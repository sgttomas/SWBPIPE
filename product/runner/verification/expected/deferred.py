"""Identify the direct inputs that still lack a quantity, independently of the solver."""
from .population import require

ARC = "validation/references/t4_i9/arc_load_references.txt"
NEAR_PI = "near pi 1-s^2~1e-19"
RF = "validation/benchmarks/numerical_robustness"

# Each key is an input in the carried direct inventory. No numerical answer is supplied here.
LENGTHS = {f"RF-RANGE-{model}-{scale}": count
           for model, count in (("CHAIN", 79), ("SKEW", 31), ("CONT", 157))
           for scale in ("L-240", "LEF-small", "SIM-a")}
SCALES = {"RF-RANGE-SKEW-E+960": "radix scaling loses normal range",
          "RF-RANGE-SKEW-F-960": "arithmetic outside normal range"}
LARGE = {f"RF-LARGE-{model}-n10000-{load}": count
         for model, count in (("CHAIN", 103), ("TREE", 194)) for load in ("AX", "ROT")}


def first(source, case):
    if source == RF and case in LENGTHS.keys() | SCALES.keys() | LARGE.keys():
        return "DEL-03-13"
    if source == ARC and case == NEAR_PI:
        return "DEL-03-02"
    return None


def validate(row, outcome):
    """A missing observation at any other input or stage cannot inherit this disposition."""
    case = row["case"]
    piece = first(row["reference"], case)
    require(piece and row["first_responsible_piece"] == piece, f"unassigned direct input {case}")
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
