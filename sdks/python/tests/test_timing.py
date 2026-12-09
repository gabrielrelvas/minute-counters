import unittest
from minute_counters import TimedAggregator, Outcome, CounterError, ErrorCode, MAX_DURATION_US, MAX_TOTAL_US

class TimingTests(unittest.TestCase):
    def test_total_overflow_and_weighted_mean(self):
        a = TimedAggregator()
        count = MAX_TOTAL_US // MAX_DURATION_US
        for _ in range(count):
            a.record_at('q', Outcome.SUCCESS, 0, MAX_DURATION_US, 120)
        with self.assertRaises(CounterError):
            a.record_at('q', Outcome.FAILURE, 0, MAX_DURATION_US, 120)
        d = a.finalize(180)[0]
        self.assertEqual((d.duration.count, d.duration.total_us, d.counters.failed),
                         (count, count * MAX_DURATION_US, 0))
        a.record_at('q', Outcome.SUCCESS, 0, 10_000, 180)
        a.record_at('q', Outcome.SUCCESS, 0, 10_000, 180)
        first = a.finalize(240)[0].duration
        a.record_at('q', Outcome.SUCCESS, 0, 100_000, 240)
        second = a.finalize(300)[0].duration
        self.assertEqual((first.total_us + second.total_us) / (first.count + second.count) / 1000, 40)

    def test_mean_failure_and_atomic_rejection(self):
        a = TimedAggregator(max_buckets=1, max_count=1)
        a.record_at('db.users.find', Outcome.SUCCESS, 0, 10_000, 120)
        for invalid in (-1, True, 1.5, 86_400_000_001):
            with self.assertRaises(CounterError) as e:
                a.record_at('db.users.find', Outcome.FAILURE, 0, invalid, 120)
            self.assertEqual(e.exception.code, ErrorCode.OVERFLOW)
        a.record_at('db.users.find', Outcome.FAILURE, 1, 30_000, 121)
        with self.assertRaises(CounterError):
            a.record_at('other', Outcome.SUCCESS, 0, 1, 120)
        b = a.finalize(180)[0]
        self.assertEqual((b.counters.succeeded, b.counters.failed, b.counters.warnings), (1, 1, 1))
        self.assertEqual((b.duration.count, b.duration.total_us, b.duration.min_us, b.duration.max_us, b.duration.mean_ms), (2, 40_000, 10_000, 30_000, 20.0))
        with self.assertRaises(CounterError):
            a.record_at('db.users.find', Outcome.SUCCESS, 0, 1, 120)
        a.record_at('q', Outcome.SUCCESS, 0, 0, 180)
        self.assertEqual(a.pending_buckets(), 1)
        self.assertEqual(a.discard_pending(), 1)
        self.assertEqual(a.finalize(240), ())
