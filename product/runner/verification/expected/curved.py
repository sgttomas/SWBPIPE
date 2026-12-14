"""Exercise frozen direct and captured T4 elbows against two distinct product builds."""

import json
import math
import struct
from collections import Counter
from copy import deepcopy
from fractions import Fraction

from product.reference.archive import encode
from product.reference.comparison import compare_expected
from product.reference.direct import inventory as direct

from . import binding, geometry, live
from .geometry import T6
from .runtime import HERE


def require(ok, message):
    if not ok:
        raise ValueError(message)


def rigid(k, args):
    d = [Fraction(args[i + 3] - args[i]) for i in range(3)]
    for i in range(3):
        axis = [int(j == i) for j in range(3)]
        swing = [axis[(j + 1) % 3] * d[(j + 2) % 3] - axis[(j + 2) % 3] * d[(j + 1) % 3] for j in range(3)]
        for mode in (axis + [0] * 3 + axis + [0] * 3, [0] * 3 + axis + swing + axis):
            for row in k:
                terms = [Fraction(v) * u for v, u in zip(row, mode, strict=True) if u]
                require(abs(sum(terms)) * 10**11 <= sum(map(abs, terms)), "P1 row-relative rigid residual")


def row(name, kind, unit, value, origin=None, criterion=None):
    result = dict(id=name, kind=kind, unit=unit, value=value)
    if origin:
        result.update(origin=origin)
    if criterion is not None:
        result.update(criterion=criterion)
    return result


def dof(i, v):
    name = f"result:disp:N{i // 6}:" + ("ux", "uy", "uz", "rx", "ry", "rz")[i % 6]
    if i % 6 < 3:
        return row(name, "displacement", "m", v)
    return row(name, "rotation", "rad", v)


def from_envelope(values, targets, case):
    result = []
    for t in targets:
        r = values[t["id"]]
        quantity = t["kind"]
        require(r["basis_ref"] == {"ref_type": "load_case", "ref_id": case}, f"{case} basis")
        require(r["entity_ref"] == t["id"].split(":")[2], t["id"])
        require(r["kind"] == "global_nodal_" + quantity + "_" + t["id"][-1], t["id"])
        require(r["unit"] == ("mm" if quantity == "displacement" else "rad"), t["id"])
        result.append(
            dict(
                t,
                value=r["value"] / 1000 if quantity == "displacement" else r["value"],
                published=[binding.published(r)],
            )
        )
    return result


def stiffness(i, j, v, allow=None):
    unit = (("N/m", "N/rad"), ("N*m/m", "N*m/rad"))[i % 6 >= 3][j % 6 >= 3]
    return row(f"K[{i},{j}]", "stiffness:" + unit, unit, v, "without_solve", allow)


def load(i, v, allow=None):
    if i % 6 < 3:
        return row(f"f[{i}]", "force", "N", v, "without_solve", allow)
    return row(f"f[{i}]", "moment", "N*m", v, "without_solve", allow)


def flatten(matrix):
    require(len(matrix) == 12 and all(len(r) == 12 for r in matrix), "12x12")
    return [stiffness(i, j, v) for i, r in enumerate(matrix) for j, v in enumerate(r)]


def quantities(ref, stated):
    largest = max(abs(v) for r in ref for v in r)
    for i, r in enumerate(ref):
        for j, v in enumerate(r):
            limit = 1e-9 * min(largest, math.sqrt(abs(ref[i][i] * ref[j][j]))) if stated else None
            yield stiffness(i, j, v, limit)


def bits(k):
    return b"".join(struct.pack(">d", v) for r in k for v in r)


def verify_population(expected, actual):
    if Counter(expected) != Counter(actual):
        raise ValueError(
            f"population differs, missing {Counter(expected) - Counter(actual)}, extra {Counter(actual) - Counter(expected)}"
        )


class Results:
    def __init__(self, report):
        self.report = report
        self.totals = Counter()

        self.negative = set()

    def compare(self, category, ref, key, case, target, arrays):
        expected = dict(reference=ref, request=key, case=case, states={}, values=target)
        observed = [dict(request=key, case=case, states={}, solved=True, values=values) for values in arrays]
        for actual in observed:
            verify_population([v["id"] for v in target], [v["id"] for v in actual["values"]])
        result = self.report.compare("curved " + category, expected, *observed)
        if not all(r.passed for r in live.reports(result)):
            return
        if category not in self.negative:
            require(bool(target), category)
            changed = deepcopy(observed[-1])
            changed["values"].pop()
            require(not compare_expected(expected, changed).passed, "omitted result accepted")
            changed = deepcopy(observed[-1])
            slot = changed["values"][0]
            slot["value"] += max(1.0, abs(slot["value"])) * 1e15
            require(not compare_expected(expected, changed).passed, "changed result accepted")
            bad = deepcopy(expected)
            bad["values"][0]["value"] = slot["value"]
            require(not compare_expected(bad, observed[-1]).passed, "changed expectation accepted")
            changed = deepcopy(observed[-1])
            changed["states"] = {"unexpected": "open"}
            require(not compare_expected(expected, changed).passed, "changed states accepted")
            self.negative.add(category)


def check_terms(key, name, exact, divisor, target, observations):
    """Cross-check the leading-word verdict against the full stored vector and its uncertainty."""
    base = dict(request=key, case=name, states={}, solved=True, reference=geometry.T9)
    original = dict(base, values=target)
    allowance = None if divisor is None else max(abs(v) for v, _ in exact) / divisor
    precise = dict(base, values=[load(i, v, allowance) for i, (v, _) in enumerate(exact)])
    for values in observations:
        observed = dict(base, values=values)
        leading = compare_expected(original, observed)
        full = compare_expected(precise, observed)
        require(not leading.issues and not full.issues, key + " vector coverage")
        for first, second, (expected, bound) in zip(
            leading.measurements, full.measurements, exact, strict=True
        ):
            delta = abs(Fraction(second.actual) - expected)
            separated = (
                delta + bound <= second.allowance if first.passed else delta - bound > second.allowance
            )
            require(
                first.passed == second.passed and separated,
                key + " reference precision affects " + first.result,
            )


def compare(ms, vs, ws, es, outputs, values, report, read):
    results = Results(report)
    inventory = [*direct.matrices(read), *direct.vectors(read)]
    info = {(r.source, r.selector, r.name, r.expected): r for r in inventory}
    require(len(info) == len(inventory) == 250, "frozen inventory count")
    verify_population([(r.source, r.selector, r.name) for r in inventory], [r[:3] for r in (*ms, *vs, *ws)])
    for rows in (ms, vs, ws, es):
        try:
            verify_population([r[:3] for r in rows], [r[:3] for r in rows[1:]])
        except ValueError:
            results.totals["omitted population rejected"] += 1
        else:
            raise ValueError("omitted case accepted")
    for path, selector, name, ref, xs in ms:
        request = path + "#" + selector
        item = info[path, selector, name, "K_global" if path.endswith(".json") else "12x12 matrix"]
        target = list(quantities(ref, "P4d" in item.criterion))
        anchors = []
        for x, args in xs.items():
            key = request + "@" + x
            matrices = [out[key]["Ok"] for out in outputs]
            if "P1" in item.criterion:
                for k in matrices:
                    rigid(k, args)
                results.totals["P1"] += 1
            if not anchors:
                anchors = matrices
            elif "P3" in item.criterion:
                require(all(bits(k) == bits(a) for k, a in zip(matrices, anchors)), key + " P3")
                results.totals["P3"] += 1
            results.compare(
                "matrix" if "P4d" in item.criterion else "long chord",
                path,
                request,
                name + "@" + x,
                target,
                [[binding.direct(row) for row in flatten(k)] for k in matrices],
            )
        if "P2" in item.criterion:
            permute = lambda i: 3 * (i // 3) + (i % 3 + 1) % 3
            limit = 1e-12 * max(abs(v) for r in ref for v in r)
            for k, out in zip(anchors, outputs):
                rotated = out[request + "@P2"]["Ok"]
                require(
                    all(
                        abs(k[i][j] - rotated[permute(i)][permute(j)]) <= limit
                        for i in range(12)
                        for j in range(12)
                    ),
                    name + " P2",
                )
            results.totals["P2"] += 1
    for path, selector, name, ref, args, exact in vs:
        key = path + "#" + selector
        item = info[path, selector, name, "ref 0..11"]
        pair = [out[key] for out in outputs]
        if any("Err" in value for value in pair):
            require(live.agreed(pair) and "Err" in pair[0], key + " asymmetric refusal")
            unavailable = [
                dict(load(i, value), leading=ref[i], reference_bound=str(bound))
                for i, (value, bound) in enumerate(exact)
            ]
            report.absent(path, key, name, unavailable, *pair)
            continue
        limit = None
        if item.criterion != direct.FALLBACK:
            limit = max(map(abs, ref)) * (1e-13 if "1e-13" in item.criterion else 1e-12)
            results.totals["arc 1e-12 cohort"] += 1
            if "1e-13" in item.criterion:
                results.totals["arc 1e-13 cohort"] += 1
        target = [load(i, v, limit) for i, v in enumerate(ref)]
        actual = [[load(i, v) for i, v in enumerate(value["Ok"])] for value in pair]
        for components in actual:
            for component in components:
                component["published"] = [binding.published(component)]
        divisor = None if limit is None else 10 ** (13 if "1e-13" in item.criterion else 12)
        check_terms(key, name, exact, divisor, target, actual)
        results.totals["four-term vector components"] += len(exact)
        results.compare("arc" if limit is not None else "arc fallback", path, key, name, target, actual)
    require(
        results.totals["arc 1e-12 cohort"] >= 50 and results.totals["arc 1e-13 cohort"] == 18, "arc cohort"
    )
    for path, selector, name, ref, xs in ws:
        request = path + "#" + selector
        for x, args in xs.items():
            for mode in ["dense"] if args["entry"] == "solve_structural_dense" else ["sparse", "dense"]:
                case = name + "@" + x + ":" + mode
                key = request + "@" + x + ":" + mode
                actual = [[binding.direct(dof(i, out[key]["Ok"][i])) for i in ref] for out in outputs]
                results.compare(
                    "direct solve", path, request, case, [dof(i, v) for i, v in ref.items()], actual
                )
    for key, name, case, pairs, data in es:
        target = [dof(i, v) for i, v in pairs.items()]
        results.compare(
            "elbow",
            T6.rstrip("/"),
            key,
            case,
            target,
            [from_envelope(rows[key], target, case) for rows in values],
        )
    return results


def permute(a):
    r = list(a)
    for i in (0, 3, 7):
        r[i : i + 3] = a[i + 2 : i + 3] + a[i : i + 2]
    return r


def plan(ms, vs, ws):
    jobs = {}
    for file, selector, name, ref, xs in ms:
        k = f"{file}#{selector}"
        for x, args in xs.items():
            jobs[k + "@" + x] = {"args": args}
        if selector.startswith("cases["):
            jobs[k + "@P2"] = {"args": permute(next(iter(xs.values())))}
    for file, selector, name, ref, args, exact in vs:
        jobs[f"{file}#{selector}"] = {"args": args}
    for file, selector, name, ref, xs in ws:
        for x, args in xs.items():
            for mode in ["dense"] if args["entry"] == "solve_structural_dense" else ["sparse", "dense"]:
                jobs[f"{file}#{selector}@{x}:{mode}"] = dict(args, mode=mode)
    assert len(jobs) == 308 + 49 + 79 + 204, len(jobs)
    return jobs


def read_outputs(jobs, tool, target):
    names = ["serde_json", "open_pipe_stress_frame_kernel"]
    if tool.earlier:
        names.extend(["open_pipe_stress_nonlinear_integration", "open_pipe_stress_curved_bend"])
    driver = tool.probe(HERE / "curved.rs", names, target)
    data = b"".join(encode(dict(v, key=k)) + b"\n" for k, v in jobs.items())
    rows = tool.invoke(driver, data=data).splitlines()
    actual = {}
    for row in rows:
        obj = json.loads(row)
        if obj["key"] in actual:
            raise ValueError("duplicate response")
        actual[obj["key"]] = obj["result"]
    if actual.keys() != jobs.keys():
        raise ValueError("wrong evaluated population")
    return actual


def solve_elbows(es, tool):
    outputs = {}
    for key, name, case, expected, data in es:
        raw = tool.invoke("value", data=encode(data))
        live.record_response(key, raw)
        check, solved = json.loads(raw)
        actual = solved["Ok"]
        assert actual["status"]["mechanics"] == "MECHANICS_SOLVED" and "Ok" in check
        results = {}
        for row in actual["results"]:
            if row["id"].startswith("result:disp:"):
                assert row["id"] not in results
                results[row["id"]] = row
        outputs[key] = results
    return outputs


def check(report, tools, target):
    for i, tool in enumerate(tools):
        names = ["serde_json", "open_pipe_stress_frame_kernel"]
        if tool.earlier:
            names.append("open_pipe_stress_curved_bend")
        part = "core/product_physics" if tool.earlier else "product/crates/case-solving"
        suite = tool.root / part / "tests/t4_u1_reference.rs"
        exe = tool.probe(suite, names, target / f"seeded{i}", test=True)
        tests = tool.invoke(exe, "--list").decode().splitlines()
        actual = {t.removesuffix(": test") for t in tests if t.endswith(": test")}
        require(
            len(actual) == 6 and "t4_u1_seeded_elbows_at_every_x_are_formed" in actual, "missing elbow test"
        )
        if i == 0:
            expected = actual
        else:
            require(expected == actual, "elbow test identities changed")
        output = tool.invoke(exe, "--test-threads=1")
        require(b"6 passed; 0 failed; 0 ignored" in output, "direct elbow controls did not run")
    report.controls.append(dict(entry="seeded elbows", tests=sorted(expected)))

    def read(name):
        return geometry.read(name, tools[0].root if tools[0].earlier else None, tools[-1].root)

    ms = list(geometry.shapes(read))
    vs = list(geometry.vectors(read))
    ws = list(geometry.witnesses(read))
    physics = "core/product_physics" if tools[0].earlier else "product/crates/case-solving"
    es = list(geometry.elbows(read, tools[0].root / physics / "tests/formation_check_runtime.rs"))
    jobs = plan(ms, vs, ws)
    outputs = [read_outputs(jobs, t, target / f"curved{i}") for i, t in enumerate(tools)]
    values = [solve_elbows(es, t) for t in tools]

    if not live.agreed(outputs) or not live.agreed(values):
        report.issues.append(dict(entry="elbows", reason="changed solver response"))
    controls = compare(ms, vs, ws, es, outputs, values, report, read)
    report.controls.append(dict(entry="elbows", checks=controls.totals, negative=sorted(controls.negative)))
