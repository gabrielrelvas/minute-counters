use crate::{Aggregator, CounterError, MinuteDelta, Outcome};
use std::collections::BTreeMap;

pub const MAX_DURATION_US: u64 = 86_400_000_000;
pub const MAX_TOTAL_US: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DurationSummary {
    pub count: u64,
    pub total_us: u64,
    pub min_us: u64,
    pub max_us: u64,
}
impl DurationSummary {
    /// Derived milliseconds. Export/merge count and total, never averages alone.
    pub fn mean_ms(&self) -> f64 {
        self.total_us as f64 / self.count as f64 / 1000.0
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimedMinuteDelta {
    pub counters: MinuteDelta,
    pub duration: DurationSummary,
}
/// Additive timing core; duration uses a caller-owned monotonic clock.
#[derive(Default)]
pub struct TimedAggregator {
    counters: Aggregator,
    durations: BTreeMap<(i64, String), DurationSummary>,
}
impl TimedAggregator {
    pub fn with_limits(max_buckets: usize, max_count: u64) -> Result<Self, CounterError> {
        Ok(Self {
            counters: Aggregator::with_limits(max_buckets, max_count)?,
            durations: BTreeMap::new(),
        })
    }
    pub fn record_at(
        &mut self,
        operation: &str,
        outcome: Outcome,
        warnings: u64,
        duration_us: u64,
        unix_seconds: i64,
    ) -> Result<(), CounterError> {
        if duration_us > MAX_DURATION_US {
            return Err(CounterError::Overflow);
        }
        if operation.trim().is_empty()
            || operation.len() > 200
            || operation.chars().any(char::is_control)
        {
            return Err(CounterError::InvalidOperation);
        }
        let key = (crate::minute(unix_seconds)?, operation.to_owned());
        let previous = self.durations.get(&key);
        let total = previous.map_or(0, |d| d.total_us);
        if total > MAX_TOTAL_US - duration_us {
            return Err(CounterError::Overflow);
        }
        let next = DurationSummary {
            count: previous.map_or(1, |d| d.count + 1),
            total_us: total + duration_us,
            min_us: previous.map_or(duration_us, |d| d.min_us.min(duration_us)),
            max_us: previous.map_or(duration_us, |d| d.max_us.max(duration_us)),
        };
        self.counters
            .record_at(operation, outcome, warnings, unix_seconds)?;
        self.durations.insert(key, next);
        Ok(())
    }
    pub fn finalize(&mut self, unix_seconds: i64) -> Result<Vec<TimedMinuteDelta>, CounterError> {
        Ok(self
            .counters
            .finalize(unix_seconds)?
            .into_iter()
            .map(|counters| {
                let duration = self
                    .durations
                    .remove(&(counters.interval_start, counters.operation.clone()))
                    .expect("Every timed outcome has a summary");
                TimedMinuteDelta { counters, duration }
            })
            .collect())
    }
    pub fn pending_buckets(&self) -> usize {
        self.counters.pending_buckets()
    }
    pub fn discard_pending(&mut self) -> u64 {
        self.durations.clear();
        self.counters.discard_pending()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn total_overflow_is_atomic() {
        let mut a = TimedAggregator::default();
        a.record_at("q", Outcome::Success, 0, 1, 120).unwrap();
        a.durations.get_mut(&(120, "q".into())).unwrap().total_us = MAX_TOTAL_US;
        assert_eq!(
            a.record_at("q", Outcome::Failure, 0, 1, 120),
            Err(CounterError::Overflow)
        );
        let batch = a.finalize(180).unwrap();
        assert_eq!(batch[0].counters.failed, 0);
        assert_eq!(batch[0].duration.total_us, MAX_TOTAL_US);
    }
}
