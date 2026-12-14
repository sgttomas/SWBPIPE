"""Controls for the uncaptured bends, snubbers and added difference witnesses."""

from copy import deepcopy
from fractions import Fraction
import math
from unittest import TestCase, mock

from product.reference.archive import identity

from . import annular_element, generated_frames, supplemental
from .binding import published
from .combination import operands, witness_model, witnesses
from .combination.check import reference
from .support import snubber


class SupplementalTests(TestCase):
    def test_rounded_diameter_is_not_the_represented_span(self):
        for radius in (1., 1.5, 3., 5., 10.):
            start = radius, 0., 0.
            diameter = -radius, 0., 0.
            generated = -radius, radius * math.sin(math.pi), 0.
            self.assertEqual(math.dist(start, generated), 2 * radius)
            self.assertLess(annular_element.span_margin(start, generated, radius), 0)
            self.assertEqual(annular_element.span_margin(start, diameter, radius), 0)
            self.assertGreater(annular_element.span_margin(start, diameter, math.nextafter(radius, math.inf)), 0)

    def test_adding_fields_can_change_no_value_of_a_frame(self):
        model = dict(nodes=[dict(id="b2", position=dict(x=3., y=1., z=-0.))],
                     components=[dict(geometry=dict(bend_radius=dict(value=1., unit="m")))],
                     load_cases=[dict(id="outplane", primitive_loads=[dict(category="concentrated_force",
                                                                          direction="global_z", target=dict(node="b2"))])])
        full = generated_frames.document(model)["model"]
        self.assertTrue(generated_frames.retains(model, full))
        for field, wrong in (("x", 3), ("z", 0.), ("y", -1.)):
            changed = deepcopy(full)
            changed["nodes"][0]["position"][field] = wrong
            self.assertFalse(generated_frames.retains(model, changed))
        full["load_cases"][0]["primitive_loads"][0]["direction"] = "global_y"
        self.assertFalse(generated_frames.retains(model, full))
        self.assertFalse(generated_frames.retains(model, dict(full, nodes=[])))

    def test_complete_snubber_population_and_admission(self):
        source = reference("snubber_static")
        case = source["cases"][0]
        variant = case["variants"][-1]
        control = snubber.control(source, case, True, "1/4")
        sample = snubber.installed(source, control, variant)
        devices = [s for s in sample["model"]["supports"] if s["family"] == "snubber"]
        blocked = [dict(severity="blocking", code=snubber.CODE, affected_refs=[s["id"]]) for s in devices]

        def apply(body, entries, checks):
            reply = {"Ok": dict(status=dict(mechanics="MODEL_INCOMPLETE"), diagnostics=entries, results=[])}
            return snubber.refused(variant, body, {"Ok": [checks, []]}, reply)

        self.assertEqual(apply(sample, blocked, blocked), 4)
        for bad in (blocked[:-1], [*blocked[:-1], blocked[0]], [dict(blocked[0], code="other"), *blocked[1:]]):
            with self.assertRaises(ValueError):
                apply(sample, bad, bad)
        with self.assertRaises(ValueError):
            apply(sample, blocked, [])
        with self.assertRaises(ValueError):
            apply(control, blocked, blocked)

    def test_mode_and_fallback_are_checked_at_the_solve(self):
        body = dict(model=dict(load_cases=[dict(id="O")]))
        mode, other = supplemental.MODES
        row = dict(kind="linear_solver_mode_basis", basis_ref=dict(ref_id="O", ref_type="load_case"),
                   metadata=dict(basis=f"solver_mode={mode};dense_fallback=false;"))
        answer = {"Ok": dict(results=[row], diagnostics=[], status=dict(mechanics="MECHANICS_SOLVED"))}
        admission = {"Ok": [[], []]}
        self.assertIs(supplemental.solved(admission, answer, body, mode), answer["Ok"])
        with self.assertRaises(ValueError):
            supplemental.solved(admission, answer, body, other)
        row["metadata"]["basis"] = f"solver_mode={mode};dense_fallback=true;"
        with self.assertRaises(ValueError):
            supplemental.solved(admission, answer, body, mode)


class WitnessTests(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.items = witness_model.cases()

    def bodies(self, name):
        return dict(witness_model.requests(self.items[name], self.items))

    def test_all_additional_cases_are_built_from_their_own_inputs(self):
        runs = []
        for key in self.items:
            for label, body in self.bodies(key).items():
                for mode in supplemental.MODES:
                    runs.append(((f"witness/{key}/{label}", mode), identity(body)))
        self.assertEqual(len(runs), 88)
        self.assertEqual(identity(sorted(runs)), "1d68434ca83196bdbb261789ae9d12abbe378dffce50c26be37cd4fd18dc4ea7")
        for name in ("W6", "W7a", "W7b", "X3", "X6"):
            trials = self.bodies(name)
            field = "materials" if name == "X6" else "supports"
            self.assertNotEqual(trials["O"]["model"][field], trials["S"]["model"][field])

    def test_signed_motion_and_separate_ledger(self):
        first, last = self.bodies("W9")["joint"]["model"]["load_cases"]
        self.assertNotIn("boundary_motion", first["analysis_state"]["support_states"][-1])
        motion, = last["analysis_state"]["support_states"][-1]["boundary_motion"]
        self.assertEqual(motion["value"]["value"].hex(), "-0x0.0p+0")
        case, = self.bodies("X1")["O"]["model"]["load_cases"]
        self.assertEqual(case["analysis_state"]["load_sources"], [dict(factor=1.5, source_ref="f:B:x")])
        self.assertEqual(case["primitive_loads"][0]["magnitude"]["value"], 1024.)

    def test_pressure_correction_uses_each_members_own_poisson_ratio(self):
        model = self.bodies("W2")["O"]["model"]
        rows = []
        for pipe in ("AB", "BC"):
            for kind, amount in (("wall", 8.), ("effective", 0.)):
                rows.append(dict(id=f"{pipe}/{kind}", kind=f"pipe_{kind}_axial_force_v2", entity_ref=pipe,
                                 value=amount, unit="N", metadata=dict(location="end_i"),
                                 basis_ref=dict(ref_type="load_case", ref_id="O")))
        for _ in range(2):
            values = operands.observe(model, dict(results=rows), "O")
            self.assertEqual(values["axial/AB/N_mech"]["value"], 10.)
            self.assertEqual(values["axial/BC/N_mech"]["value"], 4.)
            self.assertEqual(len(values["axial/BC/N_mech"]["published"]), 2)
            model["materials"].reverse()

    def test_fit_and_installation_are_independent_of_the_axial_response(self):
        for key, delta in (("F2", Fraction(-8217, 8388608)), ("F2b", Fraction(-205425, 134422528)), ("X4", 0)):
            pair = self.items[key]
            self.assertEqual(witnesses.strain(pair["operating"]) - witnesses.strain(pair["sustained"]), delta)
        changed = deepcopy(self.items["F2"])
        changed["sustained"]["member_states"][0]["fit"] = {"kind": "none"}
        with self.assertRaisesRegex(ValueError, "free-strain"):
            witnesses.calculate(changed, "free strain increment", "1", {}, {})

    def test_original_inputs_and_solved_alternatives_are_counted_separately(self):
        inputs, alternatives = set(), set()
        for name, item in self.items.items():
            for key, row in witnesses.targets(item).items():
                source = witnesses.origin(name, key)
                if source == "input":
                    inputs.add((name, key))
                    self.assertEqual(witnesses.calculate(item, key, row["unit"], self.bodies(name), {}), row["value"])
                elif source == "alternative":
                    alternatives.add((name, key))
        self.assertEqual(inputs, {("W8", witnesses.RECIPE), ("F2", witnesses.STRAIN),
                                  ("F2b", witnesses.STRAIN), ("X4", witnesses.STRAIN)})
        self.assertEqual(alternatives, {("K1", "axial/AB/N_mech"), ("K1", "reaction/C/FX"),
                                        ("K1", "u/B/UX"), ("X4", witnesses.FIXED)})

    def test_an_alternative_does_not_discharge_the_original_refusal(self):
        for name, label in witnesses.REFUSALS:
            bodies = self.bodies(name)
            trial = bodies["alternative_" + label]
            self.assertNotEqual(trial, bodies[label])
            with self.assertRaises(ValueError):
                witnesses.refusal((name, label), {"Ok": [[], []]},
                                  {"Ok": dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[1], diagnostics=[])})
            if name == "X4":
                self.assertEqual(trial["model"]["load_cases"][:1], bodies[label]["model"]["load_cases"])
                self.assertEqual(trial["model"]["load_cases"][1]["id"], "companion_W3_O")

    def test_exact_recipe_force_keeps_the_binary_input(self):
        pair = self.bodies("W8")
        self.assertEqual(witnesses.recipe(pair["O"]) - witnesses.recipe(pair["S"]), -Fraction(1, 2**57))
        wind = pair["S"]["model"]["load_cases"][0]["equivalent_static"]["wind"]
        wind["shape_factor"]["value"] = 8.
        wind["pressure"]["value"] = 0.125
        with self.assertRaisesRegex(ValueError, "recipe force"):
            witnesses.calculate(self.items["W8"], witnesses.RECIPE, "N", pair, {})

    def wind(self):
        rows = []
        for name, u, v in (("W5", 4., 1.), ("W8", 1., math.nextafter(1., 2.))):
            for mode in supplemental.MODES:
                operands = [[published(dict(id="result:disp:B:ux", unit="mm", value=x))] for x in (u, v)]
                delta = u / 1000 - v / 1000
                rows.append(dict(name=name, mode=mode, publications=operands, displacement_m=delta,
                                 scaled_N_m=witnesses.rigidity() * delta, expected_N_m=3 if name == "W5" else 0,
                                 met=name == "W5"))
        return rows

    def test_signed_difference_and_nonzero_miss_are_not_optional(self):
        rows = self.wind()
        self.assertEqual(len(supplemental.wind_results(rows)), 4)
        for field, change in (("met", True), ("scaled_N_m", 0.), ("displacement_m", 0.)):
            altered = deepcopy(rows)
            altered[-1][field] = change
            with self.assertRaises(ValueError):
                supplemental.wind_results(altered)
        rows[-1]["publications"].reverse()
        with self.assertRaises(ValueError):
            supplemental.wind_results(rows)

    def test_even_a_common_omission_fails_before_the_transfer_comparison(self):
        inputs = [(("test", mode), identity(mode)) for mode in supplemental.MODES]
        runs = [dict(name=k, mode=m, request=h, response=identity(k)) for (k, m), h in inputs]
        report = dict(runs=runs, witnesses=dict(wind=self.wind()),
                      elements=dict(requests=supplemental.ELEMENTS, responses=identity("bend")))
        with mock.patch.object(supplemental, "INPUTS", identity(sorted(inputs))):
            supplemental.reconcile(report, deepcopy(report), True)
            for changed in (runs[:-1], [runs[0], runs[0]], [runs[0], dict(runs[1], request=runs[0]["request"])]):
                wrong = dict(report, runs=changed)
                with self.assertRaisesRegex(ValueError, "supplemental input"):
                    supplemental.reconcile(wrong, deepcopy(wrong), True)
            for section in ("runs", "elements"):
                after = deepcopy(report)
                if section == "runs":
                    after["runs"][0]["response"] = identity("other")
                else:
                    after["elements"]["responses"] = identity("other")
                with self.assertRaisesRegex(ValueError, "publication changed"):
                    supplemental.reconcile(report, after, True)
