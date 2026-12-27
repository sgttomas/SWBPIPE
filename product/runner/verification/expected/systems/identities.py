"""Reference-system member temperatures, signed combinations and magnitudes."""

from collections import defaultdict
from fractions import Fraction
from functools import cache
import json
from math import inf, nextafter, sqrt

from product.reference.archive import identity, recorded_cases
from product.reference.comparison import compare_recorded
from product.reference.records import extract

from ..binding import direct, published, readings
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
                    obs.append(direct(quantity(pipe + "/" + field, kind, read(out), unit=unit)))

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


def signed(obs, cid, combo, *, difference="combination:RS-EXP"):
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
                and x["affected_refs"][0] == difference
            ),
            "withheld tie rods",
        )
        require(
            withheld and all(i.partition("result:")[2] in reason for i in withheld), "unlisted withheld row"
        )
    return out


def components(key, rows):
    kind, unit, entity, loc, _, axes, section = key
    if kind == "displacement_magnitude":
        return [
            rows[
                "global_nodal_displacement_" + axis,
                unit,
                entity,
                "node",
                "nodal_displacement_" + axis,
                "global",
                "",
            ]
            for axis in "xyz"
        ]
    letter = "F" if kind == "support_reaction_force_magnitude_v2" else "M"
    return [rows["support_reaction_component_v2", unit, entity, loc, letter + axis, axes, section]
            for axis in "xyz"]


def magnitude(key, rows):
    return sqrt(sum(row["value"] * row["value"] for row in components(key, rows)))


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


@cache
def operand_records():
    """Keep the original case comparisons behind the reference system's combination checks."""
    cases = {"load:RS-OPE-REF", "load:RS-SUS", "load:RS-EQX", "load:RS-EQY", "load:RS-EQZ"}
    records = {}
    for record in recorded_cases():
        if record["case"] in cases:
            key = record["request"], record["case"]
            require(key not in records, "duplicate recorded combination operand")
            records[key] = record
    return records


def held_case(record, actual, rows, *, difference=None):
    """Require numerical CON-01 coverage of every contributing solved row."""
    require(record["rcond"] >= 1.5e-8 and compare_recorded(record, actual).passed,
            f"{record['case']}: combination operand outside its recorded comparison")
    held = {json.loads(row["id"])[-1] for row in record["values"] if row["required"]}
    require({row["id"] for row in rows.values()} <= held, "unrecorded combination operand")


def differences(item, obs, pairs, *, check_case=held_case):
    """Check the signed inputs to EQ-4 directly against the solved cases before combining them."""
    key = item["id"]
    model = item["request"]["model"]
    observed = {c["case"]: c for c in extract(key, item["request"], obs.env)}
    for cid, inputs in pairs.items():
        definition = one((r for r in model["combinations"] if r["id"] == cid), cid)
        require(definition["basis"] == "result_state_subtraction"
                and [definition["minuend_id"], definition["subtrahend_id"]] == inputs,
                cid + " wrong ordered operands")
        operands = []
        for name in inputs:
            readings(key, name, False, obs.cases[name])
            rows = signed(obs, name, False, difference=cid)
            check_case(operand_records()[key, name], observed[name], rows, difference=cid)
            operands.append(rows)
        if cid == "combination:RS-EXP":
            continue
        result = signed(obs, cid, True)
        left, right = operands
        require(result.keys() == left.keys() == right.keys(), cid + " missing difference operand")
        for k, row in result.items():
            if k[0] not in MAGNITUDES:
                require(row["value"] == left[k]["value"] - right[k]["value"],
                        cid + " incorrect signed difference " + row["id"])


def equations(item, refs):
    operands = refs["ope"]["eq3"]
    pairs = {"combination:RS-EXP": [operands["minuend"], operands["subtrahend"]]}
    functions = list(pairs.items())
    if "reference_system_full" in item["packages"]:
        directions = ["combination:RS-dEQ" + axis for axis in "XYZ"]
        for key, axis in zip(directions, "XYZ", strict=True):
            pairs[key] = ["load:RS-EQ" + axis, "load:RS-SUS"]
        for name, operation in (("SRSS", "srss"), ("ABS", "absolute_sum")):
            cid = "combination:RS-EQ-" + name
            definition = one((r for r in item["request"]["model"]["combinations"] if r["id"] == cid), cid)
            require(definition["basis"] == operation and definition["terms"] ==
                    [dict(combination=k, factor=1.0) for k in directions], cid + " wrong combination terms")
            functions.append((cid, directions))
    return functions, pairs


def combo(item, envs, refs, *, check_case=held_case):
    functions, pairs = equations(item, refs)
    for obs in envs:
        differences(item, obs, pairs, check_case=check_case)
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
            operands = identity([[(k, row["id"], row["value"]) for k, row in sorted(source.items())
                                  if k[0] not in MAGNITUDES] for source in basis])
            supplied.append((rows, nominal, operands, basis))
        groups, answers, fingerprints, sources = zip(*supplied, strict=True)
        first, a, operands, _ = supplied[0]
        require(len(set(fingerprints)) == 1, cid + " changed signed inputs at transfer")
        require(all(value == a for value in answers[1:]), cid + " changed operands or recomputed norm")
        scales = defaultdict(float)
        for key, value in a.items():
            scales[key[1]] = max(scales[key[1]], abs(value))
        observations = [[] for _ in envs]
        expected, rules = [], []
        for k in sorted(first):
            unit, scale = POWER[k[1]]
            kind = TO_KIND[unit]
            key = first[k]["id"]
            require(all(key == other[k]["id"] for other in groups[1:]), cid + " changed row identity")
            relative = 1e-9 if diff or k[0] in MAGNITUDES else 0
            size = (abs(a[k]) or scales[k[1]]) if diff else abs(a[k])
            allowed = relative * size if relative else 0
            rules.append((key, k, scale, relative, k[0] in MAGNITUDES))
            if not diff and k[0] not in MAGNITUDES:
                for group in groups:
                    require(group[k]["value"] == a[k], cid + " exact signed row " + key)
            expected.append(
                quantity(key, kind, a[k] * scale, origin="supplied_cases", criterion=allowed * scale)
            )
            for group, output, source in zip(groups, observations, sources, strict=True):
                terms = components(k, group) if k[0] in MAGNITUDES else [part[k] for part in source]
                output.append(quantity(key, kind, si(group[k], kind),
                                       published=[published(row) for row in [group[k], *terms]]))
        target, observed = compare_formed(
            item,
            cid,
            "reference_system_ope_ref/EQ3" if diff else "reference_system_full/EQ4",
            expected,
            observations,
            True,
        )
        target["formation"] = identity([cid, inputs, pairs, rules])
        target["operands"] = operands
        yield target, observed
