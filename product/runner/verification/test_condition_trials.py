"""Adverse controls for the operating-condition comparison."""

from copy import deepcopy
import json
from unittest import TestCase
from unittest.mock import Mock, patch

from . import condition_trials as trials
from .expected.fittings.common import Compare, reference


PRESSURE = dict(model=dict(schema_version="0.9.0", pressure_contract=dict(version="3.0.0", mode="exact_pressure_v3")))


def response(formation, generation, refusals, *, results=(), status="MODEL_INCOMPLETE", producer="pressure-3"):
    envelope = dict(status=dict(mechanics=status), diagnostics=refusals, results=results,
                    producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + producer),
                    contract_evidence=dict(exact_cases=[dict(load_case_id="L")]))
    tool = Mock()
    tool.invoke.return_value = json.dumps([dict(Ok=[formation, generation]), dict(Ok=envelope)])
    return tool


class ConditionTrials(TestCase):
    def test_pressure_refusal_must_be_the_same_blocker_before_formation(self):
        veto = dict(id="diagnostic:load-case:L:condition-use", severity="blocking",
                    affected_refs=["L"], code=trials.VETO)
        other = dict(veto, code="LOAD_INPUT_MISSING")
        valid = response([veto], [], [veto])
        self.assertEqual(trials.refused(valid, PRESSURE, "dense_scrutiny", "pressure", pressure=True), [trials.VETO])
        for tool in (
            response([], [], [veto]),
            response([], [veto], [veto]),
            response([veto], [], [dict(veto, affected_refs=["SUS"])]),
            response([dict(veto, id="other")], [], [veto]),
            response([other], [], [other]),
            response([veto, other], [], [veto, other]),
            response([veto], [], [veto], results=[{}]),
            response([veto], [], [veto], status="MECHANICS_SOLVED"),
            response([veto], [], [veto], producer="preview-physics-2"),
        ):
            with self.assertRaises(ValueError):
                trials.refused(tool, PRESSURE, "dense_scrutiny", "pressure", pressure=True)

    def test_exact_solve_cannot_hide_a_stale_standalone_refusal(self):
        veto = dict(id="condition-use", severity="blocking", affected_refs=["L"], code=trials.VETO)
        body = dict(model=dict(load_cases=[dict(id="L")]))
        tool = response([veto], [], [], results=[{}], status="MECHANICS_SOLVED")
        with self.assertRaisesRegex(ValueError, "admission"):
            trials.solved(tool, body, "sparse_interactive", "temperature")

    def test_shifted_response_or_expectation_fails_the_shared_comparison(self):
        kind = "global_nodal_displacement_x"
        row = dict(id="ux", unit="mm", kind=kind, entity_ref="C", value=4.0,
                   basis_ref=dict(ref_type="load_case", ref_id="L"))
        env = dict(status=dict(mechanics="MECHANICS_SOLVED"), results=[row])
        job = Compare(trials.PACKAGE, "free_expansion", dict(id="condition"), [env], "L")
        job.add(0.004, "mm", kind, "C")
        self.assertEqual(trials.compare(job, "dense_scrutiny"), 1)
        for packet in (job.expected, job.actual[0]):
            with patch.dict(packet["values"][0], value=0.0), self.assertRaisesRegex(ValueError, "free_expansion"):
                trials.compare(job, "dense_scrutiny")

    def test_temperature_table_uses_the_explicit_kelvin_twin(self):
        pairs, _, variants, sources = trials.inputs()
        self.assertEqual((len(pairs), len(variants), len(sources)), (8, 11, 8))
        document = reference(trials.PACKAGE)
        with patch.object(trials, "solved", return_value={"results": [1]}) as solve:
            trials.temperature_trials(None, pairs, document, False)
            self.assertEqual(solve.call_count, 62)
            calls = {call.args[3]: call.args[1]["model"] for call in solve.call_args_list}
            explicit = calls["celsius_typed_decimals explicit"]
            using = calls["celsius_typed_decimals"]
            self.assertEqual(using["condition_sets"][0]["conditions"][0]["temperature"]["value"], 20.3)
            self.assertEqual(explicit["load_cases"][0]["primitive_loads"][0]["magnitude"], dict(value=0.2, unit="K"))
        with patch.object(trials, "solved", side_effect=[{"results": [1]}, {"results": [2]}]):
            with self.assertRaisesRegex(ValueError, "kelvin temperature twin"):
                trials.temperature_trials(None, pairs, document, False)

    def test_variant_checks_detect_wrong_case_and_lost_spring_response(self):
        def row(case, value):
            return dict(basis_ref=dict(ref_type="load_case", ref_id=case), value=value,
                        kind="support_reaction_along_direction_v1", entity_ref="spring")

        results = {name: [row("PLAIN", 1), row("OPE", 2)] for name in trials.VARIANTS.values()}
        results["without_wind"][1]["value"] = 3
        trials.relationships(results)
        for name in ("prepended", "spare", "no_weight", "without_wind", "inclined"):
            altered = deepcopy(results)
            altered[name] = []
            with self.assertRaises(ValueError):
                trials.relationships(altered)
        for index, value, case in ((0, 3, "PLAIN"), (1, 2, "OPE")):
            altered = deepcopy(results)
            altered["without_wind"][index]["value"] = value
            with self.assertRaisesRegex(ValueError, case):
                trials.relationships(altered)
