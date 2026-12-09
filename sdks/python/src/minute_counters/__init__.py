"""Bounded, caller-owned UTC-minute aggregation. No I/O or automatic synchronization."""

from dataclasses import dataclass
from enum import Enum
import unicodedata

__version__ = "0.1.0"
DEFAULT_MAX_BUCKETS = 256
DEFAULT_MAX_COUNT = 1_000_000_000
MAX_TIMESTAMP = 253_402_300_799


class Outcome(Enum):
    SUCCESS = "success"
    FAILURE = "failure"


class ErrorCode(Enum):
    INVALID_LIMITS = "invalid_limits"
    INVALID_OPERATION = "invalid_operation"
    INVALID_CLOCK = "invalid_clock"
    FINALIZED_MINUTE = "finalized_minute"
    CAPACITY = "capacity"
    OVERFLOW = "overflow"


_MESSAGES = {
    ErrorCode.INVALID_LIMITS: "Counter limits are outside the supported bounds",
    ErrorCode.INVALID_OPERATION: "Operation must be a fixed nonempty template of at most 200 UTF-8 bytes without controls",
    ErrorCode.INVALID_CLOCK: "Clock is outside the supported Unix time range",
    ErrorCode.FINALIZED_MINUTE: "The observation belongs to an already finalized minute",
    ErrorCode.CAPACITY: "The operation-minute bucket limit was reached",
    ErrorCode.OVERFLOW: "A counter would exceed its configured limit",
}


class CounterError(ValueError):
    """A fixed domain error; caller-provided labels are never echoed."""

    def __init__(self, code: ErrorCode):
        self.code = code
        super().__init__(_MESSAGES[code])


@dataclass(frozen=True, slots=True)
class MinuteDelta:
    operation: str
    interval_start: int
    interval_end: int
    succeeded: int
    failed: int
    warnings: int


def _minute(unix_seconds: int) -> int:
    if type(unix_seconds) is not int or not 0 <= unix_seconds <= MAX_TIMESTAMP:
        raise CounterError(ErrorCode.INVALID_CLOCK)
    return unix_seconds // 60 * 60


def _valid_operation(operation: str) -> bool:
    if not isinstance(operation, str) or len(operation) > 200 or not operation.strip():
        return False
    try:
        return len(operation.encode("utf-8")) <= 200 and not any(
            unicodedata.category(character) == "Cc" for character in operation
        )
    except UnicodeEncodeError:
        return False


class Aggregator:
    """Single-owner in-memory core. Supply whole Unix seconds and fixed labels.

    Completed deltas are immutable; a watermark rejects late writes. Hosts own
    locking, scheduling, bounded export snapshots and transport. Crashes can lose
    pending observations. Warning annotations are not additional operations.
    """

    def __init__(self, max_buckets: int = DEFAULT_MAX_BUCKETS,
                 max_count: int = DEFAULT_MAX_COUNT):
        if (type(max_buckets) is not int or type(max_count) is not int
                or not 1 <= max_buckets <= 65_536
                or not 1 <= max_count <= DEFAULT_MAX_COUNT):
            raise CounterError(ErrorCode.INVALID_LIMITS)
        self._max_buckets = max_buckets
        self._max_count = max_count
        self._finalized_through = -1
        self._buckets: dict[tuple[int, str], tuple[int, int, int]] = {}

    def record_at(self, operation: str, outcome: Outcome,
                  warnings: int, unix_seconds: int) -> None:
        if not isinstance(outcome, Outcome):
            raise TypeError("Outcome must be an Outcome enum value")
        if not _valid_operation(operation):
            raise CounterError(ErrorCode.INVALID_OPERATION)
        minute = _minute(unix_seconds)
        if minute + 60 > MAX_TIMESTAMP:
            raise CounterError(ErrorCode.INVALID_CLOCK)
        if minute <= self._finalized_through:
            raise CounterError(ErrorCode.FINALIZED_MINUTE)
        if type(warnings) is not int or not 0 <= warnings <= self._max_count:
            raise CounterError(ErrorCode.OVERFLOW)
        key = (minute, operation)
        previous = self._buckets.get(key)
        if previous is None:
            if len(self._buckets) == self._max_buckets:
                raise CounterError(ErrorCode.CAPACITY)
            previous = (0, 0, 0)
        succeeded, failed, annotations = previous
        value = succeeded if outcome is Outcome.SUCCESS else failed
        if value == self._max_count or annotations > self._max_count - warnings:
            raise CounterError(ErrorCode.OVERFLOW)
        self._buckets[key] = (
            succeeded + int(outcome is Outcome.SUCCESS),
            failed + int(outcome is Outcome.FAILURE),
            annotations + warnings,
        )

    def finalize(self, unix_seconds: int) -> tuple[MinuteDelta, ...]:
        boundary = _minute(unix_seconds)
        self._finalized_through = max(self._finalized_through, boundary - 60)
        keys = sorted(key for key in self._buckets if key[0] < boundary)
        result = []
        for minute, operation in keys:
            succeeded, failed, warnings = self._buckets.pop((minute, operation))
            result.append(MinuteDelta(operation, minute, minute + 60,
                                      succeeded, failed, warnings))
        return tuple(result)

    def pending_buckets(self) -> int:
        return len(self._buckets)

    def discard_pending(self) -> int:
        discarded = sum(succeeded + failed for succeeded, failed, _ in self._buckets.values())
        self._buckets.clear()
        return discarded


MAX_DURATION_US = 86_400_000_000
MAX_TOTAL_US = 9_007_199_254_740_991


@dataclass(frozen=True, slots=True)
class DurationSummary:
    count: int
    total_us: int
    min_us: int
    max_us: int

    @property
    def mean_ms(self) -> float:
        return self.total_us / self.count / 1000


@dataclass(frozen=True, slots=True)
class TimedMinuteDelta:
    counters: MinuteDelta
    duration: DurationSummary


class TimedAggregator:
    """Additive timing core. The host supplies monotonic elapsed microseconds."""

    def __init__(self, max_buckets=DEFAULT_MAX_BUCKETS, max_count=DEFAULT_MAX_COUNT):
        self._counters = Aggregator(max_buckets, max_count)
        self._durations = {}

    def record_at(self, operation, outcome, warnings, duration_us, unix_seconds):
        if type(duration_us) is not int or not 0 <= duration_us <= MAX_DURATION_US:
            raise CounterError(ErrorCode.OVERFLOW)
        if not _valid_operation(operation):
            raise CounterError(ErrorCode.INVALID_OPERATION)
        key = (_minute(unix_seconds), operation)
        previous = self._durations.get(key)
        total = previous.total_us if previous else 0
        if total > MAX_TOTAL_US - duration_us:
            raise CounterError(ErrorCode.OVERFLOW)
        summary = DurationSummary(
            previous.count + 1 if previous else 1, total + duration_us,
            min(previous.min_us, duration_us) if previous else duration_us,
            max(previous.max_us, duration_us) if previous else duration_us)
        self._counters.record_at(operation, outcome, warnings, unix_seconds)
        self._durations[key] = summary

    def finalize(self, unix_seconds):
        return tuple(TimedMinuteDelta(d, self._durations.pop((d.interval_start, d.operation)))
                     for d in self._counters.finalize(unix_seconds))

    def pending_buckets(self):
        return self._counters.pending_buckets()

    def discard_pending(self):
        self._durations.clear()
        return self._counters.discard_pending()


__all__ = ["Aggregator", "CounterError", "ErrorCode", "MinuteDelta", "Outcome",
           "TimedAggregator", "TimedMinuteDelta", "DurationSummary", "MAX_DURATION_US", "MAX_TOTAL_US",
           "DEFAULT_MAX_BUCKETS", "DEFAULT_MAX_COUNT", "MAX_TIMESTAMP"]
