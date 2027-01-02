"""Adverse controls for the restored input comparisons."""
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch
from product.reference.raw.sources import MODES

from product.checks import changeset
from product.reference.archive import encode, identity, inventory
from . import moving_contact, replay, contact_bytes, contact_change, four_entries, four_kinds, gap_arm, overhang, route_history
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
    def test_moving_contact_requires_the_complete_repair_on_either_side(self):
        repo = Path.cwd()
        base, first, completed = moving_contact.BASE, moving_contact.REPAIR, moving_contact.COMPLETED
        sides = moving_contact.sides
        self.assertEqual(sides(repo, base, completed), (False, True))
        self.assertEqual(sides(repo, base, moving_contact.REVIEWED), (False, True))
        self.assertEqual(sides(repo, base, base), (False, False))
        self.assertEqual(sides(repo, completed, completed), (True, True))
        with self.assertRaisesRegex(ValueError, "reversed"):
            sides(repo, completed, base)
        for left, right in [(base, first), (first, completed), (first, first)]:
            with self.assertRaisesRegex(ValueError, "partial"):
                sides(repo, left, right)

    def test_moving_contact_rejects_unexamined_code_after_the_completed_repair(self):
        with TemporaryDirectory() as folder:
            root = Path(folder) / "trial"
            changeset.git(Path.cwd(), "clone", "--local", "--shared", "--no-checkout", "--quiet", ".", str(root))
            completed = moving_contact.COMPLETED

            def git(*args):
                return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                     "-c", "commit.gpgsign=false", *args).decode().strip()

            git("read-tree", completed)
            source = "product/crates/solver-kernel/src/structural/contact.rs"
            path = root / source
            path.parent.mkdir(parents=True)
            content = git("show", completed + ":" + source)
            path.write_text(content.replace("for _ in 0..4 {", "for _ in 0..2 {", 1) + "\n")
            self.assertNotEqual(path.read_text().strip(), content)
            git("add", "--", source)
            changed = git("commit-tree", git("write-tree"), "-p", completed, "-m", "shorten quotient search")
            self.assertEqual(git("diff", "--name-only", completed, changed), source)
            with self.assertRaisesRegex(ValueError, "unexamined solver"):
                moving_contact.sides(root, moving_contact.BASE, changed)

    def test_contact_push_keeps_the_reviewed_change_and_both_source_trees(self):
        m = moving_contact
        old = m.MAIN
        with TemporaryDirectory() as folder:
            root = Path(folder) / "test"
            changeset.git(Path.cwd(), "clone", "--shared", "--no-checkout", "--quiet", ".", str(root))

            def git(*args):
                return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                                     "-c", "commit.gpgsign=false", *args).decode().strip()

            def commit(tree, *parents):
                flags = [word for rev in parents for word in ("-p", rev)]
                return git("commit-tree", tree, *flags, "-m", "test contact integration")

            def alter(rev, path, mode="100644", content=None):
                git("read-tree", rev)
                blob = git("rev-parse", rev + ":" + path) if content is None else content
                git("update-index", "--add", "--cacheinfo", mode, blob, path)
                return git("write-tree")

            git("read-tree", m.REVIEWED)
            for path in m.PROOF:
                blob = git("hash-object", "-w", str(Path.cwd() / path))
                git("update-index", "--cacheinfo", "100644", blob, path)
            proof_tree = git("write-tree")
            second = commit(proof_tree, m.REVIEWED)
            tree = git("merge-tree", "--write-tree", old, second)
            joined = commit(tree, old, second)
            self.assertEqual(m.sides(root, m.FORK, second), (False, True))
            self.assertEqual(m.sides(root, old, joined), (False, True))
            self.assertEqual(m.raw_change(root, old, joined), m.raw_change(root, m.FORK, second))
            source = "product/crates/solver-kernel/src/structural.rs"
            ref = "product/reference/capture/typed.rs"
            replacement = root / "unexamined.rs"
            replacement.write_bytes((Path.cwd() / "product/crates/solver-kernel/src/lib.rs").read_bytes()
                                    + b"\npub const UNEXAMINED: bool = true;\n")
            changed = git("hash-object", "-w", str(replacement))
            previous = git("rev-parse", m.REVIEWED + "^")
            replaced = commit(git("rev-parse", m.REVIEWED + "^{tree}"), previous)
            reverted = commit(git("rev-parse", m.COMPLETED + "^{tree}"), second)
            for other in (replaced, reverted):
                with self.subTest(other=other), self.assertRaisesRegex(ValueError, "unexamined solver"):
                    m.sides(root, m.FORK, other)
            for path in (source, "product/crates/solver-kernel/src/structural/sparse.rs",
                         "product/crates/solver-kernel/tests/s11_site_table.rs",
                         "product/crates/case-solving/tests/s11f_site_test.rs"):
                stale = git("rev-parse", m.COMPLETED + ":" + path)
                proposal = commit(alter(second, path, content=stale), second)
                with self.subTest(stale=path), self.assertRaisesRegex(ValueError, "unexamined solver"):
                    m.sides(root, m.FORK, proposal)
                with self.subTest(merged=path), self.assertRaisesRegex(ValueError, "unexamined integrated crates"):
                    m.sides(root, old, commit(alter(joined, path, content=stale), old, second))

            def joined_proof(other):
                return commit(git("merge-tree", "--write-tree", old, other), old, other)

            original = git("rev-parse", m.REVIEWED + ":" + m.PROOF[1])
            one_file = commit(alter(second, m.PROOF[1], content=original), m.REVIEWED)
            gitlink = commit(alter(second, "extra-link", "160000", m.REVIEWED), m.REVIEWED)
            hidden = commit(alter(second, "product/crates/extra-link", "160000", m.REVIEWED), second)
            with patch.dict("os.environ", GIT_CONFIG_COUNT="1", GIT_CONFIG_KEY_0="diff.ignoreSubmodules",
                            GIT_CONFIG_VALUE_0="all"):
                with self.subTest(extra="gitlink"), self.assertRaisesRegex(ValueError, "unexamined proposal change"):
                    m.sides(root, old, joined_proof(gitlink))
                with self.subTest(extra="crate gitlink"), self.assertRaisesRegex(ValueError, "unexamined solver"):
                    m.sides(root, m.FORK, hidden)
            for bad in (
                joined_proof(one_file),
                joined_proof(previous),
                joined_proof(m.REVIEWED),
                joined_proof(commit(proof_tree, replaced)),
                joined_proof(commit(proof_tree, previous)),
                joined_proof(commit(proof_tree, m.REVIEWED, previous)),
                joined_proof(commit(alter(second, "product/runner/verification/value.rs", content=changed), m.REVIEWED)),
                joined_proof(commit(alter(second, m.PROOF[0], "100755"), m.REVIEWED)),
                joined_proof(commit(alter(second, m.PROOF[1], content=changed), m.REVIEWED)),
                commit(tree, second, old),
                commit(tree, old, m.COMPLETED),
                commit(tree, old, second, m.BASE),
                commit(tree, old, commit(tree, second, old)),
                commit(alter(joined, source, "100755"), old, second),
                commit(alter(joined, source, content=changed), old, second),
                commit(alter(joined, ref, content=changed), old, second),
                commit(alter(joined, "product/runner/verification/value.rs", content=changed), old, second),
            ):
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    m.sides(root, old, bad)
            # Why: Equal deltas do not identify the files untouched by the patch.
            untouched = "product/crates/solver-kernel/src/lib.rs"
            for path in (untouched, ref):
                earlier = commit(alter(old, path, content=changed), old)
                later = commit(alter(joined, path, content=changed), earlier, second)
                self.assertEqual(m.raw_change(root, earlier, later), m.raw_change(root, old, joined))
                with self.assertRaises(ValueError):
                    m.integrated(root, earlier, later)
            with self.assertRaises(ValueError):
                m.integrated(root, m.FORK, joined)

    def test_contact_release_inputs_are_physical_files_at_the_committed_modes(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git = repository(root)
            path = root / "product" / "member.rs"
            path.parent.mkdir()
            path.write_bytes(b"original")
            git("add", "product")
            tree = git("write-tree")
            moving_contact.materialized(root, tree, root)
            path.write_bytes(b"modified")
            with self.assertRaisesRegex(ValueError, "changed product input"):
                moving_contact.materialized(root, tree, root)
            path.write_bytes(b"original")
            path.chmod(0o755)
            with self.assertRaisesRegex(ValueError, "changed product mode"):
                moving_contact.materialized(root, tree, root)
            path.unlink()
            with self.assertRaisesRegex(ValueError, "missing product inputs"):
                moving_contact.materialized(root, tree, root)

    def test_contact_push_checks_the_checkout_and_both_build_inputs(self):
        with TemporaryDirectory() as folder:
            root = Path(folder) / "checkout"
            root.mkdir()
            git = repository(root)
            member = Path("product/member.rs")
            builds, revisions = [], []
            for label in ("before", "after"):
                export = Path(folder) / label
                for directory in (root, export):
                    path = directory / member
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(label.encode())
                git("add", "product")
                revisions.append(git("commit-tree", git("write-tree"), "-m", label))
                builds.append(Mock(root=export))
            old, new = revisions
            git("update-ref", "HEAD", new)
            check = moving_contact.check_sources
            check(root, old, new, builds)
            with self.assertRaisesRegex(ValueError, "wrong comparison checkout"):
                check(root, old, old, builds)
            with self.assertRaisesRegex(ValueError, "changed product input"):
                check(root, old, new, builds[::-1])
            with self.assertRaises(ValueError):
                check(root, old, new, builds[:1])
            for build in builds:
                path = build.root / member
                data = path.read_bytes()
                path.write_bytes(b"unexamined")
                with self.assertRaisesRegex(ValueError, "changed product input"):
                    check(root, old, new, builds)
                path.write_bytes(data)
                extra = path.with_name("extra.rs")
                extra.write_bytes(data)
                with self.assertRaisesRegex(ValueError, "unexpected product input"):
                    check(root, old, new, builds)
                extra.unlink()
                extra.symlink_to(path)
                with self.assertRaisesRegex(ValueError, "redirected product input"):
                    check(root, old, new, builds)
                extra.unlink()
            check(root, old, new, builds)
            (root / member).write_bytes(b"unstaged")
            with self.assertRaisesRegex(ValueError, "dirty moving-contact checkout"):
                check(root, old, new, builds)

    def test_input_and_mode_are_fixed_including_attempts_outside_the_sparse_solves(self):
        rows = list(replay.population(Path(".")))
        calls = four_entries.entries(Path("."), rows)
        self.assertEqual(len(calls), 3786)
        self.assertEqual(sum(len(entries) for entries in calls.values()), 8096)
        for row in rows:
            key = row["id"]
            if row.get("reason") == "typed only":
                self.assertNotIn(key, calls)
            elif "pressure_contract" not in row["request"]["model"]:
                self.assertTrue({("value", mode) for mode in MODES} <= calls[key])
            elif row.get("reason") == "dense only":
                self.assertIn(("value", "DenseScrutiny"), calls[key])
            elif row.get("group"):
                self.assertIn(("value", "SparseInteractive"), calls[key])
        with patch.object(four_entries, "attempts", return_value=[]), self.assertRaisesRegex(ValueError, "entries and modes"):
            four_entries.entries(Path("."), rows)

    def test_a_pressureless_member_reaches_each_product_entry_in_both_modes(self):
        plain = dict(model=dict(load_cases=[dict(id="case")]))
        for fault in (None, "typed", "value", "admission", "runner", "fallback"):
            calls = []
            build = Mock()

            def run(entry, data, mode):
                declared = "pressure_contract" in json.loads(data)["model"]
                calls.append((entry, mode, declared))
                result = envelope()
                result["results"][0]["value"] = 0.0
                if fault == "fallback":
                    result["producer"]["semantic_contract_id"] = "preview-physics-2"
                if not declared and fault == entry:
                    result["results"][0]["value"] = -1.0
                findings = [{"severity": "blocking"}] if fault == "admission" else []
                return encode([dict(Ok=[findings, []]), dict(Ok=result)] if entry == "value" else result)

            def runner(verb, body, flag, mode):
                self.assertEqual((verb, flag), ("solve", "--solver-mode"))
                return 0, dict(mechanics_envelope=json.loads(run("runner", encode(body["solve"]["preview_model"]), mode)))

            build.call.side_effect = run
            build.command.side_effect = runner
            with self.subTest(fault=fault):
                if fault:
                    with self.assertRaises(ValueError):
                        four_entries.paired(build, plain)
                else:
                    four_entries.paired(build, plain)
                    self.assertEqual(calls, [(entry, mode, declared) for mode in MODES.values()
                                             for declared in (False, True) for entry in ("value", "typed", "runner")])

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

        for item in items:
            key = item["id"]
            declared = check.OP in item["packages"]
            kinds = ["motion", "difference"] if declared else ["motion"]
            entry = dict(project="project:w16nl-a1", cases=cases, packages=item["packages"], kinds=kinds)
            calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}

            def run(sparse, dense):
                builds = (Build(sparse, dense), Build(sparse, dense))
                return four_entries.examine((item, item["request"]), calls, builds, {key: entry})[-1]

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
        def run(sparse, dense):
            builds = (StateBuild(support, sparse, dense),) * 2
            return four_entries.examine((item, item["request"]), calls, builds, {key: entry})[-1]

        trial = run(states, states)
        self.assertNotIn("errors", trial)
        for case, code in (("load:IN-PLANE", 3), ("load:IN-PLANE", 1), ("load:PRESSED", 0)):
            bad = {**states, case: code}
            reference = dict(request=key, case=case, entry="support", reference="kd5_nonlinear/u1_oracle.json",
                             combination=False, current_passed=True,
                             states={support: check.STATES[states[case]]}, alternatives=[])
            for mode, result in zip(MODES.values(), (run(bad, states), run(states, bad)), strict=True):
                with self.assertRaisesRegex(ValueError, mode + ".*" + case):
                    four_kinds.weak_boundaries({key: result}, dict(cases=[reference]), dict(cases=[reference]))

        row = dict(request=key, case="load:PRESSED", entry="support", reference="kd5_nonlinear/u1_oracle.json",
                   combination=False, current_passed=True, states={support: "active"}, alternatives=[])
        report = dict(cases=[row])
        self.assertEqual(four_kinds.weak_boundaries({key: trial}, report, report),
                         {"sparse_interactive": [], "dense_scrutiny": []})
        for mode, reading in trial["modes"].items():
            for edit in ({}, {row["case"]: {support: "inactive"}}):
                with patch.dict(reading, support_states=edit), self.assertRaisesRegex(ValueError, mode):
                    four_kinds.weak_boundaries({key: trial}, report, report)

    def test_a_dense_gap_cannot_borrow_the_sparse_state_or_change_between_builds(self):
        from product.reference.archive import inventory

        item = next(row for row in inventory() if row["id"].startswith("5c9210fc863b"))
        key, case = item["id"], "load:EQUAL"
        entry = dict(project="project:w16nl-b2_positive", cases=[case], packages=[check.NL], kinds=["motion"])
        calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        support = "support:GAP"

        def run(dense, prior=None):
            builds = (StateBuild(support, {case: 0}, {case: dense if prior is None else prior}),
                      StateBuild(support, {case: 0}, {case: dense}))
            return four_entries.examine((item, item["request"]), calls, builds, {key: entry})[-1]

        bad = run(3)
        self.assertRegex(" ".join(bad.get("errors", [])), "dense_scrutiny.*load:EQUAL.*sliding")
        with self.assertRaisesRegex(ValueError, "dense_scrutiny.*solve bytes"):
            run(0, prior=1)
        good = run(1)
        self.assertNotIn("errors", good)
        for mode, state in (("sparse_interactive", "inactive"), ("dense_scrutiny", "active")):
            reading = good["modes"][mode]["weak_contacts"][case]
            self.assertEqual(reading["base"], {"support:GAP": state})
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
        for left, right, entry in [(bad, good, "product"), (good, bad, "base")]:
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

        builds = (SameAtBothBuilds(),) * 2
        calls = {item["id"]: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        *_, trial = four_entries.examine((item, request), calls, builds, {item["id"]: entry})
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

    def test_weak_contacts_must_match_each_build_and_the_sparse_reference(self):
        from .preservation import assess

        def sample(state):
            report = PackageControls(set())
            facts = dict(reference=check.NL, request="request", case="load:EQUAL")
            choices = [dict(states=dict(gap=v), values=[]) for v in ("active", "inactive")]
            report.compare("combinations", dict(facts, readings=choices, values=[]),
                           dict(facts, solved=True, states=dict(gap=state), values=[]))
            return dict(report.result(), observed_requests=3147)

        left, right = sample("active"), sample("inactive")
        states = left["cases"][0]["states"]
        modes = {m: dict(weak_contacts={"load:EQUAL": dict(base=states, product=states)}) for m in MODES.values()}
        trials = dict(request=dict(modes=modes))
        four_kinds.weak_boundaries(trials, left, left)
        for mode in modes.values():
            with patch.dict(mode, weak_contacts={}), self.assertRaises(ValueError):
                four_kinds.weak_boundaries(trials, left, left)
            for edit in (dict(base=dict(gap="inactive")), dict(product=dict(gap="inactive")),
                         dict(base=dict(gap="sliding"), product=dict(gap="sliding"))):
                with patch.dict(mode["weak_contacts"]["load:EQUAL"], edit), self.assertRaises(ValueError):
                    four_kinds.weak_boundaries(trials, left, left)
        for a, b in ((left, right), (right, left)):
            with self.assertRaises(ValueError):
                four_kinds.weak_boundaries(trials, a, b)
            with self.assertRaises(ValueError):
                assess(a, b, a["input_census"], transfer=False)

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


class Overhang(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tie = next(r["request"] for r in inventory() if r["id"].startswith("326cf013db9c"))

    def test_cut_at_the_rest_distinguishes_a_load_there_from_one_at_the_tip(self):
        from copy import deepcopy
        from math import pi

        for load, seated in ((0.00016, False), (-0.00016, True), (0, True)):
            body = deepcopy(self.tie)
            loads = body["model"]["load_cases"][0]["primitive_loads"]
            loads[0]["magnitude"]["value"] = 1600
            loads.append(dict(direction="global_x", magnitude=dict(value=load, unit="N"),
                              target=dict(type="node", node="node:1")))
            rows, states = overhang.statics(body)
            self.assertEqual(states, {"support:rest": seated, "support:gap": 0})
            self.assertEqual(rows["support:rest", overhang.FINAL, overhang.FINAL, "ux", ""], ("N", max(-load, 0)))
            ux = rows["node:1", "global_nodal_displacement_x", "nodal_displacement_x", "node", ""][1]
            self.assertAlmostEqual(ux, max(load, 0) * 10 / (200e9 * pi * 0.01 * 0.11), delta=1e-25)
            root = "support:root", overhang.SUP, "Mz", "node", ""
            self.assertAlmostEqual(rows[root][1], -16080)
            loads[-1]["target"]["node"] = "node:2"
            tip, _ = overhang.statics(body)
            self.assertAlmostEqual(tip[root][1], -16080 + 0.01 * load, delta=1e-10)

    def test_a_rotated_stub_bends_about_local_y_and_carries_shear_along_local_z(self):
        from math import hypot, pi

        body = next(r["request"] for r in inventory() if r["id"].startswith("12e94d189567"))
        rows, states = overhang.statics(body)
        self.assertEqual(states, {"support:s": 1})
        # Why: The tip pull acts below the local tangent and gives a negative couple about local y.
        dx, dy = 10.049029033784546 - 10, 0.009805806756909202
        couple = 0.0001 * dx - 0.001 * dy
        self.assertLess(couple, 0)
        for field, expected in (("shear_force_y", 0), ("shear_force_z", -couple / hypot(dx, dy)),
                                ("bending_moment_y", couple / 2), ("bending_moment_z", 0)):
            self.assertAlmostEqual(rows["pipe:stub", "element_local_" + field, field, "midspan", ""][1],
                                   expected, delta=1e-18)
        moment_of_inertia = pi * (0.5**4 - 0.4**4) / 64
        stress = rows["pipe:stub", "element_local_bending_normal_stress_y", "bending_normal_stress_y",
                      "midspan", "nominal_section"]
        self.assertAlmostEqual(stress[1], couple / 2 * 0.25 / moment_of_inertia, delta=1e-16)

    def reading(self, request=None):
        # Why: The test must not depend on a stored product reply.
        targets, states = overhang.statics(request or self.tie)
        rows = []
        case = dict(ref_type="load_case", ref_id="case:c")
        for (entity, kind, component, location, section), (unit, amount) in targets.items():
            if unit == "Pa" and kind != overhang.PEAK:
                unit, amount = "MPa", amount / 1e6
            elif unit == "m":
                unit, amount = "mm", amount * 1000
            metadata = dict(component=component, location=location,
                            basis="cut; section_basis=" + section if section else "cut")
            rows.append(dict(id=str(len(rows)), entity_ref=entity, kind=kind, unit=unit,
                             value=amount, basis_ref=case, metadata=metadata))
        for entity, state in states.items():
            rows.append(dict(id=entity, entity_ref=entity, kind=overhang.STATE, unit="state_code",
                             value=state, basis_ref=case))
        return dict(results=rows)

    def test_the_tie_needs_each_row_and_exact_contact_even_below_the_force_allowance(self):
        env = self.reading()
        report, contact = overhang.compare(self.tie, env)
        self.assertTrue(report.passed and not contact)
        self.assertEqual(len(report.measurements), 205)
        rows = env["results"]
        for kind in (overhang.FINAL, overhang.SUP, "support_reaction_force_magnitude_v2", overhang.STROKE):
            row = next(r for r in rows if r["kind"] == kind and r["entity_ref"] == "support:rest")
            with self.subTest(kind=kind), patch.dict(row, value=1e-12):
                report, contact = overhang.compare(self.tie, env)
                self.assertTrue(report.passed)
                self.assertEqual(contact, [dict(result=row["id"], expected=0, observed=1e-15 if kind == overhang.STROKE else 1e-12)])
        with patch.dict(rows[-1], value=1 - rows[-1]["value"]):
            self.assertFalse(overhang.compare(self.tie, env)[0].passed)
        for damaged in (rows[1:], rows + rows[:1]):
            with self.assertRaisesRegex(ValueError, "missing|duplicate"):
                overhang.compare(self.tie, dict(results=damaged))

    def test_correct_contact_cannot_hide_bad_flexure_stress_or_recovery(self):
        env = self.reading()
        for kind, entity in (("global_nodal_rotation_z", "node:2"), ("global_nodal_displacement_y", "node:1"),
                             ("element_local_bending_moment_z", "pipe:stiff"),
                             ("element_global_end_force_v1", "pipe:stiff"),
                             ("element_local_normal_stress_extreme", "pipe:flex"),
                             ("element_local_transverse_shear_stress_maximum", "pipe:stiff"),
                             (overhang.PEAK, "pipe:stiff")):
            row = next(r for r in env["results"] if r["kind"] == kind and r["entity_ref"] == entity)
            with self.subTest(kind=kind), patch.dict(row, value=row["value"] + 1):
                report, contact = overhang.compare(self.tie, env)
                self.assertFalse(contact)
                self.assertEqual([m.result for m in report.failures], [row["id"]])
            with patch.dict(row, unit="unknown"), self.assertRaisesRegex(ValueError, "unit"):
                overhang.compare(self.tie, env)


    def test_free_extension_decides_whether_the_initially_open_gap_engages(self):
        from math import pi

        wire = [(r, r["request"]) for r in inventory() if r.get("reason") != "typed only"]
        original = contact_change.population(wire)[1]
        selected = gap_arm.population(wire)
        self.assertEqual(len(selected), 16)
        self.assertTrue(original.isdisjoint(selected))
        combinations = set()
        measurements = differences = 0
        for row, request in wire:
            if row["id"] not in selected:
                continue
            model = request["model"]
            gap = model["supports"][1]["nonlinear"]["gap"]["value"]
            force = model["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"]
            wall = model["pipe_segments"][1]["section"]["wall_thickness"]["value"]
            combinations.add((gap, wall, force, "pressure_contract" in model))
            free = force * 10 / (200e9 * pi * 0.11 * 0.01)
            targets, states = overhang.statics(request)
            self.assertEqual(states, {"support:s": int(gap == 0)})
            self.assertEqual(targets["support:s", overhang.FINAL, overhang.FINAL, "ux", ""], ("N", -force if not gap else 0))
            self.assertAlmostEqual(targets["support:s", overhang.STROKE, overhang.STROKE, "ux", ""][1],
                                   free if gap else 0, delta=free * 1e-14)
            env = self.reading(request)
            report, contact = overhang.compare(request, env)
            self.assertTrue(report.passed and not contact)
            measurements += len(report.measurements)
            count = dict(kind="nonlinear_support_active_set_iteration_count", value=1 if gap else 2)
            rows = env["results"]
            rows.append(count)
            if gap == 0:
                for axis, unit, amount in (("translation", "mm", 1000 * free), ("rotation", "rad", 0),
                                           ("force_reaction", "N", force), ("moment_reaction", "N*m", 0)):
                    rows.append(dict(id=axis, kind="nonlinear_support_observed_max_" + axis + "_delta",
                                     unit=unit, value=amount))
            movement = overhang.deltas(request, env)
            self.assertTrue(movement.passed)
            differences += len(movement.measurements)
            with patch.dict(count, value=3 - count["value"]), self.assertRaisesRegex(ValueError, "iteration count"):
                overhang.deltas(request, env)
            if gap == 0:
                for delta in rows[-4:]:
                    with patch.dict(delta, value=delta["value"] + 1):
                        self.assertFalse(overhang.deltas(request, env).passed)
                with self.assertRaisesRegex(ValueError, "missing"):
                    overhang.deltas(request, dict(results=rows[:-1]))
        self.assertEqual((len(combinations), measurements, differences), (16, 3696, 32))

    def test_each_open_gap_force_must_be_zero_even_when_the_ordinary_comparison_passes(self):
        request = next(r["request"] for r in inventory() if r["id"].startswith("65b737f4"))
        env = self.reading(request)
        for kind in (overhang.FINAL, overhang.SUP, "support_reaction_force_magnitude_v2"):
            row = next(r for r in env["results"] if r["kind"] == kind and r["entity_ref"] == "support:s")
            with self.subTest(kind=kind), patch.dict(row, value=7e-12):
                report, contact = overhang.compare(request, env)
                self.assertTrue(report.passed)
                self.assertEqual(contact, [dict(result=row["id"], expected=0, observed=7e-12)])

    def short_report(self, key):
        from math import ulp

        request = next(r["request"] for r in inventory() if r["id"].startswith(key))
        mode = "sparse_interactive"
        rows = self.reading(request)["results"]
        case = rows[0]["basis_ref"]
        peaks = []
        for row in rows:
            if row["kind"] == overhang.PEAK:
                row["id"] += ":nominal_section"
                value = row["value"]
                peaks.append(dict(result_id=row["id"], pipe_id=row["entity_ref"], section_basis="nominal_section",
                                  station_fraction=0, local_fraction=0, value_lower_pa=value, value_upper_pa=value,
                                  global_upper_bound_pa=value, certified_gap_pa=ulp(0.0)))
            if row["kind"].startswith("global_nodal_displacement_"):
                row["id"] = "result:disp:" + row["entity_ref"].replace(":", "-") + ":u" + row["kind"][-1]
        summary = dict(max_open_formula_stress_reduced_section=None)
        for name, kind in (("max_open_formula_stress_nominal_section", overhang.PEAK),
                           ("max_displacement", "displacement_magnitude")):
            best = max((r for r in rows if r["kind"] == kind), key=lambda r: r["value"])
            summary[name] = dict(unit=best["unit"], value=best["value"], location_ref=best["entity_ref"], result_ref=best["id"])

        def add(name, kind, value, basis=""):
            rows.append(dict(id="result:" + name, kind=kind, basis_ref=case, entity_ref="nonlinear_supports",
                             value=value, metadata=dict(basis=basis)))

        add("solver-mode:linear-solve-basis", "linear_solver_mode_basis", 1, "solver_mode=" + mode + "; dense_fallback=false;")
        add("nonlinear-support:iteration-count", "nonlinear_support_active_set_iteration_count", 1)
        for name in ("force", "moment", "work"):
            prefix = "" if name == "work" else "observed_"
            add("nonlinear-support:free-dof-" + name + "-residual", "nonlinear_support_" + prefix + "free_dof_" + name + "_residual",
                0, "observed_governing_global_dof=Some(13)" if name == "work" else "")
        ratio = "residual ratio 1.63e-15 of 9.95e-14 allowed, at node:2:UX. "
        finding = dict(id="diagnostic:numerical-integrity:case:c", severity="warning",
                       code="NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED",
                       message="inspection only. " + ratio + "Refinement steps: 2. " + ratio)
        after = dict(envelope(), results=rows, diagnostics=[finding], summary=summary,
                     numerical_quality=dict(status="unresolved"),
                     contract_evidence=dict(exact_cases=[dict(load_case_id="case:c", pipe_stress_extrema=peaks)]))
        return request, mode, after

    def test_a_short_arm_correction_has_to_improve_the_solve_and_keep_the_other_bytes(self):
        from copy import deepcopy

        request, mode, after = self.short_report("a4e222e8")
        rows, summary = after["results"], after["summary"]
        peaks = after["contract_evidence"]["exact_cases"][0]["pipe_stress_extrema"]
        finding, = after["diagnostics"]
        ratio = finding["message"].removeprefix("inspection only. ").partition("Refinement")[0]
        before = deepcopy(after)
        before["diagnostics"][0]["message"] = finding["message"].replace("steps: 2", "steps: 0")
        reaction = next(r for r in before["results"] if r["kind"] == overhang.FINAL)

        def compare(admission=None):
            left = encode([dict(Ok=[[], []]), dict(Ok=before)])
            right = encode([dict(Ok=admission or [[], []]), dict(Ok=after)])
            return contact_change.correction(request, "value", mode, left, right)

        with self.assertRaisesRegex(ValueError, "no independently measured improvement"):
            compare()
        reaction["value"] = 1e-12
        self.assertEqual(len(compare()["prior_contact"]), 1)
        shear = next(r for r in before["results"] if r["kind"] == overhang.SUP and r["metadata"]["component"] == "Fy")
        with patch.dict(shear, value=0.):
            result = compare()
            self.assertEqual((len(result["prior_contact"]), len(result["prior_shear"])), (1, 1))
        with patch.dict(next(r for r in rows if r["id"] == shear["id"]), value=0.), self.assertRaisesRegex(ValueError, "shear"):
            compare()
        with patch.dict(rows[-3], value=1e9), patch.dict(rows[-2], value=1e9), patch.dict(rows[-1], value=0.01):
            with self.assertRaisesRegex(ValueError, "gap force"):
                compare()
        with self.assertRaisesRegex(ValueError, "admission"):
            compare([[dict(severity="warning")], []])

        class Build:
            def __init__(self, body):
                self.body = body

            def call(self, entry, data, selected):
                body = deepcopy(self.body)
                if selected == "dense_scrutiny":
                    basis = next(r for r in body["results"] if r["kind"] == "linear_solver_mode_basis")
                    basis["value"] = 2
                    basis["metadata"]["basis"] = basis["metadata"]["basis"].replace(mode, selected)
                return encode(body if entry == "typed" else [dict(Ok=[[], []]), dict(Ok=body)])

        key = identity(request)
        pair = dict(id=key, request=request), request
        calls = {key: {("value", "SparseInteractive"), ("value", "DenseScrutiny")}}
        found = {}
        builds = Build(before), Build(after)
        four_entries.examine(pair, calls, builds, {}, contact=({key}, set(), found))
        self.assertEqual(len(found), 4)
        for (_, _, entry), result in found.items():
            self.assertIn("correction", result)
        with self.assertRaisesRegex(ValueError, "unrelated reply"):
            four_entries.examine(pair, calls, builds, {}, contact=(set(), {key}, {}))
        with self.assertRaisesRegex(ValueError, "admission or solve bytes"):
            four_entries.examine(pair, calls, builds, {})
        present = Build(after), Build(after)

        def retained(versions):
            result = {}
            four_entries.examine(pair, calls, versions, {}, contact=(set(), {key}, result))
            return result

        observed = retained(present)
        self.assertEqual(len(observed), 4)
        self.assertTrue(all("retained" in item and "correction" not in item for item in observed.values()))

        class WrongTyped(Build):
            def call(self, entry, data, selected):
                raw = super().call(entry, data, selected)
                return raw + b" " if entry == "typed" else raw

        with self.assertRaisesRegex(ValueError, "typed unrelated reply"):
            retained((present[0], WrongTyped(after)))
        with patch.dict(next(r for r in rows if r["kind"] == overhang.FINAL), value=1e-12):
            with self.assertRaisesRegex(ValueError, "failed overhang statics"):
                retained(present)

        for item, edit, reason in ((finding, dict(severity="info"), "byte changed"),
                                   (finding, dict(message=ratio * 2), "qualification"),
                                   (rows[0]["metadata"], dict(extra="changed"), "byte changed"),
                                   (peaks[0], dict(local_fraction=1, station_fraction=1), "peak station"),
                                   (summary["max_displacement"], dict(value=0), "summary"),
                                   (rows[-1], dict(value=1), "impossible residual work"),
                                   (rows[-1]["metadata"], dict(basis="observed_governing_global_dof=Some(8)"),
                                    "fixed or unloaded equation")):
            with self.subTest(edit=edit), patch.dict(item, edit), self.assertRaisesRegex(ValueError, reason):
                compare()

    def test_small_tip_thrust_cannot_lose_transverse_loads_inside_the_force_floor(self):
        wire = [(r, r["request"]) for r in inventory() if r.get("reason") != "typed only"]
        ids = gap_arm.population(wire)
        for row, request in wire:
            if row["id"] not in ids:
                continue
            env = self.reading(request)
            counts = {}
            report, misses = overhang.compare(request, env, counts=counts)
            self.assertTrue(report.passed and not misses)
            self.assertEqual(counts, dict(contact_checks=15, shear_checks=15))
            if gap_arm.check(request["model"])[1] != 0.001:
                continue
            shear = [r for r in env["results"] if r["unit"] == "N" and r["value"] != 0
                     and r["metadata"]["component"] in ("Fy", "shear_force_y", "shear_force_z")]
            self.assertEqual(len(shear), 15)
            for r in shear:
                with self.subTest(key=row["id"], name=r["id"]), patch.dict(r, value=0.):
                    report, misses = overhang.compare(request, env)
                    self.assertTrue(report.passed)
                    self.assertEqual([(m["result"], m["check"]) for m in misses], [(r["id"], "shear")])
                with patch.dict(r, value=r["value"] * (1 + 0.99e-6)):
                    self.assertFalse(overhang.compare(request, env)[1])

    def test_short_residuals_use_the_reported_fraction_and_governing_row(self):
        request, mode, env = self.short_report("a4e222e8")
        force, moment, work = env["results"][-3:]
        force["value"], moment["value"], work["value"] = 6e-9, 1e-12, 2e-20
        work["metadata"]["basis"] = "observed_governing_global_dof=Some(6)"
        contact_bytes.inspect(request, mode, env)
        # Why: Work can fit the largest force times joint UX but exceed the bound for the UX equation itself.
        for row, value, reason in ((force, 2e-8, "force"), (moment, 1e-9, "moment"), (work, 6e-20, "work")):
            with patch.dict(row, value=value), self.assertRaisesRegex(ValueError, "impossible gap " + reason):
                contact_bytes.inspect(request, mode, env)
        finding, = env["diagnostics"]
        with patch.dict(finding, message=finding["message"].replace("1.63e-15", "1.00e-14")), patch.dict(force, value=2e-8):
            contact_bytes.inspect(request, mode, env)

    def test_closed_gap_cannot_report_work_on_its_held_joint_axis(self):
        request, mode, env = self.short_report("cb78ac13")
        contact_bytes.inspect(request, mode, env)
        env["results"][-1]["metadata"]["basis"] = "observed_governing_global_dof=Some(6)"
        with self.assertRaisesRegex(ValueError, "work on a fixed or unloaded equation"):
            contact_bytes.inspect(request, mode, env)

    def test_contact_comparison_checks_admission_even_when_both_contact_replies_match(self):
        request, mode, answer = self.short_report("a4e222e8")
        key = identity(request)
        typed = deepcopy(answer)

        class Build:
            def call(self, entry, data, selected):
                return encode(typed)

        def observe(left, right):
            def value(check):
                return encode([check, dict(Ok=answer)])

            return contact_change.trial(dict(id=key), request, mode, (Build(), Build()),
                                        value(left), value(right), set(), {key})

        good = dict(Ok=[[dict(severity="warning")], [dict(severity="info")]])
        found = observe(good, good)
        for entry in ("value", "typed"):
            self.assertEqual(found[key, mode, entry]["retained"], (len(overhang.statics(request)[0]), 1, 0))
        with self.assertRaisesRegex(ValueError, "unrelated reply"):
            observe(good, dict(Ok=[[], []]))
        for bad in (dict(Ok=[]), dict(Ok=[[]]), dict(Ok=[[], [], []]), dict(Ok=[[], []], Err="also refused"),
                    dict(Ok=[[], {}]), dict(Ok=[[dict(severity="unknown")], []]),
                    dict(Ok=[[dict(severity="blocking")], []]), dict(Ok=[[], [dict(severity="blocking")]])):
            with self.subTest(check=bad), self.assertRaisesRegex(ValueError, "admission"):
                observe(bad, bad)
        for body in (answer, typed):
            with patch.dict(body["results"][-3], value=1e9), self.assertRaisesRegex(ValueError, "gap force"):
                observe(good, good)

    def test_retained_replies_need_unblocked_admission_and_both_statics_checks(self):
        request, mode, env = self.short_report("1b6a9a41")
        key = identity(request)

        from copy import deepcopy
        typed = deepcopy(env)

        class Build:
            def call(self, entry, data, selected):
                return encode(typed)

        def trial(check):
            direct = encode([check, dict(Ok=env)])
            return contact_change.trial(dict(id=key), request, mode, (Build(), Build()), direct, direct, set(), {key})

        good = dict(Ok=[[dict(severity="warning")], []])
        found = trial(good)
        for entry in ("value", "typed"):
            self.assertEqual(found[key, mode, entry]["retained"], (len(overhang.statics(request)[0]), 2, 0))
        for bad in (dict(Err="blocked"), dict(Ok=[]), dict(Ok=[[], [dict(severity="blocking")]]),
                    dict(Ok=[[dict(severity="blocking")], []]), dict(Ok=[[], []], Err="also refused")):
            with self.assertRaisesRegex(ValueError, "admission"):
                trial(bad)
        for answer in (env, typed):
            with patch.dict(answer["results"][-3], value=1e9), self.assertRaisesRegex(ValueError, "gap force"):
                trial(good)


class ContactCorrection(unittest.TestCase):
    def test_requires_the_introducing_base_and_the_examined_product_tree(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            git = repository(root)

            def commit(name):
                git("add", ".")
                git("commit", "--allow-empty", "-qm", name)
                return git("rev-parse", "HEAD")

            base = commit("base")
            git("switch", "-qc", "candidate")
            (root / "solver").write_text("repair")
            repair = commit("repair")
            verification = root / "product/runner/verification"
            verification.mkdir(parents=True)
            (verification / "examined.py").write_text("proof")
            proof = commit("proof")
            git("switch", "-q", "original")
            git("merge", "-q", "--no-ff", "-m", "merge", proof)
            merge = git("rev-parse", "HEAD")
            (root / "solver").write_text("later")
            later = commit("later")
            with patch.object(contact_change, "BASE", base), patch.object(contact_change, "REPAIR", repair):
                self.assertFalse(contact_change.introduces(root, base, merge, None))
                for new in (merge, proof):
                    self.assertTrue(contact_change.crossing(root, base, new))
                for old, new in ((base, later), (base, base), (proof, merge), (repair, proof), (merge, later)):
                    self.assertFalse(contact_change.crossing(root, old, new))

    def test_follow_on_needs_original_successes_and_the_sparse_addition_on_both_sides(self):
        added = contact_change.ADDED
        dense = added[0], "dense_scrutiny"
        value = {dense, ("value", "sparse_interactive")}
        typed = {dense, ("typed", "dense_scrutiny")}
        with patch.object(contact_change, "ORIGINAL", identity(sorted(value))), \
                patch.object(contact_change, "TYPED", identity(sorted(typed))):
            for entry, original in (("typed", typed), ("value", value)):
                complete = original | {added}
                contact_change.preserved(entry, complete, complete)
                for wrong in (original, complete - {dense}, complete | {("extra", "dense_scrutiny")},
                              (value if entry == "typed" else typed) | {added}):
                    for before, after in ((complete, wrong), (wrong, complete), (wrong, wrong)):
                        with self.assertRaisesRegex(ValueError, entry + " lost"):
                            contact_change.preserved(entry, before, after)

    def test_short_arm_membership_requires_the_whole_unbound_grid_and_the_exact_load_path(self):
        wire = [(r, r["request"]) for r in inventory() if r.get("reason") != "typed only"]
        ids = gap_arm.population(wire)
        pairs = [(r, q) for r, q in wire if r["id"] in ids]
        row, request = pairs[0]
        self.assertEqual(row["id"], identity(request))
        for incomplete in (pairs[1:], pairs + pairs[:1]):
            with self.assertRaisesRegex(ValueError, "gap input"):
                gap_arm.population(incomplete)
        for change in (dict(group="G3"), dict(packages=["carried"]), dict(reason="runner refusal")):
            with patch.dict(row, change), self.assertRaisesRegex(ValueError, "carried"):
                gap_arm.population(pairs)
        model = request["model"]
        case, = model["load_cases"]
        x, y = case["primitive_loads"]
        seat = model["supports"][1]
        law = seat["nonlinear"]
        for item, change in ((seat, dict(node="node:2")), (law, dict(dof="UY")), (law, dict(initial_state="active")),
                             (law, dict(closes_when="negative_displacement")), (law["gap"], dict(value=1)),
                             (law["gap"], dict(unit="mm")), (x["target"], dict(node="node:1")),
                             (y["target"], dict(node="node:1")), (x["magnitude"], dict(value=-1000)),
                             (model["pressure_contract"], dict(shear_model="other")), (case, dict(pressure_regions=[{}])),
                             (model["pipe_segments"][1], {"from": "node:0"})):
            with self.subTest(change=change), patch.dict(item, change), self.assertRaisesRegex(ValueError, "wrong"):
                gap_arm.check(model)

    def test_the_addition_cannot_replace_an_original_success_or_change_mode(self):
        sparse = contact_change.ADDED
        dense = sparse[0], "dense_scrutiny"
        original = {(str(i), "sparse_interactive") for i in range(7631)} | {dense}
        after = original | {sparse}
        other = "other", "dense_scrutiny"
        with patch.object(contact_change, "ORIGINAL", identity(sorted(original))):
            contact_change.successes(original, after)
            for old, new in ((original, original), (original, original | {other}), (original, after - {dense} | {other}),
                             (original - {dense} | {other}, after - {dense} | {other}), (after, after)):
                with self.assertRaisesRegex(ValueError, "original"):
                    contact_change.successes(old, new)

    def test_retained_accounting_requires_each_population_and_each_per_reply_count(self):
        wire = [(r, r["request"]) for r in inventory() if r.get("reason") != "typed only"]
        groups, retained = contact_change.population(wire)
        gaps = gap_arm.population(wire)
        checked = retained | gaps
        calls = {}
        for row, request in wire:
            key = row["id"]
            model = request["model"]
            if key in checked:
                targets, states = overhang.statics(request)
                moved = key != contact_change.TIE and any(
                    (s["nonlinear"]["initial_state"] == "active") != states[s["id"]] for s in model["supports"][1:])
            for mode in contact_change.MODES.values():
                for entry in ("value", "typed"):
                    item = calls[key, mode, entry] = dict(before=True, after=True, states=0)
                    if key not in checked:
                        continue
                    if entry == "typed" and "pressure_contract" not in model:
                        item["replay"] = "unchanged"
                    if key == contact_change.TIE:
                        item["metadata"] = "same"
                    item["states"] = len(states)
                    if key in retained:
                        item["retained"] = len(targets), len(states), 4 * moved
                    else:
                        item["correction"] = dict(measurements=len(targets), states=list(states), deltas=4 * moved,
                                                  max_use=0, contact_checks=15, shear_checks=15, prior_shear=[])

        def account():
            # Why: Exercise real inventory membership and both mode grids without a solver run in this unit test.
            with patch.object(contact_change, "preserved") as preserved:
                result = contact_change.account(groups, gaps, calls, retained)
                self.assertEqual(preserved.call_count, 2)
                return result

        report = account()
        self.assertEqual(len(report["typed_replay"]), 102)
        self.assertEqual(report["totals"]["preserved_replies"], 340)
        self.assertEqual((report["totals"]["contact_checks"], report["totals"]["shear_checks"]), (960, 960))
        tie = calls[contact_change.TIE, "sparse_interactive", "typed"]
        with patch.dict(tie, metadata="different"), self.assertRaisesRegex(ValueError, "metadata"):
            account()
        for field, reason in (("retained", "incomplete original"), ("replay", "historical")):
            with patch.dict(tie), self.assertRaisesRegex(ValueError, reason):
                del tie[field]
                account()
        for index in range(3):
            values = list(tie["retained"])
            values[index] += 1
            with patch.dict(tie, retained=values), self.assertRaisesRegex(ValueError, "original overhang readings"):
                account()
        first, second, *_ = [item["correction"] for item in calls.values() if "correction" in item]
        for field in ("contact_checks", "shear_checks"):
            with patch.dict(first), self.assertRaisesRegex(ValueError, field):
                del first[field]
                account()
            with patch.dict(first, {field: 14}), patch.dict(second, {field: 16}), self.assertRaisesRegex(ValueError, field):
                account()
        for edit in (dict(measurements=first["measurements"] - 1), dict(deltas=first["deltas"] + 1), dict(states=[])):
            with patch.dict(first, edit), self.assertRaisesRegex(ValueError, "iteration comparisons"):
                account()

    def test_untouched_entries_and_refusals_are_compared_as_bytes(self):
        row = dict(id="outside")
        refused = encode([dict(Ok=[[], []]), dict(Err="refusal")])
        typed = encode(dict(status=dict(mechanics="MODEL_INCOMPLETE")))

        class Build:
            def __init__(self, raw):
                self.raw = raw

            def call(self, entry, data, mode):
                return self.raw

        def check(right=refused, direct=typed):
            return contact_change.trial(row, {}, "dense_scrutiny", (Build(typed), Build(direct)), refused, right, set())

        self.assertEqual(len(check()), 2)
        for entry, edit in (("value", dict(right=refused + b" ")), ("typed", dict(direct=typed + b" ")),
                            ("typed", dict(direct=b""))):
            with self.assertRaisesRegex(ValueError, "outside dense_scrutiny " + entry):
                check(**edit)

    def test_a_permitted_numerical_change_cannot_carry_an_unrelated_byte(self):
        def signature(amount=1., untouched=0., suffix=b""):
            env = dict(summary={}, contract_evidence=dict(exact_cases=[dict(pipe_stress_extrema=[])]),
                       results=[dict(id="r", kind="global_nodal_displacement_x", value=amount,
                                     metadata=dict(value=untouched))], diagnostics=[])
            doc = [dict(Ok=[[], []]), dict(Ok=env)]
            return contact_bytes.signature(encode(doc) + suffix)

        self.assertEqual(signature(), signature(2.))
        self.assertNotEqual(signature(), signature(2., -0.))
        self.assertNotEqual(signature(), signature(2., suffix=b" "))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            contact_bytes.integrity("StructuralReport { residual_rows: [] }", {})
        with self.assertRaisesRegex(ValueError, "gap residuals"):
            contact_bytes.integrity("residual ratio 1 of 0 allowed, at node:1:UX. " * 2, {})

    def test_membership_is_from_the_requests_and_cannot_include_the_linear_controls(self):
        wire = [(r, r["request"]) for r in inventory() if r.get("reason") != "typed only"]
        groups, eligible = contact_change.population(wire)
        self.assertEqual(len(eligible), 85)
        self.assertIn(contact_change.TIE, eligible)
        self.assertEqual(sum(group == "G3" for group in groups.values()), 1079)
        unaltered = ("05274eb6", "06a912d4", "074d6400", "626a9540", "0f9721ae", "d1bd0aa2", "fe2c4a11")
        unaltered += ("104c21acc0f7", "2ba06dfd902c", "729be38b48a2", "76ede86eda21", "c88169c2a246", "ffe0f2427f58")
        self.assertEqual(sum(key.startswith(unaltered) for key in groups), 13)
        self.assertFalse(any(key.startswith(unaltered) for key in eligible))
        tie = next(r for r, _ in wire if r["id"] == contact_change.TIE)
        with patch.dict(tie, group="G3"), self.assertRaisesRegex(ValueError, "carried"):
            contact_change.population(wire)

    def test_missing_entries_and_mode_substitution_fail_even_at_the_expected_count(self):
        sparse = contact_change.ADDED
        expected = {sparse, (contact_change.TIE, "dense_scrutiny")}
        groups = {contact_change.TIE: None}
        found = {(key, mode, entry): dict(states=0, before=(key, mode) != sparse, after=True,
                                         correction=dict(metadata="checked"))
                 for key, mode in expected for entry in ("value", "typed")}
        with patch.object(contact_change, "INPUTS", identity(sorted(expected))), patch.object(contact_change, "successes"):
            for entry in ("value", "typed"):
                missing = dict(found)
                lost = missing.pop((*sparse, entry))
                with self.assertRaisesRegex(ValueError, entry + " missing"):
                    contact_change.account(groups, groups, missing)
                missing["other", "dense_scrutiny", entry] = lost
                with self.assertRaisesRegex(ValueError, entry + " missing"):
                    contact_change.account(groups, groups, missing)

    def test_short_report_cannot_hide_negative_maxima_or_impossible_work(self):
        prefix = "result:nonlinear-support:free-dof-"
        readings = {prefix + name + "-residual": dict(value=amount) for name, amount in
                    (("force", 4.), ("moment", 2.), ("work", 0.012))}
        work = readings[prefix + "work-residual"]
        work["metadata"] = dict(basis="observed_governing_global_dof=Some(13)")
        readings["result:disp:node-2:uy"] = dict(value=-3.)
        message = "residual ratio 2.00e-15 of 9.95e-14 allowed, at node:2:UY. " * 2
        contact_bytes.integrity(message, readings)
        for name in ("force", "moment", "work"):
            with patch.dict(readings[prefix + name + "-residual"], value=-1.), self.assertRaisesRegex(ValueError, "absolute"):
                contact_bytes.integrity(message, readings)
        with patch.dict(work, value=0.013), self.assertRaisesRegex(ValueError, "impossible"):
            contact_bytes.integrity(message, readings)
        with patch.dict(work, metadata=dict(basis="")), self.assertRaisesRegex(ValueError, "governing"):
            contact_bytes.integrity(message, readings)

    def test_gap_reports_must_agree_on_the_ratio_target_and_equation(self):
        statement = "residual ratio 1.63e-15 of 9.95e-14 allowed, at node:2:UX. "
        contact_bytes.nearest(statement * 2)
        for old, new in (("1.63e-15", "0.00e0"), ("9.95e-14", "1e+60"), ("node:2:UX", "node:2:RZ")):
            with self.subTest(field=old), self.assertRaisesRegex(ValueError, "inconsistent"):
                contact_bytes.nearest((statement * 2).replace(old, new, 1))
        for old, new in (("9.95e-14", "1e+60"), ("9.95e-14", "1.28e-13"), ("node:2:UX", "node:1:UX"),
                         ("node:2:UX", "node:2:UZ"), ("node:2:UX", "node:1:RZ"), ("1.63e-15", "1.00e999"),
                         ("1.63e-15", "1.00e-75"), ("1.63e-15", "0.00e0"), ("1.63e-15", "1.00e-12")):
            with self.subTest(field=old, value=new), self.assertRaisesRegex(ValueError, "gap residual"):
                contact_bytes.nearest(statement.replace(old, new) * 2)

    def test_straight_extremum_requires_both_the_width_budget_and_exact_midpoint(self):
        from math import inf, nextafter

        def record(lower, upper):
            return dict(value_lower_pa=lower, value_upper_pa=upper, global_upper_bound_pa=upper,
                        certified_gap_pa=nextafter(upper - lower, inf))

        lower = 10_000_000.
        valid = record(lower, lower + 2**-24)
        midpoint = lower + 2**-25
        contact_bytes.bounds(valid, midpoint)
        wide = record(lower, lower + 1e6)
        with self.assertRaisesRegex(ValueError, "bounds"):
            contact_bytes.bounds(wide, lower + 5e5)
        narrower = record(lower, valid["value_upper_pa"] + 1e-6)
        with self.assertRaisesRegex(ValueError, "bounds"):
            contact_bytes.bounds(narrower, midpoint)
        for field in contact_bytes.EXTREMA:
            for bad in (True, False, inf, float("nan")):
                with self.subTest(field=field, bad=bad), self.assertRaisesRegex(ValueError, "bounds"):
                    contact_bytes.bounds(dict(valid, **{field: bad}), midpoint)
        with self.assertRaisesRegex(ValueError, "bounds"):
            contact_bytes.bounds(record(1., 1.), True)

    def test_work_and_its_limits_must_use_the_same_motion(self):
        factors = (2**-51, 2**-48, 2**-42)
        values = tuple(v * 1.75 for v in factors)
        contact_bytes.work_products(factors, values)
        for index in range(3):
            bad = list(values)
            bad[index] *= 0.75
            with self.assertRaisesRegex(ValueError, "work products"):
                contact_bytes.work_products(factors, tuple(bad))

    def test_opposing_support_ranges_have_the_sign_and_force_of_the_input(self):
        request = dict(model=dict(load_cases=[dict(primitive_loads=[dict(magnitude=dict(value=-1000.))])]))
        warning = ("total reaction 1000 N. support support:rest carries 1000 N, range 1000 to inf; "
                   "support support:hold carries 0 N, range -inf to 0. ")
        first = dict(metadata=dict(basis="active; share_range=1000..inf"), value=1000.)
        last = dict(metadata=dict(basis="inactive; share_range=-inf..0"), value=0.)
        rows = {"result:nonlinear-support:support-rest:ux-reaction": first,
                "result:nonlinear-support:support-hold:ux-reaction": last}
        contact_bytes.shares(request, warning, rows)
        with self.assertRaisesRegex(ValueError, "shares"):
            contact_bytes.shares(request, warning.replace("range 1000", "range 0"), rows)
        for bad in (dict(value=999.), dict(metadata=dict(basis="active; share_range=0..inf")),
                    dict(metadata=dict(basis="active; share_range=0..inf; share_range=1000..inf"))):
            with patch.dict(first, bad), self.assertRaisesRegex(ValueError, "range"):
                contact_bytes.shares(request, warning, rows)
