"""Independent node, support, member and section bindings for RT-A3 fittings."""

import math

from .. import binding
from .common import (
    BASIS,
    FAMILIES,
    LOCAL,
    MOTION,
    SHEAR,
    SLOTS,
    STRESSES,
    UNIT,
    Compare,
    reference,
    require,
    val,
    vector,
)


def model_match(pkg, ref, case, model):
    x = case["inputs"]
    nodes = {n["id"]: vector(n["position"]) for n in model["nodes"]}
    anchors = sorted(s["node"] for s in model["supports"])
    (case_input,) = model["load_cases"]
    if case_input["id"] != "case:pressure":
        return False
    regions = {
        r["id"]: (
            r["member_pipe_ids"],
            r["pressure"]["value"],
            sorted((t["node_ref"], t["closure_transfer"]) for t in r["terminals"]),
        )
        for r in case_input["pressure_regions"]
    }
    loads = {
        (l["target"]["node"], l["direction"]): l["magnitude"]["value"] for l in case_input["primitive_loads"]
    }
    pipes = {
        p["id"]: (
            p["from"],
            p["to"],
            p["section"]["outside_diameter"]["value"],
            p["section"]["wall_thickness"]["value"],
            p["section"]["mill_tolerance"]["value"],
            p["section"]["corrosion_allowance"]["value"],
        )
        for p in model["pipe_segments"]
    }
    if pkg == FAMILIES[2]:
        if nodes != {k: tuple(val(v)) for k, v in x["nodes"].items()} or anchors != sorted(
            s["node"] for s in x["supports"]
        ):
            return False
        if regions != {
            r["id"]: (
                r["pipes"],
                val(r["pressure_Pa"]),
                sorted((t["node"], t["closure_transfer"]) for t in r["terminals"]),
            )
            for r in x["pressure_regions"]
        }:
            return False
        if loads != {
            (l["node"], "global_" + axis): v
            for l in x["nodal_loads"]
            for axis, v in zip("xyz", val(l["force_N"]), strict=True)
            if v
        }:
            return False
        if pipes != {
            p["id"]: (
                p["from"],
                p["to"],
                *(
                    val(x["pipe_sections"][p["id"]][k + "_m"])
                    for k in (
                        "outside_diameter",
                        "wall_thickness",
                        "mill_tolerance",
                        "corrosion_allowance",
                    )
                ),
            )
            for p in x["pipes"]
        }:
            return False
        tee = x["tee"]
        if tee is None:
            return not model["components"]
        if len(model["components"]) != 1:
            return False
        c = model["components"][0]
        return c["node"] == tee["node"] and all(
            c["geometry"]["branch_" + side + "_pipe_ref"] == tee[side + "_pipe_ref"]
            and c["modifiers"]["branch_" + side + "_sif_user_value"]["value"] == val(tee["i_" + side])
            for side in ("header", "branch")
        )
    two = pkg == FAMILIES[1]
    if anchors != sorted("node:" + a for a in x["anchors_all_six_dof"]):
        return False
    if two:
        if model["pressure_contract"]["shear_model"] != x["shear_model"]:
            return False
        if nodes != {"node:" + k: tuple(map(val, v)) for k, v in x["nodes_m"].items()}:
            return False
        if loads != {
            ("node:" + node, tag + axis): val(v)
            for node, load in x["mechanical_nodal_loads"].items()
            for field, tag in (("F_N", "global_"), ("M_Nm", "rotation_"))
            for axis, v in zip("xyz", load[field], strict=True)
        }:
            return False
        members = x["members"]
    else:
        if nodes != {"node:" + k: (val(v), 0.0, 0.0) for k, v in x["nodes_x_m"].items()} or loads:
            return False
        members = case["results"]["members"]
    expected_pipes = {}
    expected_regions = {}
    for m in members:
        pipe = "pipe:" + m["id"].split(":")[0] if two else m["id"]
        section = ref["model"]["sections"][m["section"]]
        fields = ("D", "t", "cm", "ca") if two else ("D_m", "t_m", "c_m_m", "c_a_m")
        expected_pipes[pipe] = (
            "node:" + m["from"],
            "node:" + m["to"],
            *(val(section[k]) for k in fields),
        )
        if val(m["pressure_Pa"]):
            terminal = sorted(
                (
                    "node:" + m[k],
                    "transfers_to_wall"
                    if not two or m[k] in m["transferring_terminals"]
                    else "separately_supported_or_compensated",
                )
                for k in ("from", "to")
            )
            expected_regions[pipe.replace("pipe:", "region:")] = ([pipe], val(m["pressure_Pa"]), terminal)
        if m["role"] == "reducer_body" and model["components"][0]["modifiers"][
            "stiffness_scaling_user_value"
        ]["value"] != val(m["stiffness_scale"]):
            return False
    return expected_regions == regions and expected_pipes == pipes


def inverse_force(output, pipe):
    (applied,) = [
        q
        for src in output.env["contract_evidence"]["pressure"]
        if src["load_case_id"] == output.case
        for q in src["applied_loads"]
        if q["pipe_id"] == pipe
    ]
    require(applied["thermal_included"] is False, pipe)
    return output.scalar(("pipe_wall_axial_force_v2", pipe, "end_i"), "N") - binding.field(
        pipe + "/eigenload/i", "N", applied["eigenload_pair_local_n"][0]
    )


def cap_at(o, node):
    actions = [
        binding.field(
            region["region_id"] + "/" + node + "/cap/x", "N", terminal["pipe_cap_transfer_global_n"][0]
        )
        for region in o.env["contract_evidence"]["pressure"]
        if region["load_case_id"] == o.case
        for terminal in region["terminals"]
        if terminal["node_ref"] == "node:" + node
    ]
    require(len(actions) == 2, node, len(actions))
    return sum(actions)


def endpoint(o, p, b):
    maximum = o.row("pipe_elastic_normal_stress_maximum_v2", p, None, None, b)
    (record,) = [
        e
        for q in o.env["contract_evidence"]["exact_cases"]
        if q["load_case_id"] == o.case
        for e in q["pipe_stress_extrema"]
        if e["result_id"] == maximum["id"]
    ]
    require(record["section_basis"] == b and record["pipe_id"] == p, p, b)
    return binding.field(maximum["id"] + "/station", "1", record["station_fraction"])


def reducer_a(c, ref, case, model):
    results = case["results"]
    for name, ux in results["axial_displacement_x_m"].items():
        c.motion("node:" + name, [ux, 0, 0, 0, 0, 0])
    for name, rx in results["reaction_x_N"].items():
        c.support("support:" + name, [rx, 0, 0, 0, 0, 0])
    for m in results["members"]:
        pipe = m["id"]
        for loc, end in [("end_i", "from"), ("end_j", "to")]:
            c.add(m["wall_force_N_w_N"], "N", "pipe_wall_axial_force_v2", pipe, loc)
            c.add(m["effective_force_S_N"], "N", "pipe_effective_axial_force_v2", pipe, loc)
            for j, kind in enumerate(LOCAL[1:], 1):
                c.add(0, "N" if j < 3 else "N*m", kind, pipe, loc)
            c.add(
                m["end_action_axial_local_" + end + "_N"],
                "N",
                "pipe_wall_endpoint_action_v2",
                pipe,
                loc,
                "wall_axial_end_action",
            )
            for basis in BASIS:
                c.add(
                    m["axial_membrane_stress_Pa"][basis]["axial_membrane_sigma_m"],
                    "Pa",
                    "pipe_axial_membrane_stress_v2",
                    pipe,
                    loc,
                    None,
                    basis,
                )
        for basis in BASIS:
            c.lame(
                pipe,
                "end_i",
                basis,
                ref["lame_rows_Pa"][m["section"] + "@" + m["pressure_Pa"] + "Pa"][basis],
            )
        c.add(
            m["mechanical_force_N_m_N"],
            "N",
            key=pipe + "/mechanical",
            read=lambda o, pipe=pipe: inverse_force(o, pipe),
        )
        c.add(
            m["elongation_m"],
            "m",
            key=pipe + "/elongation",
            read=lambda o, m=m: (
                (
                    1
                    if val(case["inputs"]["nodes_x_m"][m["to"]]) > val(case["inputs"]["nodes_x_m"][m["from"]])
                    else -1
                )
                * (
                    o.scalar((MOTION[0], "node:" + m["to"]), "mm")
                    - o.scalar((MOTION[0], "node:" + m["from"]), "mm")
                )
            ),
        )
    for node, expected in results["junction_cap_sum_x_N"].items():
        c.add(expected, "N", key="cap/" + node, read=lambda o, node=node: cap_at(o, node))
    c.add(
        results["fitting_resultant_x_N"],
        "N",
        key="fitting/resultant",
        read=lambda o: sum(cap_at(o, node) for node in results["junction_cap_sum_x_N"]),
    )
    c.add(
        results["total_reaction_x_N"],
        "N",
        key="total reaction",
        read=lambda o: sum(
            o.scalar(("support_reaction_component_v2", "support:" + support, None, "Fx"), "N")
            for support in results["reaction_x_N"]
        ),
    )


def reducer_b(c, ref, case, model):
    r = case["results"]
    for name, motion in r["displacements"].items():
        c.motion(
            "node:" + name,
            [motion[k] for k in ("ux_m", "uy_m", "uz_m", "rx_rad", "ry_rad", "rz_rad")]
            if isinstance(motion, dict)
            else [0] * 6,
        )
    fields = ("Fx_N", "Fy_N", "Fz_N", "Mx_Nm", "My_Nm", "Mz_Nm")
    for name, rx in r["reactions"].items():
        c.support("support:" + name, [rx[k] for k in fields])
    region = any(val(m["pressure_Pa"]) for m in case["inputs"]["members"])
    for m, spec, sec in zip(
        r["members"], case["inputs"]["members"], case["section_recovery"]["members"], strict=True
    ):
        require(m["id"] == spec["id"] == sec["id"], m["id"])
        p = "pipe:" + m["id"].split(":")[0]
        for loc, end in [("end_i", "from"), ("end_j", "to")]:
            for j, k in enumerate(fields):
                c.add(
                    m["end_wrench_on_member_global"][end][k],
                    "N" if j < 3 else "N*m",
                    "element_global_end_force_v1" if j < 3 else "element_global_end_moment_v1",
                    p,
                    loc,
                    SLOTS[j],
                )
            if region:
                c.add(
                    m["end_wrench_on_member_local"][end]["Fx_N"],
                    "N",
                    "pipe_wall_endpoint_action_v2",
                    p,
                    loc,
                    "wall_axial_end_action",
                )
        if region:
            c.add(
                m["mechanical_axial_force_N_m_N"],
                "N",
                key=p + "/mechanical",
                read=lambda o, p=p: inverse_force(o, p),
            )
        for station in sec["stations"]:
            loc = station["location"]
            a = station["section_action_j_side_local"]
            if region:
                c.add(a["N_w_N"], "N", "pipe_wall_axial_force_v2", p, loc)
                c.add(m["effective_axial_force_S_N"], "N", "pipe_effective_axial_force_v2", p, loc)
            for j, k in enumerate(("N_w_N", "V_y_N", "V_z_N", "T_Nm", "M_y_Nm", "M_z_Nm")):
                if j == 0 and region:
                    continue
                value = val(a[k])
                if loc in ("end_i", "end_j"):
                    end = "from" if loc == "end_i" else "to"
                    value = val(m["end_wrench_on_member_local"][end][fields[j]])
                    require(value * (-1 if end == "from" else 1) == val(a[k]), k)
                c.add(value, "N" if j < 3 else "N*m", LOCAL[j], p, loc)
            for b in BASIS:
                stress = station["stress"][b]
                c.add(
                    stress["axial_membrane_Pa"],
                    "Pa" if region else "MPa",
                    "pipe_axial_membrane_stress_v2" if region else "element_local_axial_normal_stress",
                    p,
                    loc,
                    None,
                    b,
                )
                for key, (kind, component) in STRESSES.items():
                    c.add(stress[key], "MPa", kind, p, loc, component, b)
                c.add(
                    stress["max_abs_normal_Pa"],
                    "Pa",
                    key=p + "/" + loc + "/" + b + "/abs",
                    read=lambda o, p=p, loc=loc, b=b: max(
                        abs(o.scalar(("element_local_normal_stress_extreme", p, loc, k, b), "MPa"))
                        for k in ("sigma_plus", "sigma_minus")
                    ),
                )
                if region:
                    c.lame(
                        p,
                        loc,
                        b,
                        ref["lame_rows_Pa"][spec["section"] + "@" + spec["pressure_Pa"] + "Pa"][b],
                    )
        for b in BASIS:
            maximum = sec["member_maximum_abs_normal_Pa"][b]
            c.add(maximum["value"], "Pa", "pipe_elastic_normal_stress_maximum_v2", p, None, None, b)
            stations = maximum["governing_locations"]
            tie = stations == ["end_i", "quarter_1", "midspan", "quarter_3", "end_j"]
            require(tie or stations in (["end_i"], ["end_j"]), p, stations)
            c.add(
                float(stations == ["end_j"]),
                "1",
                key=p + "/" + b + "/governing location",
                read=lambda o, p=p, b=b: endpoint(o, p, b),
                origin="stress_place",
                criterion=(lambda _, x: 0 <= x <= 1) if tie else 0.0,
            )


def tee(c, ref, case, model):
    for r in case["rows"]:
        q, p, k, v, u = r["quantity"], r["entity"], r["component"], r["value"], r["unit"]
        if "location" in r:
            inp = next(f for f in case["inputs"]["pipes"] if f["id"] == p)
            loc = ("end_i", "end_j")[[inp["from"], inp["to"]].index(r["location"])]
        if q == "nodal_motion":
            c.add(v, "mm" if u == "m" else "rad", MOTION[("ux", "uy", "uz", "rx", "ry", "rz").index(k)], p)
        elif q == "support_reaction":
            c.add(v, u, "support_reaction_component_v2", p.replace("node:", "support:"), None, k)
        elif q == "member_end_action":
            if k == "Fx":
                c.add(v, u, "pipe_wall_endpoint_action_v2", p, loc, "wall_axial_end_action")
            else:
                c.add(v, u, LOCAL[SLOTS.index(k)], p, loc)
        elif q == "wall_axial_force":
            c.add(v, u, "pipe_wall_axial_force_v2", p, "end_i")
        elif q == "effective_axial_force":
            c.add(v, u, "pipe_effective_axial_force_v2", p, "end_i")
        elif q == "mechanical_axial_force":
            c.add(v, u, key=p + "/mechanical", read=lambda o, p=p: inverse_force(o, p))
        elif q == "axial_membrane_stress":
            c.add(v, u, "pipe_axial_membrane_stress_v2", p, "end_i", None, r["basis"])
        elif q == "tee_intensified_bending_stress":
            c.add(v, u, "branch_intensified_bending_stress_v1", p, loc, "intensified_bending", r["basis"])
            c.add(
                r["bending_moment_magnitude_N_m"],
                "N*m",
                key=p + "/" + loc + "/" + r["basis"] + "/bending",
                read=lambda o, p=p, loc=loc: math.hypot(
                    *(o.scalar((LOCAL[j], p, loc), "N*m") for j in (4, 5))
                ),
            )
        else:
            raise ValueError(q)


def bind(package, observations, tests, *, observe=Compare):
    ref = reference(package)
    index = FAMILIES.index(package)
    objects = [
        c for c in ref["cases"] if c.get("admitted_case", True) and c.get("status") != "mutation_control"
    ]
    require(len(objects) == [10, 27, 10][index], package)
    expected = {
        (c.get("label", c.get("id")), s)
        for c in objects
        for s in (SHEAR if index == 0 else (c["inputs"].get("shear_model", SHEAR[0]),))
    }
    term = [
        "every_admitted_reference_case_solves_on_the_exact_route_within_its_criterion",
        "every_reference_case_binds_on_the_exact_route_within_its_criterion",
        "every_reference_case_solves_on_the_exact_route_within_its_criterion",
    ][index]
    for item, *envs in observations:
        if not any(name == term for _, name in tests[item["id"]]):
            continue
        model = item["request"]["model"]
        candidates = [c for c in objects if model_match(package, ref, c, model)]
        require(len(candidates) == 1, package, item["id"], [c.get("label", c.get("id")) for c in candidates])
        (case,) = candidates
        label = case.get("label", case.get("id"))
        shear = model["pressure_contract"]["shear_model"]
        expected.remove((label, shear))
        job = observe(package, label, item, envs, "case:pressure")
        (reducer_a, reducer_b, tee)[index](job, ref, case, model)
        yield job
    require(not expected, package, expected)


def additional(pkg, observations, tests, *, observe=Compare):
    ref = reference(pkg)
    by_name = {r.get("label", r.get("id")): r for r in ref["cases"]}
    for item, *envs in observations:
        model = item["request"]["model"]
        origins = {test for _, test in tests[item["id"]]}
        if any(t.startswith(("every_reference_case_", "every_admitted_reference_case_")) for t in origins):
            continue
        if pkg == FAMILIES[0]:
            if "the_step_and_its_reference_response_rotate_with_the_entered_geometry" in origins:
                case = by_name["R2A-HELD-S2"]
                obs = Compare(pkg, "R2A-HELD-S2/rotation", item, envs, "case:pressure")
                for node, v in case["results"]["axial_displacement_x_m"].items():
                    obs.motion("node:" + node, [0.6 * val(v), 0.8 * val(v), 0, 0, 0, 0])
                for node, v in case["results"]["reaction_x_N"].items():
                    obs.support("support:" + node, [0.6 * val(v), 0.8 * val(v), 0, 0, 0, 0])
                for m in case["results"]["members"]:
                    obs.add(m["wall_force_N_w_N"], "N", "pipe_wall_axial_force_v2", m["id"], "end_i")
                    for b in BASIS:
                        obs.add(
                            m["axial_membrane_stress_Pa"][b]["axial_membrane_sigma_m"],
                            "Pa",
                            "pipe_axial_membrane_stress_v2",
                            m["id"],
                            "end_i",
                            None,
                            b,
                        )
            elif origins.intersection(
                {
                    "adjacent_body_regions_are_each_checked_as_a_step",
                    "reversing_only_the_body_keeps_the_reference_response",
                }
            ):
                obs = Compare(pkg, "R2A-HELD-S2/topology", item, envs, "case:pressure")
                reducer_a(obs, ref, by_name["R2A-HELD-S2"], model)
            elif origins.intersection(
                {
                    "end_sizes_do_not_enter_the_numbers",
                    "unscaled_and_marker_bodies_keep_their_warnings",
                    "offsets_and_slanted_bodies",
                }
            ):
                if "offsets_and_slanted_bodies" in origins:
                    offset = model["components"][0]["geometry"].get("eccentric_offset")
                    if not offset or any(vector(offset)):
                        continue
                    if any(x["position"]["y"] != 0 or x["position"]["z"] != 0 for x in model["nodes"]):
                        continue
                obs = Compare(pkg, "R2A-HELD/controls", item, envs, "case:pressure")
                reducer_a(obs, ref, by_name["R2A-HELD"], model)
            else:
                continue
        elif (
            pkg == FAMILIES[1]
            and "absent_and_unread_offsets_admit_the_same_actual_geometry_with_identical_numbers" in origins
        ):
            (case,) = [c for c in ref["cases"] if model_match(pkg, ref, c, model)]
            obs = observe(pkg, case["label"] + "/offset", item, envs, "case:pressure")
            reducer_b(obs, ref, case, model)
        elif (
            pkg == FAMILIES[2]
            and "a_junction_closure_is_admitted_with_its_named_warning_and_unchanged_numbers" in origins
        ):
            case = by_name["T1"]
            p = {
                r["id"]: r["pressure"]["value"] * UNIT[r["pressure"]["unit"]][2]
                for r in model["load_cases"][0]["pressure_regions"]
            }
            require(all(v in (1e7, 5e6) for v in p.values()), p)
            obs = Compare(pkg, "T1/closure", item, envs, "case:pressure")
            for row in case["rows"]:
                if row["quantity"] == "nodal_motion" and row["entity"] != "node:T":
                    factor = p.get(row["entity"].replace("node:", "region:"), 0.0) / 1e7
                    k = ("ux", "uy", "uz", "rx", "ry", "rz").index(row["component"])
                    obs.add(factor * row["value"], "mm" if k < 3 else "rad", MOTION[k], row["entity"])
            obs.support("support:T", [0] * 6)
        else:
            continue
        yield obs
