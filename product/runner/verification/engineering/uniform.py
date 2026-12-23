"""Check the original tilted cantilever and both typed joint controls in each solver mode."""
from fractions import Fraction
import json
import math

from product.reference.archive import encode, identity, inventory
from product.reference.comparison import compare_expected
from .. import route_bindings
from ..expected.population import require
from ..route_replay import exact

SKEW = "843f3faf4119cdc2c19620f1176518ae38342ecf85a189efa5f886cb591a12e9"
JOINT = "7ea948f2e377253959b59e9c49a1e8f877caa615d3ad390b8114b8bfd4c9e712"
TWO_BODIES = "410b87210d0b20b857a5b2d9d2a04ff036891a426eec505faf839eb735333b9a"


def skew_targets(body):
    """F1a adds a line load and nine compensating nodal actions to the reference beam."""
    require(identity(body) == SKEW, "substituted F1a load or geometry")
    model = body["model"]
    start, end = model["nodes"]
    chord = [Fraction(end["position"][a]) - Fraction(start["position"][a]) for a in "xyz"]
    length = 3
    require(chord == [1, 2, 2], "wrong cantilever")
    direction = [v / length for v in chord]
    rates = [s["stiffness"]["value"]["value"] for s in model["supports"] if "stiffness" in s]
    require(rates == [144, 1e6, 1e6], "wrong spring rates")
    ei = 200e9 * math.pi * (0.2**4 - 0.18**4) / 64
    gj = 80e9 * math.pi * (0.2**4 - 0.18**4) / 32

    def add(*terms):
        return [sum(c) for c in zip(*terms, strict=True)]

    def scale(factor, vector):
        return [factor*v for v in vector]

    def cross(a, b):
        return [a[i-2]*b[i-1] - a[i-1]*b[i-2] for i in range(3)]

    def axial(v):
        return scale(sum(x*y for x, y in zip(direction, v, strict=True)), direction)

    # Why: The recorded nodal loads cancel earlier rounded components. Keep their exact binary values.
    line, force, root, tip = ([Fraction(0)] * 3 for _ in range(4))
    for action in model["load_cases"][0]["primitive_loads"]:
        vector = (line if action["dimension"] == "force_per_length" else
                  force if action["dimension"] == "force" else
                  root if action["target"]["node"] == "N0" else tip)
        vector["xyz".index(action["direction"][-1].lower())] += Fraction(action["magnitude"]["value"])

    # Why: The springs resist the whole applied torque about N0, including the line load at its centroid.
    torque = add(root, tip, cross(chord, force), scale(Fraction(length, 2), cross(chord, line)))
    rotation = [v / int(rate) for v, rate in zip(torque, rates, strict=True)]
    # Why: The free-end flexibility integrates the equivalent force and moment after the root rotation.
    f = add(force, scale(Fraction(length, 2), line))
    m = add(tip, scale(Fraction(-length**2, 12), cross(direction, line)))
    transverse = add(f, scale(-1, axial(f)))
    bending = add(m, scale(-1, axial(m)))
    turn = add(rotation, scale(length/gj, axial(m)), scale(length/ei, bending),
               scale(length**2/(2*ei), cross(direction, f)))
    ea = 200e9 * math.pi * (0.2**2 - 0.18**2) / 4
    move = add(cross(rotation, chord), scale(length/ea, axial(f)), scale(length**3/(3*ei), transverse),
               scale(-length**2/(2*ei), cross(direction, m)))
    targets = {"result:disp:N1": ("m", math.hypot(*move))}
    for node, letter, unit, vector in (("N0", "r", "rad", rotation), ("N1", "r", "rad", turn), ("N1", "u", "m", move)):
        for axis, value in zip("xyz", vector, strict=True):
            targets[f"result:disp:{node}:{letter}{axis}"] = unit, float(value)
    return targets


def movements(body, envelope):
    address = dict(request=SKEW, case="case", states={})
    rows = {r["id"]: r for r in envelope["results"]}
    require(len(rows) == len(envelope["results"]), "duplicate cantilever reading")
    expected, actual = [], []
    for key, (unit, target) in skew_targets(body).items():
        row = rows[key]
        require(row["unit"] == ("mm" if unit == "m" else unit)
                and row["basis_ref"] == dict(ref_id="case", ref_type="load_case"), "wrong cantilever source")
        entry = dict(id=key, unit=unit, kind="rotation" if unit == "rad" else "displacement")
        expected.append(dict(entry, value=target))
        actual.append(dict(entry, value=row["value"] * (0.001 if unit == "m" else 1)))
    result = compare_expected(dict(address, reference="F1a/skew", values=expected), dict(address, solved=True, values=actual))
    require(result.passed and len(result.measurements) == 10, f"F1a cantilever movement changed {result.failures[:1]}")
    return max(float(m.error / m.allowance) for m in result.measurements)


def check(tools, mode):
    body = next(row["request"] for row in inventory() if row["id"] == SKEW)
    report = {}
    for name, tool in zip(("base", "head"), tools, strict=True):
        admission, reply = json.loads(tool.invoke("value", mode, data=encode(body)))
        typed = json.loads(tool.invoke("typed", mode, data=encode(body)))
        captured = reply["Ok"]
        exact(captured, "F1a value")
        exact(typed, "F1a typed")
        # Why: Only the captured entry may attempt source recovery on this distributed load.
        recovery = [d for d in captured["diagnostics"] if d["code"] == "SOURCE_BLOCK_RECOVERY_UNAVAILABLE"]
        require(len(recovery) == 1 and "non-nodal load producer present" in recovery[0]["message"],
                "F1a changed source-recovery disposition")
        shared = [d for d in captured["diagnostics"] if d not in recovery]
        require(not any(d["severity"] == "blocking" for stage in admission["Ok"] for d in stage)
                and encode(dict(captured, diagnostics=shared)) == encode(typed), "F1a admission or entry disagreement")
        report[name] = dict(typed=movements(body, typed), value=movements(body, captured))
    if route_bindings.restored(tools[1].root):
        return report
    # Why: Until the four-family comparison takes over, check both modes of all 21 isolated typed solves.
    seen = set()
    for row in inventory():
        if (row.get("reason") != "runner refusal" or "pressure_contract" in row["request"]["model"]
                or row["id"] in route_bindings.controls()):
            continue
        key = row["id"]
        data = encode(row["request"])
        first, last = [tool.invoke("typed", mode, data=data) for tool in tools]
        envelope = json.loads(last)
        exact(envelope, key)
        if key in (JOINT, TWO_BODIES):
            node, couple = ("S1", 1e-8) if key == JOINT else ("uS1", 0.2 + 0.875 / 3)
            answer, = (r for r in envelope["results"] if r["id"] == f"result:disp:{node}:rz")
            ei = 200e9 * math.pi * (0.2**4 - 0.18**4) / 64
            target = couple / (4 * ei)
            require(answer["unit"] == "rad" and abs(answer["value"] - target) <= abs(target) * 1e-6,
                    f"{mode} lost joint couple on {key}")
        else:
            require(first == last, f"{mode} unexamined typed change on {key}")
        seen.add(key)
    require(len(seen) == 21 and {JOINT, TWO_BODIES} <= seen, "missing typed control")
    return dict(report, isolated_typed=len(seen))
