"""Equilibrium, pressure, held supports and grade-specific generation on the reference system."""

from collections import Counter
from decimal import Decimal
from fractions import Fraction
from math import fsum

from ..binding import direct, readings
from .hydro import PLACES
from .system_common import one, quantity, ref, require, si

CE = "support:RS-CE1"
HYD = "load:RS-HYD"
SUS = "load:RS-SUS"
RELATIVE = 1e-9
FORCES = ("Fx", "Fy", "Fz")
MOMENTS = ("Mx", "My", "Mz")
RS = frozenset(
    {"reference_system", "fixtures/reference_system", "reference_system_full", "reference_system_arrangement"}
)


def total(e, m, cid, component, exclude=None):
    """Read just the reactions used by one force or one moment about the origin."""
    require(m["project"]["units"]["length"] == "m", cid)
    positions = {n["id"]: [n["position"][i] for i in "xyz"] for n in m["nodes"]}
    locations = {s["id"]: positions[s["node"]] for s in m["supports"]}
    require(
        {x["entity_ref"] for x in e.cases[cid] if x["kind"] == "support_reaction_component_v2"}
        == locations.keys(),
        cid + " support coverage",
    )
    terms = []
    for key, xyz in locations.items():
        if key == exclude:
            continue
        value = e.reaction(cid, key, component)
        if component in MOMENTS:
            i, j = ((1, 2), (2, 0), (0, 1))[MOMENTS.index(component)]
            value += xyz[i] * e.reaction(cid, key, FORCES[j]) - xyz[j] * e.reaction(cid, key, FORCES[i])
        terms.append(value)
    return fsum(terms)


def force_moment(record):
    return [
        Decimal(q["decimal"])
        for field in ("support_action_force_N", "support_action_moment_about_origin_N_m")
        for q in record[field]
    ]


def vector_expectation(cid, plain, refs):
    full = refs["full"]
    if cid == "combination:RS-dSAM":
        return [0] * 6
    if cid.startswith("combination:"):
        return force_moment(full["EQ-6"][cid])
    if not plain:
        return force_moment(full["case_resultants"][cid])
    if cid == HYD:
        r = refs["pending"]["key_values"]["fixture_today"]["RS-HYD"]
        return [
            Decimal(q["decimal"])
            for key in (
                "expected_reaction_force_resultant_N",
                "expected_reaction_moment_resultant_about_origin_N_m",
            )
            for q in r[key]
        ]
    r = refs["early"]["key_values"]
    return [
        0,
        0,
        Decimal(r["W_total_N"]["decimal"]),
        *[-Decimal(v["decimal"]) for v in r["weight_moment_about_origin_N_m"]],
    ]


def weight_expectation(cid, plain, refs):
    records = refs["full"]["self_weight_per_member"]
    members = {
        k: v["test_N_per_m" if cid == HYD else "operating_N_per_m"]["value"]
        for k, v in records["members"].items()
    }
    if plain:
        members["pipe:RS-P150"] = members["pipe:RS-P010"]
    weights = {
        f"load:self-weight:{len(cid)}:{cid}:{len(k)}:{k}": ("intensity", "N/m", v) for k, v in members.items()
    }
    for component, entry in records["components"].items():
        if component == "component:RS-R1" and plain:
            continue
        prefix = f"load:self-weight:{len(cid)}:{cid}:component:{len(component)}:{component}"
        weights[prefix + ":force:z"] = ("force", "N", float(Fraction(entry["force_global_z_N"])))
        for axis, x in zip("xyz", entry["moment_about_node_N_m"]):
            if Fraction(x):
                weights[prefix + ":moment:" + axis] = ("moment", "N*m", float(Fraction(x)))
    return weights


def weights(obs, cid, expected):
    state = one(
        (r for r in obs.env["contract_evidence"]["load_reference_states"] if r["load_case_id"] == cid), cid
    )
    entries = [x for x in state["contributions"] if x["owner_kind"] == "stored_primitive"]
    require(Counter(x["source_id"] for x in entries) == Counter(expected.keys()), cid + " load identities")
    result = {}
    for x in entries:
        k = x["source_id"]
        require(x["factor"] == 1.0, cid + " weight scaling")
        require(
            x["dimension"]
            == {"force": "force", "moment": "moment", "intensity": "force_per_length"}[expected[k][0]],
            k,
        )
        result[k] = x["applied_magnitude"]
    return result


def tables():
    return {
        k: ref(p)
        for k, p in [
            ("early", "reference_system"),
            ("pending", "reference_system_pending_cases"),
            ("full", "reference_system_full"),
            ("arr", "reference_system_arrangement"),
            ("ce", "reference_system_r1_ce"),
            ("ope", "reference_system_ope_ref"),
            ("gen", "reference_system_generated_loads_r2"),
        ]
    }


def measure(item, envs, refs):
    m = item["request"]["model"]
    ordinary = "component:RS-R1" not in {c["id"] for c in m["components"]}
    ce = one((s for s in m["supports"] if s["id"] == CE), CE)
    ce_basis = refs["ce" if ce["node"] == "node:RS-100" else "full"]["constant_effort"]
    require(
        ce["node"] == ce_basis["node"]
        and ce["hanger"]["constant_load"]["value"] == float(ce_basis["constant_load_N"]),
        "CE input changed",
    )
    force = float(ce_basis["constant_load_N"])
    full = refs["full"]
    nonlinear = {s["id"] for s in m["supports"] if s.get("nonlinear")}
    cases = [c["id"] for c in m["load_cases"]]
    cases += [
        c["id"] for c in m["combinations"] if c["id"] == "combination:RS-dSAM" or c["id"] in full["EQ-6"]
    ]
    for cid in cases:
        combination = cid.startswith("combination:")
        for env in envs:
            readings(item["id"], cid, combination, env.cases[cid])
        expected = []
        columns = [[] for _ in envs]

        def add(key, kind, nom, read):
            expected.append(quantity(key, kind, nom))
            for out, e in zip(columns, envs, strict=True):
                out.append(e.observed(key, kind, read))

        initial = vector_expectation(cid, ordinary, refs)
        for i, (k, nom) in enumerate(zip(FORCES + MOMENTS, initial, strict=True)):
            add("equilibrium/" + k, "force" if i < 3 else "moment", nom, lambda e: total(e, m, cid, k))
        if not combination:
            for e in envs:
                require(e.states[cid].keys() == nonlinear, (cid, "incomplete nonlinear states"))
            require(
                len(envs) == 1 or envs[0].states[cid] == envs[1].states[cid],
                cid + " changed simultaneous states",
            )
            if cid != HYD:
                if not ordinary and force == 9300:
                    others = full["constant_effort"]["other_supports"][cid]
                    for i, w in enumerate(others["force_N"] + others["reaction_moment_about_origin_N_m"]):
                        add(
                            "without-CE/" + (FORCES + MOMENTS)[i],
                            "force" if i < 3 else "moment",
                            Decimal(w["decimal"]),
                            lambda e: total(e, m, cid, (FORCES + MOMENTS)[i], exclude=CE),
                        )
                if force == 9000:
                    ce_data = refs["ce"]["constant_effort"]
                    add(
                        "without-CE/Fz",
                        "force",
                        ce_data["other_supports_sum_Fz_N"]["value"],
                        lambda e: total(e, m, cid, "Fz", exclude=CE),
                    )
                    for i, w in enumerate(ce_data["other_supports_reaction_moment_about_origin_N_m"]):
                        add(
                            "without-CE/" + MOMENTS[i],
                            "moment",
                            Decimal(w["decimal"]),
                            lambda e: total(e, m, cid, MOMENTS[i], exclude=CE),
                        )
                for comp in FORCES + MOMENTS:
                    add(
                        CE + "/" + comp,
                        "force" if comp in FORCES else "moment",
                        force if comp == "Fz" else 0,
                        lambda e: e.reaction(cid, CE, comp),
                    )
                add(
                    CE + "/applied",
                    "force",
                    force,
                    lambda e: e.read(cid, "constant_effort_support_applied_load", CE, "force"),
                )
            else:
                held = full["held_supports"][cid]
                for e in envs:
                    mark = one(
                        (x for x in e.env["contract_evidence"]["exact_cases"] if x["load_case_id"] == cid),
                        cid,
                    )["test_condition"]
                    require(
                        mark["held_supports"] == held["held_supports"]
                        and sorted(mark["held_support_refs"]) == sorted(held["held_support_refs"]),
                        cid + " held supports",
                    )
                    require(not e.select(cid, "constant_effort_support_applied_load", CE), cid + " CE held")
                for support in held["held_support_refs"]:
                    node = one((s["node"] for s in m["supports"] if s["id"] == support), support)
                    add(support + "/held", "displacement", 0, lambda e: e.disp(cid, node, "UZ"))
            joint = full["joint_pressure"]
            add(
                "joint/pAe",
                "force",
                Fraction(joint["cases"][cid]["joint_pressure_force_N"]),
                lambda e: e.read(
                    cid, "connector_pressure_force_v1", joint["component"], "force", component="pe_x"
                ),
            )
            p = full["pressure_evidence"]
            members = {k for r in p["regions"].values() for k in r["members"]}
            for e in envs:
                supplied = {
                    z["entity_ref"]
                    for z in e.cases[cid]
                    if z["kind"] in ("pipe_lame_radial_stress_v2", "pipe_toroidal_radial_surface_stress_v1")
                }
                require(supplied == members, (cid, "members under pressure", supplied ^ members))
            for member in sorted(members):
                shape = p["published_as"][
                    "arc" if member in p["published_as"]["arc"]["members"] else "straight"
                ]
                for station in PLACES:
                    for section in ("nominal_section", "reduced_section"):
                        for side in ("bore", "outer"):
                            component = shape[side]
                            wanted = Fraction(p["cases"][cid][side + "_radial_stress_Pa"])
                            key = "/".join((member, station, section, component))

                            def pressure(e):
                                rows = e.select(
                                    cid, shape["kind"], member, location=station, component=component
                                )
                                return si(
                                    one(
                                        (
                                            x
                                            for x in rows
                                            if "section_basis=" + section in x["metadata"]["basis"]
                                        ),
                                        key,
                                    ),
                                    "stress",
                                )

                            add(key, "stress", wanted, pressure)
            wanted = weight_expectation(cid, ordinary, refs)
            actual = [weights(e, cid, wanted) for e in envs]
            for k, (kind, unit, value) in wanted.items():
                expected.append(
                    quantity(
                        k, kind, value, origin="without_solve", criterion=abs(value) * RELATIVE, unit=unit
                    )
                )
                for out, readings_by_id in zip(columns, actual, strict=True):
                    out.append(direct(quantity(k, kind, readings_by_id[k], unit=unit)))
        # Why: These references give no independent state answers. State parity is checked separately.
        nominal = dict(
            reference="reference_system" if ordinary else "reference_system_full",
            request=item["id"],
            case=cid,
            values=expected,
            states={},
            combination=combination,
        )
        observed = [
            dict(request=item["id"], case=cid, combination=combination, values=col, solved=True, states={})
            for col in columns
        ]
        yield nominal, observed
