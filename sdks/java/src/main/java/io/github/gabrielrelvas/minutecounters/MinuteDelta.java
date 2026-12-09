package io.github.gabrielrelvas.minutecounters;

/**
 * Immutable completed-minute measurement. Start is inclusive and end exclusive.
 * Warnings overlap outcomes: operation totals are succeeded + failed.
 */
public record MinuteDelta(
        String operation,
        long intervalStart,
        long intervalEnd,
        long succeeded,
        long failed,
        long warnings) { }
