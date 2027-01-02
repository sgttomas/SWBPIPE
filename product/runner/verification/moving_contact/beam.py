"""SI cantilever comparisons using entered dimensions, end equilibrium and compatibility."""

import math
from fractions import Fraction as F

from product.reference.archive import identity
from product.reference.comparison import compare_expected

from ..expected.population import require
from . import BOUNDARY, S6, SPARSE
from .wire import exact


def vals(row, lc, m, formed):
    """On a 4 m cantilever the load is at 2 m. The free tip drops
    5P/16 times the tip flexibility. Constrain only penetration, then
    superpose the prop reaction and the prescribed rigid motion.
    """
    k = row["kind"]
    ent = row["entity_ref"]
    md = row.get("metadata", {})
    c = md.get("component")
    loc = md.get("location")
    if (
        ent in ("solver:linear_static_preview", "nonlinear_supports")
        or k == "nonlinear_support_active_set_state_code"
    ):
        return None
    z = F(0)
    section = m["pipe_segments"][0]["section"]
    ro = section["outside_diameter"]["value"] / 2
    wall = section["wall_thickness"]["value"]
    ri = ro - wall
    inertia = ((math.pi * wall) * (2 * ro - wall)) * (ro * ro + ri * ri) / 4
    require(inertia.hex() == "0x1.0d8ab1e2f9481p-15", "unexpected formed section")
    i = F(inertia if formed else math.nextafter(inertia, 0.0))
    E = F(m["materials"][0]["elastic_modulus"]["value"])
    EI = E * i
    p = -F(lc["primitive_loads"][0]["magnitude"]["value"])
    if "analysis_state" in lc:
        moves = {
            b["dof"]: F(b["value"]["value"])
            for s in lc["analysis_state"]["support_states"]
            for b in s.get("boundary_motion", [])
        }
    else:
        motion = lc["primitive_loads"][1]
        moves = {motion["target"]["dof"]: F(motion["magnitude"]["value"])}
    rise, theta = (moves.get("UZ", z), moves.get("RY", z))
    H = 5 * p / 16 - 3 * EI * (rise - 4 * theta) / 64
    if lc["id"].endswith("BOUNDARY"):
        require(H == (-F(15, 2**48) if formed else 0), "wrong midpoint holding reaction")
    R = max(H, z)
    A = p - R
    B = 4 * R - 2 * p

    def node(x):
        v = F(min(x, 2))
        return (
            rise - x * theta + (-p * v * v * (3 * x - v) + R * x * x * (12 - x)) / (6 * EI),
            theta + (p * v * v - R * x * (8 - x)) / (2 * EI),
        )

    if ent.startswith("node:"):
        w, r = node({"node:A": 0, "node:M": 2, "node:T": 4}[ent])
        if k.startswith("global_nodal_displacement_"):
            return w if k.endswith("_z") else z
        if k.startswith("global_nodal_rotation_"):
            return r if k.endswith("_y") else z
        if k == "displacement_magnitude":
            return abs(w)
    elif ent.startswith("support:"):
        a, b = {"support:ANCHOR": (A, B), "support:PROP": (R, z)}[ent]
        if k == "support_reaction_component_v2":
            return {"Fz": a, "My": b}.get(c, z)
        return {
            "support_reaction_force_magnitude_v2": abs(a),
            "support_reaction_moment_magnitude_v2": abs(b),
            "nonlinear_support_final_reaction": R,
            "nonlinear_support_final_displacement": node(4)[0],
        }[k]
    elif ent.startswith("pipe:"):
        shear, m0 = {"pipe:AM": (A, B), "pipe:MT": (-R, 2 * R)}[ent]
        ro, ri = F(ro), F(ri)
        if k == "pipe_elastic_normal_stress_maximum_v2":
            return max(abs(m0), abs(m0 + 2 * shear)) * ro / i
        x = {"end_i": 0, "end_j": 2, "quarter_1": F(1, 2), "midspan": 1, "quarter_3": F(3, 2)}[loc]
        cut = m0 + shear * x
        v = shear if x == 0 else -shear
        b = -m0 if x == 0 else cut
        if k == "element_global_end_force_v1":
            return v if c == "Fz" else z
        if k == "element_global_end_moment_v1":
            return -b if c == "My" else z
        return {
            "element_local_normal_stress_extreme": (1 if c == "sigma_plus" else -1) * abs(cut) * ro / i,
            "element_local_transverse_shear_stress_maximum": abs(v) * (7 * ro**2 + 3 * ri**2) / (10 * i),
            "element_local_shear_force_y": v,
            "element_local_bending_moment_z": b,
            "element_local_bending_normal_stress_z": cut * ro / i,
            "element_local_axial_force": z,
            "element_local_shear_force_z": z,
            "element_local_bending_moment_y": z,
            "element_local_torsional_moment": z,
            "element_local_axial_normal_stress": z,
            "element_local_bending_normal_stress_y": z,
            "element_local_torsional_shear_stress": z,
        }[k]
    raise ValueError((k, ent))


units = {
    "mm": ("displacement", 0.001),
    "m": ("displacement", 1),
    "N": ("force", 1),
    "N*m": ("moment", 1),
    "Pa": ("stress", 1),
    "MPa": ("stress", 1000000.0),
    "rad": ("rotation", 1),
}


def schema(row):
    md = row.get("metadata", {})
    return (
        row["id"],
        row["kind"],
        row["entity_ref"],
        row["unit"],
        row["basis_ref"]["ref_id"],
        row["basis_ref"]["ref_type"],
        md.get("component"),
        md.get("location"),
    )


def predict(q, roster):
    m = q["model"]
    pred = {}
    for lc in m["load_cases"]:
        cid = lc["id"]
        vv = []
        for row in roster:
            if row["basis_ref"]["ref_id"] != cid:
                continue
            x = vals(row, lc, m, True)
            if x is None:
                continue
            y = vals(row, lc, m, False)
            vv.append((schema(row), x, y))
        require(len(vv) == (267 if "analysis_state" in lc else 195), "missing midpoint section or action")
        pred[cid] = vv
    return pred


def check_extrema(case, specs):
    # Why: The moment is affine on each unloaded span. Its largest magnitude is at an end.
    maxima = {
        row[0]: formed for row, formed, _ in specs if row[1] == "pipe_elastic_normal_stress_maximum_v2"
    }
    for e in case["pipe_stress_extrema"]:
        name = e["result_id"]
        require(name in maxima, "unknown or repeated prop extremum")
        lo, hi = F(e["value_lower_pa"]), F(e["value_upper_pa"])
        require(lo <= maxima.pop(name) <= hi, name + " excludes the formed beam maximum")
        # Why: elastic_extrema.rs bounds the published gap in Pa. CON-02 still judges the response.
        gap = F(e["certified_gap_pa"])
        require(hi - lo <= gap <= (1 + lo) / 10**12, name + " unsupported stress gap")
    require(not maxima, "missing prop extremum")


def unexcited(row, active):
    # Why: These beams bend in XZ. End shear Fz and moment My can retain recovery residues.
    kind = row["kind"]
    if row["entity_ref"] == "support:PROP":
        if kind == "support_reaction_component_v2":
            return not active or row["metadata"]["component"] != "Fz"
        if kind == "support_reaction_moment_magnitude_v2":
            return True
        if kind == "support_reaction_force_magnitude_v2":
            return not active
    if kind in ("support_reaction_component_v2", "element_global_end_force_v1", "element_global_end_moment_v1"):
        return row["metadata"]["component"] in ("Fx", "Fy", "Mx", "Mz")
    return kind in ZERO_COMPONENTS


def check(doc, key, mode, env, roster):
    """Compare every mechanical field against both the formed and the historical section."""
    pred = predict(doc, roster)
    rows = {schema(r): r for r in env["results"]}
    require(
        len(rows) == len(env["results"]) == len({r["id"] for r in rows.values()}) == (1666 if key == S6 else 207),
        "missing or duplicate prop rows",
    )
    require([c["load_case_id"] for c in env["contract_evidence"]["exact_cases"]] == list(pred), "case order")
    for case in env["contract_evidence"]["exact_cases"]:
        check_extrema(case, pred[case["load_case_id"]])
    for cid, specs in pred.items():
        here = [r for r in rows.values() if r["basis_ref"]["ref_id"] == cid]

        def unique(kind, here=here):
            (r,) = [r for r in here if r["kind"] == kind]
            return r

        solver = unique("linear_solver_mode_basis")
        require(
            solver["unit"] == "mode_code"
            and solver["value"] == (1 if mode == SPARSE else 2)
            and "solver_mode=" + mode + ";" in solver["metadata"]["basis"],
            "wrong solve mode",
        )
        state = unique("nonlinear_support_active_set_state_code")
        active = cid in ("load:ACTIVE", "load:ROT-ACTIVE")
        require(state["entity_ref"] == "support:PROP" and state["unit"] == "state_code", "wrong prop")
        exact(float(active), state["value"], cid + " prop sign")
        for name, value in [
            ("iteration_count", 1 if active else 2),
            ("converged_flag", 1),
            ("final_residual_count", 0),
        ]:
            exact(float(value), unique("nonlinear_support_active_set_" + name)["value"], cid + " " + name)
        if not active:
            exact(0.0, unique("nonlinear_support_final_reaction")["value"], "force on open prop")
            require(unique("nonlinear_support_final_displacement")["value"] > 0, "prop penetration")
        meta = dict(case=cid, request=key, reference="midpoint load", states={"support:PROP": int(active)})
        for column in (1, 2):
            req, got = [], []
            for item in specs:
                row = rows[item[0]]
                kind, factor = units[row["unit"]]
                base = dict(id=row["id"], kind=kind)
                value = row["value"] * factor
                if row["entity_ref"] == "node:A" and row["kind"].startswith("global_nodal"):
                    require(value == float(item[column]), "changed prescribed motion")
                if unexcited(row, active):
                    exact(0.0, row["value"], cid + " inactive component")
                req.append(dict(base, value=item[column]))
                got.append(dict(base, value=value))
            report = compare_expected(dict(meta, values=req), dict(meta, solved=True, values=got))
            require(report.passed, f"{key} {mode} {cid} failed midpoint response {report.failures[:2]}")


ZERO_COMPONENTS = {
    "global_nodal_displacement_x",
    "global_nodal_displacement_y",
    "global_nodal_rotation_x",
    "global_nodal_rotation_z",
} | {
    "element_local_" + suffix
    for suffix in (
        "axial_force",
        "shear_force_z",
        "bending_moment_y",
        "torsional_moment",
        "axial_normal_stress",
        "bending_normal_stress_y",
        "torsional_shear_stress",
    )
}


def compare_beam(doc, rows, inertia, mode):
    m = doc["model"]
    p, g, z = [F(x["magnitude"]["value"]) for x in m["load_cases"][-1]["primitive_loads"]]
    p = -p
    E = F(m["materials"][0]["elastic_modulus"]["value"])
    section = m["pipe_segments"][0]["section"]
    ro = F(section["outside_diameter"]["value"]) / 2
    ri = ro - F(section["wall_thickness"]["value"])
    free = z - 64 * p / (3 * E * inertia)
    shear = p * (7 * ro**2 + 3 * ri**2) / (10 * inertia)
    req, got = [], []
    for r in rows:
        name = r["entity_ref"]
        if name in ("solver:linear_static_preview", "nonlinear_supports"):
            continue
        kind = r["kind"]
        comp = r.get("metadata", {}).get("component")
        loc = r.get("metadata", {}).get("location")
        if kind == "nonlinear_support_active_set_state_code":
            require(name == "support:LIFT" and r["value"] == 0, "active release")
            continue
        if name.startswith("node:"):
            x = {
                "global_nodal_displacement_z": z if name == "node:A" else free,
                "displacement_magnitude": z if name == "node:A" else free,
                "global_nodal_rotation_y": 0 if name == "node:A" else 8 * p / (E * inertia),
            }.get(kind, 0)
        elif name == "support:ANCHOR":
            x = {"Fz": p, "My": -4 * p, "force_magnitude": p, "moment_magnitude": 4 * p}.get(comp, 0)
        elif name == "support:LIFT":
            x = {
                "nonlinear_support_final_displacement": free,
                "nonlinear_support_final_relative_displacement": free - g,
            }.get(kind, 0)
        elif kind == "pipe_elastic_normal_stress_maximum_v2":
            x = 4 * p * ro / inertia
        else:
            station = {"end_i": 0, "quarter_1": 1, "midspan": 2, "quarter_3": 3, "end_j": 4}[loc]
            M = (4 - station) * p
            x = {
                "Fz": p if not station else -p,
                "My": -M,
                "shear_force_y": p if not station else -p,
                "bending_moment_z": -M if station else M,
                "bending_normal_stress_z": -M * ro / inertia,
                "sigma_plus": M * ro / inertia,
                "sigma_minus": -M * ro / inertia,
                "tau_v_max": shear,
            }.get(comp, 0)
        unit, factor = units[r["unit"]]
        spec = dict(id=r["id"], kind=unit)
        req.append(dict(spec, value=x))
        got.append(dict(spec, value=r["value"] * factor))
    meta = dict(request=identity(doc), case=BOUNDARY, states={"support:LIFT": "inactive"}, reference="tip load")
    report = compare_expected(dict(meta, values=req), dict(meta, values=got, solved=True))
    require(report.passed and len(req) == 111, f"{mode} physical readings: {report.failures[:2]}")
