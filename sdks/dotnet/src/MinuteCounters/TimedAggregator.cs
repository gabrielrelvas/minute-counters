namespace MinuteCounters;

/// <summary>Integer microsecond statistics. Merge counts and sums, not means.</summary>
public sealed record DurationSummary(long Count, long TotalUs, long MinUs, long MaxUs)
{
    public double MeanMs => (double)TotalUs / Count / 1000;
}
public sealed record TimedMinuteDelta(MinuteDelta Counters, DurationSummary Duration);

/// <summary>Single-owner bounded timing core. Hosts supply monotonic elapsed time.</summary>
public sealed class TimedAggregator
{
    public const long MaxDurationUs = 86_400_000_000;
    public const long MaxTotalUs = 9_007_199_254_740_991;
    private readonly Aggregator counters;
    private readonly Dictionary<(long Minute, string Operation), DurationSummary> durations = [];
    public TimedAggregator(int maxBuckets = Aggregator.DefaultMaxBuckets, long maxCount = Aggregator.DefaultMaxCount)
    {
        counters = new Aggregator(maxBuckets, maxCount);
    }
    public void RecordAt(string operation, Outcome outcome, long warnings, long durationUs, long unixSeconds)
    {
        if (durationUs < 0 || durationUs > MaxDurationUs) throw new CounterException(CounterError.Overflow);
        Aggregator.ValidateOperation(operation);
        var key = (Aggregator.Minute(unixSeconds), operation);
        durations.TryGetValue(key, out var previous);
        var total = previous?.TotalUs ?? 0;
        if (total > MaxTotalUs - durationUs) throw new CounterException(CounterError.Overflow);
        var next = new DurationSummary((previous?.Count ?? 0) + 1, total + durationUs,
            previous is null ? durationUs : Math.Min(previous.MinUs, durationUs),
            previous is null ? durationUs : Math.Max(previous.MaxUs, durationUs));
        counters.RecordAt(operation, outcome, warnings, unixSeconds);
        durations[key] = next;
    }
    public IReadOnlyList<TimedMinuteDelta> Finalize(long unixSeconds)
    {
        var values = counters.Finalize(unixSeconds).Select(delta => {
            var key = (delta.IntervalStart, delta.Operation);
            var summary = durations[key];
            durations.Remove(key);
            return new TimedMinuteDelta(delta, summary);
        }).ToArray();
        return Array.AsReadOnly(values);
    }
    public int PendingBuckets => counters.PendingBuckets;
    public long DiscardPending()
    {
        durations.Clear();
        return counters.DiscardPending();
    }
}
