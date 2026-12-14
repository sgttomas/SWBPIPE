"""Reference-system member temperatures, signed combinations and magnitudes."""

from collections import defaultdict
from fractions import Fraction
from math import inf, nextafter, sqrt

from ..binding import readings
from .system_common import POWER, UNITS, one, quantity, require, si

MAGNITUDES = {
    "displacement_magnitude",
    "support_reaction_force_magnitude_v2",
    "support_reaction_moment_magnitude_v2",
}
NONSIGNED = {
    "branch_intensified_bending_stress_v1",
    "curved_bend_directional_intensified_bending_maximum_v1",
    "curved_bend_directional_intensified_bending_stress_v1",
    "element_local_normal_stress_extreme",
    "element_local_transverse_shear_stress_maximum",
    "pipe_elastic_normal_stress_maximum_v2",
    "linear_solver_mode_basis",
    "combination_modulus_basis_record",
}
HELD = "connector_tie_rod_force_v1"
TO_KIND = {unit: k for k, unit in UNITS.items()}


def compare_formed(item, cid, name, expected, actual, combo=False):
    spec = dict(request=item["id"], case=cid, combination=combo, states={})
    exp = dict(**spec, reference=name, values=expected)
    return exp, [dict(**spec, values=rows, solved=True) for rows in actual]


def material(item, envs, refs):
    for cid, rows in refs["ope"]["member_states"].items():
        table = {row["member"]: row for row in rows}
        require(len(table) == len(rows) == 26, "material inputs")
        table.pop("pipe:RS-P180")

        def members(obs):
            state = one(
                (
                    s
                    for s in obs.env["contract_evidence"]["load_reference_states"]
                    if s["load_case_id"] == cid
                ),
                cid,
            )
            result = {v["pipe_id"]: v for v in state["members"]}
            require(result.keys() == table.keys() and len(state["members"]) == 25, "material states")
            return result

        member_sets = list(map(members, envs))
        expected = []
        actual = [[] for _ in envs]
        for pipe, row in table.items():
            outs = [rows[pipe] for rows in member_sets]

            def add(field, unit, value, read):
                kind = "material/" + field
                target = float(value)
                expected.append(
                    quantity(
                        pipe + "/" + field,
                        kind,
                        target,
                        origin="without_solve",
                        criterion=1e-12 * abs(target),
                        unit=unit,
                    )
                )
                for out, obs in zip(outs, actual):
                    obs.append(quantity(pipe + "/" + field, kind, read(out), unit=unit))

            for member in outs:
                require(
                    member["material_selection_kind"] == row["material_selection_kind"],
                    pipe + " material selection",
                )
                require(
                    (member.get("analysis_basis_override") or {}).get("reason")
                    == row["analysis_basis_override_reason"],
                    pipe + " material override",
                )
                require(
                    [p["point_id"] for p in member["consumed_material_points"]]
                    == [p["point_id"] for p in row["consumed_material_points"]],
                    pipe + " points",
                )
            for n, point in enumerate(row["consumed_material_points"]):
                for field, key, unit in [
                    ("E_Pa", "E_pa", "Pa"),
                    ("nu", "nu", None),
                    ("temperature_K", "temperature_k", "K"),
                ]:
                    v = point[field]
                    add(
                        point["point_id"] + "/" + field,
                        unit,
                        v["value"] if isinstance(v, dict) else Fraction(v),
                        lambda x: x["consumed_material_points"][n][key],
                    )
            for field, source, unit in [
                ("selected_E_pa", "E_Pa", "Pa"),
                ("selected_nu", "nu", None),
                ("derived_G_pa", "G_Pa", "Pa"),
                ("thermal_strain", "thermal_strain", None),
                ("total_eigenstrain", "thermal_strain", None),
                ("interpolation_fraction", "interpolation_fraction", None),
                ("operating_temperature_k", "operating_temperature_K", "K"),
                ("material_selection_temperature_k", "material_selection_temperature_K", "K"),
            ]:
                v = row[source]
                if v is None:
                    require(all(x[field] is None for x in outs), pipe + " unexpected " + field)
                else:
                    add(field, unit, v["value"] if isinstance(v, dict) else Fraction(v), lambda x: x[field])
        yield compare_formed(item, cid, "reference_system_ope_ref/material", expected, actual)


def signed(obs, cid, combo):
    out = {}
    withheld = []
    for row in obs.cases[cid]:
        kind = row["kind"]
        if kind in NONSIGNED or kind.startswith("nonlinear_support_"):
            require(
                not combo or kind == "combination_modulus_basis_record", cid + " unexpected record " + kind
            )
            continue
        if kind == HELD and not combo:
            withheld.append(row["id"])
            continue
        meta = row.get("metadata") or {}
        key = (
            kind,
            row["unit"],
            row["entity_ref"],
            meta.get("location", ""),
            meta.get("component", ""),
            meta.get("coordinate_system", ""),
            meta.get("basis", "").partition("section_basis=")[2],
        )
        if kind == "displacement_magnitude":
            require(key[3:] in (("", "", "", ""), ("node", "displacement_magnitude", "global", "")), key)
            key = key[:3] + ("node", "displacement_magnitude", "global", "")
        require(key not in out, (cid, "duplicate key", key))
        out[key] = row
    if not combo:
        reason = one(
            (
                x["message"]
                for x in obs.env["diagnostics"]
                if x["code"] == "LOAD_COMBINATION_ROW_WITHHELD"
                and x["affected_refs"][0] == "combination:RS-EXP"
            ),
            "withheld tie rods",
        )
        require(
            withheld and all(i.partition("result:")[2] in reason for i in withheld), "unlisted withheld row"
        )
    return out


def magnitude(key, rows):
    kind, unit, entity, loc, _, axes, section = key
    if kind == "displacement_magnitude":
        components = (
            rows[
                "global_nodal_displacement_" + axis,
                unit,
                entity,
                "node",
                "nodal_displacement_" + axis,
                "global",
                "",
            ]["value"]
            for axis in "xyz"
        )
    else:
        letter = "F" if kind == "support_reaction_force_magnitude_v2" else "M"
        components = (
            rows["support_reaction_component_v2", unit, entity, loc, letter + axis, axes, section]["value"]
            for axis in "xyz"
        )
    return sqrt(sum(x * x for x in components))


def rounded_root(square):
    if square == 0:
        return 0.0
    estimate = sqrt(float(square))
    for _ in range(4):
        previous = nextafter(estimate, 0.0)
        following = nextafter(estimate, inf)
        low = ((Fraction(previous) + Fraction(estimate)) / 2) ** 2
        high = ((Fraction(estimate) + Fraction(following)) / 2) ** 2
        if low < square < high:
            return estimate
        if low == square or high == square:
            return float((Fraction(estimate) + Fraction(previous if low == square else following)) / 2)
        estimate = previous if square < low else following
    raise ArithmeticError(square)


def combo(item, envs, refs):
    operands = refs["ope"]["eq3"]
    functions = [("combination:RS-EXP", [operands["minuend"], operands["subtrahend"]])]
    if "reference_system_full" in item["packages"]:
        functions.extend(
            [
                ("combination:RS-EQ-" + name, ["combination:RS-dEQ" + c for c in "XYZ"])
                for name in ["SRSS", "ABS"]
            ]
        )
    for cid, inputs in functions:
        for env in envs:
            readings(item["id"], cid, True, env.cases[cid])
            for key in inputs:
                readings(item["id"], key, key.startswith("combination:"), env.cases[key])
        diff = cid == "combination:RS-EXP"
        supplied = []
        for obs in envs:
            rows = signed(obs, cid, True)
            basis = [signed(obs, i, not diff) for i in inputs]
            require(rows and all(r.keys() == rows.keys() for r in basis), cid + " combination row inventory")
            nominal = {}
            for k in rows:
                if k[0] in MAGNITUDES:
                    nominal[k] = magnitude(k, rows)
                elif diff:
                    nominal[k] = basis[0][k]["value"] - basis[1][k]["value"]
                else:
                    values = [Fraction(d[k]["value"]) for d in basis]
                    nominal[k] = (
                        rounded_root(sum(x * x for x in values))
                        if cid.endswith("SRSS")
                        else float(sum(map(abs, values)))
                    )
            supplied.append((rows, nominal))
        groups, answers = zip(*supplied)
        first, a = supplied[0]
        require(all(value == a for value in answers[1:]), cid + " changed operands or recomputed norm")
        scales = defaultdict(float)
        for key, value in a.items():
            scales[key[1]] = max(scales[key[1]], abs(value))
        observations = [[] for _ in envs]
        expected = []
        for k in sorted(first):
            unit, scale = POWER[k[1]]
            kind = TO_KIND[unit]
            key = first[k]["id"]
            require(all(key == other[k]["id"] for other in groups[1:]), cid + " changed row identity")
            allowed = (
                1e-9 * (abs(a[k]) or scales[k[1]])
                if diff
                else (1e-9 * abs(a[k]) if k[0] in MAGNITUDES else 0)
            )
            if not diff and k[0] not in MAGNITUDES:
                for group in groups:
                    require(group[k]["value"] == a[k], cid + " exact signed row " + key)
            expected.append(
                quantity(key, kind, a[k] * scale, origin="supplied_cases", criterion=allowed * scale)
            )
            for group, output in zip(groups, observations):
                output.append(quantity(key, kind, si(group[k], kind)))
        yield compare_formed(
            item,
            cid,
            "reference_system_ope_ref/EQ3" if diff else "reference_system_full/EQ4",
            expected,
            observations,
            True,
        )
