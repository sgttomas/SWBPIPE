"""Protect the rest of each contact reply while checking its numerical evidence."""
from hashlib import sha256
import json
from math import inf, isfinite, ldexp, nextafter
import re

from . import gap_arm, overhang, restated
from .expected.population import require

NUMBER = r"-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?"
ROW = re.compile(r"(Residual|Work)Row \{ ([^{}]+) \}")
FIELD = re.compile(r"(\w+): (" + NUMBER + r")(?=, )")
NEAREST = re.compile(r"residual ratio (" + NUMBER + r") of (" + NUMBER + r") allowed, at (node:[12]:[UR][XYZ])")
WORK_DOF = re.compile(r"observed_governing_global_dof=Some\(([6-9]|1[0-7])\)")
STEPS = re.compile(r"(refinement_attempts: |Refinement steps: )(\d+)")
EXTREMA = ("value_lower_pa", "value_upper_pa", "global_upper_bound_pa", "certified_gap_pa")


def finite(number):
    return type(number) in (int, float) and isfinite(number)


def gamma(operations):
    scale = operations * 2**-53
    require(0 < scale < 1, "invalid residual operation count")
    return scale / (1 - scale)


# Why: Six arm columns per planar row, plus root UX for joint UX or root UY and RZ for joint UY and RZ.
PLANAR_TERMS = {6: 7, 7: 8, 11: 8, 12: 6, 13: 6, 17: 6}
LIMITING = {"node:1:UY": 7, "node:1:RZ": 11, "node:2:UX": 12, "node:2:UY": 13, "node:2:RZ": 17}


def nearest(message):
    """The solve and final equilibrium use the same represented equations.

    Joint UX is prescribed on the 13 earlier short reports and the eight
    closed single stops. On the eight open single stops it is free and
    contributes to the residual bounds. In those measured replies a tip
    equation or joint RZ takes the largest guard fraction. The limiting
    locations are specific to this inventory, not a general rule for UX.
    """
    pairs = NEAREST.findall(message)
    require(len(pairs) == 2 and pairs[0] == pairs[1], "inconsistent gap residuals")
    ratio, target, location = pairs[0]
    require(location in LIMITING, "invalid gap residuals at constrained or unloaded equation")
    guard = gamma(2 * PLANAR_TERMS[LIMITING[location]] + 2)
    require(target == restated.number(64 * guard) and isfinite(float(ratio))
            and ratio == restated.number(ratio) and float(restated.number(guard)) <= float(ratio) <= float(target),
            "invalid gap residuals")
    return NEAREST.sub("limiting equation", message)


def gap_residuals(readings):
    """A short report omits row residuals. Its work still needs a possible governing equation."""
    force, moment, work = (readings["result:nonlinear-support:free-dof-" + name + "-residual"]
                           for name in ("force", "moment", "work"))
    require(all(finite(r["value"]) and r["value"] >= 0 for r in (force, moment, work)),
            "invalid absolute residual")
    match = WORK_DOF.search(work["metadata"]["basis"])
    require(match and len(WORK_DOF.findall(work["metadata"]["basis"])) == 1, "missing governing work equation")
    node, dof = divmod(int(match[1]), 6)
    component = ("ux", "uy", "uz", "rx", "ry", "rz")[dof]
    motion = abs(readings[f"result:disp:node-{node}:{component}"]["value"])
    # Why: Published millimetres round once, so bound the motion outward before converting back to metres.
    if dof < 3:
        motion = nextafter(nextafter(motion, inf) / 1000, inf)
    maximum = force if dof < 3 else moment
    require(work["value"] <= nextafter(motion * maximum["value"], inf), "impossible residual work")


def gap_limits(model, message, readings):
    """Bound each free planar residual from the reported worst fraction of its guard.

    For these two straight spans, bound |F| + |K| |u| before any cancellation.
    L >= dx, |cos| <= 1, |sin| <= |dy|/dx. Using a solid disk with pi bounded
    by 4 gives A <= D² and I <= D⁴/16. Even for a solid section the 4/pi
    margin dominates binary64 formation, rotation and summation roundoff.
    The positive guard reserve also leaves slack for rounding the row
    denominator and work. The out-of-plane equations are unforced.
    """
    motions = {(r["entity_ref"], r["kind"]): r["value"] for r in readings.values()}
    u = {}
    for n, node in enumerate(model["nodes"]):
        for axis, name in ((0, "UX"), (1, "UY"), (5, "RZ")):
            value = motions[node["id"], overhang.displacement(name)]
            require(finite(value), "invalid gap motion")
            u[6 * n + axis] = (nextafter(nextafter(abs(value), inf) / 1000, inf) if axis < 3 else abs(value))

    scale = dict.fromkeys(u, 0.0)
    for load in model["load_cases"][0]["primitive_loads"]:
        axis = {"global_x": 0, "global_y": 1}[load["direction"]]
        require(load["target"]["node"] == model["nodes"][2]["id"], "gap force must act at tip")
        scale[12 + axis] += abs(load["magnitude"]["value"])
    elastic = model["materials"][0]["elastic_modulus"]["value"]
    nodes = model["nodes"]
    for n, pipe in enumerate(model["pipe_segments"]):
        a, b = nodes[n]["position"], nodes[n + 1]["position"]
        length = b["x"] - a["x"]
        sine = abs(b["y"] - a["y"]) / length
        diameter = pipe["section"]["outside_diameter"]["value"]
        ei = elastic * diameter**4 / 16
        i, j = 6 * n, 6 * n + 6
        x, y = u[i] + u[j], u[i + 1] + u[j + 1]
        axial = elastic * diameter**2 / length * (x + sine * y)
        transverse = sine * x + y
        shear = 12 * ei / length**3 * transverse + 6 * ei / length**2 * (u[i + 5] + u[j + 5])
        for end, other in ((i, j), (j, i)):
            scale[end] += axial + sine * shear
            scale[end + 1] += sine * axial + shear
            scale[end + 5] += 6 * ei / length**2 * transverse + ei / length * (4 * u[end + 5] + 2 * u[other + 5])

    # Why: Ranking uses the fraction of each guard. A full last digit encloses rounding even across a decade.
    ratio, _, location = NEAREST.findall(message)[-1]
    upper = float(ratio) + 10.0**(int(ratio.split("e")[1]) - 2)
    held = any(r["kind"] == overhang.STATE and r["value"] for r in readings.values())
    nearest_guard = gamma(2 * PLANAR_TERMS[LIMITING[location]] + 2)
    multiple = min(64.0, upper / nearest_guard)
    limits = {i: nextafter(multiple * gamma(2 * count + 2) * scale[i], inf)
              for i, count in PLANAR_TERMS.items() if i != 6 or not held}
    require(all(isfinite(x) for x in limits.values()), "nonfinite gap residual limit")
    prefix = "result:nonlinear-support:free-dof-"
    work = readings[prefix + "work-residual"]
    governing = int(WORK_DOF.search(work["metadata"]["basis"])[1])
    require(governing in limits, "work on a fixed or unloaded equation")
    for name, rotation in (("force", False), ("moment", True)):
        maximum = max(limit for i, limit in limits.items() if (i % 6 == 5) == rotation)
        require(readings[prefix + name + "-residual"]["value"] <= maximum, "impossible gap " + name + " residual")
    require(work["value"] <= nextafter(u[governing] * limits[governing], inf), "impossible gap work residual")


def work_products(factors, values):
    """All three normalized products must use one binary64 displacement mantissa.

    Dividing a rounded product by its factor can return a neighbouring
    mantissa. Accept only products reproduced exactly in the forward direction.
    """
    quotient = values[1] / factors[1] if factors[1] else 0
    possible = (quotient, nextafter(quotient, 0), nextafter(quotient, inf))
    require(any((m == 0 or 1 <= m < 2) and tuple(m * x for x in factors) == values for m in possible),
            "inconsistent residual work products")


def integrity(message, readings):
    """Check the reported residuals against their own targets and the published maxima.

    Keep the factors, pivots, warnings, row identities, policies and every
    word outside the numbers. Gap reports print only the limiting equations.
    """
    if "residual ratio " in message:
        fixed = nearest(message)
        gap_residuals(readings)
        return fixed
    rows, work, equations, factors = [], [], [], {}

    def row(match):
        fields = dict(FIELD.findall(match[2]))
        require(match[2].endswith("passed: true") and all(isfinite(float(x)) for x in fields.values()),
                "invalid residual record")
        dof = int(fields["global_dof"])
        if match[1] == "Residual":
            scale = int(fields["row_scale_exponent"])
            guard = gamma(int(fields["operation_count"]))
            require(float(fields["target"]) == 64 * guard
                    and 0 <= float(fields["guarded_ratio"]) <= float(fields["target"]), "wrong equilibrium target")
            denominator = float(fields["normalized_denominator"])
            allowance = float(fields["normalized_evaluation_allowance"])
            residual = abs(float(fields["normalized_residual"]))
            ratio = ((residual / denominator + guard / (1 - guard)) * (1 + guard) * (1 + 2**-50)
                     if denominator else 0)
            require(denominator >= 0 and (denominator or not residual)
                    and allowance == guard * denominator / (1 - guard)
                    and ratio == float(fields["guarded_ratio"]), "inconsistent residual guard")
            numbers = ("residual", "denominator", "evaluation_allowance")
            rows.append((dof, abs(float(fields["residual"]))))
            equations.append(match[0])
            factors[dof] = residual, allowance, float(fields["target"]) * (denominator / (1 + guard))
        else:
            scale = int(fields["scale_exponent"])
            numbers = ("observed_work", "evaluation_allowance", "derived_target")
            require(0 <= float(fields["normalized_work"]) + float(fields["normalized_allowance"])
                    <= float(fields["normalized_target"]) and float(fields["observed_work"]) >= 0, "wrong work target")
            work_products(factors[dof], tuple(float(fields["normalized_" + k]) for k in ("work", "allowance", "target")))
            work.append((dof, float(fields["observed_work"])))
        for name, normalized in zip(numbers, ("work", "allowance", "target") if match[1] == "Work" else numbers,
                                    strict=True):
            require(ldexp(float(fields["normalized_" + normalized]), scale) == float(fields[name]),
                    f"inconsistent {name} at {dof}")
        return match[1] + "Row { " + FIELD.sub(lambda m: m[0] if m[1] == "global_dof" else m[1] + ": #", match[2]) + " }"

    fixed = ROW.sub(row, message)
    n = len(work)
    require(n in (11, 12) and len(rows) == 3 * n and [i for i, _ in rows] == [i for i, _ in work] * 3
            and {i for i, _ in work} == set(range(18 - n, 18)), "incomplete equilibrium report")
    require(equations[:n] == equations[-n:], "solve and final equilibrium disagree")
    for kind in ("force", "moment", "work"):
        peak = (max(x for _, x in work) if kind == "work" else
                max(x for i, x in rows[-n:] if (i % 6 < 3) == (kind == "force")))
        reported = readings["result:nonlinear-support:free-dof-" + kind + "-residual"]["value"]
        require(finite(reported) and reported == peak,
                f"incorrect {kind} residual")
    peak = max(x for _, x in work)
    govern = re.search(r"observed_governing_work_dof: Some\((\d+)\)", fixed)
    require(govern and (int(govern[1]), peak) in work, "wrong governing work equation")
    basis = readings["result:nonlinear-support:free-dof-work-residual"]["metadata"]["basis"]
    require(WORK_DOF.findall(basis) == [govern[1]], "misidentified work residual")
    return fixed[:govern.start()] + "work dof" + fixed[govern.end():]


def bounds(item, value):
    lower, upper, bound, gap = (item[k] for k in EXTREMA)
    require(all(finite(x) for x in (value, lower, upper, bound, gap)) and 0 <= lower <= upper == bound
            and gap == nextafter(bound - lower, inf) and gap <= 1e-12 + 1e-12 * lower
            and value == lower + 0.5 * (upper - lower), "invalid straight extremum bounds")


def maxima(env, readings):
    case, = env["contract_evidence"]["exact_cases"]
    peaks = {k: v for k, v in readings.items() if v["kind"] == overhang.PEAK}
    require(case["load_case_id"] == "case:c", "wrong case for extrema")
    for item in case["pipe_stress_extrema"]:
        row = peaks.pop(item["result_id"])
        bounds(item, row["value"])
        require(item["pipe_id"] == row["entity_ref"] and row["id"].endswith(":" + item["section_basis"])
                and finite(item["station_fraction"]) and finite(item["local_fraction"])
                and item["station_fraction"] == item["local_fraction"] in (0, 1), row["id"] + " wrong extremum")
    require(not peaks, "missing maximum evidence")
    summary = env["summary"]
    for field, kind, basis in (("max_displacement", "displacement_magnitude", ""),
                               ("max_open_formula_stress_nominal_section", overhang.PEAK, "nominal_section"),
                               ("max_open_formula_stress_reduced_section", overhang.PEAK, "reduced_section")):
        rows = [r for r in readings.values() if r["kind"] == kind and r["id"].endswith(basis)]
        best = max(rows, key=lambda r: r["value"], default=None)
        require((not best or finite(summary[field]["value"])) and summary[field] == (dict(value=best["value"], unit=best["unit"], location_ref=best["entity_ref"],
                                        result_ref=best["id"]) if best else None), field + " wrong summary")


def shares(request, message, readings):
    force = -request["model"]["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"]
    amount = str(force).removesuffix(".0")
    positive = force > 0
    order = ("rest", "hold") if positive else ("hold", "rest")
    parts = []
    for i, support in enumerate(order):
        load = "0" if i else amount
        low, high = (load, "inf") if support == "rest" else ("-inf", load)
        parts.append(f"support support:{support} carries {load} N, range {low} to {high}")
        row = readings[f"result:nonlinear-support:support-{support}:ux-reaction"]
        basis = row["metadata"]["basis"]
        require(basis.count("; share_range=") == 1 and basis.endswith(f"; share_range={low}..{high}")
                and finite(row["value"]) and row["value"] == float(load), "wrong reaction range")
    require("total reaction " + amount + " N. " + "; ".join(parts) + ". " in message, "wrong reaction shares")


def inspect(request, mode, env):
    readings = {r["id"]: r for r in env["results"]}
    require(len(readings) == len(env["results"]), "duplicate result")
    basis = readings["result:solver-mode:linear-solve-basis"]
    require(basis["value"] == (1 if mode == "sparse_interactive" else 2)
            and f"solver_mode={mode};" in basis["metadata"]["basis"]
            and "dense_fallback=false;" in basis["metadata"]["basis"], "wrong solver mode")
    require(env["status"]["mechanics"] == "MECHANICS_SOLVED"
            and not any(d["severity"] == "blocking" for d in env["diagnostics"]), "missing solve")
    maxima(env, readings)
    finding, = [d for d in env["diagnostics"] if d["id"] == "diagnostic:numerical-integrity:case:c"]
    integrity(finding["message"], readings)
    if gap_arm.candidate(request["model"]):
        require(env["numerical_quality"]["status"] == "unresolved"
                and finding["code"] == "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED"
                and "inspection only" in finding["message"], "missing gap qualification")
        # Why: The root couple dominates at A. On the arm the only bending is due to the tip force about B.
        case, = env["contract_evidence"]["exact_cases"]
        require(all(item["station_fraction"] == 0 for item in case["pipe_stress_extrema"]),
                "wrong short-arm peak station")
        work = readings["result:nonlinear-support:free-dof-work-residual"]
        dof, = WORK_DOF.findall(work["metadata"]["basis"])
        closed, _, _ = overhang.engagement(request["model"])
        require(int(dof) in (7, 11, 12, 13, 17) or (not closed and dof == "6"), "work on a fixed or unloaded equation")
    if "residual ratio " in finding["message"]:
        gap_limits(request["model"], finding["message"], readings)
    if any(s["id"] == "support:hold" for s in request["model"]["supports"]):
        sharing, = [d for d in env["diagnostics"] if d["code"] == "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED"]
        shares(request, sharing["message"], readings)


# Why: Digits in diagnostic strings must never consume the next numerical result.
TOKEN = re.compile(rb'"(?:[^"\\]++|\\.)*+"|' + NUMBER.encode())


def fields(doc):
    """Visit exactly the string and numeric tokens, including field names, in wire order."""
    for key, value in (enumerate(doc) if isinstance(doc, list) else doc.items()):
        if isinstance(key, str):
            yield None
        if type(value) in (str, float, int):
            yield id(doc), key
        elif isinstance(value, (dict, list)):
            yield from fields(value)


def signature(raw, *, original=False, across_modes=False):
    """Leave only byte changes justified by the independent checks out of the digest."""
    # Why: Nested metadata can precede the value on the wire.
    doc = json.loads(raw)
    env = doc[1]["Ok"] if isinstance(doc, list) else doc
    numeric = set()
    strings = {}
    rows = {r["id"]: r for r in env["results"]}
    for item in env["contract_evidence"]["exact_cases"][0]["pipe_stress_extrema"]:
        numeric.update((id(item), name) for name in EXTREMA)
    for headline in env["summary"].values():
        if isinstance(headline, dict) and headline.get("result_ref") in rows:
            numeric.add((id(headline), "value"))
    for row in rows.values():
        kind = row["kind"]
        if kind == "linear_solver_mode_basis":
            if across_modes:
                numeric.add((id(row), "value"))
        elif kind != overhang.STATE and not kind.startswith("nonlinear_support_active_set_"):
            # Why: Axial and planar flexure cannot move the clamp or excite out-of-plane nodal motion.
            if (row.get("entity_ref") != "node:0"
                    and kind not in ("global_nodal_displacement_z", "global_nodal_rotation_x",
                                     "global_nodal_rotation_y")):
                numeric.add((id(row), "value"))
        if kind == "nonlinear_support_free_dof_work_residual" or kind == overhang.FINAL:
            meta = row["metadata"]
            basis = WORK_DOF.sub("work dof", meta["basis"])
            if kind == overhang.FINAL and "; share_range=" in basis:
                require("result:nonlinear-support:support-hold:ux-reaction" in rows, "unexpected reaction range")
                basis = basis.partition("; share_range=")[0]
            strings[id(meta), "basis"] = basis
    for finding in env["diagnostics"]:
        message = finding["message"]
        if finding["id"] == "diagnostic:numerical-integrity:case:c":
            fixed = integrity(message, rows)
            # Why: One correction balances the frame, the second refines its homogeneous increment.
            require([n for _, n in STEPS.findall(fixed)] == (["0"] if original else ["2"]),
                    "wrong contact refinement count")
            fixed = STEPS.sub(r"\1#", fixed)
            if across_modes:
                pattern = r"Structural solve quality: Sensitive\. Reciprocal condition estimate: (" + NUMBER + ")"
                estimate, = re.findall(pattern, fixed)
                require(0 < float(estimate) < 2**-26, "invalid sensitive condition estimate")
                fixed = re.sub(pattern, "sensitive condition", fixed)
            strings[id(finding), "message"] = fixed
        if finding["code"] == "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED":
            values = r"(?:(?<=total reaction )|(?<=carries )|(?<=range )|(?<= to ))" + NUMBER
            strings[id(finding), "message"] = re.sub(values, "#", message)

    def quoted(text):
        return json.dumps(text, ensure_ascii=False).encode()

    order = iter(fields(doc))

    def replace(token):
        field = next(order)
        if field in strings:
            require(quoted(json.loads(token[0])) == token[0], "changed diagnostic encoding")
            return quoted(strings[field])
        return b"#" if field in numeric else token[0]

    fixed = TOKEN.sub(replace, raw)
    require(not list(order), "incomplete numerical reply")
    if across_modes:
        fixed = fixed.replace(b"sparse_interactive", b"dense_scrutiny")
        fixed = fixed.replace(b"solution_basis=sparse_structural", b"solution_basis=dense_structural")
    return sha256(fixed).hexdigest()


def new_solve(old, new):
    """The formerly refused call keeps its input, identity and professional boundaries."""
    changed = {"results", "summary", "diagnostics", "contract_evidence", "numerical_quality", "run_id", "status"}
    require(old.keys() == new.keys() and all(old[k] == new[k] for k in old.keys() - changed)
            and new["status"] == dict(old["status"], mechanics="MECHANICS_SOLVED")
            and new["run_id"] == "run:preview-linear-static-001", "unrelated change in new sparse solve")
    require(new["numerical_quality"]["status"] == "unresolved" and
            any(d["code"] == "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED" and
                "inspection only" in d["message"] for d in new["diagnostics"]), "missing gap qualification")
