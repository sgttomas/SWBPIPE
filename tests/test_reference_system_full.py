#!/usr/bin/env python3
"""The full specified reference system, solved headless (DEL-09-01; release exit criteria 1, 2 and 18).

**What is solved.** `generate_reference_system.py --full-system` writes the specified system with its pending rows: the
fixture plus the friction support RS-FR1, the gap RS-G1, RS-FR1V as the one-way rest of spec §6, the wind case RS-WIN,
the static seismic cases RS-EQX, RS-EQY and RS-EQZ, and the combinations RS-dWIN, RS-dEQX, RS-dEQY, RS-dEQZ,
RS-EQ-SRSS, RS-EQ-ABS, RS-OCC-SRSS and RS-OCC-ABS (spec §6, §8.1, §8.2). The document is generated here and is not
committed. Pressure elongation is named in all nine pressurised cases, following §8's "every pressurised case".
The added cases' W is RS-SUS's captured W relabelled to each case; the solve's own lineage check of applied
self-weight judges it.

**The springs act from zero load in this document.** The preload law of DEL-04-11 REQ-014 is not on main, so RS-VS1
and RS-VS2 act as linear springs from zero load and each entered load warns
`SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD`. The document holds no hanger sizing request, no modal or spectrum
request, no snubber and no RS-EXP difference basis (spec §10). Its results are therefore evidence about the product's
solve of this document, not the system's design values.

**What is checked**, in both solver modes (sparse_interactive and dense_scrutiny):

- Nothing is refused: no blocking, error or fatal diagnostic; every case and combination publishes rows, and no
  combination is withheld. A refusal would be a finding, never an expected value.
- EQ-1 and EQ-2 (the five cases §9.2 names), each case's full reaction resultant, EQ-5 and EQ-6. These are checked
  against `validation/references/reference_system_full/`, the successor of `reference_system_arrangement` for this
  document. EQ-6 is also checked against `reference_system_pending_cases`, the reference §9.2 names.
- EQ-3 on RS-EXP's operands RS-OPE-REF and RS-SUS, as the fixture's test checks it on the fixture.
- EQ-4, exactly. On every signed component row, RS-EQ-SRSS is the correctly rounded square root of the exact sum of
  the squared operand rows, RS-EQ-ABS is the correctly rounded exact sum of their magnitudes, and SRSS <= ABS
  (DEL-05-02's definitions, as `reference_system_pending_cases`'s README states them). Magnitude rows are the norm of
  the combination's own combined components (EQ-3's rule). No row is withheld from either.

**What is reported and not asserted.** KR-04's support states (RS-LO1, RS-G1, RS-FR1 and RS-FR1V, with RS-FR1's
force), per case and mode: no state has an expected value here. The result's size in bytes, by case and combination
and by table family (`tests/reference_system_full_measure.py` states what is measured).

**Exit criterion 18** ("That the bound is not verified is carried as a field in every verdict and file output a
consumer reads"), on the result of each mode. Agent 0's ruling: a verdict is a statement of a result's or a case's
numerical standing. An admission is not one: "Readers and consumers preserve these outcomes and apply their existing
standing and admission rules; admission asserts no bound." The field's home is the reader replies and the carriers'
wrappers, not the result document.

- Asserted: the `dispatch` verdict carries `integrity_bound` {status `not_verified`, reason
  `inverse_norm_bound_not_verified`}. Its standing covers the whole result, every case of the model together; it is
  not per case.
- Strict expected failure, which fails the day the field lands: the `standing` reader's verdict, asked for each case
  alone, states a standing token without the field. It is the only output reached headless that should carry the
  field and does not; no file output falls in that group.
- Recorded, with nothing asserted about the field:
  - `classification-summary` and `row-semantics`: facts about rows, not verdicts;
  - `pressure` (a consistency validation) and `rule-binding` (whether a row may bind): admissions, which assert no
    bound and carry no field;
  - the runner's solve reply, the result document: it carries no status, by decision. The status is the reader's,
    not the document's (LIM-026);
  - `pressure-transport`: it refuses this source with `SOURCE_PRESSURE_TRANSPORT_UNSUPPORTED`, with an empty detail.
    No entry of `docs/RELEASE_LIMITATIONS_v1.0.md` and no sentence of DEL-05-02's scope names the refusal. By Agent
    0's rule it is not a limitation: no product route reaches it, because the desktop reads an exact-route package
    through its source. It is reached headless only. The code's comments still call the identity "pressure-2"; the
    current identity is pressure-3.
- Not reached headless, so neither checked nor marked:
  - the report package: `openpipestress-runner export-results` refuses an exact-route result, `ROUTE_NOT_ADMITTED`;
  - the analysis-run record and the stress-neutral export through Python (`core/analysis_runs`, `core/handoff`):
    the record's builder did not finish within 300 s on this result, at a peak of about 1.5 GiB, so the package was
    never reached. No product route runs that builder on a person's result. Outside tests, its one caller,
    `core/product_preview/service.py`, builds only on its frozen demo result, and the desktop builds its record
    itself;
  - the result JSON export, the results CSV, the rendered report and its PDF, the local-private and user-released
    report packages and the local FEA handoff: only the desktop builds them.

Invented inputs only. Agreement here is evidence, not acceptance (F-PIP-3).
"""

from __future__ import annotations

import ast
from fractions import Fraction
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import re
import struct
import subprocess
import sys

import pytest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "tests") not in sys.path:
    sys.path.insert(0, str(ROOT / "tests"))

from schema_validation import JsonSchemaDependencyMissing, _skip_or_note_missing_jsonschema, validate_instance  # noqa: E402
import reference_packages  # noqa: E402
import reference_system_full_measure as MEASURE  # noqa: E402

FIXTURE = ROOT / "fixtures" / "reference_system"
REFS = ROOT / "validation" / "references"
FULL = REFS / "reference_system_full"
FULL_GENERATOR = FULL / "generators" / "rs_full_reference.py"
SOLVER_MODES = MEASURE.MODES
RELATIVE = 1e-9
FORCES, MOMENTS = ("Fx", "Fy", "Fz"), ("Mx", "My", "Mz")
INTEGRITY_BOUND = {"status": "not_verified", "reason": "inverse_norm_bound_not_verified"}
CRITERION_18 = "That the bound is not verified is carried as a field in every verdict and file output a consumer reads."
NONLINEAR = ("support:RS-LO1", "support:RS-G1", "support:RS-FR1", "support:RS-FR1V")


def load_generator():
    spec = importlib.util.spec_from_file_location("generate_reference_system_full", FIXTURE / "generate_reference_system.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


GENERATOR = load_generator()
MODEL = GENERATOR.full_system_document("all")
FIXTURE_MODEL = json.loads((FIXTURE / GENERATOR.MODEL_FILE).read_text(encoding="utf-8"))
CASES = [case["id"] for case in MODEL["load_cases"]]
COMBINATIONS = [combination["id"] for combination in MODEL["combinations"]]


def refs(package="reference_system_full"):
    return json.loads((REFS / package / "references.json").read_text(encoding="utf-8"))


# -- (a) the document, without a solve --------------------------------------------------------------------------------
def test_the_committed_fixture_is_unchanged_by_the_full_document(capsys):
    """The committed files are still the generator's output; the full document is written only where it is asked."""
    assert GENERATOR.main(["--check", "--pressure-elongation", "all"]) == 0, capsys.readouterr().out


def test_the_full_document_is_the_fixture_with_the_specified_pending_rows():
    """Spec §6, §8.1, §8.2: what the full document adds to the fixture and how, and that nothing else moves."""
    for key in ("nodes", "pipe_segments", "components", "sections", "materials", "condition_sets",
                "reference_configurations", "pressure_contract", "data_boundary"):
        assert MODEL[key] == FIXTURE_MODEL[key], key
    assert CASES == [c["id"] for c in FIXTURE_MODEL["load_cases"]] + ["load:RS-WIN", "load:RS-EQX", "load:RS-EQY",
                                                                       "load:RS-EQZ"]
    for original in FIXTURE_MODEL["load_cases"]:
        case = next(c for c in MODEL["load_cases"] if c["id"] == original["id"])
        added = [s for s in case["analysis_state"]["support_states"]
                 if s["support_ref"] not in {"support:RS-FR1", "support:RS-G1"}]
        assert added == original["analysis_state"]["support_states"], original["id"]
        assert {k: v for k, v in case.items() if k != "analysis_state"} == \
            {k: v for k, v in original.items() if k != "analysis_state"}, original["id"]
    assert COMBINATIONS[:2] == [c["id"] for c in FIXTURE_MODEL["combinations"]]
    supports = {s["id"]: s for s in MODEL["supports"]}
    assert list(supports) == ["support:RS-A", "support:RS-B", "support:RS-C", "support:RS-FR1V", "support:RS-FR1",
                              "support:RS-G3", "support:RS-VS1", "support:RS-LO1", "support:RS-CE1", "support:RS-G1",
                              "support:RS-VS2", "support:RS-G2", "support:RS-V200"]
    assert supports["support:RS-FR1V"]["nonlinear"] == {"behavior": "one_way", "dof": "UZ", "initial_state": "active",
                                                        "active_when": "positive_reaction"}
    assert supports["support:RS-FR1"]["nonlinear"] == {
        "behavior": "friction", "dof": "UX", "initial_state": "sticking",
        "friction_coefficient": {"value": 0.30, "unit": "none"},
        "normal_reaction_source": {"support_ref": "support:RS-FR1V", "dof": "UZ"}}
    assert supports["support:RS-G1"]["nonlinear"] == {"behavior": "gap", "dof": "UX", "initial_state": "inactive",
                                                      "closes_when": "positive_displacement",
                                                      "gap": {"value": 5.0, "unit": "mm"}}
    for tag, node in (("RS-FR1V", "node:RS-060"), ("RS-FR1", "node:RS-060"), ("RS-G1", "node:RS-120")):
        assert (supports[f"support:{tag}"]["family"], supports[f"support:{tag}"]["node"],
                supports[f"support:{tag}"]["restraints"]) == ("nonlinear", node, []), tag
    cases = {c["id"]: c for c in MODEL["load_cases"]}
    assert cases["load:RS-WIN"]["equivalent_static"]["wind"] == {
        "pressure": {"value": 0.9, "unit": "kPa"}, "shape_factor": {"value": 0.7, "unit": "1"},
        "direction": "global_x",
        "exposed_pipe_refs": [f"pipe:{p}" for p in ("RS-P070", "RS-P080", "RS-P085", "RS-P090", "RS-P100", "RS-P110",
                                                    "RS-P120", "RS-P130", "RS-P140", "RS-P150", "RS-P160", "RS-P170",
                                                    "RS-P190", "RS-P200")]}
    for case, axis, factor in (("RS-EQX", "x", 0.30), ("RS-EQY", "y", 0.30), ("RS-EQZ", "z", 0.20)):
        assert cases[f"load:{case}"]["equivalent_static"]["seismic"] == {
            "gravity_acceleration": {"value": 9.80665, "unit": "m/s^2"}, f"g_factor_{axis}": {"value": factor, "unit": "1"}}
    for case in ("load:RS-WIN", "load:RS-EQX", "load:RS-EQY", "load:RS-EQZ"):
        regions = cases[case]["pressure_regions"]
        assert [r["pressure"] for r in regions] == [{"value": 1600, "unit": "kPa"}] * 5, case
        assert all(not s.get("thermal_state") or s["thermal_state"]["kind"] == "unchanged_reference"
                   for s in cases[case]["analysis_state"]["element_states"]), case
    combos = {c["id"]: c for c in MODEL["combinations"]}
    for name, minuend in (("RS-dWIN", "RS-WIN"), ("RS-dEQX", "RS-EQX"), ("RS-dEQY", "RS-EQY"), ("RS-dEQZ", "RS-EQZ")):
        c = combos[f"combination:{name}"]
        assert (c["basis"], c["minuend_id"], c["subtrahend_id"]) == ("result_state_subtraction", f"load:{minuend}",
                                                                     "load:RS-SUS"), name
    terms = [{"combination": f"combination:RS-dEQ{a}", "factor": 1.0} for a in "XYZ"]
    assert (combos["combination:RS-EQ-SRSS"]["basis"], combos["combination:RS-EQ-SRSS"]["terms"]) == ("srss", terms)
    assert (combos["combination:RS-EQ-ABS"]["basis"], combos["combination:RS-EQ-ABS"]["terms"]) == ("absolute_sum", terms)
    for occ, inner in (("RS-OCC-SRSS", "RS-EQ-SRSS"), ("RS-OCC-ABS", "RS-EQ-ABS")):
        assert (combos[f"combination:{occ}"]["basis"], combos[f"combination:{occ}"]["terms"]) == (
            "mechanics", [{"load_case": "load:RS-SUS", "factor": 1.0}, {"combination": f"combination:{inner}", "factor": 1.0}])
    assert MODEL["model_settings"]["pressure_elongation"]["operating_load_cases"] == CASES


def test_the_full_document_holds_no_preload_sizing_modal_spectrum_snubber_or_difference_basis():
    """Spec §10: rows the full document leaves out; each spring still enters only its stiffness."""
    text = json.dumps(MODEL)
    assert "support:RS-SN1" not in text and "spectrum:RS-SP1" not in text
    assert not MODEL.get("spectra") and "hanger_sizing" not in MODEL and "modal" not in MODEL
    assert all("difference_basis" not in c for c in MODEL["combinations"])
    springs = [s for s in MODEL["supports"] if s["family"] == "variable_spring_hanger"]
    assert [s["hanger"]["mechanics_consumption"] for s in springs] == ["linear_spring_primitive_user_stiffness"] * 2


def test_the_full_document_validates_as_a_current_model_document():
    schema = json.loads((ROOT / "schemas" / "model.schema.yaml").read_text(encoding="utf-8"))
    try:
        validate_instance(schema, MODEL, schema_label="model.schema.yaml", instance_label="full system")
    except JsonSchemaDependencyMissing as exc:
        _skip_or_note_missing_jsonschema(exc)


def test_the_added_cases_carry_rs_sus_s_captured_weight_under_their_own_identity():
    """W of each added case is RS-SUS's captured W with the case's identity and request provenance; the payloads are
    the capture's. The solve's lineage check judges each (test_w_of_the_added_cases_is_fresh_for_its_case)."""
    cases = {c["id"]: c for c in MODEL["load_cases"]}
    source = cases["load:RS-SUS"]["primitive_loads"]
    for case in ("RS-WIN", "RS-EQX", "RS-EQY", "RS-EQZ"):
        loads = cases[f"load:{case}"]["primitive_loads"]
        assert len(loads) == len(source) == 29, case
        prefix = f"load:self-weight:{len('load:' + case)}:load:{case}:"
        for mine, theirs in zip(loads, source):
            assert mine["id"].startswith(prefix), mine["id"]
            for key in ("category", "dimension", "direction", "magnitude", "target"):
                assert mine[key] == theirs[key], (case, key)
            evidence = json.loads(mine["provenance"])
            assert evidence["generated_payload"]["id"] == mine["id"]
            assert f"; W of {case}: " in evidence["request_provenance"]
        assert [s["source_ref"] for s in cases[f"load:{case}"]["analysis_state"]["load_sources"]] == \
            [load["id"] for load in loads], case


# -- (b) the successor reference package -------------------------------------------------------------------------------
def test_the_successor_package_check_passes(tmp_path):
    problems = reference_packages.check_problems("reference_system_full", 0, tmp_path / "check_output")
    assert not problems, problems


def test_the_successor_transcribes_its_siblings_exactly():
    """SIBLINGS: each transcribed value equals the sibling file's, and each file's SHA-256 is the one recorded."""
    tree = ast.parse(FULL_GENERATOR.read_text(encoding="utf-8"))
    siblings = names = None
    for node in tree.body:
        if isinstance(node, ast.Assign) and getattr(node.targets[0], "id", None) == "SIBLINGS":
            siblings = node.value
    names = {node.targets[0].id: ast.literal_eval(node.value) for node in tree.body if isinstance(node, ast.Assign)
             and isinstance(node.targets[0], ast.Name) and node.targets[0].id.endswith("_REL")}
    assert siblings is not None
    keys = [names[k.id] for k in siblings.keys]
    entries = [ast.literal_eval(v) for v in siblings.values]
    for rel, entry in zip(keys, entries):
        raw = (ROOT / rel).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == entry["sha256"], rel
        data = json.loads(raw)
        for path, value in entry["values"].items():
            node = data
            for part in path.split("."):
                node = node[part]
            got = [v["exact"] for v in node] if isinstance(node, list) else node["exact"]
            assert got == value, (rel, path)


def test_the_successor_generator_and_comparison_are_independent_of_the_product():
    """Standard library only, no dynamic import or evaluation, no product path literal."""
    for path in (FULL_GENERATOR, FULL / "compare" / "rs_full_compare.py"):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        modules, called, paths = set(), set(), set()
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                modules |= {alias.name.split(".")[0] for alias in node.names}
            elif isinstance(node, ast.ImportFrom):
                assert node.level == 0
                modules.add(node.module.split(".")[0])
            elif isinstance(node, ast.Call):
                func = node.func
                name = func.id if isinstance(func, ast.Name) else func.attr if isinstance(func, ast.Attribute) else None
                if name in {"__import__", "import_module", "exec", "eval", "spec_from_file_location"}:
                    called.add(name)
            elif isinstance(node, ast.Constant) and isinstance(node.value, str) and not re.search(r"\s", node.value):
                if set(re.split(r"[\\/]+", node.value)) & {"core", "apps", "tests", "tools", "fixtures", "schemas"}:
                    paths.add(node.value)
        assert modules <= set(sys.stdlib_module_names), (path, sorted(modules - set(sys.stdlib_module_names)))
        assert not called and not paths, (path, called, paths)


def test_the_successor_reproduces_its_predecessor_for_the_five_cases_it_names():
    """The added supports carry no mass: reference_system_arrangement's values still hold for its five cases."""
    old, new = refs("reference_system_arrangement"), refs()
    assert old["key_values"] == new["key_values"]
    assert new["cases"]["eq1_eq2"] == ["load:RS-SUS", "load:RS-OPE", "load:RS-SAM", "load:RS-OPE-REF", "load:RS-HYD"]
    assert sorted(new["case_resultants"]) == sorted(CASES)
    assert all(check["agrees"] for check in new["crosscheck"])


# -- (c) the solve ----------------------------------------------------------------------------------------------------
def runner():
    path = os.environ.get("OPENPIPESTRESS_RUNNER_BIN")
    if not path:
        pytest.skip("OPENPIPESTRESS_RUNNER_BIN is not set")
    return path


def row_key(row):
    meta = row.get("metadata") or {}
    section = meta.get("basis", "").partition("section_basis=")[2]
    return (row["kind"], row["unit"], row["entity_ref"], meta.get("location", ""), meta.get("component", ""),
            meta.get("coordinate_system", ""), section)


@pytest.fixture(scope="module", params=SOLVER_MODES)
def solved(request, tmp_path_factory):
    """One mode's solve: the compact envelope (loaded), the size breakdown and what the reply file carried."""
    mode = request.param
    directory = tmp_path_factory.mktemp(f"full-{mode}")
    reply = directory / f"{mode}.runner.json"
    code, _, seconds = MEASURE.solve(runner(), MODEL, mode, reply)
    with reply.open(encoding="utf-8") as lines:
        reply_carries_field = any("integrity_bound" in line for line in lines)
    redaction = MEASURE.reply_redaction(reply)
    envelope_path = directory / f"{mode}.envelope.json"
    size = MEASURE.compact_envelope(reply, envelope_path)
    reply.unlink()
    text = envelope_path.read_text(encoding="utf-8")
    sizes = MEASURE.breakdown(text)
    envelope = json.loads(text)
    del text
    rows = {}
    for row in envelope["results"]:
        basis = (row.get("basis_ref") or {}).get("ref_id")
        if basis:
            rows.setdefault(basis, []).append(row)
    yield {"mode": mode, "code": code, "seconds": seconds, "size": size, "sizes": sizes, "envelope": envelope,
           "envelope_path": envelope_path, "rows": rows, "reply_carries_field": reply_carries_field,
           "redaction": redaction}
    envelope_path.unlink()


BLOCKING = {"blocking", "error", "fatal"}


def test_nothing_is_refused(solved):
    """No case and no combination of the full document is refused (exit criterion 1). The published statuses are
    printed (pytest -s), not asserted beyond solved and not withheld."""
    envelope = solved["envelope"]
    refused = [(d.get("code"), d.get("message")) for d in envelope["diagnostics"] if d.get("severity") in BLOCKING]
    assert not refused, refused
    assert solved["code"] == 0
    assert envelope["status"]["mechanics"] == "MECHANICS_SOLVED"
    quality = {q["basis_ref"]["ref_id"]: q for q in envelope["numerical_quality"]["cases"]}
    assert set(quality) == set(CASES)
    assert set(solved["rows"]) >= set(CASES) | set(COMBINATIONS)
    gates = {c["combination_id"]: c["gate"] for c in envelope["contract_evidence"]["exact_combinations"]}
    assert sorted(gates) == sorted(COMBINATIONS) and not any(g["withheld"] for g in gates.values()), gates
    counts = {}
    for d in envelope["diagnostics"]:
        counts[(d["severity"], d["code"])] = counts.get((d["severity"], d["code"]), 0) + 1
    print(f"\n{solved['mode']}: {envelope['status']}, {solved['seconds']:.1f} s")
    for case, q in quality.items():
        print(f"  {case}: {q['structural_status']}, solve_quality {q['solve_quality']}, accuracy_evidence "
              f"{q['accuracy_evidence']}")
    for (severity, code), count in sorted(counts.items()):
        print(f"  {severity} {code} x{count}")


def test_w_of_the_added_cases_is_fresh_for_its_case(solved):
    """No SELF_WEIGHT_* finding: the solve's lineage check regenerates each applied self-weight primitive for its case
    and finds it fresh. Each added case records its 29 primitives as stored load sources."""
    envelope = solved["envelope"]
    assert not [d["code"] for d in envelope["diagnostics"] if d["code"].startswith("SELF_WEIGHT")]
    states = {s["load_case_id"]: s for s in envelope["contract_evidence"]["load_reference_states"]}
    cases = {c["id"]: c for c in MODEL["load_cases"]}
    for case in ("load:RS-WIN", "load:RS-EQX", "load:RS-EQY", "load:RS-EQZ"):
        stored = [c["source_id"] for c in states[case]["contributions"] if c.get("owner_kind") == "stored_primitive"]
        assert sorted(stored) == sorted(load["id"] for load in cases[case]["primitive_loads"]), case


def resultant(case_rows):
    nodes = {n["id"]: [n["position"][a] for a in "xyz"] for n in MODEL["nodes"]}
    at = {s["id"]: nodes[s["node"]] for s in MODEL["supports"]}
    actions = {}
    for row in case_rows:
        if row["kind"] == "support_reaction_component_v2":
            assert row["metadata"]["coordinate_system"] == "global", row["id"]
            actions.setdefault(row["entity_ref"], {})[row["metadata"]["component"]] = row["value"]
    assert set(actions) == set(at), sorted(set(actions) ^ set(at))
    force, moment = [0.0] * 3, [0.0] * 3
    for support, values in actions.items():
        f, m, r = [values[c] for c in FORCES], [values[c] for c in MOMENTS], at[support]
        lever = (r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0])
        for i in range(3):
            force[i] += f[i]
            moment[i] += m[i] + lever[i]
    scales = (max(abs(v[c]) for v in actions.values() for c in FORCES),
              max(abs(v[c]) for v in actions.values() for c in MOMENTS))
    return force, moment, scales


def check(label, observed, expected, scale, failures, record):
    for i, (o, e) in enumerate(zip(observed, expected)):
        if e != 0.0:
            error = abs(o - e) / abs(e)
            record["relative"] = max(record.get("relative", 0.0), error)
            if error > RELATIVE:
                failures.append(f"{label}[{i}]: observed {o!r}, expected {e!r}, relative {error:.3e}")
        else:
            ratio = abs(o) / scale
            record["zero"] = max(record.get("zero", 0.0), ratio)
            if ratio > RELATIVE:
                failures.append(f"{label}[{i}]: observed {o!r} for zero, |obs|/zero_scale {ratio:.3e}")


def values(records):
    return [r["value"] for r in records]


def test_eq1_eq2_each_case_s_resultant_eq5_and_eq6(solved):
    """EQ-1, EQ-2 (the five cases §9.2 names) and each of the nine cases' reaction resultant against
    reference_system_full; EQ-5 (RS-dSAM self-equilibrated); EQ-6 against reference_system_full and against
    reference_system_pending_cases's expected_RS-d... entries. Criterion DEC-024/DEC-026 (1e-9 relative; a zero row
    at 1e-9 of its family's largest support action magnitude)."""
    full, pending = refs(), refs("reference_system_pending_cases")["key_values"]["full"]
    failures, report = [], {}
    for case, expected in full["case_resultants"].items():
        force, moment, (fs, ms) = resultant(solved["rows"][case])
        record = report.setdefault(case, {})
        check(f"{case} force", force, values(expected["support_action_force_N"]), fs, failures, record)
        check(f"{case} moment", moment, values(expected["support_action_moment_about_origin_N_m"]), ms, failures, record)
    for case in full["cases"]["eq1_eq2"]:
        key = full["key_values"]["RS-HYD" if case == "load:RS-HYD" else "operating"]
        force, moment, (fs, ms) = resultant(solved["rows"][case])
        record = report.setdefault(f"{case} EQ-1/EQ-2", {})
        check(f"EQ-1/EQ-2 {case} force", force, [0.0, 0.0, key["W_total_N"]["value"]], fs, failures, record)
        check(f"EQ-2 {case} moment", moment, values(key["reaction_moment_about_origin_N_m"]), ms, failures, record)
    force, moment, (fs, ms) = resultant(solved["rows"]["combination:RS-dSAM"])
    record = report.setdefault("EQ-5", {})
    check("EQ-5 RS-dSAM force", force, [0.0] * 3, fs, failures, record)
    check("EQ-5 RS-dSAM moment", moment, [0.0] * 3, ms, failures, record)
    for combination, expected in full["EQ-6"].items():
        name = combination.removeprefix("combination:RS-d")
        frozen = pending[f"RS-{name}"]
        force, moment, (fs, ms) = resultant(solved["rows"][combination])
        record = report.setdefault(f"{combination} EQ-6", {})
        for label, exp_f, exp_m in (
                ("reference_system_full", values(expected["support_action_force_N"]),
                 values(expected["support_action_moment_about_origin_N_m"])),
                ("reference_system_pending_cases", values(frozen[f"expected_RS-d{name}_reaction_force_resultant_N"]),
                 values(frozen[f"expected_RS-d{name}_reaction_moment_resultant_about_origin_N_m"]))):
            check(f"EQ-6 {combination} force ({label})", force, exp_f, fs, failures, record)
            check(f"EQ-6 {combination} moment ({label})", moment, exp_m, ms, failures, record)
    print(f"\n{solved['mode']} largest relative error and zero ratio:")
    for label, record in report.items():
        print(f"  {label}: {record.get('relative', 0.0):.2e}, {record.get('zero', 0.0):.2e}")
    assert not failures, failures


def rn_sqrt(q: Fraction) -> float:
    """The binary64 nearest sqrt(q), ties to even (q an exact non-negative rational)."""
    if q == 0:
        return 0.0
    x = math.sqrt(float(q))
    for _ in range(4):
        below, above = math.nextafter(x, 0.0), math.nextafter(x, math.inf)
        lo, hi = (Fraction(below) + Fraction(x)) / 2, (Fraction(x) + Fraction(above)) / 2
        if lo * lo < q < hi * hi:
            return x
        if q == lo * lo or q == hi * hi:  # a tie between x and a neighbour: the one with an even significand
            other = below if q == lo * lo else above
            return x if struct.unpack(">Q", struct.pack(">d", x))[0] % 2 == 0 else other
        x = below if q < lo * lo else above
    raise AssertionError(f"no correctly rounded square root found for {q}")


MAGNITUDES = {"displacement_magnitude": ("global_nodal_displacement_x", "global_nodal_displacement_y",
                                         "global_nodal_displacement_z"),
              "support_reaction_force_magnitude_v2": FORCES, "support_reaction_moment_magnitude_v2": MOMENTS}
NOT_SIGNED = {"combination_modulus_basis_record"} | set(MAGNITUDES)


def test_eq4_srss_and_absolute_sum_are_their_definitions_on_every_signed_row(solved):
    """EQ-4, exact: RS-EQ-SRSS = RN(sqrt(sum x^2)) and RS-EQ-ABS = RN(sum |x|) over the operand rows of RS-dEQX,
    RS-dEQY and RS-dEQZ, each the exact rational sum rounded once (DEL-05-02's definitions, as
    reference_system_pending_cases's README states them), and SRSS <= ABS. Magnitude rows are the norm of the
    combination's own combined components (EQ-3's rule), at 1e-9 relative. Both combinations publish a row for every
    signed operand row: none is withheld."""
    keyed = {}
    for basis in ("combination:RS-dEQX", "combination:RS-dEQY", "combination:RS-dEQZ", "combination:RS-EQ-SRSS",
                  "combination:RS-EQ-ABS"):
        rows = {}
        for row in solved["rows"][basis]:
            rows.setdefault(row_key(row), []).append(row)
        keyed[basis] = rows
    operands = [keyed[f"combination:RS-dEQ{a}"] for a in "XYZ"]
    srss, absolute = keyed["combination:RS-EQ-SRSS"], keyed["combination:RS-EQ-ABS"]
    signed = {k for k in srss if k[0] not in NOT_SIGNED}
    assert signed == {k for k in absolute if k[0] not in NOT_SIGNED}
    for operand in operands:
        assert {k for k in operand if k[0] not in NOT_SIGNED} == signed
    failures, exact = [], 0
    for key in sorted(signed):
        xs = [operand[key][0]["value"] for operand in operands]
        assert all(len(operand[key]) == 1 for operand in operands) and len(srss[key]) == len(absolute[key]) == 1, key
        want_srss = rn_sqrt(sum(Fraction(x) ** 2 for x in xs))
        want_abs = float(sum(Fraction(abs(x)) for x in xs))
        got_srss, got_abs = srss[key][0]["value"], absolute[key][0]["value"]
        if (got_srss, got_abs) != (want_srss, want_abs) or got_srss > got_abs:
            failures.append(f"{srss[key][0]['id']}: SRSS {got_srss!r} (want {want_srss!r}), ABS {got_abs!r} "
                            f"(want {want_abs!r})")
        else:
            exact += 1
    worst = 0.0
    for rows in (srss, absolute):
        own = {}
        for key, found in rows.items():
            if key[0] == "support_reaction_component_v2":
                own.setdefault(key[2], {})[key[4]] = found[0]["value"]
        for key, found in rows.items():
            if key[0] not in MAGNITUDES:
                continue
            if key[0] == "displacement_magnitude":
                parts = [rows[(p, key[1], key[2], "node", f"nodal_displacement_{p[-1]}", "global", "")][0]["value"]
                         for p in MAGNITUDES[key[0]]]
            else:
                parts = [own[key[2]][c] for c in MAGNITUDES[key[0]]]
            norm = math.sqrt(sum(p * p for p in parts))
            error = abs(found[0]["value"] - norm) / norm if norm else abs(found[0]["value"])
            worst = max(worst, error)
            if error > RELATIVE:
                failures.append(f"{found[0]['id']}: magnitude {found[0]['value']!r}, norm of its components {norm!r}")
    print(f"\n{solved['mode']} EQ-4: {exact} of {len(signed)} signed rows exactly their definitions; magnitude rows "
          f"within {worst:.2e} of their own components' norm")
    assert not failures, failures[:20]


# Case rows that are not signed component rows (maxima, extremes, intensified measures, solver records and the
# nonlinear supports' loop records), as tests/test_reference_system_fixture.py lists them for EQ-3, with the friction
# support's derived normal reaction, a loop record RS-FR1 adds here. The product combines none of them.
NOT_COMPONENT_ROWS = {
    "branch_intensified_bending_stress_v1", "curved_bend_directional_intensified_bending_maximum_v1",
    "curved_bend_directional_intensified_bending_stress_v1", "element_local_normal_stress_extreme",
    "element_local_transverse_shear_stress_maximum", "pipe_elastic_normal_stress_maximum_v2", "linear_solver_mode_basis",
    "nonlinear_support_active_set_state_code", "nonlinear_support_active_set_iteration_count",
    "nonlinear_support_active_set_final_residual_count", "nonlinear_support_active_set_converged_flag",
    "nonlinear_support_free_dof_work_residual", "nonlinear_support_observed_free_dof_force_residual",
    "nonlinear_support_observed_free_dof_moment_residual", "nonlinear_support_final_displacement",
    "nonlinear_support_final_reaction", "nonlinear_support_observed_max_force_reaction_delta",
    "nonlinear_support_observed_max_moment_reaction_delta", "nonlinear_support_observed_max_translation_delta",
    "nonlinear_support_observed_max_rotation_delta", "nonlinear_support_friction_normal_reaction_derived"}
WITHHELD_KINDS = {"connector_tie_rod_force_v1"}  # by name, the connector's rods sharing one key


def test_eq3_expansion_equals_rs_ope_ref_minus_sustained_on_every_component_row(solved):
    """EQ-3 on the full document (spec §8.2, §9.2), as the fixture's test checks it on the fixture: on every published
    signed component row RS-EXP equals RS-OPE-REF - RS-SUS; magnitude rows are the norm of the combined components; the
    tie-rod rows the combination withholds are excluded and named in its LOAD_COMBINATION_ROW_WITHHELD diagnostic. An
    exact identity between published rows, at the DEC-024/DEC-026 criterion; it establishes the combination's algebra
    and nothing about either solve."""
    combination = next(c for c in MODEL["combinations"] if c["id"] == "combination:RS-EXP")
    assert (combination["minuend_id"], combination["subtrahend_id"]) == ("load:RS-OPE-REF", "load:RS-SUS")
    keyed = {}
    for basis in ("load:RS-OPE-REF", "load:RS-SUS", "combination:RS-EXP"):
        rows = {}
        for row in solved["rows"][basis]:
            rows.setdefault(row_key(row), []).append(row)
        keyed[basis] = rows
    minuend, sus = keyed["load:RS-OPE-REF"], keyed["load:RS-SUS"]
    exp = {k: v for k, v in keyed["combination:RS-EXP"].items() if k[0] != "combination_modulus_basis_record"}
    case_keys = {k for k in minuend if k[0] not in NOT_COMPONENT_ROWS}
    assert case_keys == {k for k in sus if k[0] not in NOT_COMPONENT_ROWS}
    withheld = {k for k in case_keys if k[0] in WITHHELD_KINDS}
    assert withheld and all(len(minuend[k]) > 1 for k in withheld)
    assert set(exp) == case_keys - withheld, sorted(set(exp) ^ (case_keys - withheld))[:10]
    message = next(d["message"] for d in solved["envelope"]["diagnostics"]
                   if d["code"] == "LOAD_COMBINATION_ROW_WITHHELD" and d["affected_refs"][0] == "combination:RS-EXP")
    withheld_ids = sorted(row["id"] for k in withheld for row in minuend[k])
    assert all(row_id.removeprefix("result:") in message for row_id in withheld_ids), (withheld_ids, message)
    expected = {}
    for key, rows in exp.items():
        assert len(rows) == 1 and len(minuend[key]) == 1 and len(sus[key]) == 1, key
        if key[0] not in MAGNITUDES:
            expected[key] = minuend[key][0]["value"] - sus[key][0]["value"]
    for key in exp:
        if key[0] == "displacement_magnitude":
            parts = [exp[(p, key[1], key[2], "node", f"nodal_displacement_{p[-1]}", "global", "")][0]["value"]
                     for p in MAGNITUDES[key[0]]]
            expected[key] = math.sqrt(sum(v * v for v in parts))
        elif key[0] in MAGNITUDES:
            parts = [exp[("support_reaction_component_v2", key[1], key[2], key[3], c, key[5], key[6])][0]["value"]
                     for c in MAGNITUDES[key[0]]]
            expected[key] = math.sqrt(sum(v * v for v in parts))
    scales = {}
    for key, value in expected.items():
        scales[key[1]] = max(scales.get(key[1], 0.0), abs(value))
    failures, record = [], {}
    for key, rows in sorted(exp.items()):
        check(f"EQ-3 {rows[0]['id']}", [rows[0]["value"]], [expected[key]], scales[key[1]], failures, record)
    print(f"\n{solved['mode']} EQ-3: {len(exp)} rows, withheld {len(withheld_ids)}; largest relative "
          f"{record.get('relative', 0.0):.2e}, zero ratio {record.get('zero', 0.0):.2e}")
    assert not failures, failures[:20]


def test_kr04_support_states_are_published_and_reported(solved):
    """KR-04: each nonlinear support publishes one state row in each case, read from its `final_state` metadata.
    The states are reported (pytest -s), not asserted: none has an expected value here, and in this document the
    springs act from zero load."""
    print(f"\n{solved['mode']} KR-04 (state; RS-FR1 Fx and RS-FR1V Fz in N):")
    for case in CASES:
        states, forces = {}, {}
        for row in solved["rows"][case]:
            if row["kind"] == "nonlinear_support_active_set_state_code" and row["entity_ref"] in NONLINEAR:
                states.setdefault(row["entity_ref"], []).append(
                    re.search(r"final_state=(\w+)", row["metadata"]["basis"]).group(1))
            if row["kind"] == "support_reaction_component_v2" and (row["entity_ref"], row["metadata"]["component"]) in {
                    ("support:RS-FR1", "Fx"), ("support:RS-FR1V", "Fz")}:
                forces[row["entity_ref"]] = row["value"]
        assert {k: len(v) for k, v in states.items()} == {s: 1 for s in NONLINEAR}, (case, states)
        print(f"  {case}: " + ", ".join(f"{s.removeprefix('support:')} {states[s][0]}" for s in NONLINEAR)
              + f"; RS-FR1 Fx {forces['support:RS-FR1']:.2f}, RS-FR1V Fz {forces['support:RS-FR1V']:.2f}")


def test_the_result_size_is_reported_by_case_and_by_table_family(solved):
    """The compact mechanics envelope's bytes, the measure the desktop compares with its 64 MiB limit, attributed once
    each (tests/reference_system_full_measure.py). Reported (pytest -s); only the attribution is asserted."""
    sizes = solved["sizes"]
    assert sizes["total_bytes"] == solved["size"] == os.path.getsize(solved["envelope_path"])
    assert sum(sizes["results_bytes_by_basis"].values()) + 2 == sizes["top_level_member_bytes"]["results"]
    assert sum(sizes["results_bytes_by_kind"].values()) == sum(sizes["results_bytes_by_basis"].values())
    assert solved["redaction"] == {"blocked": "false", "redacted_count": "0", "omitted_count": "0"}
    mib = 1 << 20
    print(f"\n{solved['mode']}: {sizes['total_bytes']:,} bytes ({sizes['total_bytes'] / mib:.2f} MiB), "
          f"{sizes['result_rows']:,} rows")
    for member, size in sorted(sizes["top_level_member_bytes"].items(), key=lambda kv: -kv[1])[:4]:
        print(f"  {member}: {size:,}")
    for basis in CASES + COMBINATIONS:
        rows, evidence = sizes["results_bytes_by_basis"].get(basis, 0), sizes["contract_evidence_case_element_bytes"].get(basis, 0)
        print(f"  {basis}: rows {rows:,}, evidence {evidence:,}, {(rows + evidence) / mib:.2f} MiB")
    for kind, size in sorted(sizes["results_bytes_by_kind"].items(), key=lambda kv: -kv[1])[:12]:
        print(f"  {kind}: {size:,}")


# -- (d) exit criterion 18 --------------------------------------------------------------------------------------------
def read(reader, payload):
    done = subprocess.run([runner(), "read", reader, "--input", "-"], input=json.dumps(payload), capture_output=True,
                          text=True, check=False)
    assert done.returncode in (0, 1), (reader, done.returncode, done.stderr)
    verdict = json.loads(done.stdout)
    assert (verdict["artifact"], verdict["reader"]) == ("openpipestress.result_reader_verdict", reader)
    return done.returncode, verdict["outcome"]


def test_criterion_18_the_dispatch_verdict_carries_the_field(solved):
    """The dispatch verdict's standing carries the bound as not verified. It covers the whole result, every case of
    the model together: it is not a per-case verdict."""
    code, outcome = read("dispatch", {"source": solved["envelope"], "model": MODEL})
    assert code == 0 and outcome["ok"] and outcome["route"] == "pressure", outcome
    assert outcome["standing"]["integrity_bound"] == INTEGRITY_BOUND, outcome["standing"]
    print(f"\n{solved['mode']} dispatch standing: {outcome['standing']}")


@pytest.mark.xfail(strict=True, reason=f"the standing reader states a standing without the field: criterion 18, "
                                       f"\"{CRITERION_18}\"")
def test_criterion_18_the_standing_verdict_carries_the_field_for_each_case(solved):
    missing = []
    for case in CASES:
        _, outcome = read("standing", {"source": solved["envelope"],
                                       "requested_basis_refs": [{"ref_type": "load_case", "ref_id": case}]})
        if outcome.get("integrity_bound") != INTEGRITY_BOUND:
            missing.append((case, sorted(outcome)))
    assert not missing, missing


def test_criterion_18_the_other_readers_and_the_result_document_are_recorded(solved):
    """Recorded, with nothing asserted about the field (the module docstring gives Agent 0's ruling on each):
    classification-summary and row-semantics report facts about rows; pressure and rule-binding are admissions, which
    assert no bound; the result document (the runner's solve reply) carries no status by decision; pressure-transport
    refuses this source with SOURCE_PRESSURE_TRANSPORT_UNSUPPORTED and an empty detail. No limitation or scope names
    that refusal, and it is reached headless only."""
    envelope = solved["envelope"]
    row = next(r for r in envelope["results"] if r["kind"] == "support_reaction_component_v2")
    calls = {
        "classification-summary (facts about rows)": ("classification-summary", {"source": envelope}),
        "row-semantics (facts about rows)": ("row-semantics", {"row": row, "source": envelope}),
        "pressure (an admission)": ("pressure", {"source": envelope, "model": MODEL}),
        "rule-binding (an admission)": ("rule-binding", {"envelope": envelope, "row": row}),
        "pressure-transport (a refusal, reached headless only)": ("pressure-transport", {"source": envelope}),
    }
    print(f"\n{solved['mode']} result document (the solve reply) names integrity_bound: {solved['reply_carries_field']} "
          "(no status in the result document, by decision)")
    print(f"{solved['mode']} other readers:")
    for label, (reader, payload) in calls.items():
        code, outcome = read(reader, payload)
        print(f"  {label}: exit {code}, members {sorted(outcome)}, error {outcome.get('error')}")
    code, outcome = read("pressure-transport", {"source": envelope})
    assert (code, outcome) == (1, {"ok": False, "error": {"code": "SOURCE_PRESSURE_TRANSPORT_UNSUPPORTED", "detail": None}})
