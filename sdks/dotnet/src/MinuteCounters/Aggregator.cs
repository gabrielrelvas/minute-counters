using System.Text;

namespace MinuteCounters;

/// <summary>The single outcome of a completed operation.</summary>
public enum Outcome { Success, Failure }

/// <summary>Fixed domain errors that never contain caller-supplied values.</summary>
public enum CounterError { InvalidLimits, InvalidOperation, InvalidClock, FinalizedMinute, Capacity, Overflow }

/// <summary>A rejected observation or invalid configuration; existing counts remain unchanged.</summary>
public sealed class CounterException(CounterError error) : Exception(MessageFor(error))
{
    public CounterError Error { get; } = error;
    public string Code => Error switch
    {
        CounterError.InvalidLimits => "invalid_limits",
        CounterError.InvalidOperation => "invalid_operation",
        CounterError.InvalidClock => "invalid_clock",
        CounterError.FinalizedMinute => "finalized_minute",
        CounterError.Capacity => "capacity",
        CounterError.Overflow => "overflow",
        _ => throw new ArgumentOutOfRangeException(nameof(Error)),
    };
    private static string MessageFor(CounterError error) => error switch
    {
        CounterError.InvalidLimits => "Counter limits are outside the supported bounds",
        CounterError.InvalidOperation => "Operation must be a fixed nonempty template of at most 200 UTF-8 bytes without control characters",
        CounterError.InvalidClock => "Clock is outside the supported Unix time range",
        CounterError.FinalizedMinute => "The observation belongs to an already finalized minute",
        CounterError.Capacity => "The operation-minute bucket limit was reached",
        CounterError.Overflow => "A counter would exceed its configured limit",
        _ => throw new ArgumentOutOfRangeException(nameof(error)),
    };
}

/// <summary>An immutable exported delta for the half-open UTC interval [start, end).</summary>
public sealed record MinuteDelta(string Operation, long IntervalStart, long IntervalEnd, long Succeeded, long Failed, long Warnings);

/// <summary>
/// Bounded synchronous aggregation with no I/O or background work. The caller owns
/// synchronization, scheduling, fixed-label privacy policy and bounded delivery.
/// This type is single-owner and is not thread-safe.
/// </summary>
public sealed class Aggregator
{
    public const int DefaultMaxBuckets = 256;
    public const long DefaultMaxCount = 1_000_000_000;
    public const long MaxTimestamp = 253_402_300_799;
    private static readonly UTF8Encoding StrictUtf8 = new(false, true);
    private readonly Dictionary<(long Minute, string Operation), Counts> buckets = [];
    private readonly int maxBuckets;
    private readonly long maxCount;
    private long finalizedThrough = -1;

    public Aggregator(int maxBuckets = DefaultMaxBuckets, long maxCount = DefaultMaxCount)
    {
        if (maxBuckets is < 1 or > 65_536 || maxCount < 1 || maxCount > DefaultMaxCount)
            throw new CounterException(CounterError.InvalidLimits);
        this.maxBuckets = maxBuckets;
        this.maxCount = maxCount;
    }

    public int PendingBuckets => buckets.Count;

    /// <summary>Record one operation; warnings annotate rather than add operations.</summary>
    public void RecordAt(string operation, Outcome outcome, long warnings, long unixSeconds)
    {
        if (outcome is not Outcome.Success and not Outcome.Failure)
            throw new ArgumentOutOfRangeException(nameof(outcome));
        ValidateOperation(operation);
        var minute = Minute(unixSeconds);
        if (minute + 60 > MaxTimestamp) throw new CounterException(CounterError.InvalidClock);
        if (minute <= finalizedThrough) throw new CounterException(CounterError.FinalizedMinute);
        if (warnings < 0 || warnings > maxCount) throw new CounterException(CounterError.Overflow);

        var key = (minute, operation);
        if (buckets.TryGetValue(key, out var counts))
        {
            var outcomeCount = outcome == Outcome.Success ? counts.Succeeded : counts.Failed;
            // Check every addition before changing either count.
            if (outcomeCount == maxCount || counts.Warnings > maxCount - warnings)
                throw new CounterException(CounterError.Overflow);
            if (outcome == Outcome.Success) counts.Succeeded++;
            else counts.Failed++;
            counts.Warnings += warnings;
        }
        else
        {
            if (buckets.Count == maxBuckets) throw new CounterException(CounterError.Capacity);
            buckets.Add(key, new Counts
            {
                Succeeded = outcome == Outcome.Success ? 1 : 0,
                Failed = outcome == Outcome.Failure ? 1 : 0,
                Warnings = warnings,
            });
        }
    }

    /// <summary>Drain completed minutes in minute/Unicode-scalar operation order.</summary>
    public IReadOnlyList<MinuteDelta> Finalize(long unixSeconds)
    {
        var boundary = Minute(unixSeconds);
        finalizedThrough = Math.Max(finalizedThrough, boundary - 60);
        var keys = buckets.Keys.Where(key => key.Minute < boundary)
            .OrderBy(key => key.Minute)
            .ThenBy(key => key.Operation, ScalarComparer.Instance).ToArray();
        var deltas = new MinuteDelta[keys.Length];
        for (var index = 0; index < keys.Length; index++)
        {
            var key = keys[index];
            var counts = buckets[key];
            buckets.Remove(key);
            deltas[index] = new MinuteDelta(key.Operation, key.Minute, key.Minute + 60,
                counts.Succeeded, counts.Failed, counts.Warnings);
        }
        return Array.AsReadOnly(deltas);
    }

    /// <summary>Discard pending outcomes, excluding overlapping warnings; retain the watermark.</summary>
    public long DiscardPending()
    {
        var discarded = buckets.Values.Sum(counts => counts.Succeeded + counts.Failed);
        buckets.Clear();
        return discarded;
    }

    internal static long Minute(long unixSeconds)
    {
        if (unixSeconds < 0 || unixSeconds > MaxTimestamp)
            throw new CounterException(CounterError.InvalidClock);
        return unixSeconds / 60 * 60;
    }

    internal static void ValidateOperation(string operation)
    {
        if (operation is null || operation.Length > 200 || string.IsNullOrWhiteSpace(operation) || operation.Any(char.IsControl))
            throw new CounterException(CounterError.InvalidOperation);
        try
        {
            if (StrictUtf8.GetByteCount(operation) > 200)
                throw new CounterException(CounterError.InvalidOperation);
        }
        catch (EncoderFallbackException)
        {
            throw new CounterException(CounterError.InvalidOperation);
        }
    }

    private sealed class Counts
    {
        internal long Succeeded;
        internal long Failed;
        internal long Warnings;
    }

    private sealed class ScalarComparer : IComparer<string>
    {
        internal static readonly ScalarComparer Instance = new();
        public int Compare(string? left, string? right)
        {
            if (ReferenceEquals(left, right)) return 0;
            if (left is null) return -1;
            if (right is null) return 1;
            var leftRunes = left.EnumerateRunes();
            var rightRunes = right.EnumerateRunes();
            while (true)
            {
                var hasLeft = leftRunes.MoveNext();
                var hasRight = rightRunes.MoveNext();
                if (!hasLeft || !hasRight) return hasLeft.CompareTo(hasRight);
                var comparison = leftRunes.Current.Value.CompareTo(rightRunes.Current.Value);
                if (comparison != 0) return comparison;
            }
        }
    }
}
