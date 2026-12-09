package io.github.gabrielrelvas.minutecounters;

import java.util.Objects;

/** Aggregation failure with a stable code and no caller input in its message. */
public final class CounterException extends RuntimeException {
    private static final long serialVersionUID = 1L;
    private final CounterError error;

    public CounterException(CounterError error) {
        super(Objects.requireNonNull(error, "Error classification is required").message());
        this.error = error;
    }

    public CounterError error() {
        return error;
    }
}
