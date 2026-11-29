"""Reference-system per-load and warning references, the successor package
(`validation/references/reference_system_generated_loads_r2/`), with the frozen package's checks applied to it and one
of its own: its derived values are the frozen package's.

The maintained tests check byte reproduction with package-only inputs, manifest membership and hashes, static
imports and selected call and path literals, eight specification excerpts and the sibling constants. They check recorded load counts, component encodings against stored values, warning record consistency
and resultant floors. The live comparison with the fixture is in tests/test_reference_packages_live.py.
"""
import ast
import hashlib
import json
import math
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import reference_packages as R

PROJECT = Path(__file__).resolve().parents[1]
NAME = "reference_system_generated_loads_r2"
FROZEN = PROJECT / "validation" / "references" / "reference_system_generated_loads"
REFERENCE = PROJECT / "validation" / "references" / NAME
GENERATOR = REFERENCE / "generators" / "rsgl_reference.py"
MODEL_REL = "fixtures/reference_system/reference_system.json"
SPECIFICATION = PROJECT / "fixtures" / "reference_system" / "SPECIFICATION.md"

PRODUCT_ROOTS = {"core", "apps", "tests", "tools", "fixtures", "schemas"}
# The fixture the live check reads: its relative path (recorded in references.json) and its first path segment.
ALLOWED_LITERALS = {MODEL_REL, "fixtures"}
FORBIDDEN_CALLS = {"__import__", "import_module", "exec", "eval", "spec_from_file_location"}
DROPPED = ("load_cases", "combinations", "analysis_status", "diagnostics")
SEISMIC = ("RS-EQX", "RS-EQY", "RS-EQZ")


def _refs():
    return json.loads((REFERENCE / "references.json").read_text(encoding="utf-8"))


def _tree():
    return ast.parse(GENERATOR.read_text(encoding="utf-8"))


def _literal(name):
    """The value of a module-level assignment in the generator, read without running it."""
    for node in _tree().body:
        if isinstance(node, ast.Assign) and any(getattr(t, "id", None) == name for t in node.targets):
            return ast.literal_eval(node.value)
    raise KeyError(name)


def _flat(text):
    return " ".join(text.split())


def test_generator_check_rebuilds_the_committed_references(tmp_path):
    problems = R.check_problems(NAME, 0, tmp_path / "check_output")
    assert not problems, "\n".join(problems)


def test_sha256sums_verify_and_name_the_package():
    listed = {}
    for line in (REFERENCE / "SHA256SUMS").read_text().splitlines():
        digest, path = line.split("  ", 1)
        listed[path] = digest
    assert set(listed) == {"README.md", "generators/rsgl_reference.py", "references.json",
                           "staged/reference_system_model_members.json"}
    present = {p.relative_to(REFERENCE).as_posix() for p in REFERENCE.rglob("*")
               if p.is_file() and "__pycache__" not in p.parts}
    assert present == set(listed) | {"SHA256SUMS"}, sorted(present)
    for path, digest in listed.items():
        assert hashlib.sha256((REFERENCE / path).read_bytes()).hexdigest() == digest, path


def test_generator_imports_only_the_standard_library():
    modules = set()
    for node in ast.walk(_tree()):
        if isinstance(node, ast.Import):
            modules |= {alias.name.split(".")[0] for alias in node.names}
        elif isinstance(node, ast.ImportFrom):
            assert node.level == 0, "relative import"
            modules.add(node.module.split(".")[0])
    assert modules and modules <= set(sys.stdlib_module_names), sorted(modules - set(sys.stdlib_module_names))


def test_generator_makes_no_dynamic_import_or_evaluation():
    called = set()
    for node in ast.walk(_tree()):
        if isinstance(node, ast.Call):
            func = node.func
            name = func.id if isinstance(func, ast.Name) else func.attr if isinstance(func, ast.Attribute) else None
            if name in FORBIDDEN_CALLS:
                called.add(name)
    assert not called, sorted(called)


def test_generator_names_no_product_path_but_the_model_file():
    def names_product_path(literal):
        if not literal or any(c.isspace() for c in literal):
            return False
        return any(seg in PRODUCT_ROOTS for seg in literal.replace("\\", "/").split("/"))
    found = sorted({node.value for node in ast.walk(_tree())
                    if isinstance(node, ast.Constant) and isinstance(node.value, str)
                    and names_product_path(node.value) and node.value not in ALLOWED_LITERALS})
    assert not found, found


def test_the_staged_input_holds_only_the_four_model_members():
    staged = json.loads((REFERENCE / "staged" / "reference_system_model_members.json").read_text(encoding="utf-8"))
    assert staged["source"] == MODEL_REL
    assert set(staged["members"]) == {"nodes", "pipe_segments", "components", "pressure_contract"}
    assert not set(staged) & set(DROPPED) and not set(staged["members"]) & set(DROPPED)


def test_the_default_check_reads_only_the_package(tmp_path):
    """The package's check reproduces the committed files in a root that holds this package and nothing else."""
    package = tmp_path / "root" / "validation" / "references" / NAME
    shutil.copytree(REFERENCE, package, ignore=shutil.ignore_patterns("__pycache__"))
    run = subprocess.run([sys.executable, "-I", "-B", "generators/rsgl_reference.py"], cwd=package,
                         capture_output=True, text=True, timeout=R.CHECK_TIMEOUT_S)
    assert run.returncode == 0, run.stdout + run.stderr


def test_transcribed_governing_text_is_current():
    spec = _flat(SPECIFICATION.read_text(encoding="utf-8"))
    for key, quoted in _literal("SPEC").items():
        statement = quoted.split(": ", 1)[1]
        assert _flat(statement) in spec, key
    assert _literal("RIGID_KINDS") == ("valve", "flange", "reducer", "rigid", "specialty")


def test_transcribed_sibling_values_match_their_files():
    sib = _literal("SIBLING")

    def load(entry):
        return json.loads((PROJECT / entry["file"]).read_text(encoding="utf-8"))

    r1 = load(sib["r1_ce"])["key_values"]
    assert sib["r1_ce"]["W_total_N"] == r1["W_total_N"]["exact"]
    for key in ("weight_first_moment_N_m", "weight_moment_about_origin_N_m"):
        assert sib["r1_ce"][key] == [v["exact"] for v in r1[key]], key
    assert sib["tranche1"]["W_total_N"] == load(sib["tranche1"])["key_values"]["W_total_N"]["exact"]
    full = load(sib["pending_full"])["key_values"]["full"]
    for case, (force, moment) in ((k, v) for k, v in sib["pending_full"].items() if k != "file"):
        assert force == [v["exact"] for v in full[case]["generated_force_N"]], case
        assert moment == [v["exact"] for v in full[case]["generated_moment_about_origin_N_m"]], case
    ctl = sib["pending_control_before_2026_11_12"]
    control = next(c for c in load(ctl)["seismic_controls"] if c["control"] == ctl["control"])
    for case in SEISMIC:
        force, moment = ctl[case]
        values = control["values"]["full"][case]
        assert force == [v["exact"] for v in values["generated_force_N"]], case
        assert moment == [v["exact"] for v in values["generated_moment_about_origin_N_m"]], case


def test_every_cross_check_agrees():
    refs = _refs()
    assert refs["crosscheck_count"] == len(refs["crosscheck"]) == 24
    assert all(c["agrees"] for c in refs["crosscheck"]), [c["check"] for c in refs["crosscheck"] if not c["agrees"]]


def test_recorded_comparison_rule():
    rule = _refs()["comparison_rule"]
    assert rule["relative"] == 1e-9
    assert rule["rule"] == [
        "Compare load kind, target and direction or axis exactly.",
        "Compare every nonzero component force and moment against its recorded binary64 bits.",
        "For zero transverse moments, either sign is valid if a record is emitted.",
        "Compare the remaining nonzero values at 1e-9 relative alone.",
        "For an exact-zero resultant component, use 1e-9 times the largest absolute component in its force or "
        "moment vector."]


def test_floors_and_eq6_follow_from_the_resultants():
    for case, rec in _refs()["cases"].items():
        res = rec["resultant"]
        for fam, key in (("force_N", "force_N"), ("moment_N_m", "moment_about_origin_N_m")):
            values = [v["value"] for v in res[key]]
            floor = rec["floors"][fam]
            assert floor["zero_scale"] == max(abs(v) for v in values) > 0, (case, fam)
            assert floor["floor"] == 1e-9 * floor["zero_scale"], (case, fam)
            assert floor["exact_zero_components"] == [a for a, v in zip("xyz", res[key]) if v["exact"] == "0"]
        eq6 = rec["EQ-6"]
        assert eq6["term"] == "RS-d" + case[3:]
        for got, want in ((eq6["expected_reaction_force_resultant_N"], res["force_N"]),
                          (eq6["expected_reaction_moment_resultant_about_origin_N_m"],
                           res["moment_about_origin_N_m"])):
            assert [g["value"] for g in got] == [-w["value"] if w["value"] else 0.0 for w in want], case


def test_generated_load_inventory():
    cases = _refs()["cases"]
    assert cases["RS-WIN"]["generated_load_counts"] == {"distributed_on_member": 14}
    nonzero_moments = {"RS-EQX": 3, "RS-EQY": 5, "RS-EQZ": 4}
    for case in SEISMIC:
        counts = cases[case]["generated_load_counts"]
        assert counts["distributed_on_member"] == 21 and counts["component_force"] == 4, case
        assert counts["component_moment required nonzero"] == nonzero_moments[case], case
        assert counts["component_moment required nonzero"] + counts["component_moment zero"] == 8, case
        targets = {ld["target"] for ld in cases[case]["generated_loads"] if ld["kind"] == "distributed_on_member"}
        assert not targets & {"pipe:RS-P020", "pipe:RS-P030", "pipe:RS-P040", "pipe:RS-P150", "pipe:RS-P180"}


def test_component_bits_match_values_and_the_required_nonzero_set():
    for case in SEISMIC:
        for ld in _refs()["cases"][case]["generated_loads"]:
            if ld["kind"] not in ("component_force", "component_moment"):
                continue
            b = ld["binary64_by_formation"]
            assert struct.unpack(">d", bytes.fromhex(b["bits"]))[0] == b["value"], ld
            assert math.isfinite(b["value"]) and (b["value"] != 0) == ld["required_nonzero"], ld
            exact = ld["value_N"] if ld["kind"] == "component_force" else ld["value_N_m"]
            if b["value"] != 0:
                assert abs(b["value"] - exact["value"]) <= 1e-15 * abs(exact["value"]), ld


def test_the_pipes_only_twin_discriminates_every_nonzero_component():
    for case in SEISMIC:
        for d in _refs()["cases"][case]["pipes_only_twin"]["discrimination_at_the_comparison_rule"]:
            assert d["discriminates"] == (not d["expected_exact_zero"]), (case, d)
            if not d["expected_exact_zero"]:
                assert d["difference_over_tolerance"] > 1e6, (case, d)


def test_seismic_model_check_outcomes():
    refs = _refs()
    decisions = refs["seismic_warning_decisions"]
    assert len(decisions) == 4
    assert all(d["decided_by"] == "SWBPIPE's Agent 0" and d["date"] == "2026-11-18" for d in decisions)
    assert refs["supplements"]["package"] == "validation/references/reference_system_pending_cases"
    assert refs["cases"]["RS-WIN"]["seismic_model_check"]["expected_findings"] == "none"
    for case in SEISMIC:
        rec = refs["cases"][case]["seismic_model_check"]
        assert rec["weight_finding_required"] is False and rec["gravity_finding_required"] is False
        assert rec["gravity_comparison"]["gravity_finding_required"] is False
        assert "fresh" in rec["condition"] and "no other load in the weight category" in rec["condition"]
        assert rec["other_loads_in_the_weight_category"] == []
        assert rec["gravity_comparison"]["equal_after_normalization"] is True
        assert rec["any_seismic_model_check_finding_required"] is False
        assert rec["added_weight_named"] == []
        assert len(rec["gravity_comparison"]["baseline_loads"]) == 4
        loads = rec["self_weight_primitives_of_the_case"]
        assert loads["count"] == len(loads["ids"]) == len(set(loads["ids"])) == 29
        assert all(i.startswith("load:self-weight:%d:load:%s:" % (len("load:" + case), case)) for i in loads["ids"])
        for key in ("code", "message", "findings_per_load_or_per_case", "order_of_named_loads"):
            assert rec[key] is None, key
    assert all(item["frozen"] is None for item in refs["open_items"])


def test_the_successor_derives_what_the_frozen_package_derived():
    """Only the document path and the staging record differ from the frozen package's references; the staged members
    differ from its staged members only in node labels and each pipe's condition_set_ref, which the derivation does
    not read."""
    frozen, successor = json.loads((FROZEN / "references.json").read_text(encoding="utf-8")), _refs()
    assert {k for k in set(frozen) | set(successor) if frozen.get(k) != successor.get(k)} == {"document", "reads"}
    assert {k for k in frozen["reads"] if frozen["reads"][k] != successor["reads"].get(k)} == {"staged_at_commit",
                                                                                              "source_git_blob"}
    old = json.loads((FROZEN / "staged" / "reference_system_model_members.json").read_text(encoding="utf-8"))["members"]
    new = json.loads((REFERENCE / "staged" / "reference_system_model_members.json").read_text(encoding="utf-8"))["members"]
    strip = lambda members: {**members,
                             "nodes": [{k: v for k, v in n.items() if k != "label"} for n in members["nodes"]],
                             "pipe_segments": [{k: v for k, v in p.items() if k != "condition_set_ref"}
                                               for p in members["pipe_segments"]]}
    assert strip(old) == strip(new)
    assert old != new
