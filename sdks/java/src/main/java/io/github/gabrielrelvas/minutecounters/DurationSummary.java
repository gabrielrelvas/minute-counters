package io.github.gabrielrelvas.minutecounters;

/** Integer microseconds; merge counts and sums rather than means. */
public record DurationSummary(long count, long totalUs, long minUs, long maxUs) {
    public double meanMs() { return (double) totalUs / count / 1000; }
}
