"""Small controls for the three logs. Full VER-021 runs during capture."""

from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from product.reference.raw.reconcile import reconcile
from product.reference.raw.sources import _check_effort, _current, verify_sources


class RawLogTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.logs = Path(directory.name)
        self.start = dict(test="suite", thread="ThreadId(1)", mode="SparseInteractive")
        self.typed = dict(self.start, binary="suite-0123456789abcdef", python="", request={"x": 0.0})
        self.refusal = dict(self.start, entry="value", input={"undeclared": True})
        self.call = dict(self.refusal, binary="suite", python="", site="tests/model.rs:5")
        self.error = dict(self.start, outcome={"error": "UNKNOWN_MODEL_FIELD: undeclared"})

    def write(self, stream, *events):
        with (self.logs / f"42.{stream}").open("w") as log:
            for event in events:
                print(json.dumps(event), file=log)

    def read(self):
        return reconcile(self.logs, self.logs)

    def test_refusal_before_key_check_and_its_replay_are_both_required(self):
        self.write("caller", self.call, self.error)
        self.write("raw", self.refusal, self.refusal)
        row, = self.read()
        self.assertEqual(row["input"], self.call["input"])
        self.assertEqual(row["outcome"], self.error["outcome"])
        self.assertIsNone(row["request"])
        for events in ([], [self.refusal], [self.refusal, dict(self.refusal, input={})]):
            self.write("raw", *events)
            with self.assertRaises(ValueError):
                self.read()

    def test_invented_call_or_serializer_record(self):
        self.write("caller", self.call, self.error)
        self.write("raw", self.refusal, self.refusal)
        self.write("typed", self.typed)
        with self.assertRaisesRegex(ValueError, "without a caller"):
            self.read()
        self.write("typed")
        self.write("caller")
        with self.assertRaisesRegex(ValueError, "without a caller"):
            self.read()

    def test_thread_ids_distinguish_same_names_and_can_be_reused(self):
        # Two threads in one process, followed by another run with the same pid.
        other = dict(self.start, thread="ThreadId(2)")
        typed = dict(other, entry="typed", input=self.typed["request"])
        call = dict(self.call, **typed)
        returned = dict(other, outcome={"mechanics": "MECHANICS_SOLVED"})
        self.write("caller", self.call, call, self.error, returned, self.call, self.error)
        self.write("raw", typed, self.refusal, self.refusal, dict(typed, entry="captured"),
                   dict(typed, entry="once"), self.refusal, self.refusal)
        self.write("typed", dict(self.typed, **other))
        rows = self.read()
        self.assertEqual(len(rows), 3)
        self.assertTrue(all("thread" not in row for row in rows))
        self.write("typed", dict(self.typed, **other, request={"x": -0.0}))
        with self.assertRaisesRegex(ValueError, "serializer disagrees"):
            self.read()


class SourceTests(unittest.TestCase):
    def test_either_missing_j7_family_or_a_substitution_fails(self):
        cases = [{"id": name, "request": {"model": {
            "load_cases": [{"label": name}], "pipe_segments": [], "pressure_contract": {},
        }}} for name in ("RF-CANCEL", "RF-RANGE")]
        sources = {
            "j7_inputs": {"cases": cases},
            "j7_expected": {"entries": [
                dict(id=c["id"], mode="sparse_interactive", family=c["id"], public={"error": "gate"})
                for c in cases
            ]},
            "t3_r1": {"cases": {c["id"]: {} for c in cases}},
        }
        for case in cases:
            row = dict(test="j7_rf_census_rf_control", entry="value", mode="SparseInteractive",
                       input=_current(case["request"]), request=None, outcome={"error": "gate"})
            with self.assertRaisesRegex(ValueError, "missing J7 attempts"):
                verify_sources([row], sources)
            row["input"]["model"]["substituted"] = True
            with self.assertRaisesRegex(ValueError, "substituted J7 input"):
                verify_sources([row], sources)

    def test_constant_effort_factors_must_remain_in_their_original_order(self):
        combination = {"id": "combination:ce2-p53", "terms": [
            {"load_case": "case:A", "factor": float(2**53)},
            {"load_case": "case:B", "factor": -float(2**53)},
        ]}
        row = dict(entry="value", input={"model": {"combinations": [combination]}},
                   request=None, outcome={"error": "CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT: 9007199254740992"})
        _check_effort(deepcopy(row))
        combination["terms"].reverse()
        with self.assertRaisesRegex(ValueError, "combination 8 changed"):
            _check_effort(row)
