package io.github.gabrielrelvas.minutecounters;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeMap;

/**
 * Bounded, single-owner, in-memory UTC-minute aggregation.
 * This class performs no I/O or synchronization. Concurrent callers synchronize externally.
 */
public final class Aggregator {
    public static final int DEFAULT_MAX_BUCKETS = 256;
    public static final long DEFAULT_MAX_COUNT = 1_000_000_000L;
    public static final long MAX_TIMESTAMP = 253_402_300_799L;

    private record Key(long minute, String operation) { }

    private static final class Counts {
        private long succeeded;
        private long failed;
        private long warnings;
    }

    private static final Comparator<Key> KEY_ORDER = Comparator.comparingLong(Key::minute)
        .thenComparing(Key::operation, Aggregator::compareScalars);

    private final TreeMap<Key, Counts> buckets = new TreeMap<>(KEY_ORDER);
    private final int maxBuckets;
    private final long maxCount;
    private long finalizedThrough = -1;

    public Aggregator() {
        this(DEFAULT_MAX_BUCKETS, DEFAULT_MAX_COUNT);
    }

    public Aggregator(int maxBuckets, long maxCount) {
        if (maxBuckets < 1 || maxBuckets > 65_536 || maxCount < 1 || maxCount > DEFAULT_MAX_COUNT) {
            throw new CounterException(CounterError.INVALID_LIMITS);
        }
        this.maxBuckets = maxBuckets;
        this.maxCount = maxCount;
    }

    /** Records one completed operation. Rejected observations never change existing counts. */
    public void recordAt(String operation, Outcome outcome, long warnings, long unixSeconds) {
        validateOperation(operation);
        Objects.requireNonNull(outcome, "Outcome is required");
        long minute = minute(unixSeconds);
        if (minute + 60 > MAX_TIMESTAMP) {
            throw new CounterException(CounterError.INVALID_CLOCK);
        }
        if (minute <= finalizedThrough) {
            throw new CounterException(CounterError.FINALIZED_MINUTE);
        }
        if (warnings < 0 || warnings > maxCount) {
            throw new CounterException(CounterError.OVERFLOW);
        }

        Key key = new Key(minute, operation);
        Counts counts = buckets.get(key);
        if (counts == null) {
            if (buckets.size() == maxBuckets) {
                throw new CounterException(CounterError.CAPACITY);
            }
            counts = new Counts();
            counts.succeeded = outcome == Outcome.SUCCESS ? 1 : 0;
            counts.failed = outcome == Outcome.FAILURE ? 1 : 0;
            counts.warnings = warnings;
            buckets.put(key, counts);
            return;
        }

        long currentOutcome = outcome == Outcome.SUCCESS ? counts.succeeded : counts.failed;
        if (currentOutcome == maxCount || counts.warnings > maxCount - warnings) {
            throw new CounterException(CounterError.OVERFLOW);
        }
        if (outcome == Outcome.SUCCESS) {
            counts.succeeded++;
        } else {
            counts.failed++;
        }
        counts.warnings += warnings;
    }

    /** Drains only completed minutes, ordered by minute then Unicode scalar label order. */
    public List<MinuteDelta> finalize(long unixSeconds) {
        long boundary = minute(unixSeconds);
        finalizedThrough = Math.max(finalizedThrough, boundary - 60);
        List<MinuteDelta> completed = new ArrayList<>();
        Iterator<Map.Entry<Key, Counts>> entries = buckets.entrySet().iterator();
        while (entries.hasNext()) {
            Map.Entry<Key, Counts> entry = entries.next();
            Key key = entry.getKey();
            if (key.minute() >= boundary) {
                break;
            }
            Counts counts = entry.getValue();
            completed.add(new MinuteDelta(key.operation(), key.minute(), key.minute() + 60,
                counts.succeeded, counts.failed, counts.warnings));
            entries.remove();
        }
        return List.copyOf(completed);
    }

    public int pendingBuckets() {
        return buckets.size();
    }

    /** Discards pending operations without resetting the finalized watermark. */
    public long discardPending() {
        long observations = 0;
        for (Counts counts : buckets.values()) {
            observations += counts.succeeded + counts.failed;
        }
        buckets.clear();
        return observations;
    }

    static long minute(long unixSeconds) {
        if (unixSeconds < 0 || unixSeconds > MAX_TIMESTAMP) {
            throw new CounterException(CounterError.INVALID_CLOCK);
        }
        return (unixSeconds / 60) * 60;
    }

    static void validateOperation(String operation) {
        if (operation == null || operation.isEmpty()) {
            throw new CounterException(CounterError.INVALID_OPERATION);
        }
        int utf8Bytes = 0;
        boolean onlyWhitespace = true;
        for (int offset = 0; offset < operation.length();) {
            char current = operation.charAt(offset);
            if (Character.isSurrogate(current)
                    && !(Character.isHighSurrogate(current) && offset + 1 < operation.length()
                        && Character.isLowSurrogate(operation.charAt(offset + 1)))) {
                throw new CounterException(CounterError.INVALID_OPERATION);
            }
            int codePoint = operation.codePointAt(offset);
            if (Character.isISOControl(codePoint)) {
                throw new CounterException(CounterError.INVALID_OPERATION);
            }
            onlyWhitespace &= Character.isWhitespace(codePoint) || Character.isSpaceChar(codePoint);
            utf8Bytes += codePoint <= 0x7F ? 1 : codePoint <= 0x7FF ? 2 : codePoint <= 0xFFFF ? 3 : 4;
            if (utf8Bytes > 200) {
                throw new CounterException(CounterError.INVALID_OPERATION);
            }
            offset += Character.charCount(codePoint);
        }
        if (onlyWhitespace) {
            throw new CounterException(CounterError.INVALID_OPERATION);
        }
    }

    private static int compareScalars(String first, String second) {
        int a = 0;
        int b = 0;
        while (a < first.length() && b < second.length()) {
            int firstPoint = first.codePointAt(a);
            int secondPoint = second.codePointAt(b);
            int order = Integer.compare(firstPoint, secondPoint);
            if (order != 0) {
                return order;
            }
            a += Character.charCount(firstPoint);
            b += Character.charCount(secondPoint);
        }
        return Integer.compare(first.length() - a, second.length() - b);
    }
}
