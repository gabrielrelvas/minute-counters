import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from minute_counters import Aggregator, CounterError, ErrorCode, Outcome


def label(value):
    return {"<EMPTY>": "", "<SPACES>": "  ", "<LF>": "\n",
            "<LONG_ASCII>": "x" * 201, "<UTF8_200>": "é" * 100,
            "<UTF8_202>": "é" * 101}.get(value, value)


class AggregationTests(unittest.TestCase):
    def test_shared_conformance(self):
        fixture = Path(__file__).resolve().parents[3] / "contracts/aggregation/v1/cases.tsv"
        for number, line in enumerate(fixture.read_text(encoding="utf-8").splitlines(), 1):
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            with self.subTest(line=number):
                if parts[0] == "case":
                    core = Aggregator(int(parts[2]), int(parts[3]))
                elif parts[0] == "record":
                    if parts[5] == "ok":
                        core.record_at(label(parts[1]), Outcome(parts[2]), int(parts[3]), int(parts[4]))
                    else:
                        with self.assertRaises(CounterError) as error:
                            core.record_at(label(parts[1]), Outcome(parts[2]), int(parts[3]), int(parts[4]))
                        self.assertEqual(error.exception.code.value, parts[5])
                elif parts[0] == "finalize":
                    if parts[2].startswith("error:"):
                        with self.assertRaises(CounterError) as error:
                            core.finalize(int(parts[1]))
                        self.assertEqual(error.exception.code.value, parts[2].split(":")[1])
                    else:
                        actual = core.finalize(int(parts[1]))
                        expected = [] if parts[2] == "-" else [x.split(",") for x in parts[2].split(";")]
                        self.assertEqual([(d.operation, d.interval_start, d.interval_end, d.succeeded, d.failed, d.warnings) for d in actual],
                                         [(x[0], *map(int, x[1:])) for x in expected])
                elif parts[0] == "pending":
                    self.assertEqual(core.pending_buckets(), int(parts[1]))
                elif parts[0] == "discard":
                    self.assertEqual(core.discard_pending(), int(parts[1]))
                else:
                    self.fail("Unknown fixture action")

    def test_dynamic_numbers_cannot_hide_booleans_or_floats(self):
        for invalid in [True, False, 1.0, "1", None]:
            with self.subTest(value=invalid):
                with self.assertRaises(CounterError) as error:
                    Aggregator(invalid, 10)
                self.assertIs(error.exception.code, ErrorCode.INVALID_LIMITS)
                with self.assertRaises(CounterError) as error:
                    Aggregator().record_at("GET /ready", Outcome.SUCCESS, 0, invalid)
                self.assertIs(error.exception.code, ErrorCode.INVALID_CLOCK)
                with self.assertRaises(CounterError) as error:
                    Aggregator().record_at("GET /ready", Outcome.SUCCESS, invalid, 120)
                self.assertIs(error.exception.code, ErrorCode.OVERFLOW)

    def test_negative_warning_and_invalid_outcome_do_not_mutate(self):
        core = Aggregator()
        with self.assertRaises(CounterError):
            core.record_at("GET /ready", Outcome.SUCCESS, -1, 120)
        with self.assertRaises(TypeError):
            core.record_at("GET /ready", "success", 0, 120)
        self.assertEqual(core.pending_buckets(), 0)

    def test_invalid_unicode_and_controls_are_rejected_without_echo(self):
        for operation in ["\ud800", "\udfff", "GET\x00 /ready", "GET\x85 /ready", "\u00a0"]:
            with self.subTest(operation=repr(operation)):
                with self.assertRaises(CounterError) as error:
                    Aggregator().record_at(operation, Outcome.SUCCESS, 0, 120)
                self.assertIs(error.exception.code, ErrorCode.INVALID_OPERATION)
                self.assertNotIn(operation, str(error.exception))

    def test_exported_values_are_immutable(self):
        core = Aggregator()
        core.record_at("GET /ready", Outcome.SUCCESS, 0, 120)
        values = core.finalize(180)
        self.assertIsInstance(values, tuple)
        with self.assertRaises(AttributeError):
            values[0].succeeded = 50

    def test_error_precedence_and_atomicity(self):
        core = Aggregator(1, 2)
        core.record_at("GET /ready", Outcome.SUCCESS, 2, 120)
        with self.assertRaises(CounterError) as error:
            core.record_at("POST /files", Outcome.SUCCESS, 3, 120)
        self.assertIs(error.exception.code, ErrorCode.OVERFLOW)
        with self.assertRaises(CounterError) as error:
            core.record_at("GET /ready", Outcome.FAILURE, 1, 120)
        self.assertIs(error.exception.code, ErrorCode.OVERFLOW)
        self.assertEqual(core.finalize(180)[0].failed, 0)


if __name__ == "__main__":
    unittest.main()
