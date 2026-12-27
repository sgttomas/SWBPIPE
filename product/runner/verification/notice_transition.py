"""One crossing for bend and combination notices. Derive only insertions into base bytes.

The input pin covers full request identities, including the three typed solves
whose value calls refuse. Remove this check after the introducing merge.
"""
from collections import Counter
from fractions import Fraction
import json
from math import degrees, sqrt

from product.checks.changeset import git
from product.reference.archive import encode, identity, inventory
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only
from .expected.population import require

BASE = "5e2298865e984ffe473848c7bb40bb4114dbc600"
INTRODUCTION = "8eddc8e819f62f709322fc578c27c8962135e607"
TYPED = {"410b87210d0b", "9b2832b485cf", "e651c6d0966a"}
BENDS = {"0572c7a5ae98", "20bcde559cb7", "2261efea4864", "337823ef5784"}
COMBINATIONS = {
    "0786f255e801", "07b2a42edc58", "0fc101c89c96", "1321f252458d", "1971b336e220", "1cde2627da79",
    "27dc44f7ee98", "2aef57ee8567", "2e683e641a3d", "35d5b5cb4fcd", "3dd1e6aa3beb", "46de23c22b89",
    "5c14248e6f83", "673edc14ef2a", "6af9af35227e", "781982eb3184", "7e411500e082", "7ed645b8850f",
    "83261585981b", "884d9c5b0c04", "8eb85b8ffe68", "9725fe5eedc3", "9a90e2eb823c", "9b2b216a455b",
    "9b89b6c41309", "a8b849aa6b95", "ab89e0bed20d", "b8e81c073916", "bcf2fe7bb060", "c6677c0e3480",
    "c705d2ccf266", "d17b4e3a3d69", "d568289d5d83", "d85cf599c6ab", "e5df0751cf8e", "e5e7677068f3",
    "f3b6bf2da832", "fea5efad193e",
}
BOTH = BENDS | COMBINATIONS
CENSUS = "29d029bdd73301ebdf5951f525bacd52c2b5affff73241c4083245201030f64d"


def crossing(root, old, new):
    return old == BASE and INTRODUCTION.encode() in git(root, "rev-list", f"{old}..{new}").splitlines()


def population(wire, modes):
    require(sorted(modes) == ["dense_scrutiny", "sparse_interactive"], "wrong notice modes")
    selected = [(row, request) for row, request in wire if row["id"][:12] in BOTH | TYPED]
    require(identity(sorted(row["id"] for row, _ in selected)) == CENSUS, "missing or duplicate notice input")
    counts = Counter()
    for row, request in selected:
        key = row["id"]
        require(identity(request) == key, key + " changed input")
        model = request["model"]
        typed = key[:12] in TYPED
        require(typed == (row.get("reason") == "runner refusal"), key + " wrong entry")
        if typed:
            require("pressure_contract" not in model and row["typed"] == "MECHANICS_SOLVED", key + " typed control")
        counts["pressure"] += int("pressure_contract" in model)
        counts["bend" if key[:12] in BENDS | TYPED else "other"] += len(model["load_cases"])
        for c in model["combinations"]:
            counts[c.get("subtrahend_support_state", "implicit") if "difference_basis" in c else "ordinary"] += 1
    require(counts == dict(pressure=19, bend=7, other=126, ordinary=115, own=1, minuend_final=1, implicit=8),
            f"changed notice population {counts}")


def nonfinite(base, head):
    checked = 0
    for row in inventory():
        if row.get("reason") == "typed only":
            name, bits = typed_only.marker(row["request"])
            for mode in row["replay"]:
                args = ("typed", encode(row["request"]), MODES[mode], bits, name)
                require(base.call(*args) == head.call(*args), row["id"] + " changed nonfinite refusal")
                checked += 1
    require(checked == 12, "missing nonfinite control")


def notice(family, names, code, severity, text, refs):
    key = "".join(f"{len(s.encode())}:{s}" for s in names)
    return dict(id=f"diagnostic:{family}:{key}", code=code, severity=severity, message=text,
                source="core/product_physics", affected_refs=refs)


def norm(v):
    return sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])


def angle(a, b):
    """Bound twice the arctangent between consecutive exact alternating sums."""
    u, v = ([x / norm(d) for x in d] for d in (a, b))
    t = Fraction(norm([x - y for x, y in zip(u, v)])) / Fraction(norm([x + y for x, y in zip(u, v)]))
    require(0 < t < Fraction(3, 5), "outside the captured bend turns")
    low = sum((-1)**n * t**(2*n+1) / (2*n+1) for n in range(48))
    high = low + t**97 / 97
    require(float(2*low) == float(2*high), "unresolved bend angle")
    return float(2*low)


def bends(model):
    """The captured arcs have perpendicular unit bow vectors and are entered in run order."""
    arcs = {}
    for part in model["components"]:
        if part["kind"] != "bend":
            continue
        use = part["mechanics_interface"]["solver_consumption"]
        if use == "mechanics_geometry_only":
            require("sif_user_value" not in part.get("modifiers", {}), "entered bend factor")
            name = part["id"]
            yield notice("bend-factor", [name], "COMPONENT_INTENSIFICATION_SIF_NOT_SUPPLIED", "info",
                         f"bend {name} has no stress intensification factor. The bending stresses beside it are given "
                         "without intensification, and no factor is assumed", [name])
        else:
            require(use == "curved_bend_macro_element", "unexpected bend type")
            arcs[part["geometry"]["bend_pipe_ref"]] = part
    if not arcs:
        return
    points = {node["id"]: [node["position"][k] for k in "xyz"] for node in model["nodes"]}
    previous = None
    for pipe in model["pipe_segments"]:
        name, start, end = pipe["id"], pipe["from"], pipe["to"]
        entry = exit_direction = chord = [x-y for x, y in zip(points[end], points[start])]
        if name in arcs:
            diameter = 2 * arcs[name]["geometry"]["bend_radius"]["value"]
            bow = [pipe["y_reference"][k] for k in "xyz"]
            require(norm(bow) == 1 and sum(x*y for x, y in zip(chord, bow)) == 0, "unexpected bend plane")
            square = sum(Fraction(x)**2 for x in chord)
            length = sqrt(float(square))
            sine = length / diameter
            cosine = sqrt(float(Fraction(diameter)**2 - square)) / diameter
            entry, exit_direction = ([cosine * (x / length) + sign * sine * y for x, y in zip(chord, bow)]
                                     for sign in (1, -1))
        if previous and previous[0] == start and (previous[1] in arcs or name in arcs):
            _, last, direction = previous
            turn = angle(direction, entry)
            require(turn > 0.001, "expected a kink above the drawing threshold")
            arc, other = (last, name) if last in arcs else (name, last)
            bend = arcs[arc]["id"]
            refs = [bend, arc, start, other]
            yield notice("bend-alignment", refs, "CURVED_BEND_TANGENT_DISCONTINUITY", "warning",
                         f"bend {bend} does not meet {other} in line at {start}: their directions differ by {turn} rad "
                         f"({degrees(turn)} degrees), above the 0.001 rad allowed when a bend is drawn. "
                         "The case is solved for the shape as entered. The bend's flexibility and stress factors are "
                         "for a bend that meets its pipes in line, and nothing accounts for the kink", refs)
        previous = end, name, exit_direction


def reached(combo, cases, prior):
    """First occurrence in expression order, resolving untyped names to cases first."""
    basis = combo["basis"]
    if basis in ("result_state_subtraction", "range_envelope"):
        ids = (sorted(combo["operand_ids"]) if basis == "range_envelope"
               else [combo["minuend_id"], combo["subtrahend_id"]])
        operands = [(name in cases, name) for name in ids]
    else:
        operands = [("load_case" in t, t.get("load_case", t.get("combination"))) for t in combo["terms"]]
    names = []
    for direct, key in operands:
        names.extend([key] if direct else prior[key])
    return list(dict.fromkeys(names))


def listing(items, separator=", "):
    return separator.join(items[:8]) + (f" and {len(items)-8} more" if len(items) > 8 else "")


def states(model, env):
    laws = {s["id"]: s["nonlinear"] for s in model["supports"] if s.get("nonlinear")}
    kinds = {law["behavior"] for law in laws.values()}
    mixed = "gap" in kinds and bool(kinds & {"one_way", "lift_off"})
    rows = {}
    for r in env["results"]:
        if r["kind"].startswith("nonlinear_support_") and r.get("basis_ref", {}).get("ref_type") == "load_case":
            rows.setdefault((r["entity_ref"], r["basis_ref"]["ref_id"]), {})[r["kind"]] = r["value"]

    def label(support, case):
        law, values = laws[support], rows[support, case]
        code = values["nonlinear_support_active_set_state_code"]
        if law["behavior"] == "friction":
            if code == 3:
                slip = values.get("nonlinear_support_final_relative_displacement", values["nonlinear_support_final_displacement"])
                require(slip != 0, "no sliding direction")
                return "sliding toward " + ("+" if slip > 0 else "-") + law["dof"].upper()
            return {0: "out of contact", 2: "holding"}[code]
        if mixed:
            return {0: "out of contact", 1: "in contact"}[code]
        if law["behavior"] == "gap":
            return {0: "open", 1: "closed"}[code]
        return {0: "lifted off", 1: "resting"}[code]

    return sorted(laws), label


def differing(name, cases, supports, label):
    refs, descriptions, explanation = [name], [], ""
    for support in supports:
        groups = {}
        for case in cases:
            groups.setdefault(label(support, case), []).append(case)
        if len(groups) < 2:
            continue
        refs.append(support)
        if "in contact" in groups:
            explanation = (" In contact means the solve treated a rest as resting or a gap as closed."
                           " Out of contact means it treated a rest as lifted off or a gap as open.")
        if "resting" in groups:
            explanation = " Resting and lifted off describe contact along the restrained axis, regardless of orientation."
        parts = [f"{state} in {listing(ids)}" for state, ids in groups.items()]
        join = " and " if len(parts) == 2 else ", and "
        descriptions.append(f"{support} is {', '.join(parts[:-1])}{join}{parts[-1]}")
    if descriptions:
        text = (f"combination {name} takes cases in which supports ended in different states: "
                f"{listing(descriptions, '; ')}.{explanation} Each case was solved with its own support states,"
                " so the combined values do not belong to one state of the line")
        return notice("exact-combination:support-states", [name], "COMBINATION_OPERAND_SUPPORT_STATES_DIFFER",
                      "info", text, refs)


def combinations(model, env):
    """The declared differences and the ordinary gates withhold different sets."""
    cases = {c["id"] for c in model["load_cases"]}
    quality = {q["basis_ref"]["ref_id"]: q["solve_quality"] for q in env["numerical_quality"]["cases"]
               if q["basis_ref"]["ref_type"] == "load_case"}
    require(quality.keys() == cases, "incomplete case quality")
    declared = {c["id"] for c in model["combinations"] if "difference_basis" in c}
    named = [d["affected_refs"][0] for d in env["diagnostics"] if d["code"] == "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD"]
    require(sorted(named) == sorted(declared), "missing declared difference refusal")
    given = {c["id"]: c for c in model["combinations"] if c["id"] not in declared}
    published = {r["basis_ref"]["ref_id"] for r in env["results"] if r.get("basis_ref", {}).get("ref_type") == "combination"}
    supports, label = states(model, env)
    prior, differences, failures = {}, {}, []
    for record in env["contract_evidence"]["exact_combinations"]:
        name = record["combination_id"]
        combo = given.pop(name)
        require((name in published) == (not record["gate"]["withheld"]), name + " wrong publication")
        if record["gate"]["withheld"]:
            continue
        operands = prior[name] = reached(combo, cases, prior)
        changed = differing(name, operands, supports, label)
        if changed:
            differences[name] = changed
        failed = [case for case in operands if quality[case] != "checks_passed"]
        if failed:
            detail = listing([f"{case} ({quality[case]})" for case in failed])
            text = (f"combination {name} takes cases whose numerical checks did not pass: {detail}."
                    " Use its values for inspection only")
            failures.append(notice("exact-combination:case-checks", [name], "COMBINATION_OPERAND_CHECKS_NOT_PASSED",
                                   "warning", text, [name, *failed]))
    require(not given and published == prior.keys(), "wrong combination coverage")
    return differences, failures


def expected(key, request, before):
    """Preserve raw admission and every byte outside the exact solve's diagnostic list."""
    require(key[:12] in BOTH | TYPED and identity(request) == key, "wrong notice request")
    parsed = json.loads(before)
    env = parsed[1]["Ok"] if isinstance(parsed, list) else parsed
    require(env["status"]["mechanics"] == "MECHANICS_SOLVED" and "source_block_recovery" not in env,
            key + " unexpected base publication")
    model = request["model"]
    if key[:12] in COMBINATIONS:
        differences, failures = combinations(model, env)
        geometry = []
    else:
        differences, failures = {}, []
        geometry = list(bends(model))
    prior, updated = env["diagnostics"], []
    for d in prior:
        if geometry and d["code"] == "RULE_CHECK_INPUTS_MISSING":
            updated.extend(geometry)
            geometry = []
        if failures and d["id"].startswith("diagnostic:combination-certificate:"):
            updated.extend(failures)
            failures = []
        updated.append(d)
        if d["code"] == "EXACT_COMBINATION_DERIVED_FROM_CASE_RESULTS":
            name, = d["affected_refs"]
            if name in differences:
                updated.append(differences.pop(name))
    require(not (geometry or differences or failures) and len(updated) > len(prior), key + " missing insertion")
    # Why: An identical message in admission or evidence must not move with the solve.
    def field(diagnostics):
        return b'"diagnostics":' + json.dumps(diagnostics, ensure_ascii=False, separators=(",", ":")).encode()

    old = field(prior)
    require(before.count(old) == 1, key + " ambiguous solve diagnostics")
    return before.replace(old, field(updated))
