"""DEL-02-04 (e, f). Support participation in arithmetic and extrema."""
import json
from math import fsum, hypot, pi


OUT = "left out"
INVALID = ("missing result", "failed solve", "unformed operand", "absent support")
METHODS = ("algebraic", "absolute", "SRSS")


def operand(state, *values):
    row = {"state": state}
    if values:
        row["values"] = values
    return row


def combine(rows, method, factors):
    """One support. Omitted paths carry the identity through nested sums."""
    parts, omissions = [], []
    for name, factor in factors.items():
        row = rows[name]
        state = row["state"]
        if state in INVALID:
            return {"state": "unformed operand", "reason": state, "operand": name}
        if state == OUT:
            assert "values" not in row, name
            if "omissions" not in row:
                omissions.append([name])
        else:
            parts.append([factor*x for x in row["values"]])
        omissions.extend([name, *path] for path in row.get("omissions", []))
    if not parts:
        return {"state": OUT, "omissions": omissions}
    operation = {"algebraic": fsum, "absolute": lambda v: fsum(map(abs, v)),
                 "SRSS": lambda v: hypot(*v)}[method]
    values = [operation(column) for column in zip(*parts, strict=True)]
    return dict(operand("formed", *values), omissions=omissions)


def bounds(rows, names, *, automatic=False):
    """Carry the source through nested envelopes. Never rank an omission."""
    eligible, gaps = [], {}
    for name in names:
        row = rows[name]
        state = row["state"]
        if state in INVALID and not automatic:
            return {"state": "unformed operand", "reason": state, "operand": name}
        if state in INVALID or state == OUT:
            gaps[name] = state
        elif state in ("empty", "envelope"):
            gaps.update({name + "/" + key: why for key, why in row["gaps"].items()})
            if state == "envelope":
                eligible.append(row["bounds"])
        else:
            eligible.append([[[v, name], [v, name]] for v in row["values"]])
    if not eligible:
        return {"state": "empty", "gaps": gaps}
    result = []
    for column in zip(*eligible, strict=True):
        result.append([fn((pair[i] for pair in column), key=lambda x: x[0])
                       for i, fn in enumerate((min, max))])
    answer = {"state": "summary" if automatic else "envelope", "bounds": result, "gaps": gaps}
    if len(result) == 4:
        answer["mixed_by_frame"] = [[result[i][side][1] != result[i+1][side][1] for side in (0, 1)]
                                    for i in (0, 2)]
    return answer


def evaluate(cases, sums, envelopes):
    rows = dict(cases)
    for name, (method, factors) in sums.items():
        rows[name] = combine(rows, method, factors)
    for name, names in envelopes.items():
        rows[name] = bounds(rows, names)
    return dict(cases=cases, sums=sums, envelopes=envelopes,
                results={k: v for k, v in rows.items() if k not in cases})


def original_supports():
    # Same specified downward tip forces as the six-arm model. Each lock
    # holds the tip at zero, so its transverse reaction balances that force.
    loads = {"L1": -1800, "L2": -2100, "V1": -1700, "V2": -2000, "C1": -1650, "C2": -2200}
    springs = {}
    factors = {"reversed": 1, "maintenance": -1}
    for support, force in loads.items():
        locked, omitted = ("maintenance", "reversed") if support.endswith("1") else ("reversed", "maintenance")
        cases = {locked: operand("locked", -force), omitted: operand(OUT)}
        example = evaluate(cases, {m: (m, factors) for m in METHODS}, {"pair": list(factors)})
        results = example["results"]
        for method in METHODS:
            multiplier = factors[locked] if method == "algebraic" else 1
            assert results[method]["values"] == (-force*multiplier,), support
            assert results[method]["omissions"] == [[omitted]], support
        assert results["pair"]["bounds"] == [[[-force, locked], [-force, locked]]], support
        springs[support] = dict(example, tip_Fy_N=force)

    # The source's upward load opens rest A. The target excludes A by
    # identity. Independently solve the same target load with A present.
    k = 720000
    stiffness = 3 * 24e9 * pi * (.1**4-.08**4) / 64  # L = 1 m
    source, target = 850, -1450
    assert source/stiffness > 0 and target/stiffness < 0
    r = float(format(-target*k/(k+stiffness), ".14g"))
    cases = {"source": operand("lifted off", 0), "target": operand(OUT), "own": operand("resting", r)}
    lifted = evaluate(cases, {m: (m, {"target": 1, "own": -1}) for m in METHODS},
                      {"bearing": ["own", "target"], "zero": ["target", "source"]})
    lifted.update(target_source="source", tip_Fy_N={"source": source, "target": target, "own": target})
    for m in METHODS:
        assert lifted["results"][m]["values"] == ((-r if m == "algebraic" else r),)
    assert lifted["results"]["bearing"]["bounds"] == [[[r, "own"], [r, "own"]]]
    assert lifted["results"]["zero"]["bounds"] == [[[0, "source"], [0, "source"]]]
    return {"springs": springs, "lifted": {"A": lifted}}


def supplied():
    # Equivalent loads at S for arithmetic only. For the included rows a
    # rigid seat balances a force P at signed offset x, with no free couple.
    inputs = {"A": (-8000, -.5), "C": (6000, -.5), "Z": (0, -.5)}
    # Local axes at S are +Y, +X, -Z. Project before any unsigned operation.
    cases = {key: operand("locked", -p, -x*p, -p, x*p) for key, (p, x) in inputs.items()}
    cases.update(B=operand(OUT), D=operand(OUT))
    sums = {
        "difference": ("algebraic", {"B": 1, "A": -1}),
        "zero": ("algebraic", {"difference": 1, "A": 1}),
        "empty_sum": ("algebraic", {"B": 1, "D": -1}),
        "nested": ("algebraic", {"empty_sum": 2, "difference": -3}),
    }
    for method in METHODS:
        sums[method] = (method, {"A": -1.5, "B": 7, "C": -2})
        sums[method + "_out"] = (method, {"empty_sum": 3, "D": 4})
    envelopes = {"positive": ["A", "B"], "negative": ["C", "B"],
                 "empty": ["B", "D", "empty_sum"], "nested_empty": ["empty", "D"],
                 "nested_positive": ["empty", "positive"],
                 "real_zero": ["Z", "B", "A"], "formed_zero": ["zero", "B", "C"],
                 "both": ["positive", "negative"]}
    data = evaluate(cases, sums, envelopes)
    results = data["results"]
    assert results["difference"]["values"] == (-8000, 4000, -8000, -4000)
    assert results["zero"] == dict(operand("formed", 0, 0, 0, 0), omissions=[["difference", "B"]])
    assert results["nested"]["values"] == (24000, -12000, 24000, 12000)
    assert results["nested"]["omissions"] == [
        ["empty_sum", "B"], ["empty_sum", "D"], ["difference", "B"]]
    for method, measure in zip(METHODS, (0, 2, 2**.5), strict=True):
        row = results[method]
        assert row["state"] == "formed" and row["omissions"] == [["B"]]
        for value, size in zip(row["values"], (12000, 6000, 12000, 6000), strict=True):
            assert abs(value - measure*size) <= 1e-4 + 1e-6*abs(value)
        out = results[method + "_out"]
        assert out == {"state": OUT, "omissions": [["empty_sum", "B"], ["empty_sum", "D"], ["D"]]}
    for key, source in (("positive", "A"), ("negative", "C"), ("nested_positive", "A")):
        for pair, value in zip(results[key]["bounds"], cases[source]["values"], strict=True):
            assert pair == [[value, source], [value, source]], key
            assert abs(value) > 1e-4 + 1e-6*abs(value)  # manufactured zero would govern
    for key in ("empty", "nested_empty"):
        assert set(results[key]) == {"state", "gaps"} and results[key]["state"] == "empty"
    for key, source in (("real_zero", "Z"), ("formed_zero", "zero")):
        for pair in results[key]["bounds"]:
            assert [0, source] in pair, key
    assert results["both"]["bounds"] == [
        [[-6000, "C"], [8000, "A"]], [[-4000, "A"], [3000, "C"]],
        [[-6000, "C"], [8000, "A"]], [[-3000, "C"], [4000, "A"]]]
    assert results["both"]["mixed_by_frame"] == [[True, True], [False, False]]
    assert results["nested_positive"]["gaps"] == {
        "empty/B": OUT, "empty/D": OUT, "empty/empty_sum": OUT, "positive/B": OUT}
    return dict(data, applied_Fy_N_and_arm_X_m=inputs)


def unavailable(seat):
    # Each list describes a separate available inventory for the same S.
    invalid = {key: operand(key) for key in INVALID}
    rows = {**seat["cases"], **seat["results"], **invalid}
    failures = {}
    for key in invalid:
        rejected = bounds(rows, ["A", "B", key])
        assert rejected == {"state": "unformed operand", "reason": key, "operand": key}
        for method in METHODS:
            assert combine(rows, method, {"A": 1, "B": 1, key: -1}) == rejected
        # A failure does not disappear inside another operation.
        nested = {**rows, "broken": rejected}
        assert bounds(nested, ["A", "broken"])["reason"] == "unformed operand"
        assert combine(nested, "algebraic", {"A": 1, "broken": -1})["reason"] == "unformed operand"
        failures[key] = rejected
    inventories = {"positive": ["A", "B", *invalid], "negative": ["C", "B"],
                   "only_omissions": ["B", "D", "empty_sum"],
                   "empty": ["B", "D", "empty_sum", *invalid],
                   "actual_zero": ["Z", "B", "A"], "computed_zero": ["zero", "B", "C"],
                   "all": [*seat["cases"], *seat["sums"], *invalid]}
    automatic = {key: bounds(rows, names, automatic=True) for key, names in inventories.items()}
    for key, envelope in (("positive", "positive"), ("negative", "negative"),
                          ("actual_zero", "real_zero"), ("computed_zero", "formed_zero")):
        assert automatic[key]["bounds"] == seat["results"][envelope]["bounds"], key
    assert automatic["empty"] == {"state": "empty", "gaps": {"B": OUT, "D": OUT, "empty_sum": OUT,
                                                             **{k: k for k in invalid}}}
    assert automatic["only_omissions"] == seat["results"]["empty"]
    assert automatic["all"]["bounds"] == [
        [[-8000, "difference"], [24000, "nested"]], [[-12000, "nested"], [12000, "absolute"]],
        [[-8000, "difference"], [24000, "nested"]], [[-4000, "difference"], [12000, "nested"]]]
    for key in invalid:
        assert automatic["positive"]["gaps"][key] == key
    return dict(invalid=invalid, rejected_sums_and_envelopes=failures,
                automatic_inputs=inventories, automatic=automatic)


seat = supplied()
data = dict(rule="PRD CON-02", axes="model XYZ, support on pipe, right-handed moments",
            S_local_axes=["+Y", "+X", "-Z"], columns=["Fy_N", "Mz_Nm", "F1_N", "M3_Nm"],
            originals_Fy_N=original_supports(), S=seat, controls=unavailable(seat))


def render(value, indent=""):
    """One row per short calculation or source, preserving operand order."""
    line = json.dumps(value, allow_nan=False)
    if not isinstance(value, dict) or len(line) <= 130:
        return line
    child = indent + "  "
    parts = [child + json.dumps(k) + ": " + render(v, child) for k, v in value.items()]
    return "{\n" + ",\n".join(parts) + "\n" + indent + "}"


with open("expected.json", "w", encoding="utf-8") as stream:
    stream.write(render(data) + "\n")
