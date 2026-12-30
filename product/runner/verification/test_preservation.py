"""A numerical miss can be unchanged without meeting its independent criterion."""
from copy import deepcopy
from math import nextafter
import unittest

from .expected import deferred
from .expected.current import CurrentReport
from .expected.binding import published
from .preservation import assess


def report(value=1.125, *, result="u", state="closed", include=True):
    reading = dict(reference="reference", request="request", case="case", solved=True, states={"a": state})
    target = dict(id=result, value=1.0, unit="m", kind="displacement")
    record = CurrentReport()
    actual = dict(target, value=value)
    actual["published"] = [published(actual)]
    record.compare("test", dict(reading, values=[target]),
                   dict(reading, values=[actual] if include else []))
    return dict(record.result(), observed_requests=3147)


class PreservationTests(unittest.TestCase):
    def test_a_missing_miss_in_a_still_failing_case_is_not_a_resolution(self):
        def pair(second):
            case = dict(reference="beam", request="cantilever", case="tip", solved=True, states={})
            targets = [dict(id=name, kind="force", unit="N", value=0.0) for name in ("x", "y")]
            actual = [dict(row, value=value) for row, value in zip(targets, (1.0, second), strict=True)]
            for row in actual:
                row["published"] = [published(row)]
            record = CurrentReport()
            record.compare("test", dict(case, values=targets), dict(case, values=actual))
            return dict(record.result(), observed_requests=3147)

        original = pair(2.0)
        census = original["input_census"]
        self.assertEqual(len(original["misses"]), 2)
        damaged = dict(original, misses=original["misses"][:1])
        for before, after in ((original, damaged), (damaged, original), (damaged, damaged)):
            with self.assertRaisesRegex(ValueError, "unreported CON-02 failure.*'y'"):
                assess(before, after, census, transfer=False)

        first, second = original["above_tenth"]
        omitted = dict(damaged, above_tenth=[first])
        for candidate in (omitted, dict(omitted, cases=[dict(omitted["cases"][0], answers=None)])):
            with self.assertRaisesRegex(ValueError, "unsupported resolution.*'y'"):
                assess(original, candidate, census, transfer=False)

        for uses in ([first], [first, dict(second, observed=-2.0)], [first, dict(second, limit="0")]):
            with self.assertRaisesRegex(ValueError, "inconsistent CON-02 failure.*'y'"):
                assess(original, dict(original, above_tenth=uses), census, transfer=False)

        improved = pair(1e-4)
        self.assertEqual(len(improved["above_tenth"]), 2)
        result = assess(original, improved, census, transfer=False)
        self.assertEqual((result["unchanged_misses"], result["resolved_misses"]), (1, 1))
        with self.assertRaisesRegex(ValueError, "miss population"):
            assess(original, improved, census, transfer=True)

    def test_a_reference_specific_miss_needs_no_con02_referral(self):
        case = dict(reference="beam", request="inputs", case="load", solved=True, states={})
        target = dict(id="weight", kind="force", unit="N", value=1.0, origin="without_solve", criterion=0.0)
        observed = dict(target, value=2.0)
        record = CurrentReport()
        record.compare("test", dict(case, values=[target]),
                       dict(case, values=[dict(observed, published=[published(observed)])]))
        actual = dict(record.result(), observed_requests=3147)
        self.assertEqual(actual["above_tenth"], [])
        result = assess(actual, deepcopy(actual), actual["input_census"], transfer=False)
        self.assertEqual(result["unchanged_misses"], 1)

    def test_the_transfer_preserves_passing_values_before_and_after_conversion(self):
        from .expected.report import Report

        high = 1.9925434121760655
        low = nextafter(high, 0.)
        self.assertEqual(low / 1000, high / 1000)
        for a, b in [(low, high), (1., nextafter(1., 2.)), (0., -0.)]:
            address = dict(reference="reference", request="request", case="case", solved=True, states={})
            target = dict(id="u", unit="m", kind="displacement", value=a / 1000)
            expected = dict(address, values=[target])
            observations, reports = [], []
            for raw in (a, b):
                source = published(dict(id="u", unit="mm", value=raw))
                observation = dict(address, values=[dict(target, value=raw / 1000, published=[source])])
                observations.append(observation)
                single = CurrentReport()
                single.compare("model", expected, observation)
                self.assertTrue(single.result()["passed"])
                reports.append(dict(single.result(), observed_requests=3147))
            pair = Report()
            pair.compare("model", expected, *observations)
            self.assertFalse(pair.result()["passed"])
            with self.assertRaisesRegex(ValueError, "changed publication"):
                assess(*reports, reports[0]["input_census"], transfer=True)
            assess(*reports, reports[0]["input_census"], transfer=False)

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
                                 next_examination="DEL-03-02", first_responsible_piece="DEL-03-15",
                                 public_geometry_piece="DEL-03-09", expected=quantities,
                                 current={"Err": "IncludedAngleOutOfRange { angle }"})]
        from .expected.accounting import population
        census = population(a["cases"], a["unpublished"])
        result = assess(a, deepcopy(a), census, transfer=True)
        self.assertEqual(result["unavailable"], 12)
        self.assertEqual((result["unformed_inputs"], result["withheld_combinations"]), (1, 0))
        self.assertEqual(result["unchanged_misses"], 0)
        self.assertFalse(result["numerical_objective_met"])
        for change in (dict(current={"Err": "other"}), dict(case="unassigned"),
                       dict(first_responsible_piece=None), dict(first_responsible_piece="DEL-03-02"),
                       dict(next_examination="DEL-03-15"), dict(public_geometry_piece=None),
                       dict(expected=quantities[1:])):
            invalid = dict(a, unpublished=[dict(a["unpublished"][0], **change)])
            with self.assertRaises(ValueError):
                assess(a, invalid, census, transfer=False)

        reference, request, case = deferred.HELD
        a["unpublished"].append(dict(reference=reference, request=request, case=case, expected=deferred.held_targets(),
                                     current=dict(reason=deferred.WITHHELD, affected_refs=[case])))
        census = population(a["cases"], a["unpublished"])
        result = assess(a, deepcopy(a), census, transfer=False)
        self.assertEqual(result["unavailable"], 15)
        self.assertEqual((result["unformed_inputs"], result["withheld_combinations"]), (1, 1))

    def test_direct_assignment_preserves_each_distinct_obligation(self):
        for group in (deferred.LENGTHS, deferred.SCALES, deferred.LARGE):
            for name in group:
                self.assertEqual(deferred.assignment(deferred.RF, name), dict(
                    next_examination="DEL-03-02",
                    first_responsible_piece="DEL-03-15" if group is deferred.LARGE else "DEL-03-02",
                    public_geometry_piece="DEL-03-09" if group is deferred.LENGTHS else None))
                self.assertFalse(deferred.assignment(deferred.ARC, name))
        self.assertFalse(deferred.assignment(deferred.RF, deferred.NEAR_PI))
        self.assertFalse(deferred.assignment(deferred.RF, "unknown"))


class BuildTests(unittest.TestCase):
    def test_no_shared_or_historical_executable(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from .numerical import Build, separate

        with TemporaryDirectory() as tmp:
            a, b = (Path(tmp) / part for part in ("a", "b"))
            for folder in (a, b):
                folder.mkdir()
                for tool in ("value", "weight", "typed", "units", "openpipestress-runner"):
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


class PublishedUnitsTests(unittest.TestCase):
    def test_binary64_neighbors_that_collide_after_conversion(self):
        from .expected.report import Report
        from .expected.systems.system_common import Observations

        for source_unit, kind, unit, start in [
            ("mm", "displacement", "m", 1.9925434121760655),
            ("MPa", "stress", "Pa", 1.6968677854477106),
        ]:
            def observed(value):
                row = dict(id="result", entity_ref="item", kind="value", basis_ref=dict(
                    ref_type="load_case", ref_id="case"), unit=source_unit, value=value)
                response = Observations(dict(results=[row], status=dict(mechanics="MECHANICS_SOLVED")))
                return response.observed("item", kind, lambda o: o.read("case", "value", "item", kind))

            first, second = observed(start), observed(nextafter(start, float("inf")))
            self.assertEqual(first["value"], second["value"])
            self.assertNotEqual(first["published"], second["published"])
            common = dict(reference="test", request="request", case="case", solved=True, states={})
            expected = dict(common, values=[dict(id="item", kind=kind, unit=unit, value=0.0)])
            pair = Report()
            trials = [dict(common, values=[row]) for row in (first, second)]
            pair.compare("model", expected, *trials)
            self.assertFalse(pair.result()["measured_misses_identical"])
            reports = []
            for trial in trials:
                single = CurrentReport()
                single.compare("model", expected, trial)
                reports.append(dict(single.result(), observed_requests=3147))
            with self.assertRaisesRegex(ValueError, "changed miss"):
                assess(*reports, reports[0]["input_census"], transfer=True)

    def test_no_publication_or_different_unit_cannot_establish_preservation(self):
        before = report()
        for raw in (None, [], [published(dict(id="u", unit="mm", value=1125.0))]):
            changed = deepcopy(before)
            changed["misses"][0]["publication"] = raw
            with self.assertRaises(ValueError):
                assess(before, changed, before["input_census"], transfer=True)
        before["misses"][0]["publication"] = None
        with self.assertRaises(ValueError):
            assess(before, deepcopy(before), before["input_census"], transfer=True)
