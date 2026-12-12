"""Show the physical effects credited under CON-02 using only carried values."""

import json
from dataclasses import dataclass
from pathlib import Path

from product.reference.comparison import compare_expected


REFERENCES = Path(__file__).resolve().parents[1] / "validation/references"
KINDS = {"N": "force", "N*m": "moment", "m": "displacement"}


@dataclass(frozen=True)
class Effect:
    reference: str
    case: str
    effect: str
    entity: str
    component: str
    unit: str
    # Without a control case, statics or compatibility gives zero (README).
    control: str | None = None


EFFECTS = (
    Effect("rt_g5_s2_conditions", "restrained_thermal",
           "condition temperature", "expected", "reaction_x_at_start_n", "N"),
    Effect("rt_g5_s2_conditions", "free_expansion",
           "condition temperature", "expected", "tip_displacement_x_m", "m"),
    Effect("rt_g5_s2_conditions", "added_weight_cantilever",
           "condition added weight", "expected", "reaction_z_at_start_n", "N"),
    Effect("rt_g5_s2_conditions", "wind_cantilever",
           "condition wind exposure", "expected", "reaction_y_at_start_n", "N"),
    Effect("w9_benchmarks", "W9-A-LFRAME-THERMAL",
           "restrained thermal expansion", "support:d", "Fx", "N"),
    Effect("w9_benchmarks", "W9-B-SIMPLE-BEAM-SELF-WEIGHT",
           "pipe metal weight", "support:a", "Fy", "N"),
    Effect("w9_benchmarks", "W9-C-LFRAME-ANCHOR-SETTLEMENT",
           "anchor settlement", "support:d", "Fy", "N"),
    Effect("w15_component_weight", "W15-B-CANT-XYZ-G-Y-S4-EB",
           "torsion from offset weight", "support:a", "Mx", "N*m"),
    Effect("w15_rigid_scaling", "W15-R-S1_4-EB",
           "valve stiffness scaling", "node:d", "uy", "m", "W15-R-S1-EB"),
    Effect("w15_rigid_scaling", "W15-P-S4",
           "closed-end pressure elongation", "node:c", "ux", "m"),
    Effect("w15c_eccentric_reducer", "W15C-P-S1-EB",
           "reducer eccentricity", "support:n0", "Mz", "N*m", "W15C-P0-S1-EB"),
    Effect("w16_exact_equivalent_static", "W16C-SEISMIC-EX-EB",
           "equivalent seismic force", "support:a", "Fy", "N"),
    Effect("w16_exact_equivalent_static", "W16C-WIND-FULL-EX-EB",
           "wind pressure", "support:a", "Fz", "N"),
    Effect("w16_timoshenko_partial_wind", "W16T-CANT-INTERIOR",
           "limited wind exposure", "support:a", "Fz", "N", "W16T-CANT-FULL-SPANS"),
    Effect("w16_timoshenko_partial_wind", "W16T-CANT-SHORT-INTERIOR",
           "transverse shear deformation", "node:b", "uz", "m", "W16T-CANT-SHORT-INTERIOR-EB"),
    Effect("w16_imposed_motion", "W16-MOTION-THERMAL",
           "nozzle motion under heating", "support:d", "Fz", "N", "W16-THERMAL"),
    Effect("w16_nonlinear_motion_preload", "load:AXIAL",
           "variable hanger cold load", "support:K", "Fx", "N", "stiffness_only"),
)


def _condition_rows(document, effect):
    case, = (c for c in document["mechanics"]["cases"] if c["id"] == effect.case)
    for field, value in case["expected"].items():
        if field.endswith("_n") or field == "axial_force_n_magnitude":
            yield dict(entity="expected", component=field, unit="N", value=value)
        elif field.endswith("_m") and "displacement" in field:
            yield dict(entity="expected", component=field, unit="m", value=value)


def _hanger_rows(document, case):
    # This bar carries only axial force. The addendum supplies both solutions
    # side by side for every nonzero force. Each is exact in binary64.
    changed = document["preload"]["c1_hanger"][case]["changed"]
    for pair in changed:
        path = pair["path"]
        if "/displacements/" in path:
            continue
        value, high = pair["law"]
        control, upper = pair["stiffness_only"]
        if value != high or control != upper:
            raise ValueError(f"{case} {path} needs exact force values")
        yield dict(entity=path, component="Fx" if "/signed/" in path else "norm",
                   unit="N", value=value, stiffness_only=control)


def _response(rows, effect):
    entity = effect.entity
    if effect.control == "stiffness_only":
        entity = f"/strict_states/0/signed/{entity}/components/0"
    matches = [r for r in rows if (r["entity"], r["component"], r["unit"])
               == (entity, effect.component, effect.unit)]
    if len(matches) != 1:
        raise ValueError(f"Expected one {effect} response, found {len(matches)}")
    return matches[0]


def measure(effect, document):
    if effect.reference == "rt_g5_s2_conditions":
        rows = list(_condition_rows(document, effect))
        omitted = 0
    elif effect.control == "stiffness_only":
        rows = list(_hanger_rows(document, effect.case))
        omitted = _response(rows, effect)["stiffness_only"]
    else:
        cases = {c["id"]: c["rows"] for c in document["cases"]}
        rows = cases[effect.case]
        omitted = _response(cases[effect.control], effect)["value"] if effect.control else 0

    # Supply every same-kind value for the scale. Substitute only the chosen
    # response to measure its change. The other rows describe the reference.
    response = _response(rows, effect)
    target = f"{effect.entity} {effect.component}"
    values = [
        dict(id=target if row is response else f"rows[{index}]",
             value=row["value"], kind=KINDS[effect.unit], unit=effect.unit)
        for index, row in enumerate(rows) if row["unit"] == effect.unit
    ]
    expected = dict(reference=effect.reference, request=effect.reference, case=effect.case,
                    values=values, states={}, solved=True)
    without = [dict(row, value=omitted) if row["id"] == target else row for row in values]
    report = compare_expected(expected, dict(expected, values=without))
    if report.issues:
        raise ValueError(f"{effect} {report.issues}")
    result, = (m for m in report.measurements if m.result == target)
    if result.error < 100 * result.allowance:
        raise ValueError(f"{effect} changes {result.result} by less than 100 allowances")
    return response["value"], result


def credits():
    for effect in EFFECTS:
        source = REFERENCES / effect.reference / "references.json"
        value, result = measure(effect, json.loads(source.read_text(encoding="utf-8")))
        yield effect, value, result


if __name__ == "__main__":
    print("reference | case | effect | response | SI | with | without | change | allowance | multiple")
    for effect, value, result in credits():
        print(effect.reference, effect.case, effect.effect, result.result, effect.unit,
              value, result.actual, float(result.error), float(result.allowance),
              f"{float(result.error / result.allowance):.3f}", sep=" | ")
