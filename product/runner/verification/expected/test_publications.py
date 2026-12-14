"""Run the real observation readers before checking the paired and split transfer verdicts."""

from copy import deepcopy
from math import nextafter
import unittest
from unittest.mock import patch

from .. import numerical
from ..preservation import assess
from . import accounting, binding, components, curved, hanger, live, loads, physics, suites
from .binding import published
from .combination import check as combinations
from .current import CurrentReport
from .fittings.common import Compare
from .report import Report
from .support.base import Case
from .systems import hydro, rs
from .systems.system_common import Observations, quantity


MILLIMETRES = 1.9900000000000002
DIVIDED = 1.9925434121760655
MEGAPASCALS = 1.6968677854477106
KEY = "SCALED"
TIP = "global_nodal_displacement_x"
BASIS = dict(ref_id=KEY, ref_type="load_case")
ITEM = dict(id="trial", request=dict(model=dict(supports=[], load_cases=[dict(id=KEY)])))
HEADER = dict(reference="trial", request="trial", case=KEY, states={})


def envelope(number, unit="mm"):
    row = dict(
        id="result:disp:N0:ux",
        unit=unit,
        value=number,
        kind=TIP,
        entity_ref="N0",
        metadata=dict(component="nodal_displacement_x"),
        basis_ref=BASIS,
    )
    return dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[row])


class PublicationTests(unittest.TestCase):
    def require_different(self, entry, expected, before, after):
        self.assertEqual([x["value"] for x in before["values"]], [x["value"] for x in after["values"]])
        pair = Report()
        change = pair.compare(entry, expected, before, after)
        self.assertTrue(change.base.passed and change.head.passed)
        self.assertFalse(pair.result()["passed"])
        self.assertTrue(any("observed values changed" in x["reason"] for x in pair.issues))
        reports = []
        for observation in (before, after):
            single = CurrentReport()
            single.compare(entry, expected, observation)
            reading = dict(single.result(), observed_requests=3147)
            self.assertTrue(reading["passed"])
            reports.append(reading)
        census = reports[0]["input_census"]
        self.assertTrue(assess(reports[0], reports[0], census, transfer=True)["numerical_objective_met"])
        with self.assertRaisesRegex(ValueError, "changed publication"):
            assess(*reports, census, transfer=True)
        self.assertTrue(assess(*reports, census, transfer=False)["numerical_objective_met"])

    def test_assembled_nonlinear_displacement_preserves_the_original_word(self):
        def read(x):
            name = "Expected final displacement"
            text = f"## Expected Values\n| {name} | {MILLIMETRES} | mm | displacement |"
            fixture = dict(id="trial", details=[dict(u=[0.0] * 6 + [x])])
            ((expected, actual),) = suites.observations(fixture, text)
            return dict(HEADER, values=[expected]), dict(HEADER, values=[actual], solved=True)

        expected, before = read(MILLIMETRES)
        _, after = read(nextafter(MILLIMETRES, 2.0))
        self.require_different("nonlinear", expected, before, after)

    def test_signed_publication_precedes_the_magnitude_and_conversion(self):
        for number, unit, scale in [
            (MILLIMETRES, "mm", 0.001),
            (MEGAPASCALS, "MPa", 1e6),
            (0.0, "mm", 0.001),
        ]:

            def read(x):
                spec = physics.Target("N0", TIP, unit, number * scale, magnitude=True)
                return physics.actual("trial", "trial", KEY, False, [spec], envelope(x, unit)["results"])

            expected, before = read(number)
            changes = [-number]
            if number:
                changes.extend([nextafter(number, 2.0), -nextafter(number, 2.0)])
            for x in changes:
                with self.subTest(unit=unit, initial=number, changed=x):
                    self.require_different("physics", expected, before, read(x)[1])

    def test_curved_elbow_division_keeps_the_source_in_mm(self):
        target = curved.dof(0, DIVIDED / 1000)

        def read(x):
            values = {target["id"]: envelope(x)["results"][0]}
            return dict(HEADER, values=curved.from_envelope(values, [target], KEY), solved=True)

        self.require_different(
            "curved elbow", dict(HEADER, values=[target]), read(DIVIDED), read(nextafter(DIVIDED, 0.0))
        )

    def test_real_case_readers_keep_the_original_identity_units_and_bits(self):
        pair = [envelope(MILLIMETRES), envelope(nextafter(MILLIMETRES, 2.0))]
        metres = MILLIMETRES * 0.001
        component = components.Case("trial", ITEM, pair, KEY, "trial")
        component.row(TIP, "N0", None, None, "", "mm", MILLIMETRES)
        fitting = Compare("trial", "trial", ITEM, pair, KEY)
        fitting.add(metres, "mm", TIP, "N0")
        support = Case("trial", "trial", ITEM, KEY, pair)
        support.expect["states"] = {}
        support.add("x", "m", metres, (TIP, "N0"))
        spring = hanger.Trial("trial", KEY, "trial", pair)
        spring.position("N0", metres, "x")
        for entry, (target, *columns) in (
            ("component", (component.expected, *component.obs)),
            ("fitting", (fitting.expected, *fitting.actual)),
            ("support", (support.expect, *support.actual)),
            ("hanger", spring.reports()),
        ):
            with self.subTest(entry=entry):
                self.require_different(entry, target, *columns)
                for obs, source in zip(columns, pair, strict=True):
                    self.assertEqual(obs["values"][0]["published"], [published(source["results"][0])])

    def test_loads_and_combinations_capture_rows_before_division(self):
        pair = [envelope(DIVIDED), envelope(nextafter(DIVIDED, 0.0))]
        metres = DIVIDED / 1000
        target = dict(quantity="nodal_motion", entity="N0", component="ux", unit="m", value=metres)
        with (
            patch.dict(loads.CASES, {"trial": {"case": {"rows": [target]}}}),
            patch.dict(loads.CLAIMS, {"trial": set()}),
            patch.dict(loads.COVERED, {"trial": set()}),
            patch.object(loads, "check_values") as compare,
        ):
            loads.body("trial", "case", ITEM, pair, KEY)
        expected, *values = compare.call_args.args[4:]
        actual = [dict(HEADER, values=v, solved=True) for v in values]
        self.require_different("loads", dict(HEADER, values=expected), *actual)

        run = combinations.Run()
        point = combinations.point("x", "m", metres, lambda o: o.motion("N0", "ux"))
        with patch.object(run, "compare") as compare:
            run.check("trial", "trial", KEY, [point], {}, combinations.outputs(pair, KEY))
        expected, actual = compare.call_args.args
        self.require_different("combinations", expected, *actual)

    def test_hydrostatic_pressure_keeps_the_original_megapascals(self):
        def read(number):
            env = envelope(number, "MPa")
            env["results"][0].update(
                kind="pipe_lame_radial_stress_v2",
                metadata=dict(
                    location="midspan",
                    component="lame_inner_radial_stress",
                    basis="section_basis=nominal_section",
                ),
            )
            row = Observations(env).observed(
                "p",
                "stress",
                lambda e: hydro.lamé(e, KEY, "N0", "midspan", "radial", "inner", "nominal_section"),
            )
            return dict(HEADER, values=[row], solved=True)

        expected = dict(HEADER, values=[quantity("p", "stress", MEGAPASCALS * 1e6)])
        self.require_different(
            "hydrostatic_test", expected, read(MEGAPASCALS), read(nextafter(MEGAPASCALS, 2.0))
        )

    def test_equilibrium_requires_each_contributor_even_if_the_sum_does_not_move(self):
        model = dict(
            project=dict(units=dict(length="m")),
            nodes=[dict(id="n", position=dict(x=0, y=0, z=0))],
            supports=[dict(id=name, node="n") for name in ("A", "B")],
        )

        def read(force):
            rows = [
                dict(
                    id=name + component,
                    kind="support_reaction_component_v2",
                    entity_ref=name,
                    metadata=dict(component=component, coordinate_system="global"),
                    basis_ref=BASIS,
                    unit="N" if component in rs.FORCES else "N*m",
                    value=(force if name == "A" else 1e16) if component == "Fx" else 0.0,
                )
                for name in ("A", "B")
                for component in rs.FORCES + rs.MOMENTS
            ]
            obs = Observations(dict(status=dict(mechanics="MECHANICS_SOLVED"), results=rows))
            row = obs.observed("sum", "force", lambda e: rs.total(e, model, KEY, "Fx"))
            self.assertEqual(["AFx", "BFx"], [x["id"] for x in row["published"]])
            return dict(HEADER, values=[row], solved=True)

        expected = dict(HEADER, values=[quantity("sum", "force", 1e16)])
        self.require_different("RS/static", expected, read(1.0), read(nextafter(1.0, 0.0)))

    def test_source_capture_does_not_join_unrelated_or_failed_readings(self):
        first, second = [envelope(v)["results"][0] for v in (0.0, -0.0)]
        with binding.capture() as outer:
            binding.source(first)
            with self.assertRaises(ValueError), binding.capture() as inner:
                binding.source(second)
                binding.field("bad", "m", float("nan"))
            binding.source(first)
        self.assertEqual(outer, [published(first)] * 2)
        self.assertEqual(inner, [published(second)])

    def test_generated_force_and_couple_keep_the_load_id_and_the_original_bits(self):
        for unit, field, wrong in [("N", "value_N", "N*m"), ("N*m", "value_N_m", "N")]:
            raw = {"load_id": "load-1", field: "8000000000000000"}
            publication = published(binding.generated_load(raw, unit))
            self.assertEqual(publication, dict(id="load-1", unit=unit, binary64=raw[field]))
            with self.assertRaises(ValueError):
                binding.generated_load(raw, wrong)
            with self.assertRaises(ValueError):
                binding.generated_load(dict(raw, value_N=raw[field], value_N_m=raw[field]), unit)

    def test_complete_raw_responses_and_benchmark_probe_are_checked_at_transfer(self):
        with patch.object(live, "observed", {}):
            live.record_response("case", b"0.0")
            live.record_response("case", b"0.0")
            with self.assertRaises(ValueError):
                live.record_response("case", b"-0.0")
        expected = dict(response_digest="a", details=dict(suites=dict(probe_digest="b")))
        numerical.check_publications(expected, deepcopy(expected))
        for change in ("response_digest", "probe_digest"):
            for changed in (None, "different"):
                actual = deepcopy(expected)
                owner = actual if change == "response_digest" else actual["details"]["suites"]
                owner[change] = changed
                with self.assertRaises(ValueError):
                    numerical.check_publications(expected, actual)
                if changed is None:
                    with self.assertRaises(ValueError):
                        numerical.check_publications(actual, actual)

    def test_no_common_omission_of_the_publication_counts_as_identity(self):
        expected = dict(HEADER, values=[curved.dof(0, 1.0)])
        actual = dict(expected, solved=True)
        for missing in (
            None,
            [],
            [{}],
            [dict(id="x", binary64="0" * 16)],
            [dict(id="x", unit="mm")],
            [dict(id="x", unit=None, binary64="0" * 16)],
            [dict(id="", unit="mm", binary64="0" * 16)],
            [dict(id="x", unit="mm", binary64="7ff0000000000000")],
            [dict(id="x", unit="mm", binary64="0000")],
        ):
            damaged = deepcopy(actual)
            if missing is not None:
                damaged["values"][0]["published"] = missing
            with self.subTest(missing=missing):
                with self.assertRaises(ValueError):
                    accounting.answers(damaged)
                with self.assertRaises(ValueError):
                    CurrentReport().compare("test", expected, damaged)
                with self.assertRaises(ValueError):
                    Report().compare("test", expected, damaged, damaged)
