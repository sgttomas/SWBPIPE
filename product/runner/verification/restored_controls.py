"""Check the physical answers of old refusal controls on newly solved inputs."""
import math

from product.reference.archive import identity, inventory
from product.reference.raw.sources import MODES
from product.reference.translator import translate
from .condition_trials import solved
from .expected import hanger, loads
from .expected.combination import check
from .expected.combination.difference import form
from .expected.current import evaluate
from .expected.population import require
from .expected.support import skew

LIFTED = {
    "80e7e2bf217a": "DA-CE",
    "bd8166eed4b6": "DA-INCLINED",
    "9742fa24ec08": "added_weight",
    "5d6a36a0c8dc": "P_R1_stop",
    "1e324adb4b6a": "W16C-SEISMIC-EX-EB",
    "e40e16494a60": "imposed UX",
    "465ed73c0c2f": "load:BOUNDARY",
    "7a6ed678bf67": "load:ROT-BOUNDARY",
}


def compare(expected, actual):
    result = evaluate(expected, actual).head
    require(result.passed and expected["values"], f"{expected['request']} {expected['case']} {result.failures}")
    return dict(reference=expected["reference"], case=expected["case"], values=len(expected["values"]),
                measurements=len(result.measurements), states=actual["states"])


def response(item, case, reference, rows, states=None):
    address = dict(request=item["id"], case=case, reference=reference)
    expected, actual = [], []
    for label, unit, answer, observed, *criterion in rows:
        shape = dict(id=label, unit=unit, kind=check.KIND[unit])
        retained = dict(criterion=criterion[0], origin="without_solve") if criterion else {}
        expected.append(dict(shape, value=answer, **retained))
        actual.append(dict(shape, value=observed))
    choices, observed = states or ([{}], {})
    return compare(dict(address, values=expected, readings=[dict(states=s, values=[]) for s in choices]),
                   dict(address, solved=True, states=observed, values=actual))


def intact_law(request, original, mode, env):
    """Measure the uncorrupted control at the original entry, including its dense calls."""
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
    output = check.Output(env, case["id"], False)
    if name == "added_weight":
        # Why: The 2 m span carries -1 N/m in Z. The original torque is taken by the root spring.
        rows = [("root Fz", "N", 2., output.reaction("anchor", "Fz")),
                ("root My", "N*m", -2., output.reaction("anchor", "My")),
                ("spring Mx", "N*m", -1e-8, output.reaction("independent-spring", "Mx"))]
    else:
        require(name == "imposed UX", "unknown restored input")
        rows = [("prescribed UX", "m", .001, output.motion("node:d", "ux"), check.equal_bits)]
    return response(item, case["id"], name, rows)


def direct_check(request, original, mode, env):
    """Judge the actual caller's reply before the normalized inventory is run separately."""
    key = identity(request)
    name = LIFTED.get(key[:12])
    if name is None:
        return intact_law(request, original, mode, env)
    if name == "W16C-SEISMIC-EX-EB":
        loads.initialize()
    measured = trial({"id": key, "request": request}, env, name)
    return dict(input=identity(original), request=key, mode=mode, cases=measured.get("operands", [measured]))


def verify(tool):
    loads.initialize()
    results = {}
    for item in inventory():
        key = item["id"]
        name = LIFTED.get(key[:12])
        if name is None:
            continue
        results[key] = {}
        for mode in MODES.values():
            if name == "load:BOUNDARY" and mode == "sparse_interactive":
                continue
            env = solved(tool, translate(item["request"]), mode, key)
            results[key][mode] = trial(item, env, name)
    require(len(results) == 8 and sum(map(len, results.values())) == 15, "missing lifted control")
    return results
