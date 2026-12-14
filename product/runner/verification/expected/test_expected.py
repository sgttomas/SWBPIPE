"""Exercise the boundary between the independent readers and the SI comparator."""

import math
import struct
import unittest
from copy import deepcopy
from dataclasses import replace

from product.reference.comparison import compare_expected
from product.reference.direct.inventory import inventory

from .binding import direct, published, readings, validate
from .population import direct_inventory
from .report import Report
from .robustness import convert


def value(name, amount, kind="force", unit="N", **identity):
    return direct(dict(id=name, value=amount, kind=kind, unit=unit, **identity))


def case(*values, name="A", combination=False):
    return dict(
        request="R",
        case=name,
        combination=combination,
        reference="example",
        values=list(values),
        solved=True,
        states={},
    )


class CallerTests(unittest.TestCase):
    def test_preserving_a_miss_does_not_turn_it_into_an_accurate_answer(self):
        expected = case(value("force", 1.0))
        before = case(value("force", 2.0))
        before["values"][0]["published"] = [published(before["values"][0])]
        report = Report()
        report.compare("solve", expected, before, deepcopy(before))
        result = report.result()
        self.assertTrue(result["measured_misses_identical"])
        self.assertFalse(result["passed"])
        self.assertFalse(result["cases"][0]["moved_passed"])
        self.assertFalse(result["cases"][0]["change_passed"])
        report.gap("solve", "incomplete population")
        self.assertFalse(report.result()["measured_misses_identical"])

    def test_equal_error_or_improvement_does_not_show_an_unchanged_move(self):
        expected = case(value("force", 1.0))
        for start, stop in [
            (2.0, math.nextafter(2.0, 1.0)),
            (2.0, math.nextafter(2.0, 3.0)),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 2.0),
            (0.0, -0.0),
        ]:
            with self.subTest(start=start, stop=stop):
                report = Report()
                report.compare("solve", expected, case(value("force", start)), case(value("force", stop)))
                self.assertFalse(report.result()["measured_misses_identical"])

    def test_partial_or_mixed_observations_cannot_establish_exactness(self):
        expected = case(value("force", 1.0), value("second", 0.0))
        earlier = case(value("force", 2.0), value("second", 1.0))
        for later in [case(value("force", 2.0)), case(value("force", 2.0), value("second", -1.0)),
                      dict(earlier, solved=False), dict(earlier, states={"rest": "closed"})]:
            report = Report()
            report.compare("solve", expected, earlier, later)
            self.assertFalse(report.result()["measured_misses_identical"])

    def test_si_required_even_when_both_sides_agree_on_label(self):
        expected = case(value("membrane", 100, "stress", "MPa"))
        actual = case(value("membrane", 100.05, "stress", "MPa"))
        self.assertTrue(compare_expected(expected, actual).passed)
        with self.assertRaisesRegex(ValueError, "non-SI"):
            validate(expected, expected, actual)
        expected = case(value("membrane", 100_000_000, "stress", "Pa"))
        actual = case(value("membrane", 100_050_000, "stress", "Pa"))
        result = Report().compare("example", expected, expected, actual)
        self.assertFalse(result.passed)
        self.assertEqual(result.head.measurements[0].error, 50_000)

    def test_other_case_cannot_supply_scale(self):
        for combined in (False, True):
            expected = case(value("small", 10), combination=combined)
            observed = case(value("small", 10.3), combination=combined)
            self.assertFalse(compare_expected(expected, observed).passed)
            for record in (expected, observed):
                record["values"].append(value("unrelated", 50_000_000, case="B"))
            self.assertTrue(compare_expected(expected, observed).passed)
            with self.assertRaisesRegex(ValueError, "another case"):
                validate(expected, expected, observed)
            row = {"basis_ref": {"ref_type": "combination" if combined else "load_case", "ref_id": "A"}}
            self.assertEqual(readings("R", "A", combined, [row]), [row])
            with self.assertRaisesRegex(ValueError, "different case"):
                readings("R", "B", combined, [row])
            with self.assertRaisesRegex(ValueError, "different case"):
                readings("R", "A", not combined, [row])

    def test_wrong_request_or_combination(self):
        expected = case(value("left", 21))
        for change in [dict(request="wrong"), dict(case="B"), dict(combination=True)]:
            with self.assertRaisesRegex(ValueError, "mixed"):
                validate(expected, expected, dict(expected, **change))

    def test_omission_differs_from_unlisted_inherited_miss(self):
        expected = case(value("first", 10), value("second", 11))
        report = Report()
        report.compare("missing", expected, expected, case(value("first", 10)))
        self.assertTrue(report.issues)
        self.assertFalse(report.misses)
        report = Report()
        actual = case(value("first", 12), value("second", 11))
        change = report.compare("inherited", expected, actual, actual)
        self.assertFalse(change.passed)
        self.assertEqual(report.misses[0]["classification"], "inherited")
        self.assertIsNone(report.misses[0]["decision"])
        self.assertFalse(report.result()["passed"])

    def test_perturbed_expected_and_joint_state(self):
        expected = case(value("x", 100))
        actual = deepcopy(expected)
        expected["states"] = actual["states"] = {"a": "open", "b": "closed"}
        self.assertTrue(Report().compare("group", expected, actual, actual).passed)
        bad = deepcopy(expected)
        bad["values"][0]["value"] += 1
        self.assertFalse(Report().compare("group", bad, actual, actual).passed)
        flip = dict(actual, states={"a": "closed", "b": "closed"})
        self.assertFalse(Report().compare("group", expected, actual, flip).passed)

    def test_ranges_require_one_complete_reading(self):
        expected = case()
        expected["readings"] = [
            dict(states={"a": s, "b": t}, values=[dict(id="force", kind="force", unit="N", range=interval)])
            for s, t, interval in [("open", "closed", [0, 1]), ("closed", "open", [3, 4])]
        ]
        actual = dict(case(value("force", 0.5)), states={"a": "open", "b": "closed"})
        self.assertTrue(Report().compare("joint", expected, actual, actual).passed)
        other = dict(actual, states={"a": "closed", "b": "open"})
        self.assertFalse(Report().compare("joint", expected, other, other).passed)


class ContactTests(unittest.TestCase):
    def test_physical_inputs_do_not_depend_on_answers(self):
        from .support.contact import COUNTS, PRESSURE, read, request

        for name in COUNTS:
            fixture = read(name)
            for row in fixture["cases"]:
                stripped = {k: v for k, v in row.items() if k in
                            ("inputs", "primitive_loads", "set", "rest S bearing sense s")}
                self.assertEqual(request(name, fixture, row, True), request(name, fixture, stripped, True))
        fixture = read(PRESSURE)
        row = fixture["cases"][0]
        with self.assertRaisesRegex(ValueError, "pressure needs"):
            request(PRESSURE, fixture, row, False)
        changed = deepcopy(row)
        changed["inputs"]["p"]["value"] *= 2
        with self.assertRaisesRegex(ValueError, "contact input"):
            request(PRESSURE, fixture, changed, True)

    def test_contacts_are_counted_independently_of_captured_requests(self):
        from .accounting import population
        from .support.contact import inventory as contacts

        rows = contacts()
        self.assertEqual(len(rows), 66)
        self.assertEqual(len({(r["entry"], r["request"]) for r in rows}), 66)
        self.assertEqual(sum(r["assertion"] == "observed" for r in rows), 8)
        self.assertEqual(sum(r["assertion"] == "asserted not established" for r in rows), 4)
        self.assertEqual(population(rows, []), "5ccc5cb54f7d26f2762ae2fa0dbcc4b8ece6655e4a8bedc59341a7983c906e66")

    def test_contact_quantities_stay_with_their_complete_reading(self):
        from .support.contact import COUNTS, coverage, measurements, read, request

        targets = []
        for name in COUNTS:
            fixture = read(name)
            for case in fixture["cases"]:
                body = request(name, fixture, case, True)
                target, _ = measurements(name, case, body, [])
                targets.append(target)
        self.assertEqual(coverage(targets), dict(distinct_cases=19, quantities_per_reading=672,
                                                 distinct_quantities=673))
        weak, = (target for target in targets if "readings" in target)
        left, right = weak["readings"]
        self.assertEqual(len(weak["values"]), 28)
        self.assertEqual(len({v["id"] for r in weak["readings"] for v in r["values"]}), 3)
        with self.assertRaisesRegex(ValueError, "changed contact"):
            coverage(targets[:-1])
        left["states"], right["states"] = right["states"], left["states"]
        with self.assertRaisesRegex(ValueError, "state assignment"):
            coverage(targets)
        left["states"], right["states"] = right["states"], left["states"]
        left["values"][0]["id"] = "substituted"
        with self.assertRaisesRegex(ValueError, "changed contact"):
            coverage(targets)


class OperandTests(unittest.TestCase):
    def test_original_pairs_keep_their_own_inputs_and_no_published_combination(self):
        from .combination.operands import NAME, reference, request

        fixture = reference(NAME)
        for pair in fixture["pairs"]:
            physical = {key: pair[key] for key in ("id", "model", "operating", "sustained")}
            body = request(physical, fixture)
            self.assertEqual(request(pair, fixture), body)
            self.assertEqual(body["model"]["combinations"], [])
            self.assertEqual([c["id"] for c in body["model"]["load_cases"]], ["operating", "sustained"])

    def test_expected_operands_are_enumerated_before_either_solve(self):
        from .accounting import population
        from .combination.operands import inventory as operands

        rows = operands()
        self.assertEqual((len(rows), len({r["request"] for r in rows})), (68, 17))
        self.assertEqual(sum(row["values"] for row in rows), 7224)
        self.assertEqual(population(rows, []), "cb10cec67656cf65245d4affbf086f642a7d3395ce85c3e2429f217ec1429091")


class PopulationTests(unittest.TestCase):
    def test_omission_and_same_count_substitution(self):
        all_rows = list(inventory())
        direct_inventory(all_rows)
        for subset in [
            all_rows[1:],
            all_rows[1:] + [all_rows[1]],
            [replace(all_rows[0], k4src_sha256="0" * 64), *all_rows[1:]],
        ]:
            with self.assertRaises(ValueError):
                direct_inventory(subset)

    def test_the_two_range_retries_need_the_direct_scale_check(self):
        from fractions import Fraction
        import json

        from product.reference.direct.inventory import REFERENCE, ROBUST
        from .deferred import SCALES

        table = (REFERENCE / ROBUST / "rf_range.jsonl").read_text().splitlines()
        cases = [r for r in map(json.loads, table) if r["id"] in SCALES]
        self.assertEqual(len(cases), 2)
        for multiplier in (0, Fraction(1, 2), 2):
            changed = set()
            for fixture in cases:
                self.assertEqual(fixture["units"], "m")
                self.assertFalse(fixture["not_covered"])
                expected = convert(fixture)
                actual = dict(expected, values=[])
                for item, source in zip(expected["values"], fixture["rows"], strict=True):
                    key, text, kind, scale = source
                    exact = Fraction(text)
                    self.assertEqual((item["id"], item["value"]), (key, exact))
                    control = float(multiplier * exact)
                    actual["values"].append(dict(item, value=control))
                    if exact:
                        limit = max(abs(exact), Fraction(scale or fixture["scales"][kind])) / 10**9
                        self.assertGreater(abs(Fraction(control) - exact), limit)
                        changed.add((fixture["id"], key))
                self.assertTrue(compare_expected(expected, actual).passed)
            self.assertEqual(len(changed), 26)

    def test_rf_keys_units_and_missing_values(self):
        source = {
            "id": "fixture",
            "units": "mm",
            "k4src_sha256": "key",
            "rows": [["x", "500", "translation", 0], ["r", "4000", "moment", 0]],
        }
        data = {
            "id": "fixture",
            "status": "solved",
            "missing": {},
            "observed": {k: struct.pack(">d", n).hex() for k, n in [("x", 500.0), ("r", 4000.0)]},
        }
        truth, actual = convert(source), convert(source, data)
        validate(truth, actual)
        self.assertEqual([r["value"] for r in actual["values"]], [0.5, 4.0])
        self.assertTrue(compare_expected(truth, actual).passed)
        for edits in [
            {"id": "other"},
            {"status": "refusal"},
            {"observed": {"x": "0", "s": "0"}},
            {"observed": {"r": "0"}},
            {"missing": {"x": "absent"}},
        ]:
            with self.assertRaises(ValueError):
                convert(source, dict(data, **edits))


class VectorTests(unittest.TestCase):
    def test_lower_terms_retained_beyond_leading_component(self):
        from fractions import Fraction

        from .geometry import vector_component

        words = [struct.pack(">d", value).hex() for value in (1.0, 2**-60, 2**-120, 0.0, 2**-160)]
        first, value, bound = vector_component(words)
        self.assertEqual(first, 1.0)
        self.assertEqual(value, 1 + Fraction(1, 2**60) + Fraction(1, 2**120))
        self.assertEqual(bound, Fraction(1, 2**160))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            vector_component(words[:-1])
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            vector_component([words[0], words[0], *words[2:]])

    def test_reference_error_can_invalidate_an_apparent_pass(self):
        from fractions import Fraction

        from .curved import check_terms, load

        rows = [load(0, 0.0)]
        check_terms("vector", "case", [(Fraction(0), Fraction(1, 100000))], None, rows, [rows, rows])
        with self.assertRaisesRegex(ValueError, "reference precision"):
            check_terms("vector", "case", [(Fraction(0), Fraction(1, 1000))], None, rows, [rows, rows])
