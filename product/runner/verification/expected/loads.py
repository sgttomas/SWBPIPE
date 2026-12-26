"""Compare carried load references at the two sparse value entries."""

import hashlib
import json
import math
import struct
import subprocess
from collections import Counter, defaultdict
from contextlib import closing
from copy import deepcopy
from fractions import Fraction
from functools import lru_cache

from product.reference.archive import DATA, encode, identity, inventory, lines

from . import binding, components, live
from .live import all_pairs, bins, roots

BASE = DATA.parent / "validation/references"
PACKAGES = [
    "seismic_component_weight",
    "w15_component_weight",
    "w15_rigid_scaling",
    "w15c_eccentric_reducer",
    "w16_exact_equivalent_static",
    "w16_imposed_motion",
    "w16_timoshenko_partial_wind",
    "w9_benchmarks",
]
SCW, WEIGHT, RIGID, REDUCER, STATIC, MOTION, WIND, W9 = PACKAGES
EXPECTED = {
    SCW: (72, 6210, 107, 185),
    WEIGHT: (36, 1080, 22, 22),
    RIGID: (26, 1754, 34, 34),
    REDUCER: (17, 1326, 28, 28),
    STATIC: (8, 449, 53, 70),
    MOTION: (3, 270, 22, 25),
    WIND: (17, 1220, 20, 21),
    W9: (3, 270, 10, 10),
}
KINDS = {
    "N": "force",
    "N*m": "moment",
    "m": "displacement",
    "rad": "rotation",
    "Pa": "stress",
    "N/m": "force_per_length",
}
STATIONS = {"0": "end_i", "1/4": "quarter_1", "1/2": "midspan", "3/4": "quarter_3", "1": "end_j"}
END = dict(
    zip(
        "Fx Fy Fz Mx My Mz".split(),
        "axial_force shear_force_y shear_force_z torsional_moment bending_moment_y bending_moment_z".split(),
    )
)
INDEX = {}
CASES = {}
CALLS = defaultdict(set)
COUNT = defaultdict(Counter)
CHECKED = defaultdict(set)
CLAIMS = defaultdict(set)
COVERED = defaultdict(set)
REPORT = []
SEEN = set()
MISS = []
POSITIONS = []
OBS = {}
NOACC = {f"W15-R-S{10**n}-{model}" for n in range(5, 9) for model in ["TIM", "EB"]} | {"W15-T-FREE-S1000000"}


def require(ok, *why):
    if not ok:
        raise ValueError(why)


@lru_cache(maxsize=1)
def membership():
    populations = {p: set() for p in PACKAGES}
    for item in inventory():
        if item.get("group"):
            for p in set(PACKAGES) & set(item["packages"]):
                populations[p].add(item["id"])
    return populations


def initialize():
    """Verify each reference's frozen bytes and derive identities from the archived original calls."""
    for p in PACKAGES:
        source = BASE / p / "references.json"
        raw = source.read_bytes()
        (expected,) = [
            l.split()[0]
            for l in (source.parent / "SHA256SUMS").read_text().splitlines()
            if l.endswith("  references.json")
        ]
        require(hashlib.sha256(raw).hexdigest() == expected, p, "digest")
        INDEX[p] = json.loads(raw)
        checks = INDEX[p]["crosscheck"]
        if p == SCW:
            require(all((c["count"] == c["agreeing"] for c in checks)), "source cross-checks", p)
            require(all((c["holds"] for c in INDEX[p]["row_identity"])), "source row identity")
            require(INDEX[p]["binary64_input_check"]["discrete_outcome_changes"] == 0, "discrete changes")
        else:
            require(all((c["agrees"] for c in checks)), "source cross-checks", p)
        if p == WIND:
            element = INDEX[p]["element_controls"]
            require(len(element) == 43 and all((c["agrees"] for c in element)), "element derivations")
        CASES[p] = {r["id"]: r for r in INDEX[p]["cases"]}
        require(len(CASES[p]) == len(INDEX[p]["cases"]) == EXPECTED[p][0], p, "reference count")
        require(sum((len(c["rows"]) for c in CASES[p].values())) == EXPECTED[p][1], p, "reference rows")
    for c in lines(DATA / "calls.jsonl.gz"):
        if c["request"] and set(c["packages"]) & set(PACKAGES):
            CALLS[c["request"]].add(c["test"])


def scalar(r):
    return r["value"] if isinstance(r, dict) else r


def tag(c):
    return (
        c["row"]
        if "row" in c
        else "/".join((c.get(k, "") for k in ["quantity", "entity", "component", "station", "section_basis"]))
    )


def unit(r):
    if "unit" in r:
        return r["unit"]
    u = r["row"].split("/")[-1][0]
    return {"u": "m", "r": "rad", "q": "N/m", "F": "N", "M": "N*m"}[u]


def quantity(key, u, value, **options):
    require(type(value) in (int, float) and math.isfinite(value), key, value)
    return dict(id=key, kind=KINDS[u], unit=u, value=value, **options)


def get(row, *path):
    for k in path:
        if isinstance(row, dict) and k in row or (type(row) == list and type(k) == int and (len(row) > k)):
            row = row[k]
        else:
            return None
    return row


def preview_basis(env, cid, entity, model):
    """W16C's original preview stresses use wall less mill tolerance, including the millimetre inputs."""
    contract = env["producer"]["semantic_contract_id"]
    if contract == "openpipestress.result_semantics/0.3.0/preview-physics-2":
        return ""
    require(contract in (
        "openpipestress.result_semantics/0.3.0/pressure-3",
        "openpipestress.result_semantics/0.3.0/pressure-source-1",
    ), cid, "unknown section contract", contract)
    (pipe,) = (p for p in model["pipe_segments"] if p["id"] == entity)
    section = dict(pipe["section"])
    for name in ("outside_diameter", "wall_thickness", "mill_tolerance"):
        q = section[name]
        require(q["unit"] in ("m", "mm"), cid, name, q)
        if q["unit"] == "mm":
            section[name] = dict(unit="m", value=q["value"] / 1000)
    (case,) = (c for c in env["contract_evidence"]["exact_cases"] if c["load_case_id"] == cid)
    (record,) = (s for s in case["pipe_sections"] if s["pipe_id"] == entity)
    basis = components.single_section(dict(pipe, section=section), record)
    require(basis == "mill_section", cid, entity, "expected a positive mill deduction")
    return basis


def row_index(env, cid, combo, model=None):
    require(env["status"]["mechanics"] == "MECHANICS_SOLVED", cid, "refused")
    index = defaultdict(list)
    for r in env["results"]:
        basis = r.get("basis_ref") or {}
        if basis.get("ref_id") == cid and basis.get("ref_type") == ("combination" if combo else "load_case"):
            index[r["kind"], r["entity_ref"]].append(r)
    require(index, cid, "no results")
    require(
        not any((kind == "nonlinear_support_active_set_state_code" for kind, entity in index)),
        "unexpected support states",
        cid,
    )

    def read(kind, entity, component, u, station=None, section=None, raw=False):
        if section == "preview_section":
            section = preview_basis(env, cid, entity, model)

        def match(r):
            m = r["metadata"]
            return (
                (component is None or m["component"] == component)
                and (station is None or m["location"] == station)
                and (section is None or m["basis"].partition("section_basis=")[2] == section)
            )

        found = [r for r in index[kind, entity] if match(r)]
        require(len(found) == 1, cid, kind, entity, component, station, section, len(found))
        r = found[0]
        if section == "mill_section":
            require(r["id"].endswith(":mill-section"), cid, entity, "incorrect mill stress identity")
        require(r["unit"] == u, kind, r["unit"], u)
        return r if raw else binding.source(r)["value"]

    return read


def nodal(read, entity, c, u):
    q = "displacement" if c.startswith("u") else "rotation"
    require(u == ("m" if q == "displacement" else "rad"), entity, c, u)
    item = f"nodal_{q}_{c[1:]}"
    return read("global_" + item, entity, item, "mm" if u == "m" else "rad") / (1000.0 if u == "m" else 1.0)


def observed(read, r):
    u = unit(r)
    ent = r["entity"]
    c = r["component"]
    q = r["quantity"]
    if q == "support_reaction":
        return read("support_reaction_component_v2", ent, c, u)
    if q == "support_reaction_magnitude":
        return read("support_reaction_" + c + "_v2", ent, None, u)
    if q == "nodal_motion":
        return nodal(read, ent, c, u)
    if q == "section_action":
        return read("element_local_" + c, ent, c, u, STATIONS[r["station"]]) * (
            -1 if r["station"] == "0" else 1
        )
    if q == "section_stress":
        require(u == "Pa", q, u)
        return (
            read("element_local_" + c, ent, c, "MPa", STATIONS[r["station"]], r["section_basis"]) * 1000000.0
        )
    if q == "elastic_maximum":
        return read("pipe_elastic_normal_stress_maximum_v2", ent, c, u, None, r["section_basis"])
    if q == "wall_axial_force":
        return read("pipe_wall_axial_force_v2", ent, None, u, STATIONS[r["station"]])
    raise ValueError(q)


def scw_value(read, r, case):
    """Use published end actions for distributed intensity and free-node wrench by equilibrium."""
    bits = r["row"].split("/")
    c = bits[-1]
    u = unit(r)
    x = [float(Fraction(INDEX[SCW]["inputs"]["L_" + n]["exact"])) for n in ("ab", "bc", "cd")]
    pos = dict(zip("ABCD", [0, x[0], x[0] + x[1], sum(x)]))
    members = ["AB", "BC", "CD"]
    supports = ["A", "D"] if case["model"] == "FIXED" else ["A"]

    def reaction(s, c):
        return read("support_reaction_component_v2", "support:" + s, c, "N" if c[0] == "F" else "N*m")

    def end(m, e, c):
        return read("element_local_" + END[c], m, END[c], "N" if c.startswith("F") else "N*m", "end_" + e)

    if bits[0] == "disp":
        return nodal(read, bits[1], c, u)
    if bits[0] == "reaction":
        return reaction(bits[1], c)
    if bits[0] == "end":
        return end(bits[1], bits[2], c)
    if bits[0] == "load":
        m = bits[1]
        if c[0] == "q":
            force = "F" + c[1]
            return -(end(m, "i", force) + end(m, "j", force)) / (pos[m[1]] - pos[m[0]])
        require(m not in supports, "not a free node", m)
        return sum((end(i, "ij"[i.index(m)], c) for i in members if m in i))
    if bits[0] == "resultant":
        return -sum(
            (
                reaction(s, c)
                + {"My": -pos[s] * reaction(s, "Fz"), "Mz": pos[s] * reaction(s, "Fy")}.get(c, 0.0)
                for s in supports
            )
        )
    raise ValueError(bits)


def check_values(p, name, rid, cid, expected, *values, combo=False, negative=False, noacc=False, absent=()):
    """Keep the wrong-rule controls separate from unasserted accuracy and product agreement."""
    key = (p, name, rid, cid)
    require(key not in SEEN, "duplicate", key)
    SEEN.add(key)
    require(expected and all(len(expected) == len(v) + len(absent) for v in values), "count mismatch", key)
    header = dict(reference=p + "/" + name, request=rid, case=cid, combination=combo, states={})
    target = dict(header, values=expected)
    if noacc:
        require(p == RIGID and name in NOACC, "unsupported exception", key)
        source = (BASE / RIGID / "README.md").read_text()
        sentence = " ".join(
            source[source.index("The decades from 1e3") :].split(" These references are")[0].split()
        )
        require("only, never an accuracy" in sentence, "missing no-accuracy clause")
        target.update(no_accuracy=sentence, carried=True)
    cases = [dict(header, values=v, solved=True) for v in values]
    new = values[-1]
    moved = cases[-1]
    change = live.judge(target, *cases) if negative else live.compare("loads", target, *cases)
    counts = COUNT[p]
    counts["calls"] += 1
    CHECKED[p].add(name.split("/")[0])
    if negative:
        require(
            not change.passed
            and change.head.failures
            and (not change.head.issues)
            and all(r.failures and not r.issues for r in live.reports(change)),
            "wrong rule not distinguished",
            key,
        )
        counts["negative"] += 1
    elif noacc:
        require(all(r.no_accuracy for r in live.reports(change)), key)
        counts["precision"] += 1
    else:
        if not all(r.passed for r in live.reports(change)):
            MISS.append((key, *(r.failures for r in live.reports(change))))
        counts["measured"] += len(change.head.measurements)
        require(len(change.head.measurements) + len(absent) == len(expected), "missing measurement", key)
        if absent:
            require(set(change.head.issues) == {k + " missing" for k in absent}, "unreported missing peak", key)
        if not change.head.issues and change.passed:
            sample = dict(moved, values=new[1:])
            require(not live.judge(target, *cases[:-1], sample).passed, "omission accepted", key)
            sample = dict(moved, values=[dict(new[0], value=abs(new[0]["value"]) * 10 + 1e30), *new[1:]])
            require(not live.judge(target, *cases[:-1], sample).passed, "mutation accepted", key)
            counts["adverse"] += 2
    counts["observed"] += len(expected)
    REPORT.append(
        (
            p,
            name,
            rid,
            cid,
            len(expected),
            len(change.head.measurements),
            len(change.head.failures),
            negative,
            noacc,
        )
    )


def body(
    p, name, item, envs, cid=None, *, keep=None, combo=False, negative=False, modified=None, difference=None
):
    """Pair every applicable row by quantity, entity, component, station and named section basis."""
    rid = item["id"]
    m = item["request"]["model"]
    if cid is None:
        cid = m["load_cases"][0]["id"]
    require(
        any((c["id"] == cid for c in m["combinations" if combo else "load_cases"])), name, cid, "wrong case"
    )
    require(not any((s.get("nonlinear") for s in m["supports"])), p, name, "requires simultaneous readings")
    case = CASES[p][name]
    inputs = case["rows"]
    if keep:
        inputs = [r for r in inputs if keep(r)]
    rs = []
    for r in inputs:
        if r["quantity" if p != SCW else "row"] == "wall_axial_force":
            rs.extend((dict(r, station=s) for s in STATIONS))
        else:
            rs.append(r)
    expected = []
    for r in rs:
        e = modified(r) if modified else r["value"]
        annotation = {}
        if (
            not combo
            and p in (W9, MOTION)
            and (r["entity"] == "node:d")
            and (r["quantity"] == "nodal_motion")
            and (e != 0)
        ):
            annotation = dict(origin="without_solve", criterion=1e-09 * abs(e))
            COUNT[p]["prescribed_checks"] += 1
        expected.append(quantity(tag(r), unit(r), e, **annotation))
    results = []
    absent = []
    for n, env in enumerate(envs):
        read = row_index(env, cid, combo, m)
        if difference:
            minus = row_index(difference[n], cid, combo)
        actual = []
        for r in rs:
            if p == WIND and r["quantity"] == "elastic_maximum" and getattr(live.report, "without_search", False):
                require(len(envs) == 1 and not any(x["kind"] == "pipe_elastic_normal_stress_maximum_v2"
                                                    for x in env["results"]), "unexpected peak publication")
                absent.append(tag(r))
                POSITIONS.append((p, name, rid, cid, tag(r), n, r["governing_fraction"], None))
                continue
            mapped = r
            if p == MOTION and "motion_on_a_different_dof_of_the_same_node_is_allowed" in CALLS[rid]:
                if r["entity"] == "support:d" and r["component"] == "Fz":
                    mapped = dict(r, entity="support:d-z")
            with binding.capture() as sources:
                value = scw_value(read, r, case) if p == SCW else observed(read, mapped)
                if difference:
                    value -= observed(minus, r)
            actual.append(quantity(tag(r), unit(r), value, published=sources))
            if "governing_fraction" in r:
                selected = read(
                    "pipe_elastic_normal_stress_maximum_v2",
                    r["entity"],
                    r["component"],
                    "Pa",
                    None,
                    r["section_basis"],
                    True,
                )
                (ec,) = [c for c in env["contract_evidence"]["exact_cases"] if c["load_case_id"] == cid]
                (extremum,) = [c for c in ec["pipe_stress_extrema"] if c["result_id"] == selected["id"]]
                POSITIONS.append(
                    (p, name, rid, cid, tag(r), n, r["governing_fraction"], extremum["station_fraction"])
                )
        results.append(actual)
    if p == RIGID and name in NOACC:
        for env in envs:
            warnings = [d for d in env["diagnostics"] if d["code"] == "RIGID_COMPONENT_SCALE_PRECISION"]
            require(len(warnings) == 1 and warnings[0]["severity"] == "warning", rid, "precision warning")
    check_values(
        p,
        name,
        rid,
        cid,
        expected,
        *results,
        combo=combo,
        negative=negative,
        noacc=p == RIGID and name in NOACC,
        absent=absent,
    )
    CLAIMS[p].add(rid)
    COVERED[p].update(((name, tag(r)) for r in inputs))


def w15(item, p):
    m = item["request"]["model"]
    c = m["components"][0]
    l = m["load_cases"][0]
    shear = get(m, "pressure_contract", "shear_model")
    beam = "TIM" if shear == "timoshenko_annulus_energy_v1" else "EB"
    s = scalar(get(c, "modifiers", "stiffness_scaling_user_value")) or 1
    scale = "1_4" if s == 0.25 else str(int(s))
    if p == WEIGHT:
        v = c["geometry"]["center_of_gravity"]
        axes = "".join((a.upper() for a in "xyz" if v[a]))
        f = l["primitive_loads"][0]
        return f"W15-B-CANT-{axes}-G{('+' if scalar(f['magnitude']) > 0 else '-')}{f['direction'][-1].upper()}-S{scale}-{beam}"
    if p == RIGID:
        if l.get("pressure_regions"):
            return "W15-P-S4"
        if l["primitive_loads"] and l["primitive_loads"][0]["category"] == "concentrated_force":
            return f"W15-R-S{scale}-{beam}"
        if len(m["supports"]) == 1:
            return "W15-T-FREE-S1000000"
        if not shear:
            selector = (
                "INTERP"
                if "modulus_basis_temperature" in l
                else "NAMED"
                if "modulus_basis_ref" in l
                else "MAT"
            )
            return f"W15-T-PF-{selector}-S{scale}"
        selection = l["analysis_state"]["element_states"][0]["material_selection"]["kind"]
        fit = m["reference_configurations"][0]["member_references"][0]["fit"]["kind"]
        selector = {
            "explicit_base_properties": "MAT-THERMAL" if fit == "none" else "CANCEL",
            "exact_point": "NAMED-FIT",
            "temperature_interpolation": "INTERP-FITONLY",
        }[selection]
        return f"W15-T-EX-{selector}-S{scale}"
    if not l["primitive_loads"] or l["primitive_loads"][0]["category"] == "thermal":
        if len(m["supports"]) == 1:
            return "W15C-T-S1000"
        selector = "TF"
    elif c["node"] == "node:b":
        selector = "O"
    elif next((x for x in m["pipe_segments"] if x["id"] == "body:a-b"))["from"] == "node:b":
        selector = "R"
    elif l["primitive_loads"][0]["direction"] == "global_y":
        selector = "Z"
    elif not c["geometry"]["eccentric_offset"]["y"]:
        selector = "P0"
    else:
        selector = "P"
    return f"W15C-{selector}-S{scale}-{beam}"


def generated_forces(item, envs):
    name = "SCW-CANT-EX-SEISMIC-XYZ"
    reference = {r["row"]: r["value"] for r in CASES[SCW][name]["rows"]}
    measured = []

    def number(s):
        return struct.unpack(">d", bytes.fromhex(s))[0]

    for env in envs:
        (case,) = [r for r in env["contract_evidence"]["exact_cases"] if r["load_case_id"] == "case:s"]
        record = case["equivalent_static"]
        ids = record["generated_load_ids"]
        require(len(set(ids)) == len(ids), "repeated generated ID", name)
        forces = {}
        moments = dict.fromkeys("xyz", 0.0)
        sources = {part + axis: [] for part in "FM" for axis in "xyz"}
        seen = set()
        for axis, entry in zip("xyz", record["component_forces"], strict=True):
            require(
                entry["axis"] == "global_" + axis
                and entry["component_ref"] == "component:valve"
                and (entry["node_ref"] == "C"),
                entry["axis"],
            )
            require(
                number(entry["weight_N"]) == 2350.0 and entry["force"]["load_id"] in ids,
                "weight and identity",
            )
            seen.add(entry["force"]["load_id"])
            force = binding.generated_load(entry["force"], "N")
            forces[axis] = force["value"]
            sources["F" + axis].append(binding.published(force))
            require(
                {v["axis"] for v in entry["moments"]} == {"global_" + a for a in "xyz" if a != axis}
                and len(entry["moments"]) == 2,
                "couple axes",
            )
            for moment in entry["moments"]:
                seen.add(moment["load_id"])
                direction = moment["axis"][-1]
                raw = binding.generated_load(moment, "N*m")
                sources["M" + direction].append(binding.published(raw))
                moments[direction] += raw["value"]
        require(len(seen) == 9 and seen <= set(ids), "weight components not linked")
        measured.append(
            [
                quantity("load/C/" + component + axis, u, f[axis], published=sources[component + axis])
                for component, u, f in [("F", "N", forces), ("M", "N*m", moments)]
                for axis in "xyz"
            ]
        )
    expected = [
        quantity(
            r["id"],
            r["unit"],
            reference[r["id"]],
            origin="without_solve",
            criterion=1e-09 * abs(reference[r["id"]]),
        )
        for r in measured[0]
    ]
    check_values(SCW, name + "/direct", item["id"], "case:s", expected, *measured)
    body(SCW, name, item, envs, "case:s")


def seismic(item, envs, tests):
    """Use the historical warning-test documents to exercise the self-weight cases too."""
    route = "EX" if "pressure_contract" in item["request"]["model"] else "PF"
    if "a_zero_g_factor_keeps_the_component_replacement" in tests:
        body(SCW, f"SCW-CANT-{route}-SEISMIC-Y", item, envs, "case:zero-x")
    if "a_replaced_member_s_mass_is_not_read_and_a_fallback_member_s_is" in tests:
        body(SCW, f"SCW-CANT-{route}-SEISMIC-XYZ", item, envs, "case:s")
    if "the_exact_record_carries_each_component_force_and_reproduces_the_reference_loads" in tests:
        generated_forces(item, envs)
    by_id = {c["id"].removeprefix("case:"): c for c in item["request"]["model"]["load_cases"]}
    if "generation_is_independent_of_an_applied_weight_case" in tests:
        prefix = "SCW-CANT-" + ("EX-" if "pressure_contract" in item["request"]["model"] else "PF-")
        if "the_exact_record_carries_each_component_force_and_reproduces_the_reference_loads" not in tests:
            body(SCW, prefix + "SEISMIC-XYZ", item, envs, "case:s")
        if "weight" in by_id:
            body(SCW, prefix + "WEIGHT-NZ", item, envs, "case:weight")
    if "a_case_without_a_component_item_keeps_its_earlier_record" in tests:
        consumed = item["request"]["model"]["components"][0]["mechanics_interface"]["solver_consumption"]
        name = "BND-NONE-SEISMIC-XYZ-G10" if consumed == "not_solver_consumed" else "CTRL-ZERO-AS-NOT-APPLIED"
        body(SCW, "SCW-CANT-EX-" + name, item, envs, "case:s")
    if "every_frozen_warning_expectation_is_reproduced" not in tests:
        return
    for name, c in by_id.items():
        if name == "weight":
            continue
        ref = CASES[SCW][name]
        for env in envs:
            warnings = [
                d
                for d in env["diagnostics"]
                if d["code"] == "EQUIVALENT_STATIC_SEISMIC_GRAVITY_DIFFERS"
                and d["affected_refs"][0] == c["id"]
            ]
            anticipated = "weight" in by_id and ref["expected_model_check_warning"]["expected"]
            require(
                len(warnings) == int(anticipated) and all((d["severity"] == "warning" for d in warnings)),
                name,
                "warning",
            )
            COUNT[SCW]["warning_observations"] += len(warnings)
        require(ref["role"] == "reference", name)
        body(SCW, name, item, envs, c["id"])
    if "weight" in by_id:
        first = next((n for n in by_id if n != "weight"))
        prefix = "-".join(first.split("-")[:3]) + "-"
        tail = first[len(prefix) :]
        suffix = {
            "TWO-SEISMIC-XYZ": "TWO-",
            "BND-BITS-SEISMIC-XYZ": "BND-BITS-",
            "BND-NONE-SEISMIC-XYZ-G10": "BND-NONE-",
            "CTRL-ZERO-AS-NOT-APPLIED": "BND-ZERO-",
            "SEISMIC-X": "",
        }[tail]
        name = prefix + suffix + "WEIGHT-NZ"
        body(SCW, name, item, envs, "case:weight", negative=CASES[SCW][name]["role"] == "limit")
        return
    controls = {
        "SEISMIC-XYZ": ["CTRL-A-TODAY", "CTRL-B-DOUBLE", "CTRL-C-NO-MOMENT"],
        "SEISMIC-XYZ-G10": ["CTRL-G-RESCALED", "CTRL-K-TIMES-WEIGHT-CASE"],
        "TWO-SEISMIC-XYZ": ["CTRL-TWO-KEYED-ON-MAPPED"],
        "CTRL-ZERO-AS-NOT-APPLIED": ["BND-ZERO-SEISMIC-XYZ-G10"],
    }
    for name, c in by_id.items():
        prefix = "-".join(name.split("-")[:3]) + "-"
        for ctrl in controls.get(name[len(prefix) :], []):
            body(SCW, prefix + ctrl, item, envs, c["id"], negative=True)


def wind_ref(m):
    lc = m["load_cases"][0]
    wind = lc["equivalent_static"]["wind"]
    pipe_ids = [p["id"] for p in m["pipe_segments"]]

    def match(c):
        spec = c["request"]
        if "marks" not in spec or c["shear_model"] != m["pressure_contract"]["shear_model"]:
            return False
        if set(pipe_ids) != set(spec["marks"]):
            return False
        if "length_m" in spec and "node_b" not in spec:
            xyz = m["nodes"][1]["position"]
            if [scalar(xyz[a]) for a in "xyz"] != [float(Fraction(spec["length_m"])), 0.0, 0.0]:
                return False
        if "node_b" in spec:
            xyz = m["nodes"][1]["position"]
            if [scalar(xyz[a]) for a in "xyz"] != [float(Fraction(x)) for x in spec["node_b"]]:
                return False
        expected = sorted(
            (
                (member, float(Fraction(a)), float(Fraction(b)))
                for member, spans in spec["marks"].items()
                for a, b in spans
            )
        )
        actual = sorted(
            (
                (s["pipe_ref"], scalar(s["start_fraction"]), scalar(s["end_fraction"]))
                for s in wind["exposed_spans"]
            )
        )
        if not actual:
            actual = sorted(((member, 0, 1) for member in wind["exposed_pipe_refs"]))
        return expected == actual

    names = [k for k, c in CASES[WIND].items() if match(c)]
    require(len(names) == 1, "wind case identity", names, lc["id"], wind)
    return names[0]


def equivalent(item, envs, tests):
    """Match generated load variants to the subsets applicable to their geometry and sources."""
    m = item["request"]["model"]
    if m["project"]["id"] != "project:w16c":
        return
    direct = {
        "every_reference_case_matches_its_closed_form_on_its_route",
        "non_si_inputs_match_the_si_references",
        "load_state_documents_generate_as_the_plain_document_does",
    }
    direct.update(
        {
            "a_hydrostatic_test_case_does_not_put_its_contents_into_a_seismic_case",
            "a_declared_difference_over_generating_load_state_cases_is_refused",
            "a_case_without_generation_publishes_no_record",
            "a_generating_case_without_its_analysis_state_is_refused_by_name",
            "the_readers_bind_the_load_state_record_of_generated_sources",
        }
    )
    tail = {
        "replaced_spans_are_skipped_by_seismic_and_refused_for_wind",
        "a_rigid_component_scale_multiplies_stiffness_not_mass",
    }
    variants = {
        "shared_sections_generate_per_member",
        "authored_and_generated_loads_mix",
        "timoshenko_partial_span_wind_matches_the_reference",
    }
    if "certified_source_controls" in tests and m["load_cases"][0]["primitive_loads"]:
        variants.add("certified_source_controls")
    if not tests & (direct | tail | variants):
        return
    lc = m["load_cases"][0]
    es = lc["equivalent_static"]
    if "timoshenko_partial_span_wind_matches_the_reference" in tests:
        name = wind_ref(m)
        if name != "W16T-CANT-FULL-SPANS":
            body(
                WIND,
                name,
                item,
                envs,
                keep=lambda r: (
                    r["quantity"] in {"support_reaction", "nodal_motion", "section_action", "section_stress"}
                ),
            )
            CLAIMS[STATIC].add(item["id"])
            return
    route = (
        "PF"
        if not m.get("pressure_contract")
        else "EX-TIMOSHENKO"
        if m["pressure_contract"]["shear_model"].startswith("timoshenko")
        else "EX-EB"
    )
    load = (
        "SEISMIC"
        if es.get("seismic")
        else "WIND-PARTIAL"
        if es["wind"]["exposed_spans"] and scalar(es["wind"]["exposed_spans"][0]["start_fraction"]) > 0
        else "WIND-FULL"
    )
    name = f"W16C-{load}-{route}"
    keep = None
    if tests & tail:
        keep = lambda r: r["quantity"] == "support_reaction"
    elif "shared_sections_generate_per_member" in tests:
        keep = lambda r: r["quantity"] == "support_reaction" or r["entity"] == "node:b"
    elif tests & {"authored_and_generated_loads_mix", "certified_source_controls"}:
        keep = lambda r: r["quantity"] == "support_reaction"
        (l,) = lc["primitive_loads"]
        intensity = 125.0 if "authored_and_generated_loads_mix" in tests else 40.0
        require(
            l["magnitude"] == {"value": intensity, "unit": "N/m"} and l["direction"] == "global_y",
            "authored uniform input",
        )
        length = float(Fraction(INDEX[STATIC]["inputs"]["geometry"]["length_m"]))

        def mixed(r):
            return r["value"] - {"Fy": intensity * length, "Mz": intensity * length**2 / 2}.get(
                r["component"], 0
            )

        body(STATIC, name, item, envs, keep=keep, modified=mixed)
        return
    body(STATIC, name, item, envs, keep=keep)
    if tests & {
        "a_declared_difference_over_generating_load_state_cases_is_refused",
        "a_generating_case_without_its_analysis_state_is_refused_by_name",
    }:
        extra = m["load_cases"][1]
        multiplier = 2 if extra["id"] == "case:w16c-operating" else 1
        original = deepcopy(lc["equivalent_static"])
        original["seismic"]["g_factor_y"]["value"] *= multiplier
        require(extra["equivalent_static"] == original, extra["id"], "changed seismic request")
        body(STATIC, name, item, envs, extra["id"], modified=lambda r: multiplier * r["value"])


def motion(item, envs, tests):
    """At end i the published sign reverses. The maximum envelope then selects the minimum section value."""
    m = item["request"]["model"]
    l = m["load_cases"][0]
    a, b, c = ("W16-MOTION", "W16-THERMAL", "W16-MOTION-THERMAL")
    if (
        "route_parity_with_exact_boundary_motion" in tests
        or "non_si_translation_and_rotation_inputs_are_normalized" in tests
    ):
        kinds = {x["category"] for x in l["primitive_loads"]}
        if "analysis_state" in l:
            st = l["analysis_state"]
            motion = any(("boundary_motion" in s for s in st["support_states"]))
            thermal = st["element_states"][0]["thermal_state"]["kind"] != "unchanged_reference"
        else:
            motion = "imposed_displacement" in kinds
            thermal = "thermal" in kinds
        require(motion or thermal, "motion discriminator")
        body(MOTION, c if motion and thermal else a if motion else b, item, envs)
    if "a_spring_or_a_rigid_component_at_the_moved_node_is_allowed" in tests:
        body(
            MOTION,
            a,
            item,
            envs,
            keep=lambda r: r["quantity"] != "support_reaction" or r["entity"] == "support:a",
        )
    if "motion_on_a_different_dof_of_the_same_node_is_allowed" in tests:
        body(MOTION, a, item, envs)
    if "combinations_take_motion_cases" in tests:
        for name, case in zip([a, b, c], ["case:motion", "case:thermal", "case:both"]):
            body(MOTION, name, item, envs, case)
        for name, case in [(c, "comb:lin"), (a, "comb:sub")]:
            body(MOTION, name, item, envs, case, combo=True)
        x, y = [{tag(r): r["value"] for r in CASES[MOTION][name]["rows"]} for name in (a, b)]
        body(
            MOTION,
            c,
            item,
            envs,
            "comb:scaled",
            combo=True,
            modified=lambda r: 2 * x[tag(r)] - 0.5 * y[tag(r)],
        )
        body(
            MOTION,
            c,
            item,
            envs,
            "comb:env",
            combo=True,
            modified=lambda r: (min if r.get("station") == "0" else max)(x[tag(r)], y[tag(r)]),
        )


def compare_all(readings):
    for item, *envs in readings:
        rid = item["id"]
        tests = CALLS[rid]
        m = item["request"]["model"]
        require(rid not in OBS and identity(item["request"]) == rid, "input identity", rid)
        require(tests, "missing original test identity", rid)
        duplicates = []
        for env in envs:
            duplicates.append(
                sorted((k for k, v in Counter((r["id"] for r in env["results"])).items() if v > 1))
            )
        if any(duplicates):
            require(
                live.agreed(duplicates) and "every_finding_has_its_own_id" in tests,
                "unknown ambiguous identifier",
                rid,
            )
            print("Bare local result IDs shared across distinct case bases", rid, len(duplicates[0]))
        for env in envs:
            require(env["status"]["mechanics"] == "MECHANICS_SOLVED", "missing solve", rid)
            active = {c["id"] for c in m["load_cases"]}
            published = {
                r["basis_ref"]["ref_id"]
                for r in env["results"]
                if get(r, "basis_ref", "ref_type") == "load_case"
            }
            require(active == published, rid, "incomplete case publication", active - published)
            keys = [
                (get(r, "basis_ref", "ref_type"), get(r, "basis_ref", "ref_id"), r["id"])
                for r in env["results"]
            ]
            require(len(set(keys)) == len(keys), "duplicate output", rid)
        OBS[rid] = (item, envs)
        for p in set(item["packages"]) & set(PACKAGES):
            COUNT[p]["solves"] += 1
            COUNT[p]["cases"] += len(m["load_cases"])
            if p in (RIGID, REDUCER, WEIGHT):
                name = w15(item, p)
                route = "exact" if m.get("pressure_contract") else "preview"
                require(route in CASES[p][name]["routes"], p, name, route)
                body(p, name, item, envs)
            elif p == SCW:
                seismic(item, envs, tests)
            elif p == MOTION:
                motion(item, envs, tests)
            elif p == STATIC:
                equivalent(item, envs, tests)
            elif p == WIND:
                if "n1_realized_arcs_keep_their_extent_refusal" not in tests:
                    body(p, wind_ref(m), item, envs)
                    if m.get("combinations"):
                        body(p, "W16T-COMBINED", item, envs, "combination:w16t", combo=True)
            elif p == W9:
                if (
                    "without_the_euler_bernoulli_step_the_journey_is_timoshenko_and_misses_the_references"
                    in tests
                ):
                    body(p, "W9-A-LFRAME-THERMAL", item, envs, negative=True)
                else:
                    prefix = (
                        "W9-B-"
                        if any((t.startswith("w9_b_") for t in tests))
                        else "W9-C-"
                        if any((t.startswith("w9_c_") for t in tests))
                        else "W9-A-"
                    )
                    (name,) = [n for n in CASES[p] if n.startswith(prefix)]
                    body(p, name, item, envs)


def summary():
    for p in PACKAGES:
        print(
            p,
            dict(COUNT[p]),
            "requests with reference",
            len(CLAIMS[p]),
            "distinct cases",
            len(CHECKED[p]),
            "unique rows",
            len(COVERED[p]),
            "missing",
            sorted(CASES[p].keys() - CHECKED[p])[:5],
        )
    print(
        "stress station observations (no independent zero-fraction criterion stated)",
        len(POSITIONS),
        Counter(((s[-2], s[-1]) for s in POSITIONS)).most_common(12),
    )
    print("Load cases with discrepancies", len(MISS))
    for key, *failures in MISS[:14]:
        print(key, *(len(f) for f in failures), str(failures[-1][:1])[:260])


def generator_input(model):
    m = deepcopy(model)
    m["load_cases"] = []
    for field in ("condition_sets", "sections", "spectra"):
        require(not m.pop(field), field)
    require(not m["materials"][0].pop("temperature_points"), "thermal points")
    return m


def run_generators(m, axis, gravity):
    request = dict(
        case_id="case:w15b",
        label="W-15 slice b component weight",
        pipe_refs=["body:c-d"],
        gravity=dict(axis=axis, unit="m/s^2", value=gravity),
        provenance=m["components"][0]["provenance"],
        source_model_hash="sha256:" + identity(m),
    )
    raw = encode([m, request])
    answers = [
        subprocess.check_output([folder / "weight"], input=raw, cwd=root, timeout=20)
        for folder, root in zip(bins, roots)
    ]
    require(live.agreed(answers), "weight generation drift")
    return (identity([m, request]), tuple(map(json.loads, answers)))


def wrench(name, case, request, loads):
    expected = []
    observed = [[] for _ in loads]

    def append(key, u, expected_value, observed_pair, basis):
        expected.append(
            quantity(
                key, u, expected_value, origin="without_solve", criterion=1e-09 * abs(expected_value or basis)
            )
        )
        for vals, value in zip(observed, observed_pair):
            vals.append(binding.direct(quantity(key, u, value)))

    for old_or_new in loads:
        require(len(old_or_new) == len(case["primitives"]) > 0, request, "primitive count")
    for j, (reference, *responses) in enumerate(zip(case["primitives"], *loads, strict=True)):
        part = reference["part"]
        axis = reference["axis"]
        u = "N" if part == "force" else "N*m"
        evidence = []
        for value in responses:
            require(
                value["category"] == "weight"
                and value["dimension"] == part
                and (value["magnitude"]["unit"] == u),
                request,
                part,
            )
            require(
                value["direction"] == reference["direction"]
                and value["target"] == {"type": "node", "node": "node:d"},
                request,
                axis,
            )
            require(
                value["id"]
                == f"load:self-weight:9:case:w15b:component:20:component:w15b-valve:{part}:{axis}",
                value["id"],
            )
            e = json.loads(value["provenance"])
            require(
                e["component_id"] == "component:w15b-valve" and e["omitted_pipe_id"] == "body:c-d",
                e["component_id"],
            )
            require(
                e["method"] == "component_weight_at_center_of_gravity_global_offset/v1"
                and (e["wrench_part"], e["wrench_axis"]) == (part, axis),
                name,
            )
            evidence.append(e)
        append(f"{j}/{part}/{axis}", u, reference["value"], [scalar(x["magnitude"]) for x in responses], 1.0)
        for r in case["rows"]:
            c = r["component"]
            source = "force_N" if c.startswith("F") else "moment_N_m"
            zs = case["zero_scales"]["force" if c.startswith("F") else "moment"]["value"]
            append(f"{j}/{c}", unit(r), r["value"], [e[source]["xyz".index(c[-1])] for e in evidence], zs)
            COVERED[WEIGHT].add((name, tag(r)))
    check_values(WEIGHT, name, request, "case:w15b", expected, *observed)
    COUNT[WEIGHT]["generators"] += 1


def generators():
    """Replay the 22 captured cantilever plans and 24 wrench inputs in two unit systems."""
    template = None
    for rid, (item, _) in OBS.items():
        if WEIGHT not in item["packages"]:
            continue
        m = item["request"]["model"]
        name = w15(item, WEIGHT)
        if item["group"] == "none" and name == "W15-B-CANT-XYZ-G-Y-S4-EB":
            template = generator_input(m)
        ref = CASES[WEIGHT][name]["inputs"]["self_weight"]
        raw = generator_input(m)
        key, loads = run_generators(raw, ref["gravity_axis"], ref["gravity_sign"] * 9.80665)
        require(
            encode(loads[0]) == encode(m["load_cases"][0]["primitive_loads"]),
            name,
            rid,
            "generated loads differ from captured",
        )
        case = name.replace("CANT", "WRENCH").rsplit("-S", 1)[0]
        wrench(case, CASES[WEIGHT][case], key, loads)
    require(template, "weight model template")
    for name, ref in CASES[WEIGHT].items():
        if ref["family"] != "component_weight_wrench":
            continue
        inputs = ref["inputs"]
        for scaled in (False, True):
            m = deepcopy(template)
            g = m["components"][0]["geometry"]
            g["weight"] = {
                "value": float(Fraction(inputs["weight_N"])) / (1000 if scaled else 1),
                "unit": "kN" if scaled else "N",
            }
            offset = {
                axis: float(Fraction(raw)) * (1000 if scaled else 1)
                for axis, raw in zip("xyz", inputs["center_of_gravity_m"], strict=True)
            }
            g["center_of_gravity"] = dict(offset, unit="mm" if scaled else "m")
            key, loads = run_generators(
                m, inputs["gravity_axis"], inputs["gravity_sign"] * 9.80665 * (0.25 if scaled else 1)
            )
            if (WEIGHT, name, key, "case:w15b") in SEEN:
                COUNT[WEIGHT]["shared_inputs"] += 1
            else:
                wrench(name, ref, key, loads)


def superpose():
    matched = defaultdict(dict)
    for rid, (item, envs) in OBS.items():
        if "motion_superposes_on_constant_effort_forces_and_generated_weight" not in CALLS[rid]:
            continue
        loads = item["request"]["model"]["load_cases"][0]["primitive_loads"]
        kinds = {l["category"] for l in loads}
        weighted = "distributed_force" in kinds
        motion = "imposed_displacement" in kinds
        require(motion not in matched[weighted], "duplicate superposition state")
        matched[weighted][motion] = (item, envs)
    for weighted in (False, True):
        item, envs = matched[weighted][True]
        other, diff = matched[weighted][False]
        body(MOTION, "W16-MOTION", item, envs, difference=diff)
        CLAIMS[MOTION].add(other["id"])


def seismic_pairs():
    """Read the once-rounded loads against independently entered forces and couples."""
    witnesses = defaultdict(dict)
    for key, (item, envs) in OBS.items():
        if "a_generated_component_load_publishes_the_rule_s_value" not in CALLS[key]:
            continue
        m = item["request"]["model"]
        (case,) = m["load_cases"]
        geometry = m["components"][0]["geometry"]
        weight = geometry["weight"]["value"]
        require(weight in (10.0, 12.0) and geometry["weight"]["unit"] == "N", key, "witness weight")
        gravity = 0.1 if weight == 10.0 else 0.25
        generated = "equivalent_static" in case
        if generated:
            require(case["equivalent_static"]["seismic"]["g_factor_x"]["value"] == gravity, key, "factor")
        primitives = case["primitive_loads"]
        cancelled = any(r["id"].endswith(":cancel") for r in primitives)
        specified = [] if generated else [("global_x", weight * gravity)]
        if not generated and weight == 12.0:
            specified.append(("rotation_y", (weight * gravity) * 0.1))
        if cancelled:
            specified.append(("global_x", -1.0) if weight == 10.0 else ("rotation_y", -(3.0 * 0.1)))
        require(
            specified == [(r["direction"], r["magnitude"]["value"]) for r in primitives], key, "entered load"
        )
        signature = "pressure_contract" in m, weight, cancelled
        require(generated not in witnesses[signature], key, "duplicate pair")
        witnesses[signature][generated] = envs
    require(len(witnesses) == 8, "seismic cancellation coverage")

    def bits(env):
        return [(r["id"], struct.pack(">d", r["value"])) for r in env["results"]]

    for signature, pair in witnesses.items():
        for generated, entered in zip(pair[True], pair[False], strict=True):
            require(bits(generated) == bits(entered), signature, "generated/entered difference")
    return len(witnesses)


def states():
    """A separate gap control closes on positive motion at C. All other cases are linear."""
    target = "nonlinear_support_active_set_state_code"
    gaps = []
    for key, (item, envs) in OBS.items():
        model = item["request"]["model"]
        nonlinear = {s["id"]: s for s in model["supports"] if s.get("nonlinear")}
        for env in envs:
            ids = [r["entity_ref"] for r in env["results"] if r["kind"] == target]
            require(
                Counter(ids) == Counter({s: len(model["load_cases"]) for s in nonlinear}),
                "support population",
                key,
            )
        if not nonlinear:
            continue
        require(
            "rigid_motion_in_a_model_with_nonlinear_supports_solves" in CALLS[key],
            "unsupported nonlinear test",
            key,
        )
        gap = nonlinear["support:gap"]["nonlinear"]
        require(
            gap["behavior"] == "gap"
            and gap["closes_when"] == "positive_displacement"
            and (gap["dof"] == "UZ")
            and (gap["gap"] == {"unit": "m", "value": 0.0004}),
            "unknown state",
        )
        for env in envs:
            (state,) = [r for r in env["results"] if r["kind"] == target]
            (uz,) = [
                r
                for r in env["results"]
                if r["kind"] == "global_nodal_displacement_z" and r["entity_ref"] == "node:c"
            ]
            require(uz["unit"] == "mm" and uz["value"] / 1000 < gap["gap"]["value"], "gap threshold")
            require(
                state["unit"] == "state_code"
                and state["value"] == 0
                and ("final_state=inactive" in state["metadata"]["basis"]),
                "gap changed",
            )
            loads = model["load_cases"][0]["primitive_loads"]
            prescribed = next((v["magnitude"]["value"] for v in loads if v["id"] == "m"), 0)
            (ux,) = [
                r
                for r in env["results"]
                if r["kind"] == "global_nodal_displacement_x" and r["entity_ref"] == "node:d"
            ]
            require(ux["unit"] == "mm" and ux["value"] == 1000 * prescribed, "motion changed")
        gaps.append(key)
    require(len(gaps) == 3, "gap count")
    return gaps


def populations():
    """Reconcile fixed request membership, all frozen case rows, routes and governing fractions."""
    fixed = membership()
    require(set(OBS) == set.union(*fixed.values()), "request omission")
    for p in PACKAGES:
        require((COUNT[p]["solves"], COUNT[p]["cases"]) == EXPECTED[p][2:], p, "case population")
        expected = {(name, tag(r)) for name, c in CASES[p].items() for r in c["rows"]}
        require(
            len(expected) == EXPECTED[p][1] and COVERED[p] == expected,
            p,
            "reference omissions",
            expected - COVERED[p],
        )
        require(CASES[p].keys() <= CHECKED[p], p, "missing calls")
    require(
        COUNT[SCW]["negative"] == 28 and COUNT[SCW]["warning_observations"] == 6 * len(live.builds),
        "seismic controls",
    )
    require(COUNT[W9]["negative"] == 1, "wrong shear control")
    require(
        COUNT[RIGID]["precision"] == 13 and {record[1] for record in REPORT if record[-1]} == NOACC,
        "accuracy exception",
    )
    require(COUNT[WEIGHT]["generators"] + COUNT[WEIGHT]["shared_inputs"] == 70, "weight controls")
    for p in [WEIGHT, RIGID, REDUCER]:
        for name, ref in CASES[p].items():
            if "generator" in ref["routes"]:
                continue
            actual = [
                "exact" if OBS[r[2]][0]["group"] != "none" else "preview"
                for r in REPORT
                if r[0] == p and r[1] == name
            ]
            require(sorted(actual) == sorted(ref["routes"]), name, "routes", actual)
    require(
        len(POSITIONS) == 44 * len(live.builds) and len({(v[1], v[4]) for v in POSITIONS}) == 38,
        "maximum coverage",
    )
    for row in POSITIONS:
        if row[-1] is None and getattr(live.report, "without_search", False):
            require(row[0] == WIND, "wrong deferred position", row)
            continue
        require(float(Fraction(row[-2])) == row[-1], "governing fraction differs", row)
    return fixed


def defects():

    def reject(fn, *args):
        try:
            fn(*args)
        except ValueError:
            return 1
        raise ValueError("missing evidence accepted")

    tests = 0
    for p in PACKAGES:
        name, r = min(COVERED[p])
        COVERED[p].remove((name, r))
        tests += reject(populations)
        COVERED[p].add((name, r))
    key = next(iter(OBS))
    case = OBS.pop(key)
    tests += reject(populations)
    OBS[key] = case
    saved = POSITIONS.pop()
    tests += reject(populations)
    POSITIONS.append(saved)
    return tests


def adverse_sources(gaps):
    tested = 0
    rid = gaps[0]
    env = OBS[rid][1][-1]
    (state,) = [r for r in env["results"] if r["kind"] == "nonlinear_support_active_set_state_code"]
    old = state["value"]
    try:
        state["value"] = 1.0
        try:
            states()
        except ValueError as e:
            require(e.args[0][0] == "gap changed", "wrong gap failure", e)
            tested += 1
        else:
            raise ValueError("changed support admitted")
    finally:
        state["value"] = old
    for p in PACKAGES:
        record = next(
            (
                r
                for r in REPORT
                if r[0] == p and r[2] in OBS and (not r[-2]) and (not r[-1]) and (r[1] in CASES[p])
            )
        )
        package, name, rid, cid = record[:4]
        item, envs = OBS[rid]
        edited = dict(envs[-1], results=[])
        try:
            row_index(edited, cid, False)
        except ValueError as e:
            require("no results" in e.args[0], "unexpected read failure", e)
            tested += 1
        else:
            raise ValueError("empty publication accepted")
    return tested


def details():
    """Return identities and dispositions, without retaining a second copy of the observations."""
    cases = defaultdict(list)
    for p, name, rid, cid, count, compared, failures, negative, noacc in REPORT:
        cases[rid].append(
            dict(
                package=p,
                reference=name,
                case=cid,
                observations=count,
                measurements=compared,
                failures=failures,
                negative=negative,
                no_accuracy=noacc,
            )
        )
    inputs = []
    for rid, (item, envs) in sorted(OBS.items()):
        loads = item["request"]["model"]["load_cases"]
        uses = cases.pop(rid, [])
        if uses:
            purpose = "reference or deliberate adverse case"
        elif "motion_superposes_on_constant_effort_forces_and_generated_weight" in CALLS[rid]:
            purpose = "unloaded comparison for superposition"
        elif "a_generated_component_load_publishes_the_rule_s_value" in CALLS[rid]:
            purpose = "once-rounded force and couple pairing"
        elif "rigid_motion_in_a_model_with_nonlinear_supports_solves" in CALLS[rid]:
            purpose = "gap state and prescribed motion"
        else:
            purpose = "auxiliary original test with no mapped independent case"
        inputs.append(
            dict(
                id=rid,
                packages=sorted(set(item["packages"]) & set(PACKAGES)),
                group=item["group"],
                tests=sorted(CALLS[rid]),
                cases=[c["id"] for c in loads],
                uses=uses,
                purpose=purpose,
            )
        )
    return dict(solved=inputs, generated=cases, positions=POSITIONS, counts=COUNT)


def check_all():
    initialize()
    with closing(all_pairs(set(PACKAGES))) as responses:
        compare_all(responses)
    generators()
    superpose()
    summary()
    gap_ids = states()
    populations()
    seismic_pairs()
    defects()
    adverse_sources(gap_ids)
    return details()
