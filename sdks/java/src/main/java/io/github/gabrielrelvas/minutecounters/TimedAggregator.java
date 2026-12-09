package io.github.gabrielrelvas.minutecounters;

import java.util.HashMap;
import java.util.List;

/** Single-owner bounded timing core. The host supplies monotonic elapsed time. */
public final class TimedAggregator {
    public static final long MAX_DURATION_US = 86_400_000_000L;
    public static final long MAX_TOTAL_US = 9_007_199_254_740_991L;
    private record Key(long minute, String operation) { }
    private final Aggregator counters;
    private final HashMap<Key, DurationSummary> durations = new HashMap<>();
    public TimedAggregator() { this(Aggregator.DEFAULT_MAX_BUCKETS, Aggregator.DEFAULT_MAX_COUNT); }
    public TimedAggregator(int maxBuckets, long maxCount) { counters = new Aggregator(maxBuckets, maxCount); }
    public void recordAt(String operation, Outcome outcome, long warnings, long durationUs, long unixSeconds) {
        if (durationUs < 0 || durationUs > MAX_DURATION_US) throw new CounterException(CounterError.OVERFLOW);
        Aggregator.validateOperation(operation);
        Key key = new Key(Aggregator.minute(unixSeconds), operation);
        DurationSummary previous = durations.get(key);
        long total = previous == null ? 0 : previous.totalUs();
        if (total > MAX_TOTAL_US - durationUs) throw new CounterException(CounterError.OVERFLOW);
        DurationSummary next = new DurationSummary(previous == null ? 1 : previous.count() + 1,
            total + durationUs, previous == null ? durationUs : Math.min(previous.minUs(), durationUs),
            previous == null ? durationUs : Math.max(previous.maxUs(), durationUs));
        counters.recordAt(operation, outcome, warnings, unixSeconds);
        durations.put(key, next);
    }
    public List<TimedMinuteDelta> finalize(long unixSeconds) {
        return counters.finalize(unixSeconds).stream().map(delta ->
            new TimedMinuteDelta(delta, durations.remove(new Key(delta.intervalStart(), delta.operation())))).toList();
    }
    public int pendingBuckets() { return counters.pendingBuckets(); }
    public long discardPending() { durations.clear(); return counters.discardPending(); }
}
