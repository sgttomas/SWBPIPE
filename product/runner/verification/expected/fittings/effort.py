"""Constant-effort, explicit load-case and combination bindings."""

import math

from .common import BASIS, SHEAR, SLOTS, Compare, reference, require, val

DOFS = ("UX", "UY", "UZ", "RX", "RY", "RZ")
FORCES = tuple(k.upper() for k in SLOTS)
APPLIED = "constant_effort_support_applied_load"


def linear(c, case, block, pressure):
    for name, values in block["displacements"].items():
        c.motion("node:" + name, [values[k] for k in DOFS])
    for name, values in block["reactions"].items():
        c.support("support:" + name, [values[k] for k in FORCES])
    for member in case["inputs"]["members"]:
        pipe = member["id"]
        by_basis = block.get("section_stress_rows", {}).get(pipe, {})
        wall = pipe in pressure or c.expected["combination"]
        for loc, node in [("end_i", member["from"]), ("end_j", member["to"])]:
            for j, k in enumerate(FORCES):
                c.add(
                    block["member_end_actions_global"][pipe][node][k],
                    "N" if j < 3 else "N*m",
                    "element_global_end_force_v1" if j < 3 else "element_global_end_moment_v1",
                    pipe,
                    loc,
                    SLOTS[j],
                )
            n = val(block["axial_wall_force_N_w"][pipe])
            if wall:
                c.add(n, "N", "pipe_wall_axial_force_v2", pipe, loc)
            else:
                c.add(-n if loc == "end_i" else n, "N", "element_local_axial_force", pipe, loc)
            for basis in BASIS:
                expected = (
                    block["axial_normal_stress_" + pipe][basis]
                    if c.expected["combination"]
                    else by_basis[basis]["ends"][node]["axial_normal_stress"]
                )
                c.add(
                    expected,
                    "Pa" if wall else "MPa",
                    "pipe_axial_membrane_stress_v2" if wall else "element_local_axial_normal_stress",
                    pipe,
                    loc,
                    None,
                    basis,
                )


def add_block(c, case, block, pressure, active, lame=None):
    linear(c, case, block, pressure)
    for pipe, by_basis in block["section_stress_rows"].items():
        member = next(m for m in case["inputs"]["members"] if m["id"] == pipe)
        for basis in BASIS:
            for loc, node in [("end_i", member["from"]), ("end_j", member["to"])]:
                end = by_basis[basis]["ends"][node]
                c.add(
                    end["bending_normal_stress_resultant"],
                    "Pa",
                    key=pipe + "/" + basis + "/" + loc + "/bending",
                    read=lambda o, pipe=pipe, loc=loc, basis=basis: math.hypot(
                        *(
                            o.scalar(
                                ("element_local_bending_normal_stress_" + d, pipe, loc, None, basis),
                                "MPa",
                            )
                            for d in "yz"
                        )
                    ),
                )
                c.add(
                    end["torsional_shear_stress"],
                    "Pa",
                    key=pipe + "/" + basis + "/" + loc + "/torsion",
                    read=lambda o, pipe=pipe, loc=loc, basis=basis: abs(
                        o.scalar(("element_local_torsional_shear_stress", pipe, loc, None, basis), "MPa")
                    ),
                )
                if pipe in pressure and (lame or block.get("lame_rows")):
                    c.lame(pipe, loc, basis, (lame or block["lame_rows"])[basis])
            c.add(
                by_basis[basis]["elastic_normal_maximum"],
                "Pa",
                "pipe_elastic_normal_stress_maximum_v2",
                pipe,
                "governing_station",
                None,
                basis,
            )
        if pipe in pressure:
            for loc in ("end_i", "end_j"):
                c.add(
                    block["effective_axial_force_S"][pipe],
                    "N",
                    "pipe_effective_axial_force_v2",
                    pipe,
                    loc,
                )
    loads = block["constant_effort_applied_load"]
    for output in c.outputs:
        require(
            sum(len(rows) for (kind, entity), rows in output.rows.items() if kind == APPLIED) == len(loads),
            case["label"],
            "applied",
        )
    for load in loads:
        require(load["direction"] == "+" + load["acting_dof"][1:], load)
        c.add(
            load["applied_load"],
            "N",
            APPLIED,
            load["support"],
            "node:" + load["node"] + ":" + load["acting_dof"] + " applied load",
        )
    if active:
        for rec in case["inputs"]["constant_effort_records"]:
            support = rec["id"]
            values = [0] * 6
            for load in loads:
                if load["support"] == support:
                    values[DOFS.index(load["acting_dof"])] = val(load["applied_load"])
            c.support(support, values)


class Difference:
    def __init__(self, left, right):
        require(left.states == right.states == {}, "unexpected changing state")
        self.left, self.right = left, right

    def scalar(self, selector, unit):
        return self.left.scalar(selector, unit) - self.right.scalar(selector, unit)


def subtract(left, right, suffix):
    difference = Compare(
        left.pkg,
        left.label + suffix,
        {"id": left.expected["request"]},
        [o.env for o in left.outputs],
        left.expected["case"],
    )
    difference.outputs = [Difference(a, b) for a, b in zip(left.outputs, right.outputs, strict=True)]
    return difference


def pressure_set(case):
    return [pipe for r in case.get("pressure_regions", []) for pipe in r["members"]]


def bind_ce(package, observations, tests):
    objects = {case["label"]: case for case in reference(package)["cases"] if case["admitted_case"]}
    require(len(objects) == 12, len(objects))
    packets = {}
    for item, old, new in observations:
        t = {name for _, name in tests[item["id"]]}
        model = item["request"]["model"]
        tags = ("EB", "T")[SHEAR.index(model["pressure_contract"]["shear_model"])]
        pressure = "-P" if model["load_cases"][0].get("pressure_regions") else ""
        support = [s for s in model["supports"] if s["family"] == "constant_effort_support"]
        on = bool(support)
        if "ce1_cantilever_binds_with_and_without_the_record" in t:
            label = "CE1-" + tags + pressure
        elif "ce1n_non_consumed_records_apply_nothing" in t:
            require(on, "CE1N")
            label = "CE1N-" + ("ROT" if support[0]["restraints"] == ["RX"] else "2T") + "-" + tags
        elif "ce2_combinations_bind_under_the_unit_factor_sum_rule" in t:
            label = "CE2"
        elif "ce3_load_state_documents_bind_and_the_force_cancels_in_o_minus_s" in t:
            label = "CE3-" + tags + pressure
        else:
            continue
        require(label in objects and (label, on) not in packets, label, on)
        if on:
            (ctl,) = objects[label]["inputs"]["constant_effort_records"]
            require(
                support[0]["id"] == ctl["id"]
                and support[0]["restraints"] == ctl["declared_restraint_dofs"]
                and support[0]["hanger"]["constant_load"]["value"] == val(ctl["hanger.constant_load_N"]),
                label,
            )
        packets[label, on] = (item, old, new)
    require(len(packets) == 19, len(packets))
    for label, case in objects.items():

        def job(on, ident, combo=False, label=label):
            item, old, new = packets[label, on]
            return Compare(package, label, item, (old, new), ident, combination=combo)

        r, x = case["results"], case["inputs"]
        if label.startswith("CE1-"):
            a, b = job(True, "case:main"), job(False, "case:main")
            for j, block, active in [(a, "with_support", True), (b, "without_record", False)]:
                add_block(j, case, r[block], pressure_set(x), active)
                yield j
            diff = subtract(a, b, "/force-only")
            diff.motion("node:B", [r["F_only"]["tip_displacement_B"][k] for k in DOFS])
            diff.support("support:A", [r["F_only"]["reaction_A"][k] for k in FORCES])
            yield diff
        elif label.startswith("CE1N-"):
            a = job(True, "case:main")
            add_block(a, case, r, [], True)
            yield a
        elif label == "CE2":
            for name in ("A", "B"):
                a = job(True, "case:" + name)
                add_block(a, case, r["case_" + name], pressure_set(x["load_cases"][name]), True)
                yield a
            item, old, new = packets[label, True]
            specs = r["combinations"]
            combos = item["request"]["model"]["combinations"]
            require(len(specs) == 9 and len(combos) == 8, label, "count")
            for j, combo in enumerate(combos):
                record = specs[j]
                ident = combo["id"]
                require(ident == f"combination:ce2-{j}", ident)
                for term in combo["terms"]:
                    source = record["factors_binary64"][term["load_case"].split(":")[1]]
                    require(
                        term["factor"] == val(source["exact_dyadic"]) == float(source["decimal_input"]),
                        ident,
                    )
                if record["gate"] == "admitted":
                    b = job(True, ident, True)
                    linear(b, case, record["combined"], [])
                    b.add(
                        record["combined"]["constant_force_in_combined_state"],
                        "N",
                        APPLIED,
                        "support:CE1",
                        "node:B:UZ applied load",
                    )
                    yield b
                else:
                    require(record["gate"].startswith("withheld:") and j in (5, 6, 7), label, j)
                    for e in (old, new):
                        require(
                            not any(q.get("basis_ref", {}).get("ref_id") == ident for q in e["results"]),
                            ident,
                        )
        elif label.startswith("CE3-"):
            pressure = pressure_set(x["states"]["S"])
            require(pressure == pressure_set(x["states"]["O"]), label)
            states = {}
            for name in ("O", "S"):
                a = job(True, "case:" + name)
                add_block(a, case, r["state_" + name], pressure, True, r.get("lame_rows_both_states"))
                yield a
                b = job(False, "case:" + name)
                states[name] = (a, b)
                diff = subtract(a, b, "/force-only")
                diff.motion("node:C", [r["F_only"]["displacement_C"][k] for k in DOFS])
                yield diff
            for operating, sustained in zip(states["O"], states["S"], strict=True):
                diff = subtract(operating, sustained, "/O-minus-S")
                linear(diff, case, r["O_minus_S"], pressure)
                yield diff
        else:
            raise ValueError(label)


def ce_controls(pkg, observations, tests):
    for item, old, new in observations:
        names = {test for _, test in tests[item["id"]]}
        model = item["request"]["model"]
        if "rt_s3_certified_constant_effort_uses_normalized_positive_global_axes" in names:
            (support,) = [s for s in model["supports"] if s["id"] == "support:CE1"]
            axis = ("UX", "UY", "UZ").index(support["restraints"][0])
            require(support["hanger"]["constant_load"] == {"value": 7.25, "unit": "kN"}, item["id"])
            a = Compare(pkg, "RT-S3/" + support["restraints"][0], item, (old, new), "case:main")
            a.add(7250.0, "N", APPLIED, "support:CE1")
            device = [0.0] * 6
            device[axis] = 7250.0
            a.support("support:CE1", device)
            x, y, z = device[:3]
            z -= 3000.0
            a.support("support:A", [-x, -y, -z, 0.0, 5 * z, -5 * y])
            yield a
        if "ce2_withheld_envelope_fixture_is_current" in names:
            spec = next(c for c in reference(pkg)["cases"] if c["label"] == "CE2")
            for key in ("A", "B"):
                a = Compare(pkg, "CE2/2A", item, (old, new), "case:" + key)
                add_block(
                    a,
                    spec,
                    spec["results"]["case_" + key],
                    pressure_set(spec["inputs"]["load_cases"][key]),
                    True,
                )
                yield a
