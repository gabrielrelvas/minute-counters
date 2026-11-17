use minute_counters::{Aggregator, Outcome};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut counters = Aggregator::default();
    counters.record_at("POST /files", Outcome::Success, 0, 120)?;
    counters.record_at("POST /files", Outcome::Success, 1, 121)?;
    counters.record_at("POST /files", Outcome::Failure, 0, 122)?;
    for minute in counters.finalize(180)? {
        println!(
            "operation={} start={} end={} succeeded={} failed={} warnings={}",
            minute.operation,
            minute.interval_start,
            minute.interval_end,
            minute.succeeded,
            minute.failed,
            minute.warnings
        );
    }
    Ok(())
}
