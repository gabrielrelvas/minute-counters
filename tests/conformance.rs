use minute_counters::{Aggregator, CounterError, MinuteDelta, Outcome};

fn label(value: &str) -> String {
    match value {
        "<EMPTY>" => String::new(),
        "<SPACES>" => "  ".into(),
        "<LF>" => "\n".into(),
        "<LONG_ASCII>" => "x".repeat(201),
        "<UTF8_200>" => "é".repeat(100),
        "<UTF8_202>" => "é".repeat(101),
        _ => value.into(),
    }
}
fn error_code(error: CounterError) -> &'static str {
    match error {
        CounterError::InvalidLimits => "invalid_limits",
        CounterError::InvalidOperation => "invalid_operation",
        CounterError::InvalidClock => "invalid_clock",
        CounterError::FinalizedMinute => "finalized_minute",
        CounterError::Capacity => "capacity",
        CounterError::Overflow => "overflow",
    }
}

#[test]
fn all_sdks_share_the_aggregation_conformance_cases() {
    let mut core = Aggregator::default();
    let mut case = "unset";
    for (index, line) in include_str!("../contracts/aggregation/v1/cases.tsv")
        .lines()
        .enumerate()
    {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<_> = line.split('\t').collect();
        let context = format!("{case}, fixture line {}", index + 1);
        match parts[0] {
            "case" => {
                case = parts[1];
                core =
                    Aggregator::with_limits(parts[2].parse().unwrap(), parts[3].parse().unwrap())
                        .unwrap();
            }
            "record" => {
                let outcome = match parts[2] {
                    "success" => Outcome::Success,
                    "failure" => Outcome::Failure,
                    _ => panic!("Unknown fixture outcome"),
                };
                let actual = core.record_at(
                    &label(parts[1]),
                    outcome,
                    parts[3].parse().unwrap(),
                    parts[4].parse().unwrap(),
                );
                assert_eq!(
                    actual.map_err(error_code),
                    if parts[5] == "ok" {
                        Ok(())
                    } else {
                        Err(parts[5])
                    },
                    "{context}"
                );
            }
            "finalize" => {
                let actual = core.finalize(parts[1].parse().unwrap());
                if let Some(expected) = parts[2].strip_prefix("error:") {
                    assert_eq!(actual.map_err(error_code), Err(expected), "{context}");
                    continue;
                }
                let expected: Vec<MinuteDelta> = if parts[2] == "-" {
                    vec![]
                } else {
                    parts[2]
                        .split(';')
                        .map(|item| {
                            let fields: Vec<_> = item.split(',').collect();
                            MinuteDelta {
                                operation: fields[0].into(),
                                interval_start: fields[1].parse().unwrap(),
                                interval_end: fields[2].parse().unwrap(),
                                succeeded: fields[3].parse().unwrap(),
                                failed: fields[4].parse().unwrap(),
                                warnings: fields[5].parse().unwrap(),
                            }
                        })
                        .collect()
                };
                assert_eq!(actual.unwrap(), expected, "{context}");
            }
            "pending" => assert_eq!(
                core.pending_buckets(),
                parts[1].parse::<usize>().unwrap(),
                "{context}"
            ),
            "discard" => assert_eq!(
                core.discard_pending(),
                parts[1].parse::<u64>().unwrap(),
                "{context}"
            ),
            _ => panic!("Unknown fixture action: {context}"),
        }
    }
}
