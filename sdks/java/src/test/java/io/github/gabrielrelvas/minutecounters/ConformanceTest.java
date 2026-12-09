package io.github.gabrielrelvas.minutecounters;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** Dependency-free test entry point; assertions are active without the -ea flag. */
public final class ConformanceTest {
    private static int assertions;

    private ConformanceTest() { }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("Supply the aggregation conformance fixture path");
        }
        int cases = sharedCases(Path.of(args[0]));
        localValidation();
        TimedAggregator timed = new TimedAggregator(1, 1);
        timed.recordAt("db.users.find", Outcome.SUCCESS, 0, 10_000, 120);
        boolean rejected = false;
        try { timed.recordAt("db.users.find", Outcome.SUCCESS, 0, 1, 120); }
        catch (CounterException e) { rejected = e.error() == CounterError.OVERFLOW; }
        require(rejected, "timed overflow rejects atomically");
        timed.recordAt("db.users.find", Outcome.FAILURE, 1, 30_000, 121);
        var timing = timed.finalize(180).get(0);
        require(timing.duration().equals(new DurationSummary(2, 40_000, 10_000, 30_000)), "timing summary");
        require(timing.duration().meanMs() == 20.0, "timing milliseconds");
        require(timing.counters().failed() == 1, "failed queries are timed");
        timed.recordAt("q", Outcome.SUCCESS, 0, 0, 180);
        require(timed.pendingBuckets() == 1 && timed.discardPending() == 1, "timed discard");
        require(timed.finalize(240).isEmpty(), "timed state cleared");
        var bounded = new TimedAggregator();
        long samples = TimedAggregator.MAX_TOTAL_US / TimedAggregator.MAX_DURATION_US;
        for (long n = 0; n < samples; n++) bounded.recordAt("q", Outcome.SUCCESS, 0, TimedAggregator.MAX_DURATION_US, 120);
        boolean sumRejected = false;
        try { bounded.recordAt("q", Outcome.FAILURE, 0, TimedAggregator.MAX_DURATION_US, 120); }
        catch (CounterException e) { sumRejected = e.error() == CounterError.OVERFLOW; }
        require(sumRejected, "timed sum overflow");
        var boundedDelta = bounded.finalize(180).get(0);
        require(boundedDelta.duration().count() == samples && boundedDelta.duration().totalUs() == samples * TimedAggregator.MAX_DURATION_US && boundedDelta.counters().failed() == 0, "sum overflow is atomic");
        System.out.println("PASS Java SDK: " + cases + " shared cases, " + assertions + " assertions");
    }

    private static int sharedCases(Path fixture) throws Exception {
        Aggregator core = null;
        String name = "uninitialized";
        int cases = 0;
        int lineNumber = 0;
        for (String line : Files.readAllLines(fixture, StandardCharsets.UTF_8)) {
            lineNumber++;
            if (line.isBlank() || line.startsWith("#")) {
                continue;
            }
            String[] fields = line.split("\t", -1);
            try {
                switch (fields[0]) {
                    case "case" -> {
                        require(fields.length == 4, "case column count");
                        core = new Aggregator(Integer.parseInt(fields[2]), Long.parseLong(fields[3]));
                        name = fields[1];
                        cases++;
                    }
                    case "record" -> {
                        require(core != null && fields.length == 6, "record columns/state");
                        final Aggregator current = core;
                        Outcome outcome = switch (fields[2]) {
                            case "success" -> Outcome.SUCCESS;
                            case "failure" -> Outcome.FAILURE;
                            default -> throw new AssertionError("Unknown fixture outcome");
                        };
                        expectCode(fields[5], () -> current.recordAt(label(fields[1]), outcome,
                            Long.parseLong(fields[3]), Long.parseLong(fields[4])));
                    }
                    case "finalize" -> {
                        require(core != null && fields.length == 3, "finalize columns/state");
                        final Aggregator current = core;
                        long second = Long.parseLong(fields[1]);
                        if (fields[2].startsWith("error:")) {
                            expectCode(fields[2].substring(6), () -> current.finalize(second));
                        } else {
                            equal(expectedDeltas(fields[2]), current.finalize(second), "finalized deltas");
                        }
                    }
                    case "pending" -> {
                        require(core != null && fields.length == 2, "pending columns/state");
                        equal(Integer.parseInt(fields[1]), core.pendingBuckets(), "pending buckets");
                    }
                    case "discard" -> {
                        require(core != null && fields.length == 2, "discard columns/state");
                        equal(Long.parseLong(fields[1]), core.discardPending(), "discarded operations");
                    }
                    default -> throw new AssertionError("Unknown fixture instruction");
                }
            } catch (AssertionError | RuntimeException failure) {
                throw new AssertionError("Conformance failure in case " + name + ", line " + lineNumber, failure);
            }
        }
        require(cases > 0, "fixture must contain cases");
        return cases;
    }

    private static String label(String value) {
        return switch (value) {
            case "<EMPTY>" -> "";
            case "<SPACES>" -> "  ";
            case "<LF>" -> "\n";
            case "<LONG_ASCII>" -> "x".repeat(201);
            case "<UTF8_200>" -> "é".repeat(100);
            case "<UTF8_202>" -> "é".repeat(101);
            default -> value;
        };
    }

    private static List<MinuteDelta> expectedDeltas(String value) {
        if (value.equals("-")) {
            return List.of();
        }
        List<MinuteDelta> result = new ArrayList<>();
        for (String item : value.split(";", -1)) {
            String[] fields = item.split(",", -1);
            require(fields.length == 6, "delta column count");
            result.add(new MinuteDelta(fields[0], Long.parseLong(fields[1]), Long.parseLong(fields[2]),
                Long.parseLong(fields[3]), Long.parseLong(fields[4]), Long.parseLong(fields[5])));
        }
        return List.copyOf(result);
    }

    private static void localValidation() {
        for (int buckets : new int[] {Integer.MIN_VALUE, -1, 0, 65_537, Integer.MAX_VALUE}) {
            expectCode("invalid_limits", () -> new Aggregator(buckets, 1));
        }
        for (long count : new long[] {Long.MIN_VALUE, -1, 0, 1_000_000_001L, Long.MAX_VALUE}) {
            expectCode("invalid_limits", () -> new Aggregator(1, count));
        }
        Aggregator core = new Aggregator();
        for (String invalid : new String[] {null, "\uD800", "\uDC00", "x\uD800x", "x\uDC00x",
                "\u00A0", "\u2007", "\u202F", "x\u0000", "x\u007F", "x\u0085", "x\u009F"}) {
            expectCode("invalid_operation", () -> core.recordAt(invalid, Outcome.SUCCESS, 0, 120));
        }
        equal(0, core.pendingBuckets(), "invalid labels never allocate buckets");
        for (long second : new long[] {Long.MIN_VALUE, -1, Aggregator.MAX_TIMESTAMP, Long.MAX_VALUE}) {
            expectCode("invalid_clock", () -> core.recordAt("GET /ready", Outcome.SUCCESS, 0, second));
        }
        expectCode("invalid_clock", () -> core.finalize(Long.MAX_VALUE));
        expectCode("overflow", () -> core.recordAt("GET /ready", Outcome.SUCCESS, -1, 120));
        expectCode("overflow", () -> core.recordAt("GET /ready", Outcome.SUCCESS, Long.MAX_VALUE, 120));
        try {
            core.recordAt("GET /ready", null, 0, 120);
            throw new AssertionError("Null outcome must be rejected");
        } catch (NullPointerException expected) {
            assertions++;
        }
        equal(0, core.pendingBuckets(), "invalid arguments never allocate buckets");

        String preserved = " \u200B GET /ready ";
        core.recordAt(preserved, Outcome.SUCCESS, 1, 120);
        List<MinuteDelta> deltas = core.finalize(180);
        equal(preserved, deltas.get(0).operation(), "labels are not normalized");
        try {
            deltas.clear();
            throw new AssertionError("Finalized list must be immutable");
        } catch (UnsupportedOperationException expected) {
            assertions++;
        }
        expectCode("finalized_minute", () -> core.recordAt("GET /ready", Outcome.SUCCESS, -1, 120));
        expectCode("invalid_operation", () -> core.recordAt("", Outcome.SUCCESS, -1, -1));
        equal(0L, core.discardPending(), "exported deltas no longer consume pending state");

        Aggregator bounded = new Aggregator(1, 1);
        bounded.recordAt("first", Outcome.SUCCESS, 0, 120);
        expectCode("overflow", () -> bounded.recordAt("second", Outcome.SUCCESS, 2, 120));
        expectCode("capacity", () -> bounded.recordAt("second", Outcome.SUCCESS, 0, 120));
        equal(List.of(new MinuteDelta("first", 120, 180, 1, 0, 0)), bounded.finalize(180),
            "errors preserve previous measurements");
        equal("Operation must be a fixed nonempty template of at most 200 bytes without control characters",
            new CounterException(CounterError.INVALID_OPERATION).getMessage(), "fixed safe error message");
    }

    private static void expectCode(String expected, Runnable action) {
        try {
            action.run();
            equal("ok", expected, "expected domain error was not raised");
        } catch (CounterException failure) {
            equal(expected, failure.error().code(), "domain error code");
        }
    }

    private static void require(boolean condition, String message) {
        assertions++;
        if (!condition) {
            throw new AssertionError(message);
        }
    }

    private static void equal(Object expected, Object actual, String message) {
        require(expected.equals(actual), message + ": expected " + expected + ", got " + actual);
    }
}
