//! Bounded, in-memory operation counters. This crate performs no I/O and owns no credentials.
//!
//! Callers supply UTC Unix seconds and fixed operation templates. Finalized minute deltas are
//! immutable. A warning is an additional annotation, not a third mutually exclusive outcome.
//! This is an aggregation building block, not an OpenTelemetry SDK or an OTLP exporter.
//!
//! ```
//! use minute_counters::{Aggregator, Outcome};
//! let mut counters = Aggregator::default();
//! counters.record_at("POST /files/{id}", Outcome::Success, 1, 120).unwrap();
//! assert!(counters.finalize(179).unwrap().is_empty());
//! let batch = counters.finalize(180).unwrap();
//! assert_eq!((batch[0].succeeded, batch[0].warnings), (1, 1));
//! ```
use std::{collections::BTreeMap, error::Error, fmt};

mod timing;
pub use timing::{
    DurationSummary, TimedAggregator, TimedMinuteDelta, MAX_DURATION_US, MAX_TOTAL_US,
};

pub const DEFAULT_MAX_BUCKETS: usize = 256;
pub const DEFAULT_MAX_COUNT: u64 = 1_000_000_000;
/// Last Unix second representable by the year-9999 integration contract.
pub const MAX_TIMESTAMP: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Success,
    Failure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CounterError {
    InvalidLimits,
    InvalidOperation,
    InvalidClock,
    FinalizedMinute,
    Capacity,
    Overflow,
}
impl fmt::Display for CounterError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidLimits => "Counter limits are outside the supported bounds",
            Self::InvalidOperation => "Operation must be a fixed nonempty template of at most 200 bytes without control characters",
            Self::InvalidClock => "Clock is outside the supported Unix time range",
            Self::FinalizedMinute => "The observation belongs to an already finalized minute",
            Self::Capacity => "The operation-minute bucket limit was reached",
            Self::Overflow => "A counter would exceed its configured limit",
        })
    }
}
impl Error for CounterError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MinuteDelta {
    pub operation: String,
    /// Inclusive UTC minute start in Unix seconds.
    pub interval_start: i64,
    /// Exclusive UTC minute end in Unix seconds.
    pub interval_end: i64,
    pub succeeded: u64,
    pub failed: u64,
    /// Explicit warning annotations. Do not add this to succeeded + failed for request totals.
    pub warnings: u64,
}

#[derive(Default)]
struct Counts {
    succeeded: u64,
    failed: u64,
    warnings: u64,
}

/// Single-owner core. Use a caller-owned try-lock for nonblocking concurrent recording.
/// Retained state is bounded by operation-minute buckets, including old unflushed minutes.
pub struct Aggregator {
    buckets: BTreeMap<(i64, String), Counts>,
    finalized_through: i64,
    max_buckets: usize,
    max_count: u64,
}
impl Default for Aggregator {
    fn default() -> Self {
        Self::with_limits(DEFAULT_MAX_BUCKETS, DEFAULT_MAX_COUNT).expect("Default limits are valid")
    }
}
impl Aggregator {
    pub fn with_limits(max_buckets: usize, max_count: u64) -> Result<Self, CounterError> {
        if !(1..=65_536).contains(&max_buckets) || !(1..=DEFAULT_MAX_COUNT).contains(&max_count) {
            return Err(CounterError::InvalidLimits);
        }
        Ok(Self {
            buckets: BTreeMap::new(),
            finalized_through: -1,
            max_buckets,
            max_count,
        })
    }

    /// Records one completed operation. Errors leave all counters unchanged.
    /// Labels are validated for bounds, not scanned for sensitive content; callers must allowlist them.
    pub fn record_at(
        &mut self,
        operation: &str,
        outcome: Outcome,
        warnings: u64,
        unix_seconds: i64,
    ) -> Result<(), CounterError> {
        if operation.trim().is_empty()
            || operation.len() > 200
            || operation.chars().any(char::is_control)
        {
            return Err(CounterError::InvalidOperation);
        }
        let minute = minute(unix_seconds)?;
        if minute.checked_add(60).is_none_or(|end| end > MAX_TIMESTAMP) {
            return Err(CounterError::InvalidClock);
        }
        if minute <= self.finalized_through {
            return Err(CounterError::FinalizedMinute);
        }
        if warnings > self.max_count {
            return Err(CounterError::Overflow);
        }
        let key = (minute, operation.to_owned());
        if let Some(count) = self.buckets.get_mut(&key) {
            let value = match outcome {
                Outcome::Success => &mut count.succeeded,
                Outcome::Failure => &mut count.failed,
            };
            if *value == self.max_count || count.warnings > self.max_count - warnings {
                return Err(CounterError::Overflow);
            }
            *value += 1;
            count.warnings += warnings;
        } else {
            if self.buckets.len() == self.max_buckets {
                return Err(CounterError::Capacity);
            }
            self.buckets.insert(
                key,
                Counts {
                    succeeded: u64::from(outcome == Outcome::Success),
                    failed: u64::from(outcome == Outcome::Failure),
                    warnings,
                },
            );
        }
        Ok(())
    }

    /// Drains only completed minutes, in deterministic minute/operation order.
    /// The watermark never moves backwards, even if the supplied clock does.
    pub fn finalize(&mut self, unix_seconds: i64) -> Result<Vec<MinuteDelta>, CounterError> {
        let boundary = minute(unix_seconds)?;
        self.finalized_through = self.finalized_through.max(boundary - 60);
        let keys: Vec<_> = self
            .buckets
            .keys()
            .take_while(|(start, _)| *start < boundary)
            .cloned()
            .collect();
        Ok(keys
            .into_iter()
            .map(|key| {
                let count = self
                    .buckets
                    .remove(&key)
                    .expect("Selected bucket remains owned");
                MinuteDelta {
                    operation: key.1,
                    interval_start: key.0,
                    interval_end: key.0 + 60,
                    succeeded: count.succeeded,
                    failed: count.failed,
                    warnings: count.warnings,
                }
            })
            .collect())
    }

    pub fn pending_buckets(&self) -> usize {
        self.buckets.len()
    }

    /// Discards unexported observations without resetting the finalized watermark.
    /// Returns observation count; warning annotations are not counted again.
    pub fn discard_pending(&mut self) -> u64 {
        let lost = self
            .buckets
            .values()
            .map(|counts| counts.succeeded + counts.failed)
            .sum();
        self.buckets.clear();
        lost
    }
}

fn minute(unix_seconds: i64) -> Result<i64, CounterError> {
    if !(0..=MAX_TIMESTAMP).contains(&unix_seconds) {
        return Err(CounterError::InvalidClock);
    }
    Ok(unix_seconds / 60 * 60)
}
