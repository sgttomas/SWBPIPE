"""Adverse inputs for named and captured refusals."""

import json
from unittest import TestCase
from unittest.mock import Mock, patch

from product.reference.archive import encode, identity
from product.reference.direct.inventory import REFERENCE

from . import moving_contact as motion
from . import refusal_trials as trials


CURRENT = dict(model=dict(schema_version="0.9.0"))
PRODUCT = "openpipestress.result_semantics/0.3.0/pressure-3"


def response(code, *, results=(), solved=False, severity="blocking", producer=PRODUCT, request=CURRENT):
    stops = [dict(code=code, id="diagnostic:support:stop_B", affected_refs=["stop_B"],
                  severity=severity)] if code else []
    env = dict(status=dict(mechanics="MECHANICS_SOLVED" if solved else "MODEL_INCOMPLETE"),
               diagnostics=stops, results=results, producer=dict(semantic_contract_id=producer))
    tool = Mock()
    tool.invoke.return_value = encode([dict(Ok=[stops, []]), dict(Ok=env)])
    return trials.observe(tool, request, "dense_scrutiny")


def solved_model(model):
    ids = [case["id"] for case in model["load_cases"]]
    return dict(response(None, solved=True, results=[{}]), exact_cases=ids, published_cases=sorted(ids),
                contract=PRODUCT)


class RefusalTrials(TestCase):
    @classmethod
    def setUpClass(cls):
        def read(name):
            return json.loads((REFERENCE / "validation/references" / name / "references.json").read_bytes())

        cls.conditions = read(trials.TEMPERATURE)
        cls.cases = {name: (codes, body["model"]) for name, codes, body in
                     trials.named_cases(read(trials.SKEW), cls.conditions)}

    def test_both_zeros_and_all_six_redundancies_are_held(self):
        zero = "SUPPORT_DIRECTION_ZERO"
        self.assertEqual({n for n, (codes, _) in self.cases.items() if zero in codes}, {"zero", "negative_zero"})
        self.assertIn(b'"x":-0.0', encode(self.cases["negative_zero"][1]))
        self.assertEqual({n for n, (codes, _) in self.cases.items() if trials.REDUNDANT in codes}, {
            "R4_redundant_axes", "P_R4_redundant", "K2_parallel", "P_K2_parallel",
            "K2_antiparallel_scaled", "K2_axis_plus_two_stops_redundant",
        })
        stops = self.cases["K2_parallel"][1]["supports"][2:]
        self.assertEqual([s["direction"] for s in stops], [dict(x=3, y=4, z=0), dict(x=6, y=8, z=0)])
        split = [dict(entity_ref=s["id"], value=0.5) for s in stops]
        for name, results in (("zero", []), ("K2_parallel", split)):
            codes, _ = self.cases[name]
            with self.assertRaisesRegex(ValueError, name):
                trials.enforce(name, codes, response(None, solved=True, results=results), base=False)
            with self.assertRaisesRegex(ValueError, name):
                trials.enforce(name, codes, response(codes[-1], results=[{}]), base=False)

    def test_only_the_applicable_earlier_gate_can_mask_redundancy(self):
        for name in ("K2_parallel", "R4_redundant_axes"):
            codes, _ = self.cases[name]
            trials.enforce(name, codes, response(trials.EXACT), base=True)
            trials.enforce(name, codes, response(trials.REDUNDANT), base=False)
            for wrong in (trials.EXACT, trials.UNCONNECTED, trials.RECORD, None):
                with self.assertRaisesRegex(ValueError, name):
                    trials.enforce(name, codes, response(wrong), base=False)
        trials.enforce("K2_parallel", self.cases["K2_parallel"][0], response(trials.STOPS), base=False)
        with self.assertRaisesRegex(ValueError, "R4"):
            trials.enforce("R4_redundant_axes", [trials.REDUNDANT], response(trials.STOPS), base=False)

    def test_nonlinear_incline_requires_matching_stage_and_place(self):
        name = "P_R1_stop_with_gap"
        codes, model = self.cases[name]
        self.assertEqual(model["supports"][-1]["nonlinear"]["behavior"], "gap")
        self.assertEqual(model["supports"][2]["id"], "stop_B")
        valid = response(trials.NONLINEAR)
        trials.enforce(name, codes, valid, base=False)
        trials.enforce(name, codes, response(trials.EXACT), base=True)
        for wrong in (
            dict(valid, formation=[]),
            dict(valid, formation=[], generation=valid["formation"]),
            dict(valid, formation=[(trials.NONLINEAR, "other", ["stop_B"])]),
            dict(valid, formation=[(trials.NONLINEAR, "diagnostic:support:stop_B", ["gap_B"])]),
            response(trials.EXACT), response(None, solved=True), response(trials.NONLINEAR, results=[{}]),
        ):
            with self.assertRaisesRegex(ValueError, "stop_B"):
                trials.enforce(name, codes, wrong, base=False)

    def test_temperature_inputs_preserve_both_quantities_and_their_standing(self):
        rows = [r for r in self.conditions["temperature_differences"] if r["id"].startswith("refused_")]
        self.assertEqual(len(rows), 8)
        solved = response(None, solved=True, results=[{}])
        for row in rows:
            name = row["id"]
            codes, model = self.cases[name]
            cs, = model["condition_sets"]
            self.assertEqual(codes, [row["refused"]])
            for key, actual in (("temperature", cs["conditions"][0]["temperature"]),
                                ("installation", cs["installation_temperature"])):
                self.assertEqual(actual, {field: row[key][field] for field in ("value", "unit")})
            if "below_zero" in name:
                with self.assertRaisesRegex(ValueError, name):
                    trials.enforce(name, codes, solved, base=False)
                with self.assertRaisesRegex(ValueError, name):
                    trials.enforce(name, codes, response(trials.RANGE), base=False)
            else:
                trials.enforce(name, codes, solved, base=False)

    def test_replay_cannot_answer_a_named_refusal(self):
        for name, (codes, model) in self.cases.items():
            with self.subTest(name):
                request = dict(model=model)
                self.assertEqual(response(codes[0], request=request)["producer"], PRODUCT)
                # Why: Only the producer differs here. The code, place and missing results all match.
                with self.assertRaisesRegex(ValueError, "not the product's"):
                    response(codes[0], request=request, producer=trials.EARLIER)

    def test_unnamed_inputs_are_distinct(self):
        tool = Mock(root=REFERENCE.parents[1])
        direct = {
            "non_finite_overflow_text": dict(expected=["SUPPORT_DIRECTION_INVALID"]),
            "published_along_overflow": dict(expected=["SUPPORT_SKEW_REACTION_RANGE_UNSUPPORTED"]),
        }
        outcomes = {encode(model): response(codes[0]) for codes, model in self.cases.values()}
        stop = self.cases["P_R1_stop"][1]
        outcomes[encode(stop)] = solved_model(stop)

        def observe(_tool, body, _mode):
            return outcomes[encode(body["model"])]

        with patch.object(trials, "direct", return_value=direct.items()), \
                patch.object(trials, "run_controls", return_value=([], [])), \
                patch.object(trials, "observe", side_effect=observe):
            report = trials.check(tool)
        refs = report["references"]
        self.assertEqual(refs[trials.SCALED]["named_cases"], [])
        self.assertEqual(refs[trials.SCALED]["cases"], ["tiny_tip_load"])
        self.assertIn("Agent 0", refs[trials.SCALED]["clause"])
        self.assertEqual(refs[trials.NONLINEAR]["named_cases"], ["P_R1_stop"])
        self.assertEqual(len(refs[trials.STOPS]["named_cases"]), 12)
        self.assertEqual(len(refs[trials.REDUNDANT]["named_cases"]), 6)


class CapturedControls(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.calls, cls.damaged = {}, {}
        for call, _ in trials.controls():
            key = identity(call["input"])
            cls.calls[key[:12], call["mode"]] = call
            blocking = call["outcome"].get("blocking", [])
            if any(code == "NONLINEAR_SUPPORT_LAW_UNMET" for code, _ in blocking):
                group = (key, call["entry"], call["mode"])
                cls.damaged.setdefault(group, []).append(blocking)

    def test_replay_cannot_answer_a_captured_refusal_that_names_its_producer(self):
        indistinct = set()
        for call, _ in trials.controls():
            if "error" in call["outcome"]:
                continue
            request, code = call["input"], call["outcome"]["blocking"][0][0]
            key = identity(request), call["entry"], call["mode"]
            try:
                response(code, request=request, producer=trials.EARLIER)
            except ValueError as error:
                self.assertIn("not the product's", str(error))
                self.assertEqual(response(code, request=request)["producer"], PRODUCT)
            else:
                indistinct.add(key)
                model = request["model"]
                contract = model.get("pressure_contract")
                self.assertTrue(model["schema_version"] != "0.9.0" or contract["version"] != "3.0.0")
        self.assertEqual(len(indistinct), 12)
        refused = {identity(c["input"])[:12] for c, _ in trials.controls()} - {k[0][:12] for k in indistinct}
        self.assertLessEqual({"395614d60f24", "d6ad861c1dad", "48e4625be9a3"}, refused)

    def test_veto_reversal_needs_both_exact_operands(self):
        call = self.calls["4898686603fb", "SparseInteractive"]
        ok = solved_model(call["input"]["model"])
        self.assertEqual(trials.check_control(call, ok, "difference", base=False), "lifted")
        for bad in (response(trials.DIFFERENCE), dict(ok, exact_cases=ok["exact_cases"][:1]),
                    dict(ok, published_cases=[]), dict(ok, formation=[trials.DIFFERENCE]),
                    dict(ok, contract="preview"), dict(ok, codes=["UNKNOWN"])):
            with self.assertRaisesRegex(ValueError, "difference"):
                trials.check_control(call, bad, "difference", base=False)

    def test_warnings_and_other_refusals_cannot_replace_a_missing_input(self):
        call = self.calls["88e7d8c91797", "DenseScrutiny"]
        code = "LOAD_CASE_CONDITION_WIND_INPUT_MISSING"
        good = dict(response(code), refusals=[(code, "wind", ["case"])])
        trials.check_control(call, good, "wind", base=False)
        for bad in (response(code), response(code, severity="warning"), response(trials.CONDITION),
                    solved_model(call["input"]["model"]), response("UNKNOWN")):
            with self.assertRaisesRegex(ValueError, "wind"):
                trials.check_control(call, bad, "wind", base=False)

    def test_boundary_outcome_depends_on_mode(self):
        dense = self.calls["fca85e73cdca", "DenseScrutiny"]
        sparse = self.calls["fca85e73cdca", "SparseInteractive"]
        ok = solved_model(dense["input"]["model"])
        self.assertEqual(trials.check_control(dense, ok, "boundary", base=False), "A-1")
        with self.assertRaisesRegex(ValueError, "boundary"):
            trials.check_control(sparse, ok, "boundary", base=False)
        with self.assertRaisesRegex(ValueError, "boundary"):
            trials.check_control(dense, dict(ok, warnings=["NONLINEAR_SUPPORT_LOOP_NOT_CONVERGED"]),
                                 "boundary", base=False)

    def test_prop_reversal_requires_the_named_caller_and_a_complete_solve(self):
        sparse = self.calls["fca85e73cdca", "SparseInteractive"]
        valid = solved_model(sparse["input"]["model"])
        self.assertEqual(trials.check_control(sparse, valid, "prop", base=False, repaired=True), "A-1")
        for bad in (dict(valid, published=0), dict(valid, exact_cases=[]),
                    dict(valid, warnings=["NONLINEAR_SUPPORT_LOOP_NOT_CONVERGED"]), response(motion.BLOCKS[0])):
            with self.assertRaises(ValueError):
                trials.check_control(sparse, bad, "prop", base=False, repaired=True)
        for fake in (dict(sparse, entry="typed"), dict(sparse, request={}),
                     dict(sparse, input=dict(sparse["input"], extra=True))):
            with self.assertRaises(ValueError):
                trials.check_control(fake, valid, "prop", base=False, repaired=True)

    def test_sparse_prop_comparison_requires_both_original_inputs(self):
        from .expected.combination import check
        items = [r for r in check.inventory() if r["id"] in (motion.A1, motion.ROT)]
        self.assertEqual(len(items), 2)
        blocked = dict(status=dict(mechanics="MODEL_INCOMPLETE"), results=[],
                       diagnostics=[dict(code=c, severity="blocking") for c in motion.BLOCKS])
        tool = Mock(earlier=True)
        tool.invoke.return_value = encode([{}, dict(Ok=blocked)])
        with patch.object(check.live, "builds", [tool]):
            with patch.object(check, "inventory", return_value=items):
                self.assertEqual(check.refusal_cases(check.Run()), {("a1", motion.BOUNDARY), ("a1", "load:ROT-BOUNDARY")})
                self.assertEqual(tool.invoke.call_count, 2)
                for bad in (dict(blocked, results=[{}]), dict(blocked, diagnostics=blocked["diagnostics"][::-1]),
                            dict(blocked, status=dict(mechanics="MECHANICS_SOLVED"))):
                    tool.invoke.return_value = encode([{}, dict(Ok=bad)])
                    with self.assertRaises(ValueError):
                        check.refusal_cases(check.Run())
            tool.invoke.return_value = encode([{}, dict(Ok=blocked)])
            for bad in (items[:1], items + items[:1], [dict(items[0], id="other"), items[1]]):
                with patch.object(check, "inventory", return_value=bad), self.assertRaises(ValueError):
                    check.refusal_cases(check.Run())
        with patch.object(check.live, "builds", []), self.assertRaises(ValueError):
            check.refusal_cases(check.Run())

    def test_sparse_prop_contract_follows_source_even_without_git(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from .expected.combination import check
        from .expected.runtime import Build
        root = Path.cwd()
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for revision, wanted in ((motion.BASE, False), (motion.COMPLETED, True), (motion.REVIEWED, True)):
                folder_src = folder / "product/crates/solver-kernel/src"
                for name in check.PROP_SOURCES:
                    path = folder_src / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(motion.git(root, "show", revision + ":" + str(path.relative_to(folder))))
                self.assertIs(check.translated_prop_repaired(Build(folder, folder, False)), wanted)
                build = Build(folder, folder, False, revision=(root, revision))
                self.assertIs(check.translated_prop_repaired(build), wanted)
                damaged = folder_src / "structural/contact.rs"
                damaged.write_bytes(damaged.read_bytes() + b"\n")
                for trial in (Build(folder, folder, False), build):
                    with self.assertRaises(ValueError):
                        check.translated_prop_repaired(trial)
            damaged.unlink()
            with self.assertRaises(ValueError):
                check.translated_prop_repaired(Build(folder, folder, False))

    def test_contact_caller_wire_keeps_number_spelling_and_zero_signs(self):
        original = b'{"value":-0.0,"reaction":0.0}'
        expected = motion.wire.load(original, "control")
        for raw in (original.replace(b"-0.0", b"0.0"), b'{"reaction":0.0,"value":-0.0}',
                    original.replace(b"-0.0", b"-0e0"), original.replace(b":0.0", b":0.00")):
            self.assertEqual(json.loads(raw), expected)
            with self.assertRaises(ValueError):
                motion.wire.exact(expected, motion.wire.load(raw, "control"), "control")

    def test_only_the_two_named_boundary_states_can_change_across_the_repair(self):
        held, released = ({"support:LIFT": s} for s in ("active", "inactive"))
        for roles in ((False, False), (True, True), (False, True)):
            pair = motion.Evidence(roles, {})
            for key in motion.RAW:
                self.assertEqual(pair.state(key, motion.BOUNDARY, held, released),
                                 roles == (False, True) and key in (motion.SINGLE, motion.BOTH))
                self.assertFalse(pair.state(key, "load:LIFTED", held, released))
                self.assertFalse(pair.state(key, motion.BOUNDARY, released, held))
                self.assertFalse(pair.state(key, motion.BOUNDARY, held, dict(released, other="active")))

    def test_injected_failure_is_distinct_from_the_intact_model(self):
        call = self.calls["a53df42c324a", "DenseScrutiny"]
        solved = solved_model(call["input"]["model"])
        self.assertIn("intact", trials.check_control(call, solved, "intact", base=False))
        with self.assertRaisesRegex(ValueError, "intact"):
            trials.check_control(call, response("NONLINEAR_SUPPORT_LAW_UNMET"), "intact", base=False)

    def test_116_faults_cannot_be_redistributed_between_inputs_or_modes(self):
        directory = REFERENCE / "validation/references/w16_nonlinear_motion/requests"
        groups = {key: dict(original_faults=faults.copy()) for key, faults in self.damaged.items()}
        trials.check_fault_inputs(directory, groups)
        dense, sparse, b1, b3 = sorted(groups.values(), key=lambda v: len(v["original_faults"]))
        self.assertEqual([len(item["original_faults"]) for item in (dense, sparse, b1, b3)], [1, 1, 49, 65])
        for left, right in [(b1, b3), (dense, sparse)]:
            left["original_faults"].append(right["original_faults"].pop())
            with self.assertRaisesRegex(ValueError, "support-law fault"):
                trials.check_fault_inputs(directory, groups)
            right["original_faults"].append(left["original_faults"].pop())

    def test_only_ordinary_support_primitive_can_be_restored(self):
        for key in ("302993e85751", "a947ce3d0219"):
            call = self.calls[key, "DenseScrutiny"]
            with self.assertRaisesRegex(ValueError, "load state"):
                trials.check_control(call, solved_model(call["input"]["model"]), "load state", base=False)
        call = self.calls["12e7c02727ad", "DenseScrutiny"]
        trials.check_control(call, solved_model(call["input"]["model"]), "ordinary", base=False)

    def test_only_the_parallel_pair_can_reach_the_rank_refusal(self):
        parallel = self.calls["7660e402c2ad", "DenseScrutiny"]
        near = self.calls["9c1762a207ff", "DenseScrutiny"]
        trials.check_control(parallel, response(trials.STOPS), "parallel", base=False)
        trials.check_control(parallel, response(trials.REDUNDANT), "parallel", base=False)
        with self.assertRaisesRegex(ValueError, "near"):
            trials.check_control(near, response(trials.REDUNDANT), "near", base=False)

    def test_duplicate_outside_the_four_kinds_must_name_the_repeated_load(self):
        call = self.calls["483818d3ee5c", "DenseScrutiny"]
        self.assertFalse(trials.kinds(call["input"]["model"]))
        code = "DUPLICATE_ID"
        trials.check_control(call, dict(response(code), refusals=[(code, "id", ["W:F-1"])]),
                             "duplicate", base=False)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            trials.check_control(call, response(code), "duplicate", base=False)
