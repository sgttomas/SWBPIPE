"""Re-evaluate the physical rows added to the two T4-I6 matrix archives.

The archived freeze_u1.py writes only the original 49 cases. Its supplement
has no standalone writer. Use the package's own curved_ref and the exact
part of r01_lib to evaluate those additional inputs. kd5_models.py writes
a Rust test, needs external modules and is only a source for model inputs.
The RV131 quadrature ratios require an unavailable comparison module. They
and the labelled emulations are outside the physical quantities checked here.
"""

from decimal import Decimal, getcontext
import json
import math
from pathlib import Path
import sys

# Run in the temporary round_01/_run_records directory with rerun00 in place.
sys.path.insert(0, str(Path.cwd()))
import r01_lib as ref  # noqa: E402


def require(actual, expected, label):
    if actual != expected:
        raise ValueError(f"{label} differs from the frozen reference")


def compare_solution(model, elements, springs, loads, free, expected):
    # Every case here is an unbranched chain with consecutive nodes.
    matrix = ref.assemble(len(elements) + 1, elements, springs)
    solution = ref.solve_exact(matrix, loads, free)
    require({str(i): ref.C.sci(v) for i, v in solution.items()}, expected, model)


def anchored(row):
    # Inputs only from the E1 and E6 generated test records at a47e75ffc9,
    # core/solver/nonlinear_integration/src/structural_adapter/kd5_models.rs
    # lines 64–71 and 75–82. Both ends are anchored, nodes run in order.
    if row["model"] == "E1":
        xy = [(0, 0), (1.5, 0), (3, 0), (4.5, 0), (6, 0),
              (6.3, .3), (6.3, 1.8), (6.3, 3.3), (6.3, 4.8), (6.3, 6.3)]
        springs = [14, 44]
        loads = dict.fromkeys(range(8, 51, 6), -1500.)
        loads[30] = 800.
    else:
        xy = [(0, 0), (3, 0), (6, 0), (9, 0), (9.3, .3), (9.3, 3), (9.6, 3.3),
              (11.1, 3.3), (12.6, 3.3), (12.9, 3), (12.9, .3), (13.2, 0),
              (16.2, 0), (19.2, 0), (22.2, 0)]
        springs = [8, 32, 44, 62, 74]
        loads = dict.fromkeys([8, 14, 20, 32, 44, 56, 74, 80], -1500.)
        loads[66] = 5000.
    xyz = [(x, y, 0.) for x, y in xy]
    section = ref.F122_SECTION
    bends = {tuple(b["member"]): b for b in row["regenerated_bend_inputs"]}
    elements = []
    for i, (start, end) in enumerate(zip(xyz, xyz[1:])):
        bend = bends.get((i, i + 1))
        if bend:
            matrix = ref.exact_element(start, end, bend["R"], bend["y_reference"])["K"]
        else:
            matrix = ref.C.frame_element(start, end, [0., 0., 1.],
                                         section["E"], section["G"], section["A"],
                                         section["I"], section["I"], section["J"])
        elements.append((i, i + 1, matrix))
    compare_solution(row["model"], elements, [(i, 2e5) for i in springs], loads,
                     range(6, 6 * (len(xyz) - 1)), row["u_int_new"])


def skew_tip(degrees):
    # Rotate the 0.3 m radius about (1, 2, 2)/3 in the skew plane of
    # CSKEW_30_N122. Check the construction against its recorded endpoint.
    angle = math.radians(degrees)
    unit = 1 / math.sqrt(2)
    normal = (0., unit, -unit)
    tangent = (4 / 3 * unit, -unit / 3, -unit / 3)
    return [0.3 * n + 0.3 * (t * math.sin(angle) - n * math.cos(angle))
            for t, n in zip(tangent, normal)]


def check_rv5_inputs(name, nodes, bend):
    # The original rv5_models.rs.txt is absent. Check each reconstructed
    # endpoint pair against the archived geometry before solving anything.
    center = list(map(Decimal, bend["old_centre"]))
    radius = Decimal(bend["R"])
    offsets = [[Decimal(v) - c for v, c in zip(node, center)] for node in nodes]
    a, b = map(ref.C.norm, offsets)
    require(ref.C.sci((a - b) / radius, 3), bend["old_radii_rel_mismatch"], name + " radii")
    require(ref.C.sci((a + b) / 2 - radius, 3), bend["old_mean_radius_minus_0.3"], name + " mean")
    if name.endswith("_PLANAR"):
        bow = [1., 0., 0.]  # member direction recorded by these two models
    else:
        midpoint = [(x + y) / 2 for x, y in zip(*offsets)]
        length = ref.C.norm(midpoint)
        bow = [float(v / length) for v in midpoint]
    require(bow, bend["y_reference"], name + " bow")


def cantilever(name, nodes, radius, bow, expected, kx=None):
    # kd5_models.py:183–203, 215–221. The CSKEW series has a soft
    # root and one moment with its original binary64 multiplication.
    matrix = ref.exact_element(*nodes, radius, bow)["K"]
    springs = [(3, kx or 1e6), (4, 1e6), (5, 1e6)]
    loads = {9: kx * 1e-6} if kx else {9: 1., 10: 1., 11: 1.}
    compare_solution(name, [(0, 1, matrix)], springs, loads, range(3, 12), expected)


def t3_models(rows):
    # kd5_models.py:311–345 and i2_cskew.py. Reconstruct RV5's named
    # cantilevers from the same families and the two explicit UTM nodes.
    origin = [0., 0., 0.]
    skew = [origin, [.3, 0., .3]]
    soft = {"CSKEW_8_5": 8.5, "CSKEW_9": 9., "CSKEW_10": 10.,
            "CSKEW_30_RADIUS_MISMATCH": 30., "RV5_CSKEW30_K30": 30.}
    planar = [origin, [.25980762113533157, .14999999999999997, 0.]]
    tip = [.14142135623730948, -.00693503541210147, -.06377564270655325]
    require(skew_tip(30), tip, "skew construction")
    by_name = {r["model"]: r for r in rows}
    geometry = {
        "CPLANAR_60": planar, "CSKEW_30_N122": [origin, tip],
        "PP_UTM_2": [[500000., 350000., 0.], [500000.010469849, 350000.0001827519, 0.]],
        "RV5_CANT90_PLANAR": [origin, [.3, .3, 0.]],
        "RV5_CANT60_PLANAR": planar,
        "RV5_CANT30_SKEW": [origin, tip],
        "RV5_CANT10_SKEW": [origin, skew_tip(10)],
        "RV5_PP_UTM": by_name["PP_UTM_5E6 (formation_check_runtime.rs:379)"]["nodes"],
    }
    require((len(by_name), len(rows)), (19, 19), "t3_models count")
    for row in rows:
        name = row["model"]
        if name in ("E1", "E6"):
            anchored(row)
        elif "nodes" in row:
            # The four PP rows state the radius and +y direction in source.
            cantilever(name, row["nodes"], .3, [0., 1., 0.], row["u_int_new"])
        else:
            nodes = skew if name in soft else geometry[name]
            bend, = row["regenerated_bend_inputs"]
            if name.startswith("RV5_"):
                check_rv5_inputs(name, nodes, bend)
            cantilever(name, nodes, bend["R"], bend["y_reference"], row["u_int_new"], soft.get(name))


def main(package):
    base = json.loads((package / "u1_reference_cases.json").read_bytes())
    repair = json.loads((package / "round_01/u1_reference_cases_r01.json").read_bytes())
    getcontext().prec = 110
    controls = base["utm_controls_refused_today"]["cases"]
    require(len(controls), 8, "UTM case count")
    require(len(base["m31b_kill_and_mutant"]), 32, "K1 case count")
    for i, row in enumerate(controls):
        element = ref.exact_element(row["x_i"], row["x_j"], row["R"], row["y_reference"])
        matrix = [[ref.C.sci(v) for v in line] for line in element["K"]]
        require(matrix, row["K_global"], f"UTM matrix {i}")
    for row in base["m31b_kill_and_mutant"]:
        cantilever(row["model"], row["nodes"], row["R"], row["y_reference"], row["u_int"])

    # Round 01 refers back to the round 00 CSKEW and K1 displacements.
    # Compare the new physical records and P4's criterion separately.
    for part, key, fields in (
        ("i1_curved122", "curved_true_positive_candidates", ("id", "u_int", "u_int_binary64")),
        ("i4_k1", "k1f", ("id", "u_int")),
        ("i5_o4", "o4_kernel_test", ("id", "system_element_matrix_binary64", "u_int_exact")),
        ("i8_acceptance", "acceptance_range_samples", ("id", "K_global", "acc_model")),
    ):
        generated = json.loads(Path("parts", part + ".json").read_bytes())[key]
        for row, frozen in zip(generated, repair[key], strict=True):
            for field in fields:
                require(row[field], frozen[field], key + "." + field)
    p4 = json.loads(Path("parts/i6_p4.json").read_bytes())
    require(p4["p4_diag_scaled"], repair["p4_diag_scaled"], "P4")

    # 80 decimal digits reproduce even the roundoff on zero CSKEW rotations.
    getcontext().prec = 80
    t3_models(base["t3_models"])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
