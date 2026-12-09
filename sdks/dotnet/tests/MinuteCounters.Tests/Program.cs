using System.Globalization;
using System.Text;
using MinuteCounters;

static long Number(string value) => long.Parse(value, CultureInfo.InvariantCulture);
static string Expand(string value) => value switch
{
    "<EMPTY>" => "",
    "<SPACES>" => "  ",
    "<LF>" => "\n",
    "<LONG_ASCII>" => new string('x', 201),
    "<UTF8_200>" => new string('é', 100),
    "<UTF8_202>" => new string('é', 101),
    _ => value,
};
static void Equal<T>(T expected, T actual, string context)
{
    if (!EqualityComparer<T>.Default.Equals(expected, actual))
        throw new InvalidOperationException($"Assertion failed: {context}");
}
static void Error(string expected, Action action)
{
    try
    {
        action();
    }
    catch (CounterException error)
    {
        Equal(expected, error.Code, "stable error code");
        return;
    }
    throw new InvalidOperationException("Expected a counter-domain error");
}
static string Serialize(IReadOnlyList<MinuteDelta> values) => values.Count == 0 ? "-" :
    string.Join(';', values.Select(value => string.Join(',', value.Operation,
        value.IntervalStart.ToString(CultureInfo.InvariantCulture),
        value.IntervalEnd.ToString(CultureInfo.InvariantCulture),
        value.Succeeded.ToString(CultureInfo.InvariantCulture),
        value.Failed.ToString(CultureInfo.InvariantCulture),
        value.Warnings.ToString(CultureInfo.InvariantCulture))));

var fixture = args.Length == 1 ? args[0] : "contracts/aggregation/v1/cases.tsv";
var lines = File.ReadLines(fixture, new UTF8Encoding(false, true));
Aggregator? aggregator = null;
var cases = 0;
var steps = 0;
foreach (var line in lines)
{
    if (line.Length == 0 || line.StartsWith('#')) continue;
    var fields = line.Split('\t');
    if (fields[0] == "case")
    {
        aggregator = new Aggregator(int.Parse(fields[2], CultureInfo.InvariantCulture), Number(fields[3]));
        cases++;
        continue;
    }
    var core = aggregator ?? throw new InvalidOperationException("Fixture action before case");
    switch (fields[0])
    {
        case "record":
            var outcome = fields[2] switch
            {
                "success" => Outcome.Success,
                "failure" => Outcome.Failure,
                _ => throw new InvalidOperationException("Unknown fixture outcome"),
            };
            void Record() => core.RecordAt(Expand(fields[1]), outcome, Number(fields[3]), Number(fields[4]));
            if (fields[5] == "ok") Record();
            else Error(fields[5], Record);
            break;
        case "finalize":
            if (fields[2].StartsWith("error:", StringComparison.Ordinal))
                Error(fields[2][6..], () => core.Finalize(Number(fields[1])));
            else Equal(fields[2], Serialize(core.Finalize(Number(fields[1]))), "fixture deltas");
            break;
        case "pending": Equal(Number(fields[1]), (long)core.PendingBuckets, "pending buckets"); break;
        case "discard": Equal(Number(fields[1]), core.DiscardPending(), "discarded operations"); break;
        default: throw new InvalidOperationException("Unknown fixture action");
    }
    steps++;
}

foreach (var limits in new (int Buckets, long Count)[] { (0, 1), (65_537, 1), (1, 0), (1, -1), (1, 1_000_000_001) })
    Error("invalid_limits", () => new Aggregator(limits.Buckets, limits.Count));

var input = new Aggregator();
foreach (var label in new string?[] { null, "", "  ", "\u00a0", "GET\nsecret", "GET\u009fsecret", "\ud800", "\udc00", "a\ud800b", new string('é', 101) })
    Error("invalid_operation", () => input.RecordAt(label!, Outcome.Success, 0, 120));
foreach (var clock in new[] { long.MinValue, -1L, Aggregator.MaxTimestamp, long.MaxValue })
    Error("invalid_clock", () => input.RecordAt("GET /ready", Outcome.Success, 0, clock));
Error("invalid_clock", () => input.Finalize(long.MaxValue));
Error("overflow", () => input.RecordAt("GET /ready", Outcome.Success, -1, 120));
Error("overflow", () => input.RecordAt("GET /ready", Outcome.Success, long.MaxValue, 120));
Equal(0, input.PendingBuckets, "invalid input does not allocate");
try
{
    input.RecordAt("GET /ready", (Outcome)99, 0, 120);
    throw new InvalidOperationException("Expected invalid outcome rejection");
}
catch (ArgumentOutOfRangeException) { }

var unicode = new Aggregator();
unicode.RecordAt("😀", Outcome.Success, 0, 120);
unicode.RecordAt("\ue000", Outcome.Success, 0, 120);
Equal("\ue000", unicode.Finalize(180)[0].Operation, "Unicode scalar ordering");

var atomic = new Aggregator(1, 2);
atomic.RecordAt("GET /ready", Outcome.Success, 2, 120);
Error("overflow", () => atomic.RecordAt("GET /ready", Outcome.Failure, 1, 120));
Error("capacity", () => atomic.RecordAt("POST /files", Outcome.Success, 0, 120));
var retained = atomic.Finalize(180);
Equal(new MinuteDelta("GET /ready", 120, 180, 1, 0, 2), retained[0], "atomic rejection");
atomic.RecordAt("GET /ready", Outcome.Success, 0, 180);
Equal(1L, atomic.DiscardPending(), "discard returns outcomes only");
Error("finalized_minute", () => atomic.RecordAt("GET /ready", Outcome.Success, 0, 120));

var first = new Aggregator();
first.RecordAt("GET /ready", Outcome.Success, 0, 0);
var immutable = first.Finalize(60);
first.RecordAt("GET /ready", Outcome.Failure, 1, 60);
Equal(new MinuteDelta("GET /ready", 0, 60, 1, 0, 0), immutable[0], "export remains immutable");
if (immutable is IList<MinuteDelta> list)
{
    try
    {
        list[0] = new MinuteDelta("changed", 0, 60, 9, 9, 9);
        throw new InvalidOperationException("Expected read-only export");
    }
    catch (NotSupportedException) { }
}
var timed = new TimedAggregator(1, 1);
timed.RecordAt("db.users.find", Outcome.Success, 0, 10_000, 120);
Error("overflow", () => timed.RecordAt("db.users.find", Outcome.Failure, 0, -1, 120));
Error("overflow", () => timed.RecordAt("db.users.find", Outcome.Success, 0, 1, 120));
Error("capacity", () => timed.RecordAt("other", Outcome.Success, 0, 1, 120));
timed.RecordAt("db.users.find", Outcome.Failure, 1, 30_000, 121);
var timing = timed.Finalize(180)[0];
Equal(new DurationSummary(2, 40_000, 10_000, 30_000), timing.Duration, "duration summary includes failures");
Equal(20.0, timing.Duration.MeanMs, "duration milliseconds");
Equal(1L, timing.Counters.Failed, "failed timing outcome");
Error("finalized_minute", () => timed.RecordAt("q", Outcome.Success, 0, 1, 120));
timed.RecordAt("q", Outcome.Success, 0, 0, 180);
Equal(1, timed.PendingBuckets, "timed pending");
Equal(1L, timed.DiscardPending(), "timed discard");
Equal(0, timed.Finalize(240).Count, "timed discard clears all state");
Console.WriteLine($"PASS {cases} shared cases, {steps} fixture steps, signed inputs, Unicode, atomic errors, immutable exports and operation timings");
var boundedTiming = new TimedAggregator();
var samples = TimedAggregator.MaxTotalUs / TimedAggregator.MaxDurationUs;
for (long n = 0; n < samples; n++) boundedTiming.RecordAt("q", Outcome.Success, 0, TimedAggregator.MaxDurationUs, 120);
Error("overflow", () => boundedTiming.RecordAt("q", Outcome.Failure, 0, TimedAggregator.MaxDurationUs, 120));
var boundedDelta = boundedTiming.Finalize(180)[0];
Equal(samples, boundedDelta.Duration.Count, "timed sum overflow preserves samples");
Equal(samples * TimedAggregator.MaxDurationUs, boundedDelta.Duration.TotalUs, "timed sum overflow preserves sum");
Equal(0L, boundedDelta.Counters.Failed, "timed sum overflow preserves outcomes");
