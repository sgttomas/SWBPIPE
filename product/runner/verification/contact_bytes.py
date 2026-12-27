"""Protect the rest of each contact reply while checking its numerical evidence."""
from hashlib import sha256
import json
from math import inf, isfinite, ldexp, nextafter
import re

from . import overhang
from .expected.population import require

NUMBER = r"-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?"
ROW = re.compile(r"(Residual|Work)Row \{ ([^{}]+) \}")
FIELD = re.compile(r"(\w+): (" + NUMBER + r")(?=, )")
NEAREST = re.compile(r"residual ratio (" + NUMBER + r") of (" + NUMBER + r") allowed, at node:[12]:[UR][XYZ]")
WORK_DOF = re.compile(r"observed_governing_global_dof=Some\(([6-9]|1[0-7])\)")
STEPS = re.compile(r"(refinement_attempts: |Refinement steps: )(\d+)")
EXTREMA = ("value_lower_pa", "value_upper_pa", "global_upper_bound_pa", "certified_gap_pa")


def gap_residuals(readings):
    """A short report omits row residuals. Its work still needs a possible governing equation."""
    force, moment, work = (readings["result:nonlinear-support:free-dof-" + name + "-residual"]
                           for name in ("force", "moment", "work"))
    require(all(isfinite(r["value"]) and r["value"] >= 0 for r in (force, moment, work)),
            "invalid absolute residual")
    match = WORK_DOF.search(work["metadata"]["basis"])
    require(match, "missing governing work equation")
    node, dof = divmod(int(match[1]), 6)
    component = ("ux", "uy", "uz", "rx", "ry", "rz")[dof]
    motion = abs(readings[f"result:disp:node-{node}:{component}"]["value"])
    # Why: Published millimetres round once, so bound the motion outward before converting back to metres.
    if dof < 3:
        motion = nextafter(nextafter(motion, inf) / 1000, inf)
    maximum = force if dof < 3 else moment
    require(work["value"] <= nextafter(motion * maximum["value"], inf), "impossible residual work")


def integrity(message, readings):
    """Check the reported residuals against their own targets and the published maxima.

    Keep the factors, pivots, warnings, row identities, policies and every
    word outside the numbers. Gap reports print only the limiting equations.
    """
    if "residual ratio " in message:
        pairs = NEAREST.findall(message)
        require(len(pairs) == 2 and all(0 <= float(r) <= float(t) for r, t in pairs), "invalid gap residuals")
        gap_residuals(readings)
        return NEAREST.sub("limiting equation", message)
    rows, work = [], []

    def row(match):
        fields = dict(FIELD.findall(match[2]))
        require(match[2].endswith("passed: true") and all(isfinite(float(x)) for x in fields.values()),
                "invalid residual record")
        dof = int(fields["global_dof"])
        if match[1] == "Residual":
            scale = int(fields["row_scale_exponent"])
            operations = int(fields["operation_count"]) * 2**-53
            require(0 < operations < 1 and float(fields["target"]) == 64 * operations / (1 - operations)
                    and 0 <= float(fields["guarded_ratio"]) <= float(fields["target"]), "wrong equilibrium target")
            denominator = float(fields["normalized_denominator"])
            allowance = float(fields["normalized_evaluation_allowance"])
            require(denominator >= allowance >= 0 and abs(float(fields["normalized_residual"])) + allowance
                    <= float(fields["guarded_ratio"]) * denominator, "residual exceeds reported ratio")
            numbers = ("residual", "denominator", "evaluation_allowance")
            rows.append((dof, abs(float(fields["residual"]))))
        else:
            scale = int(fields["scale_exponent"])
            numbers = ("observed_work", "evaluation_allowance", "derived_target")
            require(0 <= float(fields["normalized_work"]) + float(fields["normalized_allowance"])
                    <= float(fields["normalized_target"]) and float(fields["observed_work"]) >= 0, "wrong work target")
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
    for kind in ("force", "moment", "work"):
        peak = (max(x for _, x in work) if kind == "work" else
                max(x for i, x in rows[-n:] if (i % 6 < 3) == (kind == "force")))
        require(readings["result:nonlinear-support:free-dof-" + kind + "-residual"]["value"] == peak,
                f"incorrect {kind} residual")
    peak = max(x for _, x in work)
    govern = re.search(r"observed_governing_work_dof: Some\((\d+)\)", fixed)
    require(govern and (int(govern[1]), peak) in work, "wrong governing work equation")
    basis = readings["result:nonlinear-support:free-dof-work-residual"]["metadata"]["basis"]
    require(f"observed_governing_global_dof=Some({govern[1]})" in basis, "misidentified work residual")
    return fixed[:govern.start()] + "work dof" + fixed[govern.end():]


def maxima(env, readings):
    case, = env["contract_evidence"]["exact_cases"]
    peaks = {k: v for k, v in readings.items() if v["kind"] == overhang.PEAK}
    require(case["load_case_id"] == "case:c", "wrong case for extrema")
    for item in case["pipe_stress_extrema"]:
        row = peaks.pop(item["result_id"])
        lower, upper, bound, gap = (item[k] for k in EXTREMA)
        require(item["pipe_id"] == row["entity_ref"] and row["id"].endswith(":" + item["section_basis"])
                and 0 <= lower <= row["value"] <= upper == bound and gap == nextafter(bound - lower, inf)
                and item["station_fraction"] == item["local_fraction"] in (0, 1), row["id"] + " wrong extremum")
    require(not peaks, "missing maximum evidence")
    summary = env["summary"]
    for field, kind, basis in (("max_displacement", "displacement_magnitude", ""),
                               ("max_open_formula_stress_nominal_section", overhang.PEAK, "nominal_section"),
                               ("max_open_formula_stress_reduced_section", overhang.PEAK, "reduced_section")):
        rows = [r for r in readings.values() if r["kind"] == kind and r["id"].endswith(basis)]
        best = max(rows, key=lambda r: r["value"], default=None)
        require(summary[field] == (dict(value=best["value"], unit=best["unit"], location_ref=best["entity_ref"],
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
        require(row["metadata"]["basis"].endswith(f"; share_range={low}..{high}"), "wrong reaction range")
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
                fixed = re.sub("Reciprocal condition estimate: " + NUMBER, "condition", fixed)
            strings[id(finding), "message"] = fixed
        if finding["code"] == "NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED":
            strings[id(finding), "message"] = re.sub(r"(?<=reaction )" + NUMBER + r" N\. support .*?(?=\. 0 more supports)", "#", message)

    def quoted(text):
        return json.dumps(text, ensure_ascii=False).encode()

    order = iter(fields(doc))

    def replace(token):
        field = next(order)
        if field in strings:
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
