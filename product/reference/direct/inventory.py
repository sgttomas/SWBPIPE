"""Enumerate direct fixtures without building or running a product part.

Run this file to stream one JSON object per fixture. Paths start in
product/reference. A selector is a Rust fixture builder, a JSON path or a
one-based line. No row represents a request or records a comparison result.
"""

from dataclasses import asdict, dataclass
import json
from pathlib import Path
import re
import struct


REFERENCE = Path(__file__).resolve().parents[1]
ROBUST = "validation/benchmarks/numerical_robustness/cases"
MATRIX = "CurvedBendMacroElement::global_stiffness"
VECTOR = "CurvedBendMacroElement::consistent_uniform_nodal_loads"
SOLVE = "solve_sparse_structural"
DIRECTIONAL = "binary64_model refuses directional springs before the solve"
P4 = ("Form the element. P1 row-relative rigid residual <= 1e-11, "
      "P4 |dKij| <= 1e-9 max|Kref| and P4d |dKij| <= 1e-9 sqrt(Kii Kjj)")
FALLBACK = "CON-02 for quantities formed without a solve where no criterion is stated"


@dataclass(frozen=True)
class Fixture:
    source: str
    selector: str
    name: str
    entry: str
    expected: str
    criterion: str
    obstacles: tuple = ()
    directional_springs: tuple = ()
    model_sha256: str = ""
    k4src_sha256: str = ""
    parity_only: bool = False  # Historical sparse/dense coverage. No R1 comparison.
    hand_sections: tuple = ()
    translations_m: tuple = ()
    payload: str = ""


def robustness(read, files):
    """Join generated inputs by identity, never by order or family count."""
    large = {}
    for line in read(f"{ROBUST}/large_models.sha256").splitlines():
        model_hash, source_hash, name = line.split()
        if name in large:
            raise ValueError(f"{name}: duplicate generated identity")
        large[name] = (model_hash, source_hash)
    outside = {row["case"] for row in json.loads(read(f"{ROBUST}/absolute_range_rows.json"))}
    for path in sorted(files):
        for number, line in enumerate(read(path).splitlines(), 1):
            case = json.loads(line)
            name, model = case["id"], case["model"]
            springs = ()
            parity = False
            obstacles = []
            if model is None:
                pair = case["model_sha256"], case["k4src_sha256"]
                if case["family"] != "RF-LARGE" or large.pop(name, None) != pair:
                    raise ValueError(f"{name}: wrong generated identity in large_models.sha256")
                obstacles.append("generate input with gen_vk_cases.py --large and verify both hashes")
            else:
                springs = tuple(s[0] for s in model["springs"] if s[4] is None)
                if springs:
                    obstacles.append(DIRECTIONAL)
                parity = case["family"] == "RF-LARGE" or (
                    case["family"] == "RF-MECH" and len(model["members"]) <= 100
                )
            if bool(springs) != case["needs_directional_spring"]:
                raise ValueError(f"{name}: directional spring flag differs from the input")
            if name in outside:
                obstacles.append("expected values outside binary64 range in absolute_range_rows.json")
            if name in ("RF-RANGE-THIN-A", "RF-RANGE-THIN-B"):
                obstacles.append("extreme stiffness ratio in expected_unresolved.json")
            yield Fixture(
                path, str(number), name, SOLVE,
                "R1 refusal" if case["refuse"] else
                f"R1 rows ({len(case['rows'])}, {case['basis']}, {case['units']})",
                "mechanism refusal" if case["refuse"] else "CON-02",
                tuple(obstacles), springs, case.get("model_sha256", ""), case["k4src_sha256"], parity,
            )
    if large:
        raise ValueError(f"generated identities without cases: {sorted(large)}")


# The fixture_inventory builders produce expectations. These routines take
# the actual measurements for fixtures outside fixture_observations.
MECHANICS_ENTRIES = {
    "portal_frame_sway": "solve_portal_frame_sway",
    "branch_assembly": "solve_branch_assembly_benchmark",
    "tp_phys_015a_canonical_solve_result_envelope": "tp_phys_015a_canonical_solve_result_envelope",
    "fixed_fixed_thermal": "solve_fixed_fixed_thermal_restraint_force",
}


def benchmarks(read, package):
    path = f"validation/benchmarks/{package}/src/lib.rs"
    source = read(path)
    tp_phys = json.loads(Path(__file__).with_name("tp_phys.json").read_text(encoding="utf-8"))
    for builder, body in re.findall(r"^pub fn (\w+_fixture)\((.*?)^}", source, re.M | re.S):
        fixture = re.search(r'fixture_id:\s*"([^"]+)"', body)
        if not fixture:
            continue
        name = fixture[1]
        note = re.search(r'"(validation/hand_calcs/[^"]+\.md)"', body)[1]
        obstacles = ()
        hand_sections = ()
        payload = ""
        if package == "nonlinear":
            if "expected_final_states:" in body:
                entry = "solve_active_set_frame"
                criterion = "CON-02 and expected_final_states"
                if builder == "assembled_multi_dof_multi_support_observation_fixture":
                    obstacles = ("observation only, retain expected states and values, "
                                 "no independent accuracy claim from measured iterations",)
            else:
                entry = "evaluate_active_set_iteration"
                criterion = "expected_states and expected_changed_supports"
        else:
            stem = builder.removesuffix("_fixture")
            if stem in MECHANICS_ENTRIES:
                entry = MECHANICS_ENTRIES[stem]
            elif f'"{name}" =>' in source[source.index("pub fn fixture_observations"):].split("\n}")[0]:
                entry = "fixture_observations"
            elif f"fn solve_{stem}(" in source:
                entry = f"solve_{stem}"
            else:
                entry = f"solve_{stem}_integration"
            criterion = "CON-02 for solves, retain stated non-solve criteria"
            if stem == "cantilever_tip_force":
                obstacles = ("fixture_observations uses P*L for fixed_end_moment_z, "
                             "recover the signed reaction via solve_cantilever_tip_force_fixed_end_moment",)
            elif stem == "fixed_fixed_thermal":
                criterion = "non-solve force via axial-effect preparation, free strain is reference arithmetic"
            elif stem == "portal_frame_sway":
                obstacles = ("no independent top_right_sway_x in the hand calculation",)
                criterion = "repeatability only"
            elif "let result = solve_" in body:
                obstacles = ("use hand calculation, Rust expected_values read the solve",)
            if name.startswith("MECH-TP-PHYS-"):
                number = name.split("-")[3]
                groups = tp_phys[number]
                if number in ("014", "015"):
                    payload = ("validation/benchmarks/mechanics/fixtures/"
                               "tp_phys_014_canonical_analytical_payload.json")
                hand_sections = tuple((q, section) for section, names in groups.items() for q in names)
                if "uncovered" in groups:
                    obstacles += ("hand note states zero blocking diagnostics only, "
                                  "export_validation_diagnostic_count includes all diagnostics",)
        if f"fn {entry}(" not in source and f"{entry}(&self.input)" not in source:
            raise ValueError(f"{name}: missing direct entry {entry}")
        yield Fixture(path, builder, name, entry, note, criterion, obstacles,
                      hand_sections=hand_sections, payload=payload)


def matrices(read):
    directory = "validation/references/t4_i6"
    base = f"{directory}/u1_reference_cases.json"
    repair = f"{directory}/round_01/u1_reference_cases_r01.json"
    first, second = json.loads(read(base)), json.loads(read(repair))
    for path, key, cases in (
        (base, "cases", first["cases"]),
        (repair, "acceptance_range_samples", second["acceptance_range_samples"]),
    ):
        for i, case in enumerate(cases):
            criteria = P4 + ", P3 bit-identical at every nodes_by_X, P5"
            if key == "cases":
                criteria += ", P2 cyclic permutation within 1e-12 max|Kref|"
            yield Fixture(path, f"{key}[{i}]", case["id"], MATRIX, "K_global", criteria,
                          translations_m=tuple(case["nodes_by_X"]))
    for i, case in enumerate(first["utm_controls_refused_today"]["cases"]):
        yield Fixture(base, f"utm_controls_refused_today.cases[{i}]", f"UTM-{i}",
                      MATRIX, "K_global", P4 + ", P5")
    for file in ("t4_i14_l30_matrix", "t4_i15_short_arc_matrices"):
        path = f"{directory}/{file}.stdout.txt"
        for i, line in enumerate(read(path).splitlines(), 1):
            if line.startswith(("arc ", "nominal ")):
                short = line.startswith("arc ")
                rule = P4 + ", P3 bit-identical at X=5e6 (short_arc_tests.rs)" if short else FALLBACK
                yield Fixture(path, str(i), line.split(" d ")[0], MATRIX, "12x12 matrix", rule,
                              translations_m=("0.0", "5000000.0") if short else ())

    # Keep the physical displacement witnesses distinct from the matrix
    # criteria. Repeated keys in round 01 identify the original witnesses.
    for path, data, key, expected in (
        (base, first, "t3_models", "u_int_new"),
        (base, first, "m31b_kill_and_mutant", "u_int"),
        (repair, second, "curved_true_positive_candidates", "u_int"),
        (repair, second, "k1f", "u_int"),
        (repair, second, "o4_kernel_test", "u_int_exact"),
        (repair, second, "acceptance_range_samples", "acc_model.u_int"),
    ):
        for i, row in enumerate(data[key]):
            obstacles = ()
            entry = "solve_assembled"
            if key == "o4_kernel_test":
                entry = "solve_structural_dense"
            if key == "t3_models":
                obstacles = ("kd5_models.py needs external modules for regeneration",)
                if row["model"].startswith(("review ", "RV5_", "PP_UTM_5")):
                    obstacles += ("full frame absent from kd5_models.py output",)
            yield Fixture(path, f"{key}[{i}]", row.get("id") or row["model"],
                          entry, expected, "CON-02", obstacles,
                          translations_m=tuple(row.get("nodes_by_X", ())))


def vectors(read):
    path = "validation/references/t4_i9/arc_load_references.txt"
    lines = read(path).splitlines()
    for i, line in enumerate(lines):
        if not line.startswith("case "):
            continue
        label = line[5:]
        # load_vector_tests.rs reads the leading term of each ref row.
        args = lines[i + 2].split()[1:]
        k = max(struct.unpack(">d", bytes.fromhex(word))[0] for word in args[15:17])
        if label.startswith("C-1 chord 0.3 m"):
            rule = "max|v-f|/max|f| <= 1e-13 (also in the 1e-12 set)"
        elif k <= 30 and not label.startswith("near pi"):
            rule = "max|v-f|/max|f| <= 1e-12 when formed (at least 50 across set)"
        else:
            rule = FALLBACK
        yield Fixture(path, str(i + 1), label, VECTOR, "ref 0..11", rule)


def inventory(root=REFERENCE):
    def read(path):
        return (root / path).read_text(encoding="utf-8")

    files = [p.relative_to(root).as_posix() for p in (root / ROBUST).glob("rf_*.jsonl")]
    yield from robustness(read, files)
    yield from benchmarks(read, "mechanics")
    yield from benchmarks(read, "nonlinear")
    yield from matrices(read)
    yield from vectors(read)


if __name__ == "__main__":
    for item in inventory():
        print(json.dumps(asdict(item)))
