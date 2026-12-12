"""Check each carried package in the mode stated by its own generators."""

import csv
import hashlib
import json
from itertools import zip_longest
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
REFERENCES = Path("validation/references")
TWIN = Path("core/product_physics/tests/fixtures/pressure_reference/SOURCE_ODWALL_EXPECTATIONS.json")
TWIN_SHA256 = "7e51ecb3c7eca573194ce60222f2e2e7422b817be7aacad9a2a5e79102801ab1"

# Explicit entry points. A missing script or a new carried package must fail.
# Most generators check by default. Never select --write or --check-live.
CHECKS = {
    "annular_bend_elasticity": ("generators/annular_reference.py",),
    "demo_friction_reversal_preload": ("generators/demo_friction_preload_reference.py --check",),
    "exact_difference_basis": ("generators/exact_difference_basis_reference.py",),
    "exact_difference_basis_completed": ("generators/exact_difference_basis_completed_reference.py",),
    "exact_load_state_equivalent_static": ("generators/exact_load_state_reference.py",),
    "exact_load_state_generated_interactions": ("generators/generated_interactions_reference.py",),
    "friction_lift_off_normal": ("generators/friction_lift_off_normal_reference.py",),
    "friction_one_way_normal": ("generators/friction_one_way_normal_reference.py",),
    "hanger_sizing": (
        "generate_ex_sizing.py --check",
        "generate_preload.py --check",
        "generate_preload_directed.py --check",
        "generate_r125.py --check",
        "generate_r3.py --check",
    ),
    "hydrostatic_test": ("generators/hydrostatic_test_reference.py",),
    "kd5_gap": ("generators/kd5_gap_reference.py",),
    "kd5_nonlinear": ("reference.py",),
    "kd5_nonlinear_preload": ("reference_preload.py --check",),
    "op1b_difference_basis": ("generators/op1b_reference.py",),
    "reference_system": ("generators/rs_reference.py",),
    "reference_system_arrangement": ("generators/rs_arrangement_reference.py",),
    "reference_system_full": ("generators/rs_full_reference.py",),
    "reference_system_generated_loads": ("generators/rsgl_reference.py",),
    "reference_system_generated_loads_r2": ("generators/rsgl_reference.py",),
    "reference_system_ope_ref": ("generators/rs_ope_ref_reference.py",),
    "reference_system_pending_cases": ("generators/rs_pending_reference.py",),
    "reference_system_r1_ce": ("generators/rs_r1_ce_reference.py",),
    "rt_a3_constant_effort": ("generators/rt_a3_constant_effort_reference.py --check",),
    "rt_a3_friction_pressure": ("generators/rt_a3_friction_pressure_reference.py",),
    "rt_a3_nonlinear": ("generators/rt_a3_nonlinear_reference.py --check",),
    "rt_a3_reducer": ("generators/rt_a3_reducer_reference.py --check",),
    "rt_a3_reducer_2b": ("generators/rt_a3_2b_reference.py --check",),
    "rt_a3_s6": ("generators/rt_a3_s6_reference.py --pressure-elongation all",),
    "rt_a3_tee": ("generators/rt_a3_tee_reference.py --check",),
    "rt_a4_combinations": (
        "generators/rt_a4_reference.py",
        "v5/generators/rt_a4_v5_reference.py",
    ),
    "rt_g5_s2_conditions": ("generators/rt_g5_s2_reference.py",),
    "seismic_component_weight": ("generators/scw_reference.py",),
    "shared_dof_supports": ("generators/shared_dof_supports_reference.py",),
    "skew_restraints": ("generators/skew_reference.py",),
    "snubber_static": ("generators/snubber_static_reference.py",),
    "t4_i12_preload": ("generators/u3_preload_reference.py --check",),
    "t4_i7": ("_run_records/u2_generate.py --check",),
    "t4_u4a": ("u4a_generate.py --pressure-elongation all",),
    "t4_u4b": ("generators/u4b_reference.py",),
    "t4_u5a": ("generators/u5a_reference.py --pressure-elongation all",),
    "t4_u5b": ("generators/u5b_reference.py",),
    "t4_u6": ("generators/u6_reference.py --pressure-elongation all",),
    "t4_u8": ("generators/u8_reference.py --pressure-elongation all",),
    "w15_component_weight": ("generators/w15b_reference.py",),
    "w15_rigid_scaling": ("generators/w15_reference.py",),
    "w15c_eccentric_reducer": ("generators/w15c_reference.py",),
    "w16_exact_combinations": ("generators/w16b_reference.py",),
    "w16_exact_equivalent_static": ("generators/w16c_reference.py",),
    "w16_imposed_motion": ("generators/w16_reference.py",),
    "w16_nonlinear_motion": ("generators/w16_nl_reference.py",),
    "w16_nonlinear_motion_preload": ("generators/w16_nl_preload_reference.py --check",),
    "w16_timoshenko_partial_wind": ("generators/w16t_reference.py",),
    "w9_benchmarks": ("generators/w9_reference.py",),
}


def run(root, cwd, script, *args):
    options = ["-I", "-B"]
    # The annular package alone needs its pinned NumPy and SciPy.
    if cwd.name != "annular_bend_elasticity":
        options.append("-S")
    wrapper = Path(__file__).with_name("_run.py")
    process = subprocess.run(
        [sys.executable, *options, wrapper, root, script, *args],
        cwd=cwd, capture_output=True,
    )
    if process.returncode:
        details = (process.stdout + process.stderr).decode(errors="replace")
        raise ValueError(f"{script} exited {process.returncode}\n{details[-2000:]}")
    return process.stdout


def compare(file, data):
    if file.read_bytes() != data:
        raise ValueError(f"{file} differs from generator output")


def tranche_one(root, work, name):
    # reference_system_r1_ce/README.md specifies these original basis files.
    # Today's fixture contains the reducer and a revised specification.
    basis = root / REFERENCES / "reference_system_r1_ce/tranche1_basis"
    fixture = work / "fixtures/reference_system"
    fixture.mkdir(parents=True)
    shutil.copyfile(basis / "reference_system_inputs.json", fixture / "reference_system.json")
    shutil.copyfile(basis / "SPECIFICATION.md.txt", fixture / "SPECIFICATION.md")
    for package in {"reference_system", name}:
        shutil.copytree(root / REFERENCES / package, work / REFERENCES / package)


def inplace(root, package, work):
    # These two scripts overwrite a file beside themselves. Do not even seed
    # the output in the temporary tree: a generator doing nothing must fail.
    if package.name == "t3_r1":
        relative, script, output = "REFERENCES", "references.py", "references.json"
    else:
        relative, script, output = ".", "o13_fk_references.py", "o13_fk_references.txt"
    source = package / relative
    copy = work / REFERENCES / package.name / relative
    copy.mkdir(parents=True)
    shutil.copyfile(source / script, copy / script)
    if package.name == "t4_o13":
        shutil.copyfile(source / "o13_candidates.json", copy / "o13_candidates.json")
    run(work, copy, script)
    compare(source / output, (copy / output).read_bytes())


def rebuilt(root, package, work):
    output = work / "rebuilt_reference_cases.json"
    run(root, package, "_run_records/derive_rebuilt_references.py", root / TWIN, output)
    compare(package / output.name, output.read_bytes())
    run(root, package, "_run_records/check_reference_json.py", output)


def joint(root, package, work):
    first, second = work / "first.json", work / "u3_reference_cases.json"
    run(root, package, "generators/u3_reference.py", first)
    run(root, package, "generators/u3_round02.py", first, second)
    compare(package / second.name, second.read_bytes())


def compare_arc(file, data):
    expected = file.read_bytes()
    if data == expected:
        return
    # The angle precedes the inputs in the file. Report a changed chord
    # first even when it has also changed the angle and the quadrature.
    before = expected.splitlines(keepends=True)
    after = data.splitlines(keepends=True)
    case = "header"
    for index, (old, new) in enumerate(zip_longest(before, after, fillvalue=b"")):
        if old.startswith(b"case "):
            case = old.decode(errors="replace").strip()
        if old == new:
            continue
        if old.startswith(b"phi ") and index + 1 < min(len(before), len(after)):
            if before[index + 1] != after[index + 1]:
                old, new = before[index + 1], after[index + 1]
        if old.startswith(b"args ") and new.startswith(b"args "):
            for i, (a, b) in enumerate(zip_longest(old.split()[1:], new.split()[1:])):
                if a != b:
                    raise ValueError(f"{file.name} {case} args[{i}] differs: frozen {a!r}, generated {b!r}")
        raise ValueError(f"{file.name} {case} differs: frozen {old!r}, generated {new!r}")
    raise ValueError(f"{file.name} differs from generator output")


def compare_fields(expected, actual, path):
    if expected == actual:
        return
    if isinstance(expected, dict) and isinstance(actual, dict):
        if expected.keys() != actual.keys():
            raise ValueError(f"{path} fields differ: {sorted(expected.keys() ^ actual.keys())}")
        for key in expected:
            compare_fields(expected[key], actual[key], f"{path}.{key}")
    if isinstance(expected, list) and isinstance(actual, list):
        if len(expected) != len(actual):
            raise ValueError(f"{path} lengths differ: frozen {len(expected)}, generated {len(actual)}")
        for i, (old, new) in enumerate(zip(expected, actual)):
            label = old.get("id", old.get("angle_label", i)) if isinstance(old, dict) else i
            compare_fields(old, new, f"{path}[{label}]")
    raise ValueError(f"{path} differs: frozen {expected!r}, generated {actual!r}")


def arc_loads(root, package, work):
    # The classification carries the load vector and excludes the certificate pins.
    data = run(root, package, "t4_i17_arc_refs.py", "_run_records/rv129_ref.py")
    compare_arc(package / "arc_load_references.txt", data)


def check_kd5_archive(package):
    # The original V1 and D1 modules are unavailable. Check consistency
    # between the two archived reports, separately from regenerating the
    # physical displacements and from the history check on both files.
    folder = package / "kd5_models"
    report = json.loads((folder / "kd5_models_comparison.json").read_bytes())
    rows = [("compare", row) for row in report["u_int_vs_t4_i6_frozen"]]
    rows.extend(report["frame_emulation"].items())
    data = "".join(f"{label} {json.dumps(row)}\n" for label, row in rows)
    if data.encode() != (folder / "kd5_models.stdout.txt").read_bytes():
        raise ValueError("KD5 comparison archives disagree")


def curved(root, package, work):
    check_kd5_archive(package)
    for directory in (package, package / "round_01"):
        for line in (directory / "SHA256SUMS").read_text().splitlines():
            digest, path = line.split()
            if hashlib.sha256((directory / path).read_bytes()).hexdigest() != digest:
                raise ValueError(f"{directory / path} fails its frozen digest")
    for script in ("t4_i14_l30_matrix", "t4_i15_short_arc_matrices"):
        compare(package / (script + ".stdout.txt"), run(root, package, script + ".py", "_run_records"))
    output = work / "u1.json"
    run(root, package, "_run_records/freeze_u1.py", output)
    expected = json.loads((package / "u1_reference_cases.json").read_bytes())
    actual = json.loads(output.read_bytes())
    compare_fields(expected["cases"], actual["cases"], "u1_reference_cases.json cases")

    # Each repair script writes its part beside itself. Recreate the archived
    # relative path to round 00, as documented in the package README.
    copy = work / REFERENCES / package.name
    records = copy / "round_01/_run_records"
    shutil.copytree(package / "round_01/_run_records", records)
    (records / "parts").mkdir()
    (records / "rerun00").mkdir()
    shutil.copyfile(package / "_run_records/curved_ref.py", records / "rerun00/curved_ref.py")
    for script in ("i1_curved122", "i4_k1", "i5_o4", "i6_p4", "i8_acceptance"):
        args = [package / "u1_reference_cases.json"] if script in ("i4_k1", "i6_p4") else []
        run(work, records, script + ".py", *args)
    repair = json.loads((package / "round_01/u1_reference_cases_r01.json").read_bytes())
    p4 = json.loads((records / "parts/i6_p4.json").read_bytes())
    compare_fields(repair["p4_diag_scaled"], p4["p4_diag_scaled"], "P4")
    run(work, records, Path(__file__).with_name("_curved.py"), package)


REGENERATE = {
    "t3_r1": inplace,
    "t4_i6": curved,
    "t4_i8": rebuilt,
    "t4_i9": arc_loads,
    "t4_i12": joint,
    "t4_o13": inplace,
}


def packages(root):
    classification = root.parents[1] / "execution/_Decomposition/ReferenceClassification.csv"
    with classification.open(encoding="utf-8", newline="") as stream:
        carried = [
            Path(row["Location"]).name for row in csv.DictReader(stream)
            if Path(row["Location"]).parent == REFERENCES and row["CON02"].startswith("carries")
        ]
    catalog = CHECKS.keys() | REGENERATE.keys()
    if len(carried) != len(catalog) or set(carried) != catalog:
        raise ValueError(f"classification differs from generator catalog: {set(carried) ^ catalog}")
    return carried


def check_fixture(root=ROOT):
    # Only the historical source consumes the frozen self-weight capture.
    # VER-005 checks the translated model separately.
    fixture = root / "fixtures/reference_system"
    run(root, fixture, "generate_reference_system.py", "--check", "--pressure-elongation", "all")


def check_package(name, root=ROOT):
    try:
        if name in ("t4_i8", "t4_u8"):
            if hashlib.sha256((root / TWIN).read_bytes()).hexdigest() != TWIN_SHA256:
                raise ValueError(f"{TWIN} differs from the frozen input")
        with TemporaryDirectory() as tmp:
            work = Path(tmp).resolve()
            if name in ("reference_system", "reference_system_pending_cases"):
                tranche_one(root, work, name)
                root = work
            package = root / REFERENCES / name
            if name in REGENERATE:
                REGENERATE[name](root, package, work)
            else:
                for command in CHECKS[name]:
                    script, *args = command.split()
                    cwd = package / "v5" if script.startswith("v5/") else package
                    run(root, cwd, package / script, *args)
    except (KeyError, OSError, ValueError) as error:
        raise ValueError(f"{name}: {error}") from error
