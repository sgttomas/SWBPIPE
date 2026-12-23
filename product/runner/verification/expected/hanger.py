"""Read the frozen hanger solver references against the two actual solve entries."""

import json
import math
import struct
import sys
from collections import Counter, defaultdict
from copy import deepcopy
from hashlib import sha256

from product.reference.archive import DATA, encode, identity, inventory, lines

from . import binding, live

PACKAGE = "hanger_sizing"
REFERENCE = DATA.parent / "validation/references" / PACKAGE
DISP = "global_nodal_displacement_"
REACTION = "support_reaction_component_v2"
APPLIED = "variable_spring_hanger_applied_load"
CONSTANT = "constant_effort_support_applied_load"
ALONG = "support_reaction_along_direction_v1"
STATE = "nonlinear_support_active_set_state_code"
ADDED = "load:hanger-sizing:"


OBLIGATIONS = {
    "r125_derived_solves": (57, 66),
    "ex_sizing": (73, 211),
    "preload": (42, 434),
    "preload_directed": (17, 340),
    "derived_solves.rs": (16, 24),
    "spring_preload_paths.rs": (3, 9),
    "spring_preload_law.rs": (6, 10),
    "silent_zero_guard_runtime.rs": (2, 16),
    "directed_hanger.rs": (1, 2),
    "failure_signature": (6, 9),
}


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def read(name):
    file = REFERENCE / (name + ".json")
    (pinned,) = [
        line[:64]
        for line in (REFERENCE / "SHA256SUMS").read_text().splitlines()
        if line.endswith("  " + file.name)
    ]
    body = file.read_bytes()
    require(sha256(body).hexdigest() == pinned, f"{name} input differs")
    return json.loads(body)


def route(model):
    if "reference_configurations" in model:
        return "EX-state"
    return "EX" if "pressure_contract" in model else "PF"


def by_id(rows):
    result = {r["id"]: r for r in rows}
    require(len(result) == len(rows), "duplicate identity")
    return result


def refs_by_case():
    preload = read("preload")
    return {c["id"]: (model, c) for model in preload["models"] for c in model["load_cases"]}


def positions(model):
    return {node["id"]: [node["position"][axis] for axis in "xyz"] for node in model["nodes"]}


def case_rows(env, case, combination=False):
    require(env["status"]["mechanics"] == "MECHANICS_SOLVED", "case no longer solves")
    b = dict(ref_type="combination" if combination else "load_case", ref_id=case)
    rows = [r for r in env["results"] if r.get("basis_ref") == b]
    require(rows, f"{case} omitted")
    by_id(rows)
    return rows


def find(rows, kind, entity, component=None):
    selected = [
        r
        for r in rows
        if r["kind"] == kind
        and r["entity_ref"] == entity
        and (component is None or r["metadata"]["component"] == component)
    ]
    require(len(selected) == 1, f"{kind}/{entity}/{component} expected one row, got {len(selected)}")
    (row,) = selected
    factors = {"m": 1, "mm": 1e-3} if kind.startswith(DISP) else {"N": 1, "kN": 1e3}
    require(row["unit"] in factors, f"{row['id']} unit mismatch")
    require(type(row["value"]) in (float, int) and math.isfinite(row["value"]), "invalid quantity")
    return binding.source(row)["value"] * factors[row["unit"]]


def states(rows):
    out = {}
    for row in rows:
        if row["kind"] != STATE:
            continue
        name = row["entity_ref"]
        require(name not in out and row["unit"] == "state_code" and row["value"] in (0, 1), "state table")
        label = ("inactive", "active")[int(row["value"])]
        require("final_state=" + label in row["metadata"]["basis"], "state code disagreement")
        out[name] = label
    return out


def quantity(key, target, actual, *, displacement=False, applied=False):
    row = dict(id=key, kind="displacement" if displacement else "force", unit="m" if displacement else "N")
    expected = dict(row, value=target)
    if applied:
        expected.update(
            origin="without_solve", criterion=lambda a, b: abs(a - b) <= 1e-9 * max(abs(a), abs(b)) + 1e-12
        )
    return expected, dict(row, value=actual)


class Trial:
    def __init__(self, key, case, reference, pair, *, combination=False, state=None):
        self.basic = dict(
            request=key, case=case, reference=PACKAGE + "/" + reference, combination=combination
        )
        self.state = {} if state is None else state
        self.rows = [case_rows(e, case, combination) for e in pair]
        self.expected = []
        self.observed = [[] for _ in pair]

    def measure(self, key, target, getter, **options):
        for rows, observed in zip(self.rows, self.observed, strict=True):
            with binding.capture() as sources:
                expected, actual = quantity(key, target, getter(rows), **options)
            observed.append(dict(actual, published=sources))
        self.expected.append(expected)

    def position(self, node, target, axis="z"):
        self.measure(
            node + ".u" + axis, target, lambda rows: find(rows, DISP + axis, node), displacement=True
        )

    def reaction(self, name, target, component="Fz"):
        self.measure(name + "." + component, target, lambda rows: find(rows, REACTION, name, component))

    def reports(self):
        expected = dict(self.basic, values=self.expected, states=self.state)
        observed = [
            dict(self.basic, values=values, states=states(rows), solved=True)
            for values, rows in zip(self.observed, self.rows, strict=True)
        ]
        require(self.expected, f"vacuous {self.basic}")
        return expected, *observed


def r125(item, pair, references):
    model = item["request"]["model"]
    (load,) = model["load_cases"]
    case = load["id"]
    actual_line = {
        l["target"]["pipe"]: -l["magnitude"]["value"]
        for l in load["primitive_loads"]
        if l["category"] == "weight"
    }
    actual_nodes = {
        l["target"]["node"]: l["magnitude"]["value"]
        for l in load["primitive_loads"]
        if l["category"] == "concentrated_force" and not l["id"].startswith(ADDED)
    }
    added = added_forces(load)
    role = ("cold" if added else "weight_rigid") if case == "W" else case
    if added:
        require(checked_ledger(load, added), "R125 added force omitted from ledger")
    matches = []
    for ref in references:
        if ref["nodes"] != positions(model):
            continue
        original = by_id(ref["load_cases"])[case]
        if {q["member"]: q["w_n_per_m"] for q in original["line_loads"]} != actual_line:
            continue
        if {q["node"]: q["fz_n"] for q in original["nodal_forces"]} != actual_nodes:
            continue
        matches.append(ref)
    require(
        len(matches) == 1
        or (role in ("weight_rigid", "cold") and {r["id"] for r in matches} == {"R-5a", "R-5b"}),
        f"{item['id']} ambiguous R125",
    )
    for ref in matches:
        expected = ref["expected"]
        state = {s: statuses[role] for s, statuses in expected["nonlinear_states"].items()}
        trial = Trial(item["id"], case, "r125_derived_solves/" + ref["id"] + "/" + role, pair, state=state)
        for candidate in expected["candidates"]:
            support, node = candidate["support"], candidate["node"]
            if role == "weight_rigid":
                trial.reaction(support, candidate["w_n"])
            else:
                require(added[support] == (node, candidate["w_n"]), "derived load identity changed")
                u = candidate["u_cold_m"] if role == "cold" else candidate["u_operating_m"][case]
                trial.position(node, u)
        yield trial


def added_forces(load):
    out = {}
    for row in load["primitive_loads"]:
        if row["id"].startswith(ADDED):
            name = row["id"][len(ADDED) :]
            require(
                name not in out and row["magnitude"]["unit"] == "N" and row["direction"] == "global_z",
                f"{name} repeated, wrong unit or direction",
            )
            out[name] = (row["target"]["node"], row["magnitude"]["value"])
    return out


def checked_ledger(load, added):
    if "analysis_state" not in load:
        return True
    entries = [r for r in load["analysis_state"]["load_sources"] if r["source_ref"].startswith(ADDED)]
    if not entries:
        return False
    require(
        len(entries) == len(added)
        and {r["source_ref"] for r in entries} == {ADDED + s for s in added}
        and all(r["factor"] == 1 for r in entries),
        "added force ledger mismatch",
    )
    return True


def exs(item, pair, references, ledger_omission):
    model = item["request"]["model"]
    (ref,) = [r for r in references if r["nodes"] == positions(model)]
    expected = ref["expected"]
    nodes = {s["id"]: s["node"] for s in ref["supports"] if s["candidate"]}
    supp = by_id(model["supports"])
    springs = {
        s: supp[s]["stiffness"]["value"]["value"]
        for s in nodes
        if s in supp and supp[s]["family"] == "spring"
    }
    for load in model["load_cases"]:
        case = load["id"]
        added = added_forces(load)
        name = "ex_sizing/" + ref["id"] + "/"
        if not added:
            if case != "W":
                continue
            trial = Trial(item["id"], case, name + "weight_rigid", pair)
            for support, value in expected["weight_rigid_reactions_n"].items():
                trial.reaction(support, value)
            yield trial
            continue
        require(
            set(added) == set(nodes) and all(added[k][0] == nodes[k] for k in added), "EXS candidate mismatch"
        )
        force = {k: v for k, (_, v) in added.items()}
        active = checked_ledger(load, added)
        require(active != ledger_omission, "EXS source state mismatch")
        if not springs:
            require(force == expected["hot_load_basis_n"], f"wrong applied loads {force}")
            label = "force_solve" if active else "failure_signature"
            trial = Trial(item["id"], case, name + label, pair)
            for support, value in expected[label + "_positions_m"][case].items():
                trial.position(nodes[support], value)
            if not active:
                # Why: The deliberate ledger omission is a negative control.
                for rows in trial.rows:
                    for support, value in expected["force_solve_positions_m"][case].items():
                        require(
                            abs(find(rows, DISP + "z", nodes[support]) - value) > 1e-5,
                            "omitted source failed to change the solve",
                        )
            else:
                for support, value in expected["force_solve_reactions_n"][case].items():
                    trial.reaction(support, value)
            yield trial
            continue
        matched = 0
        for run in ref["runs"]:
            candidates = run["expected"]["candidates"]
            verified = {c["support"]: c["verification"] for c in candidates if c["verification"]}
            rates = {
                s: v["configuration"]["stiffness_n_per_m"]
                for s, v in verified.items()
                if v["configuration"]["kind"] == "spring_plus_force"
            }
            forces = {
                c["support"]: c["verification"]["configuration"]["force_n"] if c["verification"] else c["w_n"]
                for c in candidates
            }
            if rates != springs or forces != force:
                continue
            matched += 1
            trial = Trial(item["id"], case, name + run["id"] + "/verification", pair)
            for support, v in verified.items():
                target = v["u_cold_m"] if case == "W" else v["u_operating_m"][case]
                trial.position(nodes[support], target)
                if support in springs:
                    target = v["f_cold_condition_n"] if case == "W" else v["f_operating_n"][case]
                    trial.measure(
                        support + ".total",
                        target,
                        lambda rows: force[support] + find(rows, REACTION, support, "Fz"),
                    )
            yield trial
        require(matched, f"no spring verification {item['id']}")


def directed(item, pair, references):
    model = item["request"]["model"]
    (load,) = model["load_cases"]
    hanger = by_id(model["supports"])["H-3"]
    direction = hanger["direction"]
    axes = tuple(direction[a] for a in "xyz")
    forces = {
        l["id"]: (l["target"]["node"], l["direction"], l["magnitude"]["value"])
        for l in load["primitive_loads"]
    }
    matches = []
    for ref in references:
        h = ref["hanger"]
        expected = {
            l["id"]: (l["node"], "global_" + l["direction"][-1].lower(), l["value_n"]) for l in ref["loads"]
        }
        scales = (1, 1e-160, 1e-200, 5e-324) if ref["id"] == "DA-DOWN" else (1, 1e-160, 1e-200)
        vectors = {tuple(h["authored_direction"][a] * scale for a in "xyz") for scale in scales}
        if h["kind"] == hanger["family"] and forces == expected and axes in vectors:
            matches.append(ref)
    if not matches:
        require(
            hanger["family"] == "constant_effort_support" and axes == (0, 0, -1),
            f"{item['id']} unknown directed case",
        )
        trial = Trial(item["id"], load["id"], "directed_hanger.rs/axis_constant_control", pair)
        trial.measure("H-3.F_applied", 6000, lambda rows: find(rows, CONSTANT, "H-3"), applied=True)
        trial.reaction("H-3", -6000)
        return trial
    (ref,) = matches
    target = ref["expected"]
    trial = Trial(item["id"], load["id"], "preload_directed/" + ref["id"], pair)
    for node, values in target["u_nodes_m"].items():
        for axis, value in values.items():
            require(axis in ("ux", "uz"), "unknown directed displacement")
            trial.position(node, value, axis[-1])
    for axis, value in target["hanger_force_components_n"].items():
        trial.reaction("H-3", value, axis)
    for support, values in target["support_force_n"].items():
        for axis, value in values.items():
            trial.reaction(support, value, axis)
    applied = APPLIED if hanger["family"] == "variable_spring_hanger" else CONSTANT
    trial.measure(
        "H-3.F_applied",
        target["applied_force_along_n_n"],
        lambda rows: find(rows, applied, "H-3"),
        applied=True,
    )
    x, _, z = ref["hanger"]["unit_direction"]
    if x:
        trial.measure("H-3.along", target["hanger_force_along_n_n"], lambda rows: find(rows, ALONG, "H-3"))
    else:
        for rows in trial.rows:
            require(
                not any(r["kind"] == ALONG and r["entity_ref"] == "H-3" for r in rows), "unexpected along row"
            )
        trial.measure(
            "H-3.along", target["hanger_force_along_n_n"], lambda rows: z * find(rows, REACTION, "H-3", "Fz")
        )
    for key, a, b in (("n_dot_u_m", x, z), ("across_n_dot_u_m", z, -x)):
        trial.measure(
            key,
            target[key],
            lambda rows: a * find(rows, DISP + "x", "N3") + b * find(rows, DISP + "z", "N3"),
            displacement=True,
        )
    return trial


def preload(item, pair, references):
    model = item["request"]["model"]
    supports = by_id(model["supports"])
    if "CE-2" in supports or "SH-R" in supports:
        for load in model["load_cases"]:
            trial = Trial(item["id"], load["id"], "spring_preload_law.rs/control", pair)
            if "SH-3" in supports:
                trial.measure("SH-3.applied", 6000, lambda rows: find(rows, APPLIED, "SH-3"), applied=True)
            if "SH-R" in supports:
                for rows in trial.rows:
                    require(
                        not any(r["entity_ref"] == "SH-R" and r["kind"] == APPLIED for r in rows),
                        "rotational spring falsely publishes preload",
                    )
            if "CE-2" in supports:
                trial.measure("CE-2.applied", 1000, lambda rows: find(rows, CONSTANT, "CE-2"), applied=True)
            yield trial
        return
    for load in model["load_cases"]:
        case = load["id"]
        parent, source = references[case]
        require(parent["nodes"] == positions(model), "preload geometry")
        expected = source["expected"]
        trial = Trial(item["id"], case, "preload/" + case, pair)
        for node, value in expected["u_nodes_m"].items():
            trial.position(node, value)
        for support, value in expected["u_hanger_m"].items():
            require(
                expected["u_nodes_m"][supports[support]["node"]] == value, "inconsistent hanger displacement"
            )
        for support, value in expected["published_support_force_n"].items():
            trial.reaction(support, value)
        for support, value in expected["published_applied_force_n"].items():
            if source["test_condition"]:
                for env in pair:
                    (record,) = [
                        c["test_condition"]
                        for c in env["contract_evidence"]["exact_cases"]
                        if c["load_case_id"] == case
                    ]
                    require(
                        record["held_support_refs"] == ([support] if value is None else []),
                        "wrong held support identity",
                    )
            if value is None:
                require(support in expected["applied_force_null_reason"], "missing applied force null basis")
                for rows in trial.rows:
                    require(
                        not any(r["entity_ref"] == support and r["kind"] == APPLIED for r in rows),
                        "held preload applied",
                    )
                continue
            trial.measure(
                support + ".applied", value, lambda rows: find(rows, APPLIED, support), applied=True
            )
            twin = expected["force_plus_spring_twin"][support]
            require(twin["applied_force_n"] == value, "inconsistent spring twin applied force")
            trial.measure(
                support + ".plain",
                twin["plain_spring_force_n"],
                lambda rows: find(rows, REACTION, support, "Fz") - find(rows, APPLIED, support),
            )
        yield trial
    if "comb:once" in by_id(model["combinations"]):
        trial = Trial(item["id"], "comb:once", "preload/comb:once", pair, combination=True)
        a, b = [references[c][1]["expected"] for c in ("PA-WT", "PA-B")]
        for key, put in (("u_nodes_m", trial.position), ("published_support_force_n", trial.reaction)):
            for identity, first in a[key].items():
                put(identity, (first + b[key][identity]) * 0.5)
        trial.measure("SH-3.applied", 6000, lambda rows: find(rows, APPLIED, "SH-3"))
        yield trial


def superposition(per_route, block):
    for route_name, known in sorted(per_route.items()):
        direct = block["direct_case"]
        a, b = block["case_a"], block["case_b"]
        _, pair = known[direct]
        request = "+".join(known[c][0] for c in (a, b, direct))
        for label in ("direct", "naive_sum", "naive_minus_direct"):
            trial = Trial(request, direct, f"preload/superposition/{route_name}/{label}", pair)
            trial.rows = [
                sum([case_rows(known[c][1][side], c) for c in (a, b, direct)], [])
                for side in range(len(pair))
            ]
            for component, kind, displacement in (
                ("u_nodes_m", DISP + "z", True),
                ("published_support_force_n", REACTION, False),
            ):
                for entity, value in block[label + "_" + component].items():

                    def component_value(rows):
                        def get(case):
                            return find(
                                [r for r in rows if r["basis_ref"]["ref_id"] == case],
                                kind,
                                entity,
                                None if displacement else "Fz",
                            )

                        if label == "direct":
                            return get(direct)
                        return get(a) + get(b) - (get(direct) if label == "naive_minus_direct" else 0.0)

                    trial.measure(
                        entity + (".uz" if displacement else ".Fz"),
                        value,
                        component_value,
                        displacement=displacement,
                    )
            yield trial


def held(item, pair):
    key = item["id"]
    d = 0.12
    stiffness = 3 * 2.0e11 * math.pi / 64 * (d**4 - (d - 0.02) ** 4) / 4**3 + 1e5
    expected_states = {"support:NL-X": "active", "support:NL-Z": "inactive"}
    for case, factor in (("case:O", 0.75), ("case:S", 0.5)):
        trial = Trial(key, case, "spring_preload_paths.rs", pair, state=expected_states)
        trial.position("node:b", factor * 800 / stiffness)
        trial.measure(
            "NL-X.reaction", 500, lambda rows: find(rows, "nonlinear_support_final_reaction", "support:NL-X")
        )
        trial.measure(
            "NL-Z.reaction", 0, lambda rows: find(rows, "nonlinear_support_final_reaction", "support:NL-Z")
        )
        yield trial
    # Why: Only D-4 supplies the held derivation. The two case trials above must use the product.
    if any(getattr(tool, "restored", False) for tool in live.builds):
        pair = [json.loads(tool.replay.invoke("value", data=encode(item["request"])))[1]["Ok"]
                if getattr(tool, "restored", False) else env
                for tool, env in zip(live.builds, pair, strict=True)]
    trial = Trial(key, "comb:o-s-held", "spring_preload_paths.rs", pair, combination=True)
    for env, rows in zip(pair, trial.rows, strict=True):
        (record,) = env["contract_evidence"]["held_status_derivation"]
        entries = record["held"]
        require(
            record["outcome"] == "admitted"
            and len(entries) == 2
            and {h["support_id"]: h["held_state"] for h in entries} == expected_states,
            "held states",
        )
        (entry,) = [h for h in entries if h["support_id"] == "support:NL-X"]
        bits = bytes.fromhex(entry["inputs"]["reaction_bits"])
        rows.append(
            dict(
                id="held.inputs.reaction_bits",
                kind="held_x_reaction",
                entity_ref="support:NL-X",
                value=struct.unpack(">d", bits)[0],
                unit="N",
            )
        )
    for is_held, factor in ((True, 0.5), (False, 0.25)):

        def value(rows):
            return find(
                [r for r in rows if "id" in r and (":held:" in r["id"]) == is_held], DISP + "z", "node:b"
            )

        trial.measure(
            "held.uz" if is_held else "difference.uz", factor * 800 / stiffness, value, displacement=True
        )
    trial.measure("held.NL-X", 500, lambda rows: find(rows, "held_x_reaction", "support:NL-X"))
    yield trial


def two_span(item, pair):
    # Why: The midspan flexibility is pinned by the original derived solve.
    model = item["request"]["model"]
    (load,) = model["load_cases"]
    case = load["id"]
    trial = Trial(item["id"], case, "derived_solves.rs/two_span", pair)
    forces = added_forces(load)
    if not forces:
        require(case == "load:W", "weight solve")
        trial.reaction("support:B", 5000)
    else:
        node, added = forces["support:B"]
        require(node == "node:B" and checked_ledger(load, forces), "two-span ledger")
        ei = 2e11 * math.pi * (0.2**4 - (0.2 - 0.02) ** 4) / 64
        delta = 8**3 / (48 * ei)
        p = {"load:W": 0, "load:O": 500}[case]
        if "support:B" in by_id(model["supports"]):
            k = 1e6
            cold = 5000 + k * delta * 500
            need = delta * (cold - 5000 + p) / (1 + delta * k)
            trial.measure(
                "spring.total", cold - k * need, lambda rows: added + find(rows, REACTION, "support:B", "Fz")
            )
        else:
            require(added == 5000, "two-span basis")
            need = p * delta
        trial.position(node, need)
    return trial


def constant_case(item, pair, section):
    trial = Trial(item["id"], "PA-EMPTY", "silent_zero_guard_runtime.rs/CE-3", pair)
    d, t = section["outside_diameter_m"], section["wall_thickness_m"]
    ei = math.pi / 64 * (d**4 - (d - 2 * t) ** 4) * section["elastic_modulus_pa"]
    for node, x in zip(("N1", "N2", "N3", "N4", "N5"), (0, 2, 4, 2, 0), strict=True):
        trial.position(node, 6000 * 4 * x * (64 - 16 - x * x) / (6 * ei * 8))
    for support in ("S-1", "S-5"):
        trial.reaction(support, -3000)
    trial.measure("CE-3.applied", 6000, lambda rows: find(rows, CONSTANT, "CE-3"), applied=True)
    return trial


def sources():
    all_items = [r for r in inventory() if PACKAGE in r["packages"]]
    expected = {i["id"]: i for i in all_items if i.get("group")}
    require(len(all_items) == 364 and len(expected) == 262, "hanger inventory changed")
    require(
        Counter(i["group"] for i in expected.values())
        == {"G1": 2, "G2": 48, "G3": 18, "G4": 57, "none": 137},
        "wrong solved route count",
    )
    original_tests = defaultdict(set)
    for call in lines(DATA / "calls.jsonl.gz"):
        if call["request"] in expected:
            original_tests[call["binary"], call["test"]].add(call["request"])
    require(set().union(*original_tests.values()) == expected.keys(), "untraced solver request")
    return expected, original_tests


def trials(source_pairs):
    required, provenance = sources()
    routes = {k: route(item["request"]["model"]) for k, item in required.items()}
    sizing_only = read("r3_arithmetic")
    require(len(sizing_only["cases"]) == 44, "R3 arithmetic population")
    r_cases = read("r125_derived_solves")["cases"]
    ex_models = read("ex_sizing")["models"]
    p_cases = refs_by_case()
    directed_refs = read("preload_directed")["cases"]
    r_keys = provenance["derived_solves", "derived_solves_reproduce_the_closed_form_references_r1_r2_r5"]
    two = provenance[
        "derived_solves",
        "two_span_interior_reaction_is_the_hot_load_basis_and_the_stored_request_is_unchanged",
    ]
    missing = provenance["ex_references", "without_its_ledger_entry_the_added_force_does_not_act"]
    pf_ex = provenance["ex_references", "the_pressure_free_expression_of_each_model_sizes_alike"]
    joins = provenance[
        "spring_preload_references", "the_naive_sum_minus_the_direct_solve_is_the_unloaded_case"
    ]
    require(
        (len(r_keys), len(two), len(missing), len(pf_ex), len(joins)) == (51, 15, 6, 17, 6),
        "changed historical bindings",
    )
    pending_pairs = defaultdict(dict)
    population, axial = [], {}
    planned = []
    for item, *pair in source_pairs:
        key = item["id"]
        require(
            required.pop(key, None) == item and key == identity(item["request"]),
            f"{key}: missing, duplicated or substituted input",
        )
        model = item["request"]["model"]
        project = model["project"]["id"]
        ids = by_id(model["load_cases"]).keys()
        for env in pair:
            observed = {
                r["basis_ref"]["ref_id"]
                for r in env["results"]
                if (r.get("basis_ref") or {}).get("ref_type") == "load_case"
            }
            require(observed == ids, f"{key}: missing or extra case")
            by_id(env["results"])
            for case in ids:
                case_rows(env, case)
        current = []
        if key in r_keys:
            current.extend(r125(item, pair, r_cases))
        elif key in two:
            current.append(two_span(item, pair))
        elif project == "project:spring-preload-paths":
            current.extend(held(item, pair))
        elif project == "project:spring-preload":
            supports = by_id(model["supports"])
            if "H-3" in supports:
                current.append(directed(item, pair, directed_refs))
            elif "CE-3" in supports:
                current.append(constant_case(item, pair, p_cases["PA-EMPTY"][0]["section"]))
            else:
                current.extend(preload(item, pair, p_cases))
            if key in joins:
                (case,) = ids
                pending_pairs[route(model)][case] = (key, pair)
        elif project.startswith("project:hanger-sizing-exs-") or key in pf_ex:
            current.extend(exs(item, pair, ex_models, key in missing))
        elif (
            key
            in provenance[
                "derived_solves",
                "verification_puts_each_selection_in_its_role_and_marks_a_no_fit_conditional",
            ]
        ):
            (case,) = ids
            if case == "load:W" and not added_forces(model["load_cases"][0]):
                trial = Trial(key, case, "derived_solves.rs/four_span", pair)
                for support, factor in (("H2", 8 / 7), ("H3", 13 / 14), ("H4", 8 / 7)):
                    trial.reaction(support, 4000 * factor)
                current.append(trial)
        if (
            key
            in provenance[
                "ex_references",
                "exs_a_with_pressure_elongation_in_o1_reproduces_its_pressure_independent_expectations",
            ]
            and not current
        ):
            require(set(ids) == {"O1"}, "unexpected pressure elongation control")
            enabled = "pressure_elongation" in model.get("model_settings", {})
            require(enabled not in axial, "duplicate pressure elongation control")
            axial[enabled] = [find(case_rows(env, "O1"), DISP + "x", "N7") for env in pair]
        for case in ids:
            references = [t.basic["reference"] for t in current if t.basic["case"] == case]
            population.append(
                (
                    key,
                    case,
                    references,
                    sorted(b + "/" + t for (b, t), keys in provenance.items() if key in keys),
                )
            )
        planned.extend(current)
    require(not required, f"missing {len(required)} solved inputs")
    require(len(population) == 305, "missing solver cases")
    require(set(pending_pairs) == {"PF", "EX"}, "superposition route missing")
    for plain, changed in zip(axial[False], axial[True], strict=True):
        require(
            abs(changed - plain) > 1e-9 * max(abs(plain), abs(changed)) + 1e-12,
            "pressure switch had no effect",
        )
    planned.extend(superposition(pending_pairs, read("preload")["superposition"]))
    verify_coverage(planned, routes, r_cases, ex_models, p_cases, directed_refs)
    return planned, population


def verify_coverage(planned, routes, r_cases, ex_models, p_cases, directed_refs):
    observed = Counter(
        (t.basic["reference"].removeprefix(PACKAGE + "/"), t.basic["case"], routes[t.basic["request"]])
        for t in planned
        if t.basic["request"] in routes
    )

    def need(reference, case, route, *, exact=None):
        n = observed[reference, case, route]
        require(n == exact if exact is not None else n > 0, f"missing role {reference} {case} {route}")

    for ref in r_cases:
        for kind in ("PF", "EX", "EX-state"):
            for load in ref["load_cases"]:
                roles = ("weight_rigid", "cold") if load["role"] == "weight" else (load["id"],)
                for role in roles:
                    need(f"r125_derived_solves/{ref['id']}/{role}", load["id"], kind, exact=1)
    for ref in ex_models:
        path = "ex_sizing/" + ref["id"] + "/"
        for kind in ("PF", "EX-state"):
            need(path + "weight_rigid", "W", kind)
            for case in ref["expected"]["force_solve_positions_m"]:
                need(path + "force_solve", case, kind)
                for run in ref["runs"]:
                    need(path + run["id"] + "/verification", case, kind)
                if kind == "EX-state":
                    need(path + "failure_signature", case, kind, exact=1)
    for case, (_, row) in p_cases.items():
        if not row["test_condition"]:
            need("preload/" + case, case, "PF")
        need("preload/" + case, case, "EX-state" if row["spring_base_displacements"] else "EX")
    for row in directed_refs:
        case = row["id"]
        need("preload_directed/" + case, "PA-EMPTY", "PF", exact=4 if case == "DA-DOWN" else 3)
        if case == "DA-DOWN":
            need("preload_directed/" + case, "PA-EMPTY", "EX", exact=4)


def stage(name):
    path = name.split("/")
    return "failure_signature" if path[-1] == "failure_signature" else path[1]


def expected_set(planned, rows):
    sizes = OBLIGATIONS
    members = Counter()
    values = Counter()
    states_seen = Counter()
    selectors = set()
    for t in planned:
        basic = t.basic
        key = (basic["request"], basic["case"], basic["reference"])
        require(key not in selectors, f"duplicate reading {key}")
        selectors.add(key)
        name = stage(basic["reference"])
        members[name] += 1
        values[name] += len(t.expected)
        states_seen[name] += len(t.state)
        by_id(t.expected)
    require(
        {k: (v, values[k]) for k, v in members.items()} == sizes, f"incomplete readings {members} {values}"
    )
    require(+states_seen == {"r125_derived_solves": 18, "spring_preload_paths.rs": 4}, "state population")
    require(
        len(rows) == len(set((key, case) for key, case, _, _ in rows)) == 305, "incomplete pair inventory"
    )
    for key, case, names, tests in rows:
        require(tests, f"missing invocation {key}")
        for name in names:
            require((key, case, name) in selectors, f"{key}/{case} missing {name}")
    return sizes


def rejected(action, expected):
    try:
        action()
    except ValueError as error:
        require(expected in str(error), f"wrong rejection {error}")
        return
    raise ValueError(f"undetected change to {expected}")


def controls(planned, rows, held_input):
    count = Counter()
    rejected(lambda: expected_set(planned[1:], rows), "incomplete readings")
    count["omitted reading"] += 1
    rejected(lambda: expected_set(planned, rows[1:]), "incomplete pair inventory")
    count["omitted case"] += 1
    expected, _ = sources()
    routes = {k: route(item["request"]["model"]) for k, item in expected.items()}
    sample = next(
        t for t in planned if "/R-2/O2" in t.basic["reference"] and routes[t.basic["request"]] == "EX"
    )
    routes[sample.basic["request"]] = "PF"
    rejected(
        lambda: verify_coverage(
            planned,
            routes,
            read("r125_derived_solves")["cases"],
            read("ex_sizing")["models"],
            refs_by_case(),
            read("preload_directed")["cases"],
        ),
        "missing role",
    )
    count["wrong route same count"] += 1
    for trial in planned:
        expected, *outcomes = trial.reports()
        head = outcomes[-1]
        missing = dict(head, solved=False)
        require(not live.judge(expected, *outcomes[:-1], missing).passed, "missed refusal")
        count["refused reading"] += 1
        for key in trial.state:
            wrong = dict(head, states={name: value for name, value in head["states"].items() if name != key})
            require(not live.judge(expected, *outcomes[:-1], wrong).passed, "missed absent support")
            count["omitted state"] += 1
        for i, row in enumerate(expected["values"]):
            observed = head["values"]
            lost = dict(head, values=observed[:i] + observed[i + 1 :])
            require(not live.judge(expected, *outcomes[:-1], lost).passed, f"missed omission {row['id']}")
            count["omitted value"] += 1
            records = list(expected["values"])
            records[i] = dict(row, value=row["value"] + 1.0)
            shifted = live.judge(dict(expected, values=records), *outcomes)
            require(
                not any(r.passed for r in live.reports(shifted)),
                f"missed shifted reference {row['id']}",
            )
            count["shifted expectation"] += 1
    held_key = next(t.basic["request"] for t in planned if t.basic["case"] == "PA-HT")
    held_item, *observed = held_input
    after = observed[-1]
    require(held_item["id"] == held_key, "wrong held control")
    cases = refs_by_case()
    wrong = deepcopy(after)
    wrong["results"].append(
        dict(
            id="invented-extra",
            kind=APPLIED,
            entity_ref="SH-3",
            basis_ref=dict(ref_type="load_case", ref_id="PA-HT"),
            value=6000,
            unit="N",
        )
    )
    rejected(lambda: list(preload(held_item, [*observed[:-1], wrong], cases)), "held preload applied")
    count["held force present"] += 1
    for removed in (REACTION, DISP + "z"):
        wrong = dict(after, results=[r for r in after["results"] if r["kind"] != removed])
        rejected(lambda: list(preload(held_item, [*observed[:-1], wrong], cases)), "expected one row")
        count["omitted physical source"] += 1
    return dict(count)


def applicability(references, tests):
    if references:
        if all(stage(name) == "failure_signature" for name in references):
            return "EXS explicit ledger omission control"
        return "numerical"
    groups = {name.split("/", 1)[0] for name in tests}
    if groups == {"ex_references"}:
        return "EXS pressure selection axial difference control"
    if "source_admission" in groups:
        return "source admission or unselected case"
    if "applied_agreement" in groups:
        return "application compared to sizing output"
    if groups == {"derived_solves"}:
        return "edited derived document, candidate or selection control"
    if groups == {"projection_family"}:
        return "projection control"
    if groups == {"engine_kind_corpus"}:
        return "candidate kind control"
    if groups & {"desktop", "publication", "size_hangers_cli"}:
        return "sizing publication or entry control"
    raise ValueError(f"unexpected unclassified test {tests}")


def check(source_pairs, *, adverse=False, details=False):
    held_input = []

    def stream():
        for item, *readings in source_pairs:
            if adverse and "PA-HT" in by_id(item["request"]["model"]["load_cases"]):
                held_input.append((item, *readings))
            yield item, *readings

    planned, rows = trials(stream())
    sizes = expected_set(planned, rows)
    problems = []
    count = Counter()
    for trial in planned:
        expected, *outcomes = trial.reports()
        head = outcomes[-1]
        result = (
            live.compare("hanger", expected, *outcomes)
            if stage(expected["reference"]) != "failure_signature"
            else live.judge(expected, *outcomes[:-1], head)
        )
        name = stage(expected["reference"])
        count[name] += len(expected["values"])
        if not all(r.passed for r in live.reports(result)):
            problems.append(
                (
                    expected["request"],
                    expected["case"],
                    expected["reference"],
                    *(r.failures for r in live.reports(result)),
                )
            )
    if details:
        for key, case, refs, tests in rows:
            print(
                json.dumps(
                    dict(
                        request=key,
                        case=case,
                        readings=refs,
                        tests=tests,
                        applicability=applicability(refs, tests),
                    ),
                    sort_keys=True,
                )
            )
    for problem in problems:
        print(problem, file=sys.stderr)
    require(not problems, "numerical comparison failed")
    mapped = [
        (key, case) for key, case, refs, _ in rows if any(stage(r) != "failure_signature" for r in refs)
    ]
    summary = {
        "solved_requests": len({r[0] for r in rows}),
        "solved_cases": len(rows),
        "case_population": Counter(applicability(refs, tests) for _, _, refs, tests in rows),
        "requests_with_values": len({key for key, _ in mapped}),
        "cases_with_values": len(mapped),
        "values_from_frozen_files": sum(
            count[k] for k in ("r125_derived_solves", "ex_sizing", "preload", "preload_directed")
        ),
        "solver_readings": sum(v[0] for k, v in sizes.items() if k != "failure_signature"),
        "solver_values": sum(v for k, v in count.items() if k != "failure_signature"),
        "reference_families": sizes,
        "separate_ledger_omissions": sizes["failure_signature"],
        "support_states": sum(len(t.state) for t in planned),
        "sizing_arithmetic_deferred_DEL_03_10": 44,
    }
    if adverse:
        (held_pair,) = held_input
        summary["rejections"] = controls(planned, rows, held_pair)
    return summary
