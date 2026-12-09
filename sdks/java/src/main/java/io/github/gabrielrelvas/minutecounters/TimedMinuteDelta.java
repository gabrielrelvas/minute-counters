package io.github.gabrielrelvas.minutecounters;

/** Immutable timing extension; the original counters remain unchanged. */
public record TimedMinuteDelta(MinuteDelta counters, DurationSummary duration) { }
