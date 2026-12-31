"""Identify the direct inputs that still lack a quantity, independently of the solver."""
import math

from product.reference.archive import encode
from .population import require

HELD = ("hanger_sizing/spring_preload_paths.rs",
        "1fa98aef724745365d395d9958cafe219b17bf1b3f6e8fdac827f6f1675e08a9", "comb:o-s-held")
WITHHELD = "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD"


def held_targets():
    d = 0.12
    stiffness = 3 * 2.0e11 * math.pi / 64 * (d**4 - (d - 0.02) ** 4) / 4**3 + 1e5
    return [
        dict(id="held.uz", kind="displacement", unit="m", value=0.5 * 800 / stiffness),
        dict(id="difference.uz", kind="displacement", unit="m", value=0.25 * 800 / stiffness),
        dict(id="held.NL-X", kind="force", unit="N", value=500),
    ]


def check_held(row):
    sides = row.keys() - {"reference", "request", "case", "expected"}
    require((row["reference"], row["request"], row["case"]) == HELD
            and encode(row["expected"]) == encode(held_targets()), "changed held obligation")
    require(sides in ({"current"}, {"earlier", "moved"})
            and all(row[k] == dict(reason=WITHHELD, affected_refs=[HELD[2]]) for k in sides),
            "incomplete held observations")



ARC = "validation/references/t4_i9/arc_load_references.txt"
NEAR_PI = "near pi 1-s^2~1e-19"
RF = "validation/benchmarks/numerical_robustness"

# Why: Identify unavailable inputs without storing or inferring a numerical answer.
LENGTHS = {f"RF-RANGE-{model}-{scale}": count
           for model, count in (("CHAIN", 79), ("SKEW", 31), ("CONT", 157))
           for scale in ("L-240", "LEF-small", "SIM-a")}
SCALES = {"RF-RANGE-SKEW-E+960": "radix scaling loses normal range",
          "RF-RANGE-SKEW-F-960": "arithmetic outside normal range"}
LARGE = {f"RF-LARGE-{model}-n10000-{load}": count
         for model, count in (("CHAIN", 103), ("TREE", 194)) for load in ("AX", "ROT")}


def assignment(source, case):
    """Name only the sixteen original inputs and keep investigation separate from correction."""
    if not ((source == RF and case in LENGTHS.keys() | SCALES.keys() | LARGE.keys())
            or (source == ARC and case == NEAR_PI)):
        return {}
    owner = "DEL-03-02" if case in LENGTHS or case in SCALES else "DEL-03-15"
    return dict(next_examination="DEL-03-02", first_responsible_piece=owner,
                public_geometry_piece="DEL-03-09" if case in LENGTHS or case == NEAR_PI else None)


def validate(row, outcome):
    """A missing observation at any other input or stage cannot inherit this disposition."""
    case = row["case"]
    if row["reference"] == HELD[0]:
        check_held(row)
        require(outcome == row["current"], "missing current withholding")
        return
    required = assignment(row["reference"], case)
    require(required and all(key in row and row[key] == value for key, value in required.items()),
            f"unassigned direct input {case}")
    if case == NEAR_PI:
        require(row["request"] == ARC + "#930" and list(outcome) == ["Err"]
                and outcome["Err"].startswith("IncludedAngleOutOfRange {"), "different near-pi stop")
        count = 12
    else:
        require(outcome["id"] == case, f"unrelated refusal for {case}")
        if case in LENGTHS:
            count = LENGTHS[case]
            require(outcome["status"] == "input" and outcome["reason"] == 'DegenerateAxis { detail: "element length" }',
                    f"changed element refusal {case}")
        elif case in LARGE:
            count = LARGE[case]
            require(outcome["status"] == "refusal" and outcome["detail"].startswith(
                    'NumericallyUnresolved { reason: "scaled condition estimate at working-precision boundary",'),
                    f"changed condition refusal {case}")
        else:
            count = 31
            require(outcome["status"] == "refusal" and outcome["detail"] == f'Range("{SCALES[case]}")',
                    f"changed range refusal {case}")
    require(len(row["expected"]) == len({v["id"] for v in row["expected"]}) == count,
            f"incomplete expected quantities at {case}")
