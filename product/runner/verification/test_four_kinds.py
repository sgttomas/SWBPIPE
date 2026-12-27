"""Adverse controls for the restored input comparisons."""
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from product.checks import changeset
from product.reference.archive import encode, inventory
from . import four_entries, four_kinds, notice_transition, route_history
from .expected import live
from .expected.combination import check, difference
from .expected.current import PackageControls


def envelope():
    return dict(status=dict(mechanics="MECHANICS_SOLVED"),
                producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/pressure-3"),
                contract_evidence=dict(exact_cases=[dict(load_case_id=k) for k in ("S", "O")]),
                results=[dict(id=k, basis_ref=dict(ref_type="load_case", ref_id=k)) for k in ("S", "O")])


def repository(root):
    def git(*args):
        return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                             "-c", "commit.gpgsign=false", *args).decode().strip()

    git("init", "-q", "-b", "original")
    return git


class FourKinds(unittest.TestCase):
    def test_typed_support_scores_must_come_from_the_ordinary_build(self):
        trials = {k: {mode: dict(case="case", reference="support", answers=k, measurements=16)
                      for mode in ("sparse_interactive", "dense_scrutiny")} for k in ("stop", "scaled", "spring")}
        rows = [dict(request=k, entry="support", current_count=16, current_passed=True,
                     case="case", reference="support", answers=k) for k in trials]
        report = dict(cases=rows)
        four_kinds.check_typed_sources(trials, report)
        for row in rows:
            for edit in (dict(answers="replay"), dict(current_passed=False), dict(current_count=15),
                         dict(entry="other"), dict(case="other"), dict(reference="other")):
                with patch.dict(row, edit), self.assertRaisesRegex(ValueError, "product answer"):
                    four_kinds.check_typed_sources(trials, report)
        for missing in ("stop", "spring", "scaled"):
            with self.assertRaisesRegex(ValueError, "missing typed"):
                four_kinds.check_typed_sources({k: v for k, v in trials.items() if k != missing}, report)

    def test_a_typed_input_that_still_refuses_must_give_its_original_reason(self):
        reasons = four_entries.typed_refusals()
        kept = {reason for key, codes in reasons.items() if key[:12] in {"48e4625be9a3", "d6ad861c1dad"} for reason in codes}
        self.assertEqual(kept, {"NUMERICAL_INTEGRITY_UNRESOLVED", "IMPOSED_DISPLACEMENT_GAP_CLOSURE_INEXACT"})
        gap = {"IMPOSED_DISPLACEMENT_GAP_CLOSURE_INEXACT"}
        model = dict(schema_version="0.9.0")

        def answer(code, severity="blocking", status="MODEL_INCOMPLETE", results=(), contract="pressure-3"):
            return dict(status=dict(mechanics=status), results=list(results), diagnostics=[dict(code=code, severity=severity)],
                        producer=dict(semantic_contract_id="openpipestress.result_semantics/0.3.0/" + contract))

        four_entries.check_typed_refusal("gap", model, answer(*gap), gap)
        for wrong in (answer("EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED"), answer(*gap, severity="warning"),
                      answer(*gap, status="MECHANICS_SOLVED"), answer(*gap, results=[{}])):
            with self.assertRaisesRegex(ValueError, "expected refusal"):
                four_entries.check_typed_refusal("gap", model, wrong, gap)
        with self.assertRaisesRegex(ValueError, "expected refusal"):
            four_entries.check_typed_refusal("unrecorded", model, answer(*gap), set())
        # Why: Historical replay gives the right reason too, and must not stand in for the product.
        with self.assertRaisesRegex(ValueError, "not the product's"):
            four_entries.check_typed_refusal("replay", model, answer(*gap, contract="preview-physics-2"), gap)

    def test_reversals_need_the_right_independent_case_in_the_right_mode(self):
        one = dict(case="A", reference="loads", values=1, measurements=1)
        observed = dict(mode="dense_scrutiny", input="raw", request="test", cases=[one])
        solved = dict(solved=True, request="test", mode="DenseScrutiny", exact_cases=["A"], assignment="lifted",
                      entry="value", input="raw", direct_check=observed)
        results = dict(test=dict(dense_scrutiny=one))
        check = four_kinds.checked_reversals
        self.assertEqual(check([solved], results, {}), 1)
        for missing in (0, None, -1, True, 2):
            retained_only = dict(one, measurements=missing)
            with self.assertRaisesRegex(ValueError, "independent"):
                check([dict(solved, direct_check=dict(observed, cases=[retained_only]))], results, {})
            with self.assertRaisesRegex(ValueError, "independent"):
                check([solved], dict(test=dict(dense_scrutiny=retained_only)), {})
        for changed in (dict(solved, mode="SparseInteractive"), dict(solved, exact_cases=["A", "B"]),
                        dict(solved, solved=False), dict(solved, request="other"),
                        dict(solved, input="wrong"), dict(solved, direct_check=None),
                        dict(solved, direct_check=dict(observed, cases=[]))):
            with self.assertRaisesRegex(ValueError, "independent"):
                check([changed], results, {})
        intact = dict(solved, assignment="intact input of injected law failure", original_faults=["damaged"],
                      entry="value", input="raw")
        row = dict(case="A", reference=four_kinds.NL, combination=False, current_count=1, current_passed=True)
        replay = dict(test=dict(modes={"dense_scrutiny": {}}, comparisons=[row]))
        with self.assertRaisesRegex(ValueError, "independent"):
            check([intact], {}, replay)
        direct = dict(mode="dense_scrutiny", input="raw", request="test",
                      cases=[dict(case="A", reference=four_kinds.NL, values=18, measurements=18)])
        intact["direct_check"] = direct
        translated = dict(direct, input="test")
        mode = replay["test"]["modes"]["dense_scrutiny"]
        for missing in (None, direct, dict(translated, mode="sparse_interactive"),
                        dict(translated, cases=[]), dict(translated, request="other"),
                        dict(translated, cases=[dict(one, reference=four_kinds.NL, measurements=0)])):
            mode["law_check"] = missing
            with self.assertRaisesRegex(ValueError, "translated"):
                check([intact], {}, replay)
        mode["law_check"] = translated
        self.assertEqual(check([intact], {}, replay), 1)
        for change in (dict(mode="sparse_interactive"), dict(input="another input"),
                       dict(request="other"), dict(cases=[]),
                       dict(cases=[dict(case="A", reference=four_kinds.NL, values=0)]),
                       dict(cases=[dict(case="B", reference=four_kinds.NL, values=18, measurements=18)])):
            with self.assertRaisesRegex(ValueError, "independent"):
                check([dict(intact, direct_check=dict(direct, **change))], {}, replay)
        row["current_passed"] = False
        with self.assertRaisesRegex(ValueError, "independent case"):
            check([intact], {}, replay)
        with self.assertRaisesRegex(ValueError, "support-law control"):
            check([dict(intact, original_faults=[])], {}, replay)

    def test_one_byte_loss_or_omission_names_the_model(self):
        raw = encode(envelope())
        four_entries.verify_bytes("request", {}, raw, raw)
        request = dict(model=dict(nodes=[]))
        for broken in (raw[:-1], None, raw.replace(b"SOLVED", b"FAILED")):
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.verify_bytes("request", request, raw, broken)

    def test_exact_evidence_and_standalone_admission_are_both_required(self):
        check = dict(formation=[], generation=[], solve=[])
        trial = dict(cases=["S", "O"])
        four_entries.require_cases("request", trial, check, envelope())
        for stage in check:
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.require_cases("request", trial, dict(check, **{stage: ["veto"]}), envelope())
        for fault in ("result", "evidence", "producer"):
            env = envelope()
            if fault == "result":
                env["results"].pop()
            elif fault == "evidence":
                env["contract_evidence"]["exact_cases"].pop()
            else:
                env["producer"]["semantic_contract_id"] = "preview"
            with self.assertRaisesRegex(ValueError, "request"):
                four_entries.require_cases("request", trial, check, env)

    def test_overlap_is_present_under_both_callers_and_each_kind(self):
        rows = dict(shared=dict(cases=["a", "b"], kinds=["skew", "condition", "difference"], packages=["p", "q"]))
        expected = dict(skew=[1, 2], condition=[1, 2], difference=[1, 2])
        self.assertEqual(four_entries.coverage(rows), dict(p=expected, q=expected))

    def test_prescribed_predicates_and_joint_states_are_not_a_numerical_measurement(self):
        trials = {k: dict(modes=dict(sparse_interactive={})) for k in ("zero", "state", "prescribed")}
        state = dict(request="state", current_count=0, expected_values=0,
                     states={"stop": "active"}, retained_criteria={})
        prescribed = dict(state, request="prescribed", expected_values=1, retained_criteria={"without_solve": 1})
        no_value = four_kinds.readings(trials, dict(cases=[state, prescribed], details={}))
        self.assertEqual(no_value, ["zero", "state"])
        self.assertTrue(trials["state"]["state_only"])
        self.assertFalse(trials["zero"]["state_only"])
        self.assertEqual(trials["prescribed"]["retained"], 1)

    def test_signed_closing_gap_ignores_product_combination_and_detects_reversal(self):
        reference, = (r for r in check.reference(check.OP)["v1"] if r["name"] == "closing")
        env = envelope()
        env["results"] = []
        for key, example in (("O", "operating"), ("S", "sustained")):
            data = reference[example]
            for entity, kind, component, location, unit, value in (
                ("node:b", "global_nodal_displacement_x", "ux", "node", "m", data["u"]),
                ("pipe:a-b", "element_global_end_force_v1", "Fx", "end_j", "N", data["N"]),
                ("pipe:a-b", "element_local_axial_force", "axial", "end_j", "N", data["N"]),
                ("support:gap", "support_reaction_component_v2", "Fx", "node", "N", data["stop_fx"]),
            ):
                env["results"].append(dict(id=key + kind, entity_ref=entity, kind=kind, unit=unit,
                                           value=float.fromhex(value), basis_ref=dict(ref_type="load_case", ref_id=key),
                                           metadata=dict(location=location, component=component)))
        env["results"].append(dict(basis_ref=dict(ref_type="combination", ref_id="C"), value=-999))
        for left, right in (("O", "S"), ("S", "O")):
            combo = dict(id="C", minuend_id=left, subtrahend_id=right)
            run = check.Run()
            report = PackageControls({check.OP})
            with patch.object(live, "builds", [None]), patch.object(live, "report", report, create=True):
                run.check(check.OP, "request", "C", check.bar_rows(reference["difference"]), {},
                          [difference.Difference(env, combo)], combination=True)
            self.assertEqual(bool(run.failures), left == "S")
            if left == "O":
                self.assertIn(check.OP, report.exercised)
            else:
                self.assertEqual(len(report.misses), 3)
                self.assertTrue(all(len(m["publication"]) == 2 for m in report.misses))
        env["results"].pop(0)
        with self.assertRaisesRegex(ValueError, "incomplete case result"):
            difference.Difference(env, combo)

    def test_only_a_declared_difference_is_formed_by_the_check(self):
        items = {i["id"][:12]: i for i in inventory()}

        def rows(basis, key, data):
            return [dict(id=key + kind, entity_ref=entity, kind=kind, unit=unit, value=float.fromhex(value),
                         basis_ref=dict(ref_type=basis, ref_id=key), metadata=dict(location=place, component=part))
                    for entity, kind, part, place, unit, value in (
                        ("node:b", "global_nodal_displacement_x", "ux", "node", "m", data["u"]),
                        ("pipe:a-b", "element_global_end_force_v1", "Fx", "end_j", "N", data["N"]),
                        ("pipe:a-b", "element_local_axial_force", "axial", "end_j", "N", data["N"]),
                        ("support:gap", "support_reaction_component_v2", "Fx", "node", "N", data["stop_fx"]))]

        def misses(item, combinations):
            model = item["request"]["model"]
            gap, = (s["nonlinear"]["gap"]["value"] for s in model["supports"] if s["id"] == "support:gap")
            force = model["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"]
            reference, = (r for r in check.reference(check.OP)["v1"]
                          if (float.fromhex(r["c"]), float.fromhex(r["F"])) == (gap, force))
            env = dict(envelope(), results=[])
            for key, example in (("case:S", "sustained"), ("case:O", "operating")):
                data = reference[example]
                env["results"] += rows("load_case", key, data)
                env["results"].append(dict(id=key + "state", entity_ref="support:gap", unit="state_code",
                                           kind="nonlinear_support_active_set_state_code",
                                           value=int(bool(float.fromhex(data["stop_fx"]))),
                                           basis_ref=dict(ref_type="load_case", ref_id=key), metadata={}))
            for key, fault in combinations.items():
                published = rows("combination", key, reference["difference"])
                published[0]["value"] += fault
                env["results"] += published
            run, report = check.Run(), PackageControls({check.OP})
            with patch.object(live, "builds", [None]), patch.object(live, "report", report, create=True):
                check.op1b(run, item, [env])
            self.assertTrue(run.checked[check.OP])
            return [(m["case"], m["result"]) for m in report.misses]

        ordinary = items["ab89e0bed20d"]
        self.assertEqual([c["id"] for c in ordinary["request"]["model"]["combinations"]], ["comb:plain"])
        self.assertEqual(misses(ordinary, {"comb:plain": 0.}), [])
        # Why: Both cases stay right here, so only the product's own subtraction can show the fault.
        self.assertEqual(misses(ordinary, {"comb:plain": 1e-3}), [("comb:plain", "u")])
        # Why: The product withholds the declared one, so this request publishes only the ordinary row.
        both = items["1cde2627da79"]
        self.assertEqual([(c["id"], "difference_basis" in c) for c in both["request"]["model"]["combinations"]],
                         [("comb:o-s", True), ("comb:plain", False)])
        self.assertEqual(misses(both, {"comb:plain": 0.}), [])
        self.assertEqual(misses(both, {"comb:plain": -1e-3}), [("comb:plain", "u")])

    def test_a_shared_zero_moment_uses_the_scale_of_the_whole_case(self):
        state, = check.reference(check.NL)["requests"]["c6"]["cases"]["load:SHARED"]["strict_states"]
        shared = {"support:K", "support:VS"}
        values = [check.support_point(entity, part, bound) for entity, signed in state["signed"].items()
                  if entity not in shared for part, bound in zip(check.PARTS, signed["components"], strict=True)]
        largest = max(abs(answer) for _, unit, answer, *_ in values if unit == "N*m")
        self.assertGreater(largest, 1000)

        class Published:
            states = state["states"]

            def __init__(self, error):
                self.error = error

            def reaction(self, entity, part):
                bound = state["signed"][entity]["components"][check.PARTS.index(part)]
                return check.middle(bound) + (self.error if (entity, part) == ("support:K", "My") else 0)

        def judge(error):
            run = check.Run()
            check.shared_actions(run, "request", "load:SHARED", Published(error), state, shared, values)
            return run.additional

        # Why: 1e-4 plus 1e-8 of the anchor's 1010.78 N*m allows the second error and not the third.
        for error in (0., 1.05e-4):
            self.assertEqual([a["measurements"] for a in judge(error)], [12])
        with self.assertRaises(ValueError):
            judge(1.11e-4)

    def test_disconnected_copy_does_not_inherit_the_old_rename(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git = repository(root)
            (root / "old").write_text("earlier")
            git("add", "old")
            git("commit", "-qm", "original")
            original = git("rev-parse", "HEAD:old")
            with patch.object(route_history, "BASELINE", git("rev-parse", "HEAD")):
                git("mv", "old", "new")
                git("commit", "-qm", "move")
                route_history.follow(root, "HEAD", "old", "new", "new", original)
                git("rm", "-q", "new")
                git("commit", "-qm", "disconnected")
                (root / "new").write_text("earlier")
                git("add", "new")
                git("commit", "-qm", "copy")
                with self.assertRaisesRegex(ValueError, "history"):
                    route_history.follow(root, "HEAD", "old", "new", "new", original)

    def test_the_records_rename_cannot_cover_a_disconnected_condition_solver(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git = repository(root)

            def save(message):
                git("add", "-A")
                git("commit", "-qm", message)
                return git("rev-parse", "HEAD")

            source = "core/product_physics/src/operating_conditions.rs"
            solver = "product/crates/case-solving/src/operating_conditions.rs"
            records = "product/crates/model-records/src/records/operating_conditions.rs"
            skew = "product/crates/case-solving/src/skew.rs"
            gate = "product/crates/solver-kernel/src/restraint_basis.rs"
            old_skew = "core/product_physics/src/skew.rs"
            old_gate = "core/solver/frame_kernel/src/restraint_basis.rs"
            for path in (source, solver, records, skew, gate, old_gate):
                (root / path).parent.mkdir(parents=True, exist_ok=True)
            fields = "pub struct Conditions { pub installation_temperature: f64 }\n"
            functions = {name: f"fn {name}() {{\n    evaluate_{name}_from_the_members_and_their_case();\n}}\n"
                         for name in ("judge", "lower", "preview_operating_conditions")}
            body = "".join(functions.values())
            (root / source).write_text(fields + body)
            (root / old_skew).write_text("fn inclined_support() {}\n")
            (root / old_gate).write_text("fn restraint_admission() {}\n")
            baseline = save("original")
            for old, new in [(source, solver), (old_skew, skew), (old_gate, gate)]:
                git("mv", old, new)
            carry = save("carry the solver")
            git("mv", solver, records)
            move = save("move records intact")
            (root / records).write_text(fields)
            (root / solver).write_text(body)
            split = save("extract the solver")
            adapted = "use records::Conditions;\n" + body.replace("fn judge() {", "fn judge() {\n    validate();")
            (root / solver).write_text(adapted)
            head = save("adapt the solver")
            with patch.object(four_kinds, "BASELINE", baseline), patch.object(route_history, "BASELINE", baseline):
                report = four_kinds.history(root, head)
                self.assertEqual(report["files"], {source: records, old_skew: skew, old_gate: gate})
                trace = report["condition_split"]
                self.assertEqual(four_kinds.history(root, "HEAD"), report)
                self.assertEqual((trace["move"], trace["split"]), (move, split))
                self.assertEqual((trace["records"], trace["solver"]), (records, solver))
                self.assertEqual(trace["statements"], {"judge": [[3, 4]], "lower": [[6, 7]],
                                                       "preview_operating_conditions": [[9, 10]]})
                self.assertGreaterEqual(trace["lines"], len(functions))
                at_split = four_kinds.history(root, split)["condition_split"]
                self.assertEqual(at_split["statements"], {"judge": [[3, 2]], "lower": [[6, 5]],
                                                         "preview_operating_conditions": [[9, 8]]})

                def child(tree, *parents):
                    args = [part for parent in parents for part in ("-p", parent)]
                    return git("commit-tree", tree + "^{tree}", *args, "-m", "trial")

                side = child(carry, carry)
                merged = child(move, carry, side)
                extracted = child(split, merged)
                result = four_kinds.history(root, child(head, extracted))["condition_split"]
                self.assertEqual((result["move"], result["split"]), (merged, extracted))
                self.assertEqual(result["statements"], trace["statements"])
                for wrong in (child(split, child(move, move)), child(split, move, side)):
                    with self.assertRaisesRegex(ValueError, "record parent"):
                        four_kinds.history(root, child(head, wrong))

                # Why: Editing the extracted solver can look like an addition against a parent that lacks it.
                (root / solver).write_text(adapted + "\n")
                updated = save("edit the solver while merging")
                for fork in (baseline, move):
                    older = child(fork, fork)
                    for parents in ((head, older), (older, head)):
                        with self.subTest(fork=fork, parents=parents):
                            result = four_kinds.history(root, child(updated, *parents))["condition_split"]
                            self.assertEqual((result["move"], result["split"]), (move, split))
                            self.assertEqual(result["statements"], trace["statements"])

                (root / solver).unlink()
                deleted = save("delete the extracted solver")
                with self.assertRaisesRegex(ValueError, "history"):
                    four_kinds.history(root, child(updated, deleted, child(move, move)))
                git("switch", "-q", "--detach", head)
                (root / solver).write_text(adapted.replace("fn lower()", "fn lower() { replace(); }\nfn unused()"))
                replaced = save("keep the old statements outside the active function")
                with self.assertRaisesRegex(ValueError, "history for lower"):
                    four_kinds.history(root, replaced)
                with self.assertRaisesRegex(ValueError, "history for lower"):
                    four_kinds.history(root, child(replaced, move))
                (root / solver).write_text(adapted.replace("evaluate_lower_from_the_members_and_their_case", "replacement"))
                dropped = save("drop the original statement")
                for parents in ((dropped, move), (move, dropped)):
                    with self.subTest(restored=parents), self.assertRaisesRegex(ValueError, "history for lower"):
                        four_kinds.history(root, child(head, *parents))
                for i, path in enumerate((solver, records, skew, gate)):
                    with self.subTest(path=path):
                        git("switch", "-qc", f"disconnected-{i}", head)
                        original = (root / path).read_bytes()
                        (root / path).unlink()
                        missing = save("lose a carried file")
                        with self.assertRaisesRegex(ValueError, "history.*" + path):
                            four_kinds.history(root, missing)
                        (root / path).write_bytes(original)
                        copied = save("copy the same text back")
                        with self.assertRaisesRegex(ValueError, "history.*" + path):
                            four_kinds.history(root, copied)


class StateBuild:
    def __init__(self, support, sparse, dense):
        def answer(states):
            result = dict(envelope(), results=[], diagnostics=[])
            if not states:
                result.update(status=dict(mechanics="MODEL_INCOMPLETE"),
                              diagnostics=[dict(code="EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED",
                                                severity="blocking")])
            else:
                result["contract_evidence"] = dict(exact_cases=[dict(load_case_id=k) for k in states])
            for case, code in states.items():
                result["results"].append(dict(id=case, entity_ref=support, unit="state_code", value=code,
                                              kind="nonlinear_support_active_set_state_code",
                                              metadata=dict(basis="final_state=" + check.STATES[code]),
                                              basis_ref=dict(ref_type="load_case", ref_id=case)))
            return encode([dict(Ok=[[], []]), dict(Ok=result)])

        self.answers = {"sparse_interactive": answer(sparse), "dense_scrutiny": answer(dense)}

    def call(self, entry, data, mode):
        return self.answers[mode]


class BoundaryControls(unittest.TestCase):
    def test_both_anchor_rise_requests_check_the_sustained_case_in_each_mode(self):
        from copy import deepcopy
        items = [i for i in inventory() if i["id"].startswith(("781982eb3184", "e5fd1709c1ab"))]
        self.assertEqual(len(items), 2)
        cases = ["case:S", "case:O-LIFT", "case:O-ACT"]
        reply = dict(envelope(), diagnostics=[], results=[],
                     contract_evidence=dict(exact_cases=[dict(load_case_id=k) for k in cases]))
        p = -items[0]["request"]["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"]
        for case, rise, tip, reaction, moment, state in [
            ("case:S", 0., 0., 5 * p / 16, -3 * 4 * p / 16, 1),
            ("case:O-LIFT", 2**-9, 2**-10, 0., -4 * p / 2, 0),
            ("case:O-ACT", 2**-11, 0., 5 * p / 32, -11 * 4 * p / 32, 1),
        ]:
            for kind, entity, component, unit, value in [
                ("global_nodal_displacement_z", "node:A", "uz", "m", rise),
                ("global_nodal_displacement_z", "node:T", "uz", "m", tip),
                ("element_global_end_moment_v1", "pipe:AM", "my", "N*m", moment),
                ("support_reaction_component_v2", "support:PROP", "Fz", "N", reaction),
                ("support_reaction_component_v2", "support:ANCHOR", "My", "N*m", moment),
                ("nonlinear_support_active_set_state_code", "support:PROP", "state", "state_code", state),
            ]:
                metadata = dict(component=component, basis="final_state=" + check.STATES[state])
                reply["results"].append(dict(id=str(len(reply["results"])), kind=kind, unit=unit,
                                             entity_ref=entity, value=value,
                                             basis_ref=dict(ref_id=case, ref_type="load_case"), metadata=metadata))

        by_case = {(r["basis_ref"]["ref_id"], r["entity_ref"], r["kind"]): r for r in reply["results"]}
        for combo, case in (("comb:lift", "case:O-LIFT"), ("comb:act", "case:O-ACT")):
            for (owner, entity, kind), row in by_case.items():
                if owner == case and kind != "nonlinear_support_active_set_state_code":
                    reply["results"].append(dict(row, id=combo + entity + kind,
                                                 value=row["value"] - by_case["case:S", entity, kind]["value"],
                                                 basis_ref=dict(ref_id=combo, ref_type="combination")))

        class Build:
            def __init__(self, sparse, dense):
                self.modes = {"sparse_interactive": sparse, "dense_scrutiny": dense}

            def call(self, entry, data, mode):
                return encode([dict(Ok=[[], []]), dict(Ok=self.modes[mode])])

        base = dict(reply, status=dict(mechanics="MODEL_INCOMPLETE"), results=[],
                    diagnostics=[dict(code="EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED", severity="blocking")])
        replay = Build(reply, reply)
        for item in items:
            key = item["id"]
            declared = check.OP in item["packages"]
            kinds = ["motion", "difference"] if declared else ["motion"]
            entry = dict(project="project:w16nl-a1", cases=cases, packages=item["packages"], kinds=kinds)
            calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}

            def run(sparse, dense):
                builds = (Build(base, base), Build(sparse, dense), replay, replay)
                return four_entries.examine((item, item["request"]), calls, builds, {key: entry}, True)[-1]

            trial = dict(entry, **run(reply, reply))
            self.assertNotIn("errors", trial)
            evidence = trial["modes"]["sparse_interactive"]["anchor_rise"]
            groups = []
            if declared:
                for row in evidence["cases"][1:] + evidence["differences"]:
                    groups.append(dict(case=row["case"], request=key, reference=check.OP, states=row["states"],
                                       combination=row in evidence["differences"], current_count=3,
                                       current_passed=True, expected_values=3, retained_criteria={}))
            report = dict(cases=groups, details={})
            self.assertEqual(four_kinds.readings({key: trial}, report), [])
            self.assertEqual((trial["measurements"], trial["expected_values"], trial["retained"], trial["states"]),
                             (15, 17, 2, 3))
            for change in (None, evidence, dict(evidence, mode="dense_scrutiny", cases=evidence["cases"][1:])):
                with patch.dict(trial["modes"]["dense_scrutiny"], anchor_rise=change), self.assertRaises(ValueError):
                    four_kinds.readings({key: trial}, report)
            wrong = deepcopy(reply)
            force, = [v for v in wrong["results"] if v["basis_ref"]["ref_id"] == "case:S"
                      and v["metadata"]["component"] == "Fz"]
            force["value"] *= -1
            self.assertRegex(" ".join(run(reply, wrong).get("errors", [])), "dense_scrutiny.*case:S")
            self.assertRegex(" ".join(run(wrong, reply).get("errors", [])), "sparse_interactive.*case:S")
            wrong = deepcopy(reply)
            force, = [v for v in wrong["results"] if v["basis_ref"]["ref_id"] == "comb:lift"
                      and v["metadata"]["component"] == "Fz"]
            force["value"] += 1
            # Why: A declared difference is formed from its cases, so its own rows carry no credit.
            self.assertEqual("comb:lift" in " ".join(run(reply, wrong).get("errors", [])), not declared)

    def test_kd5_zero_motion_cannot_use_the_w16_exception_in_either_mode(self):
        from product.reference.archive import inventory

        item = next(row for row in inventory() if row["id"].startswith("4008fc86a456"))
        key = item["id"]
        cases = [c["id"] for c in item["request"]["model"]["load_cases"]]
        entry = dict(project="project:kd5-nl-u1", cases=cases, packages=item["packages"], kinds=["motion"])
        calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        states = {"load:PRESSED": 1, "load:LIFTED": 0, "load:IN-PLANE": 0}
        support = "support:NL-U"
        base = StateBuild(support, {}, {})
        replay = StateBuild(support, states, states)

        def run(sparse, dense):
            builds = (base, StateBuild(support, sparse, dense), replay, replay)
            return four_entries.examine((item, item["request"]), calls, builds, {key: entry}, True)[-1]

        trial = run(states, states)
        self.assertNotIn("errors", trial)
        for case, code in (("load:IN-PLANE", 3), ("load:IN-PLANE", 1), ("load:PRESSED", 0)):
            bad = {**states, case: code}
            self.assertRegex(" ".join(run(bad, states).get("errors", [])), "sparse_interactive.*" + case)
            self.assertRegex(" ".join(run(states, bad).get("errors", [])), "dense_scrutiny.*" + case)

        row = dict(request=key, case="load:PRESSED", entry="support", reference="kd5_nonlinear/u1_oracle.json",
                   combination=False, current_passed=True, states={support: "active"}, alternatives=[])
        report = dict(cases=[row])
        self.assertEqual(four_kinds.weak_boundaries({key: trial}, report, report, True),
                         {"sparse_interactive": [], "dense_scrutiny": []})
        for mode, reading in trial["modes"].items():
            for edit in ({}, {row["case"]: {support: "inactive"}}):
                with patch.dict(reading, support_states=edit), self.assertRaisesRegex(ValueError, mode):
                    four_kinds.weak_boundaries({key: trial}, report, report, True)

    def test_a_dense_gap_cannot_borrow_the_sparse_state_or_change_replay(self):
        from product.reference.archive import inventory

        item = next(row for row in inventory() if row["id"].startswith("5c9210fc863b"))
        key, case = item["id"], "load:EQUAL"
        entry = dict(project="project:w16nl-b2_positive", cases=[case], packages=[check.NL], kinds=["motion"])
        calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        support = "support:GAP"

        def run(dense, replay=1):
            builds = (StateBuild(support, {}, {}), StateBuild(support, {case: 0}, {case: dense}),
                      StateBuild(support, {case: 1}, {case: 1}), StateBuild(support, {case: 1}, {case: replay}))
            return four_entries.examine((item, item["request"]), calls, builds, {key: entry}, True)[-1]

        bad = run(3)
        self.assertRegex(" ".join(bad.get("errors", [])), "dense_scrutiny.*load:EQUAL.*sliding")
        with self.assertRaisesRegex(ValueError, "dense_scrutiny.*result bytes"):
            run(0, replay=0)
        good = run(1)
        self.assertNotIn("errors", good)
        for mode, state in (("sparse_interactive", "inactive"), ("dense_scrutiny", "active")):
            reading = good["modes"][mode]["weak_contacts"][case]
            self.assertEqual(reading["replay"], {"support:GAP": "active"})
            self.assertEqual(reading["product"], {"support:GAP": state})

    def test_weak_contact_keeps_the_exact_prescription_on_both_entries(self):
        import math
        from product.reference.archive import inventory
        from . import restored_controls

        item = next(row for row in inventory() if row["id"].startswith("6591d975004c"))
        references = restored_controls.weak_references(item)
        self.assertEqual(set(references), {"load:EQUAL"})
        basis = dict(ref_type="load_case", ref_id="load:EQUAL")
        state = dict(id="state", entity_ref="support:GAP", unit="state_code", value=0, basis_ref=basis,
                     kind="nonlinear_support_active_set_state_code", metadata=dict(basis="final_state=inactive"))
        motion = dict(id="motion", entity_ref="node:A", unit="m", value=1 / 256, basis_ref=basis,
                      kind="global_nodal_displacement_z")
        good = dict(envelope(), results=[state, motion])
        bad = dict(good, results=[state, dict(motion, value=math.nextafter(motion["value"], 0))])
        restored_controls.weak_contacts(item["id"], references, good, good)
        for left, right, entry in [(bad, good, "product"), (good, bad, "replay")]:
            with self.assertRaisesRegex(ValueError, entry + " changed prescription"):
                restored_controls.weak_contacts(item["id"], references, left, right)
        for label in ("final_state=active", "missing"):
            with patch.dict(state["metadata"], basis=label), self.assertRaisesRegex(ValueError, "invalid support"):
                restored_controls.weak_contacts(item["id"], references, good, good)

    def test_translated_lift_off_cannot_use_a_good_sparse_reading_for_a_bad_dense_response(self):
        from product.reference.archive import inventory
        from product.reference.translator import translate

        item = next(row for row in inventory() if row["id"].startswith("616091b88f37"))
        request = translate(item["request"])
        case = "load:ACTIVE"
        entry = dict(project="project:w16nl-b1", cases=[case], packages=[check.NL], kinds=["motion"])
        state, = check.reference(check.NL)["requests"]["b1"]["cases"][case]["strict_states"]
        rows = []

        def publish(entity, kind, unit, value, component=None):
            rows.append(dict(id=str(len(rows)), entity_ref=entity, kind=kind, unit=unit, value=value,
                             basis_ref=dict(ref_id=case, ref_type="load_case"), metadata=dict(component=component)))

        publish("support:LIFT", "nonlinear_support_active_set_state_code", "state_code", 1)
        rows[0]["metadata"]["basis"] = "final_state=active"
        for node, bounds in state["displacements"].items():
            for dof, bound in zip(check.DOFS, bounds, strict=True):
                kind = "displacement_" if dof.startswith("u") else "rotation_"
                publish(node, "global_nodal_" + kind + dof[1], "m" if dof.startswith("u") else "rad", check.middle(bound))
        for support, signed in state["signed"].items():
            for part, bound in zip(check.PARTS, signed["components"], strict=True):
                publish(support, "support_reaction_component_v2", "N" if part[0] == "F" else "N*m", check.middle(bound), part)

        reply = dict(envelope(), contract_evidence=dict(exact_cases=[dict(load_case_id=case)]), results=rows, diagnostics=[])
        sparse = encode([dict(Ok=[[], []]), dict(Ok=reply)])
        force, = [row for row in rows if row["entity_ref"] == "support:LIFT" and row["metadata"]["component"] == "Fz"]
        force["value"] *= -1
        dense = encode([dict(Ok=[[], []]), dict(Ok=reply)])

        class SameAtBothBuilds:
            def call(self, entry, data, mode):
                return {"dense_scrutiny": dense, "sparse_interactive": sparse}[mode]

        builds = (SameAtBothBuilds(),) * 4
        calls = {item["id"]: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        *_, trial = four_entries.examine((item, request), calls, builds, {item["id"]: entry}, False)
        self.assertEqual(trial["modes"]["sparse_interactive"]["law_check"]["cases"][0]["measurements"], 24)
        self.assertNotIn("law_check", trial["modes"]["dense_scrutiny"])
        error, = trial["errors"]
        self.assertIn("dense_scrutiny", error)
        self.assertIn("signed/support:LIFT/Fz", error)

    def test_a_friction_normal_cannot_borrow_the_larger_spring_force_or_drift_from_its_guide(self):
        import math

        for name, case in [("b3", "load:STICK"), ("c7", "load:SLIDE-N"), ("c7", "load:SLIDE-SAME")]:
            basis = dict(ref_type="load_case", ref_id=case)
            normal = dict(kind="nonlinear_support_friction_normal_reaction_derived", unit="N",
                          entity_ref="support:NL-F", basis_ref=basis, value=35000.)
            guide = dict(kind="support_reaction_component_v2", unit="N", metadata=dict(component="Fy"),
                         entity_ref="support:N", basis_ref=basis, value=-35000.)
            spring = dict(guide, entity_ref="support:KY", value=105000.)
            observed = check.Output(dict(status=dict(mechanics="MECHANICS_SOLVED"),
                                         results=[guide, spring, normal]), case, False)
            check.check_guide_normal(name, observed)
            for value in (math.nextafter(35000., math.inf), 35000.00006, spring["value"], guide["value"]):
                with patch.dict(normal, value=value), self.assertRaisesRegex(ValueError, "friction normal"):
                    check.check_guide_normal(name, observed)

    def test_the_imposed_millimetre_needs_a_frame_response_and_an_exact_prescription(self):
        from product.reference.archive import inventory
        from . import restored_controls as controls
        from .expected import loads

        item, = (row for row in inventory() if row["id"] == controls.IMPOSED)
        published = {}
        for row in controls.imposed_reference():
            entity, part, unit, value = (row[key] for key in ("entity", "component", "unit", "value"))
            location = "node"
            if row["quantity"] == "nodal_motion":
                if unit == "m":
                    unit, value = "mm", 1000 * value
                part = ("nodal_displacement_" if part.startswith("u") else "nodal_rotation_") + part[1:]
                kind = "global_" + part
            elif row["quantity"] == "section_action":
                kind = "element_local_" + part
                location = loads.STATIONS[row["station"]]
                if location == "end_i":
                    value = -value
            else:
                kind = "support_reaction_component_v2"
            published[entity, part, location] = dict(kind=kind, entity_ref=entity, unit=unit, value=value,
                metadata=dict(component=part, location=location), basis_ref=dict(ref_type="load_case", ref_id="case:w16"))
        env = dict(status=dict(mechanics="MECHANICS_SOLVED"), results=list(published.values()))
        result = controls.trial(item, env, "imposed UX")
        self.assertEqual((result["measurements"], result["values"]), (89, 90))
        for point in [("support:a", "Fx", "node"), ("support:d", "Mz", "node"),
                      ("node:c", "nodal_displacement_y", "node"), ("node:c", "nodal_rotation_z", "node"),
                      ("pipe:c-d", "bending_moment_z", "midspan"), ("pipe:a-c", "axial_force", "end_i")]:
            row = published[point]
            self.assertNotEqual(row["value"], 0)
            with self.subTest(point=point), patch.dict(row, value=-row["value"]), self.assertRaises(ValueError):
                controls.trial(item, env, "imposed UX")
        prescribed = published["node:d", "nodal_displacement_x", "node"]
        with patch.dict(prescribed, value=1.0000000000000002), self.assertRaises(ValueError):
            controls.trial(item, env, "imposed UX")

    def test_a1_needs_joint_state_convergence_prescription_and_physical_response(self):
        from product.reference.archive import inventory
        from . import restored_controls

        item, = [row for row in inventory() if row["id"].startswith("465ed73c0c2f")]
        force = -item["request"]["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"]
        states = {"support:PROP": "inactive"}
        flags = {"iteration_count": 2, "converged_flag": 1, "final_residual_count": 0}

        def facts(entity, kind, unit):
            if entity == "nonlinear_supports":
                return flags[kind.removeprefix("nonlinear_support_active_set_")]
            return 0.

        positions = {("node:A", "uz"): 1 / 1024, ("node:M", "uz"): 3 / 5120, ("node:T", "uz"): 0.,
                     ("node:M", "ry"): 3 / 10240, ("node:T", "ry"): 3 / 10240}
        forces = {("support:ANCHOR", "Fz"): force, ("support:ANCHOR", "My"): -2 * force,
                  ("support:PROP", "Fz"): 0.}
        with patch.object(check, "Output") as output:
            rows = output.return_value
            rows.states = states
            rows.get.side_effect = facts
            rows.motion.side_effect = lambda node, dof: positions[node, dof]
            rows.reaction.side_effect = lambda support, part: forces[support, part]

            def run():
                return restored_controls.boundary(item, None, "load:BOUNDARY")

            self.assertEqual(run()["measurements"], 8)
            for target, bad in ((states, {"unknown": "active"}), (flags, {"converged_flag": 0}),
                                (flags, {"final_residual_count": 1}),
                                (positions, {("node:A", "uz"): 1 / 1024 + 1e-16}),
                                (forces, {("support:PROP", "Fz"): force})):
                with patch.dict(target, bad), self.assertRaises(ValueError):
                    run()

    def test_only_independently_met_weak_readings_can_differ_from_preserved_replay(self):
        from .preservation import assess

        def sample(state):
            report = PackageControls(set())
            facts = dict(reference=check.NL, request="request", case="load:EQUAL")
            choices = [dict(states=dict(gap=v), values=[]) for v in ("active", "inactive")]
            report.compare("combinations", dict(facts, readings=choices, values=[]),
                           dict(facts, solved=True, states=dict(gap=state), values=[]))
            return dict(report.result(), observed_requests=3147)

        left, right = sample("active"), sample("inactive")
        old, new = left["cases"][0], right["cases"][0]
        proof = dict(request="request", case="load:EQUAL", replay=old["states"], product=new["states"],
                     alternatives=new["alternatives"])

        def contact():
            return dict(before=dict(solve=["old refusal"]), weak_contacts={
                "load:EQUAL": dict(replay=old["states"], product=new["states"])})

        modes = dict(sparse_interactive=contact(), dense_scrutiny=contact())
        trials = dict(request=dict(project="project:w16nl-b2", modes=modes))
        self.assertEqual(four_kinds.weak_boundaries(trials, left, right, True),
                         {"sparse_interactive": [proof], "dense_scrutiny": [proof]})
        self.assertEqual(four_kinds.weak_boundaries(trials, right, right, False),
                         {"sparse_interactive": [], "dense_scrutiny": []})
        with patch.dict(modes["sparse_interactive"]["weak_contacts"]["load:EQUAL"], replay=new["states"]):
            self.assertEqual(four_kinds.weak_boundaries(trials, right, right, True),
                             {"sparse_interactive": [], "dense_scrutiny": [proof]})
        with patch.dict(modes["sparse_interactive"]["weak_contacts"]["load:EQUAL"], product=old["states"]), \
                patch.dict(trials["request"], project="unknown"), self.assertRaisesRegex(ValueError, "unexplained"):
            four_kinds.weak_boundaries(trials, left, left, True)
        for mode in modes.values():
            for edit in (dict(weak_contacts={}), dict(before=dict(solve=[]))):
                with patch.dict(mode, edit), self.assertRaises(ValueError):
                    four_kinds.weak_boundaries(trials, left, right, True)
        sparse = modes["sparse_interactive"]["weak_contacts"]["load:EQUAL"]
        for edit in (dict(product=old["states"]), dict(replay=new["states"])):
            with patch.dict(sparse, edit), self.assertRaises(ValueError):
                four_kinds.weak_boundaries(trials, left, right, True)
        census = left["input_census"]
        assess(left, right, census, transfer=False, weak_boundaries=[proof])
        for broken in ([], [dict(proof, product=old["states"])], [dict(proof, replay=new["states"])],
                       [dict(proof, alternatives=[])], [dict(proof, case="another")]):
            with self.assertRaises(ValueError):
                assess(left, right, census, transfer=False, weak_boundaries=broken)
        with self.assertRaises(ValueError):
            assess(left, right, census, transfer=True, weak_boundaries=[proof])
        for damaged in (dict(states={"gap": "sliding"}), dict(states={"gap": "active"}, values=1)):
            with patch.dict(new["alternatives"][0], damaged), self.assertRaises(ValueError):
                assess(left, right, census, transfer=False, weak_boundaries=[proof])

    def test_weight_warning_belongs_to_the_case_and_stops_at_ten_loads(self):
        from product.reference.archive import inventory

        item, = [r for r in inventory() if r["id"].startswith("07005ec9")]
        body = item["request"]
        case = "case:SCW-CANT-PF-SEISMIC-XYZ"
        names = ["AB", "BC", "CD", *(f"P{i}" for i in range(1, 8))]
        refs = [case]
        for name in names:
            refs.extend([f"load:condition-added-weight:28:{case}:2:{name}", name])
        labels = [f"{load} (member {pipe})" for load, pipe in zip(refs[1::2], names, strict=True)]
        message = (f"seismic case {case}: 12 added weights that its operating condition gives act in the case: "
                   + ", ".join(labels) + " and 2 more; static-equivalent seismic generation")
        finding = dict(code="EQUIVALENT_STATIC_SEISMIC_CONDITION_WEIGHT_ADDED", severity="warning",
                       id=f"diagnostic:equivalent-static:{case}:seismic:model-check:condition-weight",
                       affected_refs=refs, message=message)

        def run(actual, checked=finding):
            return four_entries.seismic_weight(body, encode([dict(Ok=[[checked], []]),
                                                            dict(Ok=dict(diagnostics=actual))]))

        self.assertEqual(run([finding])["generated"], 12)
        for damaged in ([], [finding, finding], [dict(finding, severity="blocking")],
                        [dict(finding, affected_refs=refs[:-2])], [dict(finding, affected_refs=refs + ["extra"])],
                        [dict(finding, code="EQUIVALENT_STATIC_SEISMIC_WEIGHT_LOAD_ENTERED")]):
            with self.assertRaisesRegex(ValueError, "warning"):
                run(damaged)
        for wrong in (dict(finding, message=message.replace("12 added", "13 added")),
                      dict(finding, message=message.replace(" and 2 more", " and 1 more")),
                      dict(finding, message=message.replace(labels[-1], labels[0])),
                      dict(finding, message=message.replace("member CD", "member AB")),
                      dict(finding, id="diagnostic:other-case")):
            with self.assertRaisesRegex(ValueError, "warning"):
                run([wrong], checked=wrong)


class NoticeTransition(unittest.TestCase):
    def test_only_the_introducing_pair_including_a_main_merge(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git = repository(root)

            def commit(name):
                git("commit", "--allow-empty", "-qm", name)
                return git("rev-parse", "HEAD")

            base = commit("base")
            git("switch", "-qc", "parts")
            parts = commit("parts")
            proof = commit("proof")
            git("switch", "-q", "original")
            unrelated = commit("other")
            git("merge", "-q", "--no-ff", "-m", "merge", proof)
            merge = git("rev-parse", "HEAD")
            with patch.object(notice_transition, "BASE", base), patch.object(notice_transition, "INTRODUCTION", parts):
                for head in (proof, merge):
                    self.assertTrue(notice_transition.crossing(root, base, head))
                for old, head in ((base, unrelated), (proof, base), (parts, proof), (unrelated, merge), (merge, merge)):
                    self.assertFalse(notice_transition.crossing(root, old, head))

    @classmethod
    def setUpClass(cls):
        cls.rows = {r["id"][:12]: r for r in inventory() if r["id"][:12] in notice_transition.BOTH | notice_transition.TYPED}

    def test_all_inputs_both_modes_and_the_original_entry_are_required(self):
        wire = [(r, r["request"]) for r in self.rows.values()]
        self.assertEqual(len(wire), 45)
        modes = ["dense_scrutiny", "sparse_interactive"]
        notice_transition.population(wire, modes)
        wrong = dict(wire[0][0], id=wire[0][0]["id"][:12] + "0"*52)
        for cases, selection in ((wire[:-1], modes), (wire + wire[:1], modes),
                                 ([(wrong, wire[0][1]), *wire[1:]], modes),
                                 (wire, modes[1:]), (wire, modes[:1]), (wire, modes + modes[:1])):
            with self.assertRaises(ValueError):
                notice_transition.population(cases, selection)
        lost = deepcopy(wire)
        next(r for r, _ in lost if r["id"].startswith("410b87210d0b")).pop("reason")
        with self.assertRaisesRegex(ValueError, "entry"):
            notice_transition.population(lost, modes)

    def test_turns_at_both_ends_and_one_joint_between_arcs(self):
        for key, degrees, count in (("337823ef5784", 60, 2), ("410b87210d0b", 30, 1),
                                    ("9b2832b485cf", 30, 1), ("e651c6d0966a", 60, 1)):
            turns = list(notice_transition.bends(self.rows[key]["request"]["model"]))
            self.assertEqual(len(turns), count)
            for turn in turns:
                self.assertEqual(turn["code"], "CURVED_BEND_TANGENT_DISCONTINUITY")
                stated = float(turn["message"].split(" rad (")[1].split()[0])
                self.assertEqual(round(stated), degrees)
        self.assertEqual(turns[0]["affected_refs"], ["component:M1", "M1", "N1", "M2"])

    def test_operands_reached_once_in_evaluation_order_and_motion_relative_to_ground(self):
        reach = notice_transition.reached
        prior = {"sum": ["B", "A"], "child": ["B", "C"]}
        self.assertEqual(reach(dict(basis="range_envelope", operand_ids=["sum", "child"]), set(), prior), ["B", "C", "A"])
        terms = [dict(combination="sum"), dict(load_case="C"), dict(combination="child")]
        self.assertEqual(reach(dict(basis="srss", terms=terms), {"C"}, prior), ["B", "A", "C"])
        laws = [dict(id=name, nonlinear=dict(behavior=kind, dof="Ux")) for name, kind in
                (("stop", "one_way"), ("shoe", "friction"), ("gap", "gap"))]
        def reading(name, kind, value):
            return dict(kind="nonlinear_support_" + kind, entity_ref=name, value=value,
                        basis_ref=dict(ref_type="load_case", ref_id="moving"))
        rows = [reading(name, "active_set_state_code", code) for name, code in (("stop", 0), ("gap", 1), ("shoe", 3))]
        rows += [reading("shoe", "final_relative_displacement", -2.0), reading("shoe", "final_displacement", 1.0)]
        supports, label = notice_transition.states(dict(supports=laws), dict(results=rows))
        self.assertEqual([label(s, "moving") for s in supports], ["in contact", "sliding toward -UX", "out of contact"])
        self.assertEqual(notice_transition.listing(list("abcdefghij")), "a, b, c, d, e, f, g, h and 2 more")

    def test_named_declared_difference_and_ordinary_withholding_remain_separate(self):
        item = self.rows["07b2a42edc58"]
        request = item["request"]
        old = dict(code="LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD", affected_refs=["comb:o-s"])
        derived = dict(code="EXACT_COMBINATION_DERIVED_FROM_CASE_RESULTS", affected_refs=["comb:plain"])
        certificate = dict(id="diagnostic:combination-certificate:10:comb:plain", code="COMBINATION_ROWS_NOT_ASSESSED")
        records = [dict(combination_id="comb:plain", gate=dict(withheld=False))]
        def ref(name):
            return dict(ref_type="load_case", ref_id=name)
        quality = [dict(basis_ref=ref(case), solve_quality=state) for case, state in
                   (("case:S", "checks_passed"), ("case:O", "unresolved"))]
        states = [dict(kind="nonlinear_support_active_set_state_code", entity_ref="support:gap", basis_ref=ref(k), value=v)
                  for k, v in (("case:S", 0), ("case:O", 1))]
        result = dict(kind="force", basis_ref=dict(ref_type="combination", ref_id="comb:plain"))
        env = dict(envelope(), results=[*states, result], diagnostics=[dict(id="old", **old), dict(id="formed", **derived), certificate],
                   numerical_quality=dict(cases=quality), contract_evidence=dict(exact_combinations=records))
        def expected():
            return json.loads(notice_transition.expected(item["id"], request, encode(env)))["diagnostics"]
        notices = expected()
        self.assertEqual([notices[i] for i in (0, 1, 4)], env["diagnostics"])
        self.assertEqual(notices[2]["affected_refs"], ["comb:plain", "support:gap"])
        self.assertIn("closed in case:O and open in case:S", notices[2]["message"])
        self.assertEqual(notices[3]["affected_refs"], ["comb:plain", "case:O"])
        self.assertIn("case:O (unresolved)", notices[3]["message"])
        env["results"].append(dict(result, basis_ref=dict(ref_type="combination", ref_id="comb:o-s")))
        with self.assertRaisesRegex(ValueError, "coverage"):
            expected()
        env["results"].pop()
        records[0]["gate"]["withheld"] = True
        with self.assertRaisesRegex(ValueError, "publication"):
            expected()
        env["results"].pop()
        self.assertEqual(notice_transition.combinations(request["model"], env), ({}, []))
        env["diagnostics"].pop(0)
        with self.assertRaisesRegex(ValueError, "declared difference"):
            expected()

    def test_both_builds_and_entries_require_the_exact_insertions_on_a_declaration(self):
        item = self.rows["0572c7a5ae98"]
        request = item["request"]
        old = dict(id="rule", code="RULE_CHECK_INPUTS_MISSING", message="unchanged")
        extra = dict(id="diagnostic:bend-factor:16:component:bend-1", code="COMPONENT_INTENSIFICATION_SIF_NOT_SUPPLIED",
                     severity="info", message="bend component:bend-1 has no stress intensification factor. "
                     "The bending stresses beside it are given without intensification, and no factor is assumed",
                     source="core/product_physics", affected_refs=["component:bend-1"])

        def raw(entry, diagnostics, value=1.0, admission="same"):
            body = dict(envelope(), diagnostics=diagnostics, results=[dict(value=value)])
            return json.dumps([dict(Ok=admission), dict(Ok=body)] if entry == "value" else body,
                              separators=(",", ":")).encode()

        class Replies:
            def __init__(self, added):
                self.answers = {e: raw(e, [extra, old] if added else [old]) for e in ("value", "typed")}
                self.calls = []

            def call(self, entry, data, mode):
                self.calls.append((entry, mode))
                return self.answers[entry]

        def check(tools, crossing=True):
            return four_entries.examine((item, request), {}, tools, {}, False, crossing=crossing)
        tools = [Replies(False), Replies(True), Replies(False), Replies(True)]
        check(tools)
        for tool in tools:
            self.assertCountEqual(tool.calls, [(e, m) for e in ("value", "typed") for m in ("sparse_interactive", "dense_scrutiny")])
        with self.assertRaises(ValueError):
            check(tools, False)
        check([Replies(True) for _ in tools], False)
        for side in (1, 3):
            for entry in ("value", "typed"):
                for diagnostics in ([old], [old, extra], [extra, extra, old], [extra, dict(old, message="changed")],
                                    [dict(extra, severity="warning"), old], [dict(extra, message="other"), old],
                                    [dict(extra, affected_refs=[]), old], [dict(extra, source="other"), old]):
                    bad = deepcopy(tools)
                    bad[side].answers[entry] = raw(entry, diagnostics)
                    with self.assertRaises(ValueError):
                        check(bad)
                for wrong in (raw(entry, [extra, old], 1.0000000000000002), raw(entry, [extra, old]) + b" "):
                    bad = deepcopy(tools)
                    bad[side].answers[entry] = wrong
                    with self.assertRaises(ValueError):
                        check(bad)
            bad = deepcopy(tools)
            bad[side].answers["value"] = raw("value", [extra, old], admission="changed")
            with self.assertRaises(ValueError):
                check(bad)
