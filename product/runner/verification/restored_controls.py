"""Check the physical answers of old refusal controls on newly solved inputs."""
import math
from decimal import localcontext
from fractions import Fraction
from functools import cache

from product.reference.archive import identity, inventory
from product.reference.raw.sources import MODES
from product.reference.translator import translate
from .condition_trials import solved
from .expected import hanger, loads
from .expected.combination import check
from .expected.combination.difference import Difference, form
from .expected.current import evaluate
from .expected.population import require
from .expected.support import skew
from .expected.support.base import Rows

IMPOSED = "e40e16494a609a06c5428f3d9e982fc81b0570bbb8c48e682555f2e36a01efa9"
ANCHOR_RISE = {
    "781982eb3184a4aecddd6f09e8e53cef38c6592a6be5d6c720c14748b2a1d305",
    "e5fd1709c1abe83b20cb7e97d02132f4f8f7660578068740f23dbd7f25375001",
}
LAW_STUDIES = {
    ("project:w16nl-b1", ("load:ACTIVE",)),
    ("project:w16nl-b3", ("load:STICK",)),
    ("project:w16nl-c7", ("load:SLIDE-N", "load:SLIDE-SAME")),
}
LIFTED = {
    "80e7e2bf217a": "DA-CE",
    "bd8166eed4b6": "DA-INCLINED",
    "9742fa24ec08": "added_weight",
    "5d6a36a0c8dc": "P_R1_stop",
    "1e324adb4b6a": "W16C-SEISMIC-EX-EB",
    IMPOSED[:12]: "imposed UX",
    "465ed73c0c2f": "load:BOUNDARY",
    "7a6ed678bf67": "load:ROT-BOUNDARY",
}


def compare(expected, actual):
    result = evaluate(expected, actual).head
    require(result.passed and expected["values"], f"{expected['request']} {expected['case']} {result.failures}")
    return dict(reference=expected["reference"], case=expected["case"], values=len(expected["values"]),
                measurements=len(result.measurements), states=actual["states"])


def response(item, case, reference, rows, states=None, *, combination=False):
    address = dict(request=item["id"], case=case, reference=reference, combination=combination)
    expected, actual = [], []
    for label, unit, answer, observed, *criterion in rows:
        shape = dict(id=label, unit=unit, kind=check.KIND[unit])
        retained = dict(criterion=criterion[0], origin="without_solve") if criterion else {}
        expected.append(dict(shape, value=answer, **retained))
        actual.append(dict(shape, value=observed))
    choices, observed = states or ([{}], {})
    return compare(dict(address, values=expected, readings=[dict(states=s, values=[]) for s in choices]),
                   dict(address, solved=True, states=observed, values=actual))


def anchor_rise(item, mode, env):
    """Measure the same three V-2 cases in the ordinary and declared subtraction requests."""
    request = item["request"]
    require(item["id"] in ANCHOR_RISE and identity(request) == item["id"], "changed anchor-rise request")
    doc = check.canonical(request)
    name, source = check.motion_docs()[doc["model"]["project"]["id"]]
    cases = doc["model"].pop("load_cases")
    geometry = {k: v for k, v in source["model"].items() if k != "load_cases"}
    require(name == "a1" and doc == dict(source, model=geometry), "wrong V-2 cantilever")
    sustained, lifted, active = cases
    point, = sustained["primitive_loads"]
    p = -point["magnitude"]["value"]
    references = {v["name"]: v for v in check.reference(check.OP)["v2"]}
    combos = {c["id"]: c for c in request["model"]["combinations"]}

    # Why: Both independent operating answers minus their signed differences must recover the same sustained case.
    def baseline(ref):
        return {k: (float.fromhex(v) - float.fromhex(ref["difference"][k])).hex()
                for k, v in ref["operating"].items()}

    def measure(case, target, output, states, *, combination=False):
        rows = [(label, unit, expected, read(output)) for label, unit, expected, read, _ in check.v2_rows(target, p)]
        return response(item, case, check.OP, rows, ([states], output.states), combination=combination)

    base = baseline(references["lift"])
    require(base == baseline(references["active"]) and p > 0, "inconsistent sustained case")
    load = sustained["id"]
    prop = "support:PROP"
    measured = [measure(load, base, check.Output(env, load, False), {prop: "active"})]
    differences = []
    for case, kind, combo, original in [
        (lifted, "lift", "comb:lift", "load:LIFTED"),
        (active, "active", "comb:act", "load:ACTIVE"),
    ]:
        ref = references[kind]
        force, motion = case["primitive_loads"]
        template, = check.motion_case(source, original)["model"]["load_cases"]
        source_force, source_motion = template["primitive_loads"]
        require(force == dict(source_force, id=force["id"]) == dict(point, id=force["id"])
                and motion == dict(source_motion, id=motion["id"]), "wrong V-2 actions")
        output = check.Output(env, case["id"], False)
        rise = float.fromhex(ref["rise"])
        require(motion["magnitude"]["value"] == rise and check.equal_bits(output.motion("node:A", "uz"), rise),
                case["id"] + " wrong imposed rise")
        state = "inactive" if kind == "lift" else "active"
        measured.append(measure(case["id"], ref["operating"], output, {prop: state}))
        subtraction = combos[combo]
        require(subtraction["minuend_id"] == case["id"] and subtraction["subtrahend_id"] == load,
                combo + " wrong V-2 operands")
        differences.append(measure(combo, ref["difference"], Difference(env, subtraction), {}, combination=True))
        if "difference_basis" not in subtraction:
            # Why: The product publishes the ordinary subtraction as well, and only its own rows can show it wrong.
            measure(combo, ref["difference"], check.Output(env, combo, True), {}, combination=True)
    return dict(request=item["id"], mode=mode, cases=measured, differences=differences, prescriptions=2)


def weak_references(item):
    """Select the matching W16 cases before reading either solve."""
    if check.NL not in item["packages"]:
        return {}
    doc = check.canonical(item["request"])
    name, source = check.motion_docs()[doc["model"]["project"]["id"]]
    records = check.reference(check.NL)["requests"][name]["cases"]
    weak = {}
    for case in doc["model"]["load_cases"]:
        key = case["id"]
        if check.motion_case(source, key) != check.motion_case(doc, key):
            continue
        record = records[key]
        if record["weak_states"]:
            require(not record["strict_states"], key + " mixed weak and strict readings")
            weak[key] = record
    return weak


def support_output(reply, case):
    try:
        output = check.Output(reply, case, False)
        if output.states:
            require(Rows(reply, case).states == output.states, "state code disagrees with its label")
    except (KeyError, TypeError, ValueError) as exc:
        raise ValueError(f"{case} invalid support state: {exc}") from exc
    return output


def matching_states(cases, weak, product, base):
    """Keep the base state outside the independently checked W16 alternatives."""
    states = {}
    for case in cases:
        if case in weak:
            continue
        current = support_output(product, case).states
        original = support_output(base, case).states
        require(current == original, f"{case} changed support states {original} -> {current}")
        if current:
            states[case] = current
    return states


def weak_contacts(request, weak, product, base):
    """Check each entry against whole readings without crediting a state as a numerical measurement."""
    observed = {}
    for key, record in weak.items():
        address = dict(request=request, reference=check.NL, case=key)
        choices = [dict(states=s, values=[]) for s in record["weak_states"]]
        expected = dict(address, readings=choices, values=[])
        observed[key] = {}
        for entry, reply in (("product", product), ("base", base)):
            output = support_output(reply, key)
            actual = dict(address, solved=True, states=output.states, values=[])
            require(evaluate(expected, actual).passed, f"{key} {entry} unrecognized weak states {output.states}")
            for label, (low, high) in record["base_prescribed"].items():
                dof, node = label.split("@")
                require(check.equal_bits(low, high) and check.equal_bits(output.motion(node, dof.lower()), low),
                        f"{key} {entry} changed prescription {label}")
            observed[key][entry] = output.states
    return observed


def intact_law(request, original, mode, env):
    """Measure the intact W16 response for the given input and solver mode."""
    doc = check.canonical(original)
    name, source = check.motion_docs()[doc["model"]["project"]["id"]]
    require(doc == check.canonical(request), name + " original law control changed")
    record = check.reference(check.NL)["requests"][name]
    cases = []
    for case in doc["model"]["load_cases"]:
        key = case["id"]
        require(check.motion_case(source, key) == check.motion_case(doc, key), key + " wrong law input")
        reference = record["cases"][key]
        require(not reference["weak_states"], key + " unexpected state alternatives")
        state = check.unique(reference["strict_states"], key)
        observed = check.Output(env, key, False)
        check.check_guide_normal(name, observed)
        values = []
        for node, bounds in state["displacements"].items():
            for dof, bound in zip(check.DOFS, bounds, strict=True):
                values.append(check.motion_point(node, dof, bound))
        for support, signed in state["signed"].items():
            for axis, bound in zip(check.PARTS, signed["components"], strict=True):
                values.append(check.support_point(support, axis, bound))
        rows = [(label, unit, expected, read(observed)) for label, unit, expected, read, _ in values]
        require(state["signed"] and state["displacements"], key + " empty support control")
        cases.append(response({"id": identity(request)}, key, check.NL, rows, ([state["states"]], observed.states)))
    return dict(input=identity(original), request=identity(request), mode=mode, cases=cases)


def boundary(item, env, case):
    """A-1 at first contact. Superpose anchor motion on a cantilever loaded at midspan."""
    model = item["request"]["model"]
    name, source = check.motion_docs()[model["project"]["id"]]
    require(name == "a1" and check.canonical(item["request"]) == check.motion_case(source, case), case)
    record = check.reference(check.NL)["requests"][name]["cases"][case]
    require(not record["strict_states"] and len(record["weak_states"]) == 2, case + " changed weak states")
    output = check.Output(env, case, False)

    def loop(metric, unit):
        return output.get("nonlinear_supports", "nonlinear_support_active_set_" + metric, unit)

    require(loop("iteration_count", "count") > 0 and loop("converged_flag", "boolean") == 1
            and loop("final_residual_count", "count") == 0, case + " no converged active set")
    load, imposed = model["load_cases"][0]["primitive_loads"]
    p = -load["magnitude"]["value"]
    section = model["pipe_segments"][0]["section"]
    diameter = section["outside_diameter"]["value"]
    bore = diameter - 2 * section["wall_thickness"]["value"]
    ei = model["materials"][0]["elastic_modulus"]["value"] * math.pi * (diameter**4 - bore**4) / 64
    _, a, length = [n["position"]["x"] for n in model["nodes"]]
    require(length == 2 * a == 4 and p > 0, case + " changed A-1 geometry or load")
    displacement = imposed["magnitude"]["value"]
    dof = imposed["target"]["dof"]
    require(record["base_prescribed"] == {dof + "@node:A": [displacement, displacement]}, case + " prescription")
    rise, rotation = (displacement, 0) if dof == "UZ" else (0, displacement)
    slope = p * a**2 / (2 * ei)
    rows = [
        ("anchor motion", imposed["magnitude"]["unit"], displacement, output.motion("node:A", dof.lower()),
         check.equal_bits),
        ("midspan UZ", "m", rise - a * rotation - p * a**3 / (3 * ei), output.motion("node:M", "uz")),
        ("tip UZ", "m", 0., output.motion("node:T", "uz")),
        ("midspan RY", "rad", rotation + slope, output.motion("node:M", "ry")),
        ("tip RY", "rad", rotation + slope, output.motion("node:T", "ry")),
        ("anchor Fz", "N", p, output.reaction("support:ANCHOR", "Fz")),
        ("anchor My", "N*m", -p * a, output.reaction("support:ANCHOR", "My")),
        ("prop Fz", "N", 0., output.reaction("support:PROP", "Fz")),
        ("prop slot", "N", 0., output.get("support:PROP", "nonlinear_support_final_reaction", "N")),
    ]
    trial = response(item, case, "w16_nonlinear_motion/a1", rows, (record["weak_states"], output.states))
    return dict(trial, iterations=loop("iteration_count", "count"), weak_states=record["weak_states"])


def seismic(item, env, name):
    """The second load doubles the one nonzero acceleration of the linear reference."""
    model = item["request"]["model"]
    source = loads.CASES[loads.STATIC][name]["rows"]
    results = []
    for scale, case in enumerate(model["load_cases"], 1):
        require(case["equivalent_static"]["seismic"]["g_factor_y"]["value"] == scale * .25,
                "changed seismic multiplier")
        read = loads.row_index(env, case["id"], False, model)
        rows = [(loads.tag(row), loads.unit(row), scale * row["value"], loads.observed(read, row))
                for row in source]
        results.append(response(item, case["id"], name, rows))
    return dict(operands=results, test_difference=form(item, env))


@cache
def imposed_reference():
    """Use the independent W16 frame with just the historical 1 mm end translation."""
    # Why: The reference generator sets decimal precision when first imported.
    with localcontext() as context:
        context.prec = 100
        from product.reference.validation.references.w16_imposed_motion.generators import w16_reference as frame

        motion = {"UX": Fraction(1, 1000)}
        name = "W16-UX"
        first = len(frame.CROSS)
        reactions, nodes, sections, _ = frame.force_method(name, motion, False)
        frame.check_direct_stiffness(name, motion, False, reactions, nodes, sections)
        checks = frame.CROSS[first:]
        require(len(checks) >= 55 and all(c["agrees"] for c in checks), "independent W16 methods disagree")
        rows, _ = frame.publish(name, reactions, nodes, sections)
    require(len(rows) == 90 and len({loads.tag(r) for r in rows}) == 90, "incomplete W16 frame reference")
    return rows


def imposed(item, env):
    """Check the free corner, both anchor reactions and member actions at all five stations."""
    require(identity(item["request"]) == item["id"] == IMPOSED, "wrong W16 imposed motion input")
    model = item["request"]["model"]
    case, = model["load_cases"]
    read = loads.row_index(env, case["id"], False, model)
    rows = []
    for row in imposed_reference():
        observed = loads.observed(read, row)
        if (row["quantity"], row["entity"], row["component"]) == ("nodal_motion", "node:d", "ux"):
            require(row["value"] == .001, "wrong W16 prescribed displacement")
            rows.append(("prescribed UX", "m", .001, observed, check.equal_bits))
        else:
            rows.append((loads.tag(row), loads.unit(row), row["value"], observed))
    result = response(item, case["id"], "w16_imposed_motion/W16-UX", rows)
    require(result["measurements"] == 89, "incomplete W16 response or missing exact prescription")
    return result


def trial(item, env, name):
    case = item["request"]["model"]["load_cases"][0]
    if name.startswith("load:"):
        return boundary(item, env, name)
    if name.startswith("DA-"):
        observation = hanger.directed(item, [env], hanger.read("preload_directed")["cases"])
        require(observation.basic["reference"].endswith("/" + name), "wrong directed hanger")
        return compare(*observation.reports())
    if name == "P_R1_stop":
        references = {r["name"]: r for r in skew.read(skew.NAME)["product"]["cases"]}
        test = skew.trial(item, [env], case, name, references)
        return compare(test.expect, test.actual[0])
    if name == "W16C-SEISMIC-EX-EB":
        return seismic(item, env, name)
    if name == "imposed UX":
        return imposed(item, env)
    require(name == "added_weight", "unknown restored input")
    output = check.Output(env, case["id"], False)
    # Why: The 2 m span carries -1 N/m in Z. The original torque is taken by the root spring.
    rows = [("root Fz", "N", 2., output.reaction("anchor", "Fz")),
            ("root My", "N*m", -2., output.reaction("anchor", "My")),
            ("spring Mx", "N*m", -1e-8, output.reaction("independent-spring", "Mx"))]
    return response(item, case["id"], name, rows)


def direct_check(request, original, mode, env):
    """Judge the actual caller's reply before the normalized inventory is run separately."""
    key = identity(request)
    name = LIFTED.get(key[:12])
    if name is None:
        return intact_law(request, original, mode, env)
    if name == "W16C-SEISMIC-EX-EB":
        loads.initialize()
    if name == "imposed UX":
        require(check.canonical(request) == check.canonical(original), "changed original W16 motion input")
    measured = trial({"id": key, "request": request}, env, name)
    return dict(input=identity(original), request=key, mode=mode, cases=measured.get("operands", [measured]))


def verify(tool, *, repaired=False):
    loads.initialize()
    results = {}
    for item in inventory():
        key = item["id"]
        name = LIFTED.get(key[:12])
        if name is None:
            continue
        results[key] = {}
        for mode in MODES.values():
            if not repaired and name == "load:BOUNDARY" and mode == "sparse_interactive":
                continue
            env = solved(tool, translate(item["request"]), mode, key)
            results[key][mode] = trial(item, env, name)
    require(len(results) == 8 and sum(map(len, results.values())) == 15 + repaired, "missing lifted control")
    return results
