package io.github.gabrielrelvas.minutecounters;

/** Fixed domain classifications shared across the aggregation SDKs. */
public enum CounterError {
    INVALID_LIMITS("invalid_limits", "Counter limits are outside the supported bounds"),
    INVALID_OPERATION("invalid_operation", "Operation must be a fixed nonempty template of at most 200 bytes without control characters"),
    INVALID_CLOCK("invalid_clock", "Clock is outside the supported Unix time range"),
    FINALIZED_MINUTE("finalized_minute", "The observation belongs to an already finalized minute"),
    CAPACITY("capacity", "The operation-minute bucket limit was reached"),
    OVERFLOW("overflow", "A counter would exceed its configured limit");

    private final String code;
    private final String message;

    CounterError(String code, String message) {
        this.code = code;
        this.message = message;
    }

    public String code() {
        return code;
    }

    public String message() {
        return message;
    }
}
