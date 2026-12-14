"""A numerical miss can be unchanged without meeting its independent criterion."""
from copy import deepcopy
from math import nextafter
import unittest

from .expected import deferred
from .expected.current import CurrentReport
from .preservation import assess


def report(value=1.125, *, result="u", state="closed", include=True):
    reading = dict(reference="reference", request="request", case="case", solved=True, states={"a": state})
    target = dict(id=result, value=1.0, unit="m", kind="displacement")
    record = CurrentReport()
    record.compare("test", dict(reading, values=[target]),
                   dict(reading, values=[dict(target, value=value)] if include else []))
    return dict(record.result(), observed_requests=3147)


class PreservationTests(unittest.TestCase):
    def test_exact_change_and_raw_result_are_distinct(self):
        a = report()
        same = assess(a, report(), a["input_census"], transfer=True)
        self.assertEqual(same["unchanged_misses"], 1)
        self.assertFalse(same["numerical_objective_met"])
        self.assertFalse(a["passed"])
        self.assertTrue(assess(a, report(1.0), a["input_census"], transfer=False)["numerical_objective_met"])
        with self.assertRaisesRegex(ValueError, "miss population"):
            assess(a, report(1.0), a["input_census"], transfer=True)

    def test_both_directions_one_bit_and_sign_of_zero(self):
        for v, w in [(1.125, nextafter(1.125, 0)), (1.125, nextafter(1.125, 2)), (0.0, -0.0),
                     (1.125, 0.875), (0, 0.0)]:
            a = report(v)
            for transfer in (False, True):
                with self.subTest(v=v, w=w, transfer=transfer), self.assertRaisesRegex(ValueError, "changed miss"):
                    assess(a, report(w), a["input_census"], transfer=transfer)

    def test_lost_shared_input_new_miss_or_disputed_observation(self):
        a = report()
        lost = report(result="different")
        with self.assertRaisesRegex(ValueError, "quantity population"):
            assess(lost, lost, a["input_census"], transfer=True)
        with self.assertRaisesRegex(ValueError, "new miss"):
            assess(report(1.0), a, a["input_census"], transfer=False)
        for changed in (report(state="open"), report(include=False), dict(a, observed_requests=3146),
                        dict(a, cases=a["cases"] * 2), dict(a, coverage_gaps=["one"]),
                        dict(a, misses=[]), dict(a, misses=a["misses"] * 2), dict(a, passed=True)):
            with self.assertRaises(ValueError):
                assess(a, changed, a["input_census"], transfer=False)

    def test_missing_numerical_answer_has_no_measurement_exception(self):
        a = report(1.0)
        a["passed"] = False
        quantities = [dict(id=str(i), kind="force", unit="N", value=0.0) for i in range(12)]
        a["unpublished"] = [dict(reference=deferred.ARC, request=deferred.ARC + "#930", case=deferred.NEAR_PI,
                                 first_responsible_piece="DEL-03-02", expected=quantities,
                                 current={"Err": "IncludedAngleOutOfRange { angle }"})]
        from .expected.accounting import population
        census = population(a["cases"], a["unpublished"])
        result = assess(a, deepcopy(a), census, transfer=True)
        self.assertEqual(result["unavailable"], 12)
        self.assertEqual(result["unchanged_misses"], 0)
        self.assertFalse(result["numerical_objective_met"])
        for change in (dict(current={"Err": "other"}), dict(case="unassigned"),
                       dict(first_responsible_piece=None), dict(expected=quantities[1:])):
            invalid = dict(a, unpublished=[dict(a["unpublished"][0], **change)])
            with self.assertRaises(ValueError):
                assess(a, invalid, census, transfer=False)


class BuildTests(unittest.TestCase):
    def test_no_shared_or_historical_executable(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from .numerical import Build, separate

        with TemporaryDirectory() as tmp:
            a, b = (Path(tmp) / part for part in ("a", "b"))
            for folder in (a, b):
                folder.mkdir()
                for tool in ("value", "weight", "typed", "openpipestress-runner"):
                    (folder / tool).write_bytes(b"trial")
            left, right = Build(a, a, False), Build(b, b, False)
            separate(left, right)
            for invalid in (left, Build(b, a, False), Build(a, b, False), Build(b, b, True)):
                with self.assertRaises(ValueError):
                    separate(left, invalid)
            (b / "typed").unlink()
            (b / "typed").hardlink_to(a / "typed")
            with self.assertRaisesRegex(ValueError, "shared binary"):
                separate(left, right)

    def test_bootstrap_only_before_the_first_product(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        from . import numerical

        parts = {name: SimpleNamespace(planned=True, path="crates/" + name) for name in ("MOD-03", "MOD-07")}
        first = numerical.prepare.FIRST_PRODUCT
        with (patch.object(numerical.changeset, "revisions", return_value=("old", "new")) as revisions,
              patch.object(numerical.structure, "source", return_value="structure"),
              patch.object(numerical.structure, "parse", return_value=(parts, set())),
              patch.object(numerical.changeset, "git", return_value=b"") as git):
            args = (None, "pull_request", "old", "new")
            self.assertEqual(numerical.comparison(*args), (first, "new", True))
            git.return_value = b"nonempty"
            with self.assertRaisesRegex(ValueError, "already has"):
                numerical.comparison(*args)
            git.side_effect = [b"", b"", b"", first.encode()]
            with self.assertRaisesRegex(ValueError, "not part"):
                numerical.comparison(*args)
            parts["MOD-03"].planned = False
            self.assertEqual(numerical.comparison(*args), ("old", "new", False))
            revisions.return_value = ("old", "old")
            with self.assertRaisesRegex(ValueError, "distinct"):
                numerical.comparison(*args)

    def test_mandatory_range_and_condition_attempts(self):
        from .preservation import attempts

        for case, modes in (("RF-RANGE-SKEW-E+960", ["scaled", "dense"]),
                            ("RF-LARGE-TREE-n10000-ROT", ["scaled"])):
            missing = {case: dict(reference=deferred.RF, case=case, request="id")}
            row = dict(request="id", entry="RF direct sparse", case=case, result="unresolved",
                       supplementary={mode: [dict(id=case, status="refusal")] for mode in modes})
            data = dict(details=dict(robustness=[row]))
            self.assertEqual(list(attempts(data, missing)), [case])
            row["supplementary"].pop(modes[-1])
            with self.assertRaisesRegex(ValueError, "changed retries"):
                attempts(data, missing)
