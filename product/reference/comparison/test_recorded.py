"""DEL-02-01 VER-013 to VER-015. Perturb copies of recorded cases only."""

import json
import math
import shutil
import subprocess
import sys
import tempfile
import unittest
from itertools import groupby
from pathlib import Path

from product.reference.archive import recorded_cases
from product.reference.comparison import compare_recorded


def control_cases():
    # A two-case request with stateful supports and member and support loads.
    records = recorded_cases(package="rt_a3_s6")
    for _, group in groupby(records, key=lambda r: r["request"]):
        cases = list(group)
        if (len(cases) == 2 and cases[0]["states"] and cases[0]["states"] != cases[1]["states"]
                and min(case["rcond"] for case in cases) > 1.5e-8):
            return cases
    raise AssertionError("No two-case rt_a3_s6 control with support states")


def change(case, row, value):
    return case | {"values": [v | {"value": value} if v["id"] == row["id"] else v
                              for v in case["values"]]}


class RecordedTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.record, cls.second = control_cases()
        cls.required = [v for v in cls.record["values"] if v["required"]]

    def check(self, record, trial, passed, releases=()):
        result = compare_recorded(record, trial, releases)
        self.assertEqual(result.passed, passed, result.failures)

    def test_case_presence_states_and_identity(self):
        row = self.required[0]
        rows = self.record["values"]
        self.check(self.record, self.record, True)
        self.check(self.record, None, False)
        self.check(self.record, self.record | {"solved": False}, False)
        self.check(self.record, self.record | {"states": {}}, False)
        self.check(self.record, self.record | {"states": self.second["states"]}, False)
        self.check(self.record, self.record | {"case": self.second["case"]}, False)
        self.check(self.record, self.record | {"values": [v for v in rows if v != row]}, False)
        self.check(self.record, self.record | {"values": [*rows, row | {"id": "new"}]}, True)
        self.check(self.record, self.record | {"values": list(reversed(rows))}, True)
        self.check(self.record, change(self.record, row, math.inf), False)
        wrong = [r | {"unit": "wrong"} if r == row else r for r in rows]
        self.check(self.record, self.record | {"values": wrong}, False)
        with self.assertRaises(ValueError):
            compare_recorded(self.record, self.record | {"values": [*rows, row]})
        self.check(self.record, change(self.record, row, 1e25), False)
        combo = self.record | {"combination": True}
        self.check(combo, change(combo, row, 1e25), True)

    def test_each_kind_at_its_recorded_scale(self):
        for kind, magnitude, limit in (
            ("displacement", 1, 1.0001e-8), ("rotation", 1, 1.0001e-8),
            ("force", 1e8, 1.0001), ("moment", 1e8, 1.0001), ("stress", 1e8, 1.1),
        ):
            with self.subTest(kind=kind):
                a, b = [v for v in self.required if v["kind"] == kind][:2]
                record = self.record | {"values": [a | {"value": 0}, b | {"value": -magnitude}]}
                for direction, passed in ((math.inf, False), (limit, True), (0, True)):
                    self.check(record, change(record, a, math.nextafter(limit, direction)), passed)

    def test_recorded_condition_only(self):
        row = self.required[0]
        low = self.record | {"rcond": 1e-9}
        high = self.record
        moved = change(high, row, 1e25)
        self.check(low, moved, True)
        self.check(low, moved | {"states": self.second["states"]}, False)
        self.check(low, moved | {"values": []}, False)
        self.check(high, moved | {"rcond": 1e-9}, False)
        self.check(high | {"rcond": 1.5e-8}, moved, False)

    def test_prescribed_normal_cannot_enlarge_force_allowance(self):
        record = next(r for r in recorded_cases(package="rt_a3_nonlinear")
                      if r["request"].startswith("f8294b92e381") and r["case"] == "case:main")
        forces = [v for v in record["values"] if v["kind"] == "force"]
        self.assertEqual(max(abs(f["value"]) for f in forces), 25000)
        self.assertFalse(any("normal_reaction_input" in v["id"] for v in forces))
        row = min(forces, key=lambda v: abs(v["value"]))
        for shift, verdict in [(0.0003, True), (0.0005, False)]:
            self.check(record, change(record, row, row["value"] + shift), verdict)

    def test_scale_includes_physical_values_even_when_presence_is_optional(self):
        a, b = [v for v in self.required if v["kind"] == "force"][:2]
        record = self.record | {"values": [a | {"value": 0}, b | {"value": 1e8, "required": False}]}
        self.check(record, record | {"values": [a | {"value": 0.5}]}, True)
        self.check(record, record | {"values": [a | {"value": 2}]}, False)

    def test_support_loads_share_scale_with_member_within_one_case(self):
        def scaled(case, kind, magnitude):
            rows = [r for r in case["values"] if r["required"] and r["kind"] == kind]
            member = next(r for r in rows if "element_local_" in r["id"])
            support = next(r for r in rows if "support_reaction_component" in r["id"])
            return case | {"values": [member | {"value": 0}, support | {"value": magnitude}]}

        for kind in ("force", "moment"):
            with self.subTest(kind=kind):
                large = scaled(self.record, kind, 1e8)
                small = scaled(self.second, kind, 10)
                self.check(large, change(large, large["values"][0], 0.1), True)
                self.check(small, change(small, small["values"][0], 0.1), False)

    def test_single_release_needs_independent_agreement(self):
        first, second = [r for r in self.required if r["kind"] == "stress"][:2]
        trial = change(self.record, first, 1e12)
        evidence = self.record | {"reference": "independent control",
                                  "values": [first | {"value": 1e12}]}
        release = dict(request=self.record["request"], case=self.record["case"],
                       result=first["id"], requirement="REQ-044", expected=evidence)
        self.check(self.record, trial, True, [release])
        self.check(self.record, change(trial, second, 1e12), False, [release])
        self.check(self.record, trial | {"states": self.second["states"]}, False, [release])
        for key in release:
            with self.subTest(missing=key):
                damaged = release.copy()
                del damaged[key]
                self.check(self.record, trial, False, [damaged])
        state = next(iter(self.record["states"]))
        self.check(self.record, trial, False, [release | {"result": state}])
        self.check(self.record, trial, False, [release | {"case": self.second["case"]}])
        self.check(self.record, trial, False, [release | {"requirement": "all"}])
        for row in (first, second):
            wrong = evidence | {"values": [row]}
            self.check(self.record, trial, False, [release | {"expected": wrong}])

    def test_replay_in_isolation(self):
        with tempfile.TemporaryDirectory() as directory:
            shutil.copyfile(Path(__file__).with_name("__init__.py"), Path(directory, "comparison.py"))
            script = """
import json, sys
sys.path.insert(0, ".")
from comparison import compare_recorded
record, changed = json.load(sys.stdin)
assert compare_recorded(record, record).passed
assert not compare_recorded(record, changed).passed
"""
            changed = change(self.record, self.required[0], 1e25)
            subprocess.run([sys.executable, "-I", "-S", "-B", "-c", script], cwd=directory,
                           text=True, input=json.dumps([self.record, changed]), check=True)
