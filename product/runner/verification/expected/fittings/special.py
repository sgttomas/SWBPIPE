"""Exact request joins for S6 and mechanics controls of RT-G5 S2."""

import collections
import hashlib
import json
from copy import deepcopy

from product.reference.archive import DATA, identity, lines
from product.reference.capture.groups import _single_cases

from .. import binding
from .common import LOCAL, MOTION, ROOT, Compare, reference, require, val


def s6_inputs(package, ref):
    index = {}
    for name, packet in ref["requests"].items():
        raw = (ROOT / package / packet["request"]).read_bytes()
        require(hashlib.sha256(raw).hexdigest() == packet["request_sha256"], name)
        request = json.loads(raw)
        index[identity(request)] = (name, None)
        for single in _single_cases(request):
            index[identity(single)] = (name, None)
            case = single["model"]["load_cases"][0]
            for key, control in packet["cases"].get(case["id"], {}).get("dropped_motion_mutants", {}).items():
                if control.get("weak_boundary"):
                    continue
                modified = deepcopy(single)
                support, field, dof = key.split("|")
                (entry,) = [
                    s
                    for s in modified["model"]["load_cases"][0]["analysis_state"]["support_states"]
                    if s["support_ref"] == support
                ]
                entries = entry[field]
                entry[field] = [x for x in entries if x["dof"] != dof]
                require(len(entry[field]) == len(entries) - 1, key)
                if not entry[field]:
                    del entry[field]
                index[identity(modified)] = (name, key)
    seen = collections.defaultdict(set)
    for call in lines(DATA / "calls.jsonl.gz"):
        if call["input"] in index and package in call["packages"] and call["entry"] == "value":
            seen[call["request"]].add(index[call["input"]])
    return seen


def support_values(c, row, item):
    for node, components in row["displacements"].items():
        c.motion(node, components)
    for support, entry in row["supports"].items():
        c.support(support, entry["components"])
    raw = item["request"]["model"]
    lc = next(q for q in raw["load_cases"] if q["id"] == c.expected["case"])
    for support, expected in row.get("relative_displacement", {}).items():
        slot = row["supports"][support]["slot"]
        unit = "mm" if slot[0] == "U" else "rad"
        s = next(x for x in raw["supports"] if x["id"] == support)
        movement = next(x for x in lc["analysis_state"]["support_states"] if x["support_ref"] == support)
        has_ground = any(q["dof"] == slot for q in movement.get("boundary_motion", []))
        if has_ground:
            c.add(expected, unit, "nonlinear_support_final_relative_displacement", support)
        else:
            j = ("UX", "UY", "UZ", "RX", "RY", "RZ").index(slot)
            c.add(
                expected,
                unit,
                key="fixed-ground/" + support,
                read=lambda o, j=j, s=s, unit=unit: o.scalar((MOTION[j], s["node"]), unit),
            )
    if "joint" in row:
        joint = row["joint"]
        for k, kind, component in [
            ("axial_force_n", "connector_generalized_force_v1", "gt_x"),
            ("joint_pressure_force_n", "connector_pressure_force_v1", "pe_x"),
        ]:
            c.add(joint[k], "N", kind, "component:JOINT", None, component)
        elastic = val(joint["axial_force_n"])
        pressure = val(joint["joint_pressure_force_n"])
        rods = row["tie_rod_force_n"]
        for name, expected in rods.items():

            def observe(o, name=name):
                (r,) = [
                    q
                    for q in o.rows["connector_tie_rod_force_v1", "component:JOINT"]
                    if q["id"].endswith(":tie_rod:" + name.replace(":", "-") + ":t_r")
                ]
                require(r["unit"] == "N", name)
                return binding.source(r)["value"]

            c.add(expected, "N", key="tie-rod/" + name, read=observe)
        c.add(
            elastic - pressure + sum(map(val, rods.values())),
            "N",
            "connector_effective_axial_force_v1",
            "component:JOINT",
            None,
            "s_x",
        )
        for pipe, n in row["wall_axial_force_n"].items():
            c.add(n, "N", "pipe_wall_axial_force_v2", pipe, "end_i")

        def delta_force(o):
            joint_force = o.scalar(("connector_generalized_force_v1", "component:JOINT", None, "gt_x"), "N")
            rod_force = sum(
                binding.source(q)["value"] for q in o.rows["connector_tie_rod_force_v1", "component:JOINT"]
            )
            left = o.scalar(("pipe_wall_axial_force_v2", "pipe:L", "end_j"), "N")
            return joint_force + rod_force - left

        c.add(joint["area_difference_force_n"], "N", key="joint/area-difference", read=delta_force)


def bind_s6(pkg, observations, tests):
    ref = reference(pkg)
    index = s6_inputs(pkg, ref)
    pending = set()
    for name, packet in ref["requests"].items():
        for ident, row in packet["cases"].items():
            pending.add((name, ident, None))
            pending.update(
                (name, ident, k)
                for k, v in row.get("dropped_motion_mutants", {}).items()
                if not v.get("weak_boundary")
            )
    for item, *envs in observations:
        if item["id"] not in index:
            continue
        ((name, mutation),) = index[item["id"]]
        for lc in item["request"]["model"]["load_cases"]:
            ident = lc["id"]
            table = ref["requests"][name]["cases"]
            if ident not in table:
                require(
                    name in ("ls1_d3_timoshenko", "ls1_c5_timoshenko")
                    and len(item["request"]["model"]["load_cases"]) > 1,
                    name,
                    ident,
                )
                continue
            record = table[ident]
            if mutation:
                record = record["dropped_motion_mutants"][mutation]
            states = record.get("states") or (
                {"support:GUIDE": record["state"]} if record.get("state") else {}
            )
            c = Compare(
                pkg,
                name + ("/" + mutation if mutation else ""),
                item,
                envs,
                ident,
                {k: {"inactive": 0, "active": 1}[v] for k, v in states.items()},
            )
            support_values(c, record, item)
            pending.discard((name, ident, mutation))
            yield c
    require(not pending, "missing S6", pending)


def g5_axial_stress(output, pipe, location):
    """The restrained thermal reference uses the full area. Only replay leaves it unlabelled."""
    contract = output.env["producer"]["semantic_contract_id"]
    if contract == "openpipestress.result_semantics/0.3.0/preview-physics-2":
        basis = ""
    else:
        require(contract in (
            "openpipestress.result_semantics/0.3.0/pressure-3",
            "openpipestress.result_semantics/0.3.0/pressure-source-1",
        ), "unexpected thermal stress contract", contract)
        basis = "nominal_section"
    return output.scalar(("element_local_axial_normal_stress", pipe, location, None, basis), "MPa")


def bind_g5(pkg, observations, tests):
    sources = {r["id"]: r for r in reference(pkg)["mechanics"]["cases"]}
    names = {
        "restrained_thermal": "mechanics_restrained_thermal_from_conditions",
        "free_expansion": "mechanics_free_expansion_from_fahrenheit_conditions",
        "added_weight_cantilever": "mechanics_added_weight_cantilever_from_a_set",
        "wind_cantilever": "mechanics_wind_cantilever_from_a_set",
    }
    expected = {(name, form) for name in names for form in (True, False)}
    for item, *envs in observations:
        matches = [k for k, test in names.items() if ("model_document_0_9_0_s2", test) in tests[item["id"]]]
        if not matches:
            continue
        (name,) = matches
        model = item["request"]["model"]
        expected.remove((name, bool(model["condition_sets"])))
        values = sources[name]["expected"]
        c = Compare(pkg, name, item, envs, "L")
        if name == "restrained_thermal":
            c.add(values["midspan_displacement_x_m"], "mm", MOTION[0], "B")
            c.add(values["reaction_x_at_end_n"], "N", "support_reaction_component_v2", "SC", None, "Fx")
            for pipe in ("AB", "BC"):
                for loc in ("end_i", "end_j", "quarter_1", "midspan", "quarter_3"):
                    c.add(
                        values["axial_force_n_magnitude"] * (1 if loc == "end_i" else -1),
                        "N",
                        LOCAL[0],
                        pipe,
                        loc,
                    )
                    c.add(
                        -values["axial_stress_pa_magnitude"],
                        "MPa",
                        "element_local_axial_normal_stress",
                        pipe,
                        loc,
                        read=lambda o, pipe=pipe, loc=loc: g5_axial_stress(o, pipe, loc),
                    )
        constants = reference(pkg)["mechanics"]["inputs"]
        length = float(constants["length_m"])
        alpha = float(constants["thermal_expansion_per_degc"])
        if name == "restrained_thermal":
            c.add(
                values["temperature_change_k"],
                "K",
                key="derived/temperature-change",
                read=lambda o, constants=constants, alpha=alpha: (
                    -g5_axial_stress(o, "AB", "midspan")
                    / (float(constants["elastic_modulus_pa"]) * alpha)
                ),
            )
        if name == "free_expansion":
            c.add(
                values["temperature_change_k"],
                "K",
                key="derived/temperature-change",
                read=lambda o, alpha=alpha, length=length: (
                    o.scalar((MOTION[0], "C"), "mm") / (alpha * length)
                ),
            )
        if name == "wind_cantilever":
            c.add(
                values["line_load_n_per_m"],
                "N/m",
                key="derived/uniform-line-load",
                read=lambda o, length=length: (
                    -o.scalar(("support_reaction_component_v2", "SA", None, "Fy"), "N") / length
                ),
            )
        if name == "added_weight_cantilever":
            c.add(values["tip_rotation_y_rad"], "rad", MOTION[4], "C")
        for j, axis in enumerate("xyz"):
            if (k := "reaction_" + axis + "_at_start_n") in values:
                c.add(values[k], "N", "support_reaction_component_v2", "SA", None, "F" + axis)
            if (k := "tip_displacement_" + axis + "_m") in values:
                c.add(values[k], "mm", MOTION[j], "C")
        yield c
    require(not expected, "missing conditions", expected)
