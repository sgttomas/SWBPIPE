"""Read RT-A3 signed end actions, stress sections, contact decisions and Lamé stresses."""

from ..live import lookup
from .base import (
    FINAL,
    NAMES,
    NORMAL,
    SUP,
    Case,
    displacement,
    model,
    num,
    reaction,
    read,
    tag,
    unit,
)

NAME = NAMES[2]


def refkey(c):
    m = c["model"]
    (n,) = m["nonlinear_supports"]
    l = c["load_case"]
    return (
        n["id"],
        num(n.get("clearance_m")),
        n.get("normal", {}).get("kind"),
        num(l["p_Pa"]),
        m["shear_model"],
        tuple(((p, k, num(v)) for p, d in l["nodal_loads"].items() for k, v in d.items())),
    )


def key(m, lc):
    (s,) = [s for s in m["supports"] if "nonlinear" in s]
    n = s["nonlinear"]
    p = lc["pressure_regions"]
    normal = ("explicit" if n.get("normal_reaction") else "derived") if n["behavior"] == "friction" else None
    return (
        s["id"],
        num(n.get("gap")),
        normal,
        num(p[0]["pressure"]) if p else 0,
        m["pressure_contract"]["shear_model"].removesuffix("_annulus_energy_v1"),
        tuple(
            (
                (l["target"]["node"][5:], "F" + l["direction"][-1].upper(), num(l["magnitude"]))
                for l in lc["primitive_loads"]
            )
        ),
    )


def mapcase(r, lc, e, envs):
    m = e["model"]
    c = Case(NAME, e["id"], r, lc["id"], envs)
    c.expect["states"] = {s: tag(t.split("/")[0]) for s, t in e["support_states"].items()}
    for node, d in e["displacements"].items():
        for k, x in d.items():
            c.add(node + "/" + k, unit(k), x, (displacement(k), "node:" + node))
    for s, d in e["reactions"].items():
        for k, x in d.items():
            c.add(s + "/" + k, unit(k), x, (SUP, s, k.capitalize()))
    for member in m["members"]:
        pipe = member["id"]
        for node, where in [(member["from"], "end_i"), (member["to"], "end_j")]:
            end = e["members"][pipe][node]
            root = pipe + "/" + node + "/"
            for k, x in end["wall_end_action_global"].items():
                c.add(
                    root + k,
                    unit(k),
                    x,
                    (
                        "element_global_end_" + ("force" if k[0] == "F" else "moment") + "_v1",
                        pipe,
                        k.capitalize(),
                        where,
                    ),
                )
            region = bool(lc["pressure_regions"])
            for item, kind in [
                ("N_w", "pipe_wall_axial_force_v2"),
                ("S_effective", "pipe_effective_axial_force_v2"),
            ]:
                c.add(
                    root + item,
                    "N",
                    end[item],
                    (kind, pipe, None, where)
                    if region
                    else lambda rows: (
                        (-1 if where == "end_i" else 1)
                        * rows.get("N", "element_local_axial_force", pipe, None, where)
                    ),
                )
            for basis in ("nominal_section", "reduced_section"):
                c.add(
                    root + "stress/" + basis,
                    "Pa",
                    end["axial_wall_stress"],
                    (
                        "pipe_axial_membrane_stress_v2" if region else "element_local_axial_normal_stress",
                        pipe,
                        None,
                        where,
                        basis,
                    ),
                )
                if member["kind"] == "straight":
                    for k, x in e.get("lame_rows_unchanged_by_supports", {}).items():
                        noun, side = k.split("_")
                        c.add(
                            root + k + "/" + basis,
                            "Pa",
                            x,
                            (
                                "pipe_lame_" + noun + "_stress_v2",
                                pipe,
                                "lame_" + side + "_" + noun + "_stress",
                                where,
                                basis,
                            ),
                        )
    for inp in m["nonlinear_supports"]:
        sid = inp["id"]
        block = e["nonlinear_supports"][sid]
        factor = 1 if inp.get("closes", "+") == "+" else -1
        u = lambda z: z.get("m", "nonlinear_support_final_displacement", sid)
        force = lambda z: z.get("N", FINAL, sid)
        if inp["kind"] == "gap":
            sep = lambda z: num(inp["clearance_m"]) - factor * u(z)
            contact = lambda z: -factor * force(z)
        else:
            sep, contact = (u, force)
        mappings = {"u_d": u, "reaction": force, "separation": sep, "contact": contact}
        if inp["kind"] == "friction":
            mu = num(inp["mu"])
            n = inp["normal"]
            if n["kind"] == "derived":
                (src,) = [
                    s
                    for s in m["linear_restraints"]
                    if s["node"] == n["source_node"] and s["dof"] == n["source_dof"]
                ]
                mappings["source_reaction"] = (SUP, src["id"], reaction(src["dof"]))
                normal = lambda z: z.get("N", NORMAL, sid)
            else:
                normal = lambda z: z.get("N", "nonlinear_support_friction_normal_reaction_input", sid)
            mappings.update(
                {
                    "N": normal,
                    "muN": lambda z: mu * normal(z),
                    "stick_margin": lambda z: mu * normal(z) - abs(force(z)),
                }
            )
        for k, x in block.items():
            if k != "state":
                c.add(sid + "/" + k, "m" if k in ("separation", "u_d") else "N", x, mappings[k])
    return c


def cases(items, unused):
    refs = {refkey(c): c for c in read(NAME)["cases"]}
    found = set()
    for r in items:
        m = model(r)
        envs = lookup(r)
        for lc in m["load_cases"]:
            token = key(m, lc)
            if token not in refs:
                unused.append((r["id"], lc["id"], "altered gap reference loads"))
                continue
            c = refs[token]
            found.add(c["id"])
            yield mapcase(r, lc, c, envs)
    if len(found) != len(refs) or len(found) != 21:
        raise ValueError(("missing reference cases", set((c["id"] for c in refs.values())) - found))
