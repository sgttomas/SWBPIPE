"""Verify each CLM-011 consequence. Observations are from the two fresh builds."""

import json
import math
import re
import struct
from copy import deepcopy
from fractions import Fraction as F

from ..expected.population import require
from . import (
    A1,
    BLOCKS,
    BOTH,
    BOUNDARY,
    DENSE,
    S6,
    SINGLE,
    SLOTS,
    SPARSE,
    beam,
    wire,
)

BEFORE, AFTER = "before", "after"


def line(body, name):
    (item,) = [s[len(name) + 1 :] for s in body.splitlines() if s.startswith(name + " ")]
    return item


def traces(body):
    parts = body.split("CASE ")[1:]
    result = {s.splitlines()[0]: s for s in parts}
    require(len(result) == len(parts), "duplicate contact case")
    return result


def reports(trace):
    structural = line(trace, "STRUCTURAL")
    equilibrium = line(trace, "EQUILIBRIUM")
    require(
        "quality: Passed" in structural
        and "passed: false" not in structural + equilibrium
        and "passed: true" in equilibrium,
        "unconfirmed equilibrium",
    )
    return structural, equilibrium


def margin(trace, active, seat, physical, established):
    def decode(n):
        return F(struct.unpack(">d", n.to_bytes(8, "big"))[0])

    held, holds, *fields = line(trace, "MARGIN").split(maxsplit=8)
    threshold, radius, remainder, rho, gap, shown = (decode(int(s, 16)) for s in fields[:6])
    mid = sum(map(decode, json.loads(fields[6])), F(0))
    require(held == str(active).lower() and threshold == (0 if active else seat), "wrong sign test")
    require(radius >= 0 and remainder >= 0 and rho >= radius + remainder and gap >= 0, "invalid decision radius")
    require(abs(mid - threshold - physical) <= rho and abs(shown - mid) <= gap, "invalid independent enclosure")
    require((mid - threshold > rho) == established and holds == str(established).lower(), "wrong sign decision")
    return shown


def prop_margin(model, case, trace):
    loads = case["primitive_loads"]
    p = -F(loads[0]["magnitude"]["value"])
    if "analysis_state" in case:
        (move,) = [b for s in case["analysis_state"]["support_states"] for b in s.get("boundary_motion", [])]
        rise = F(move["value"]["value"]) * (-4 if move["dof"] == "RY" else 1)
    else:
        rise = F(loads[1]["magnitude"]["value"]) * (-4 if loads[1]["target"]["dof"] == "RY" else 1)
    section = model["pipe_segments"][0]["section"]
    ro, t = section["outside_diameter"]["value"] / 2, section["wall_thickness"]["value"]
    inertia = F(math.pi * t * (2 * ro - t) * (ro * ro + (ro - t) * (ro - t)) / 4)
    stiffness = 3 * F(model["materials"][0]["elastic_modulus"]["value"]) * inertia / 64
    held = 5 * p / 16 - stiffness * rise
    margin(trace, held > 0, 0, held if held > 0 else -held / stiffness, True)


def signed_cuts(previous, current):
    """All sign-only differences come from four unexcited section components.

    The first recovery negates the i action, including My + distance * Vz.
    The established case publishes every section and scaled stress through
    CertifiedRow::finish, whose midpoint publication makes each zero positive.
    """
    slots = {"axial_force": 0, "shear_force_z": 2, "torsional_moment": 3, "bending_moment_y": 4}
    by_place = {
        (r["metadata"]["location"], r["kind"][14:]): r for r in previous if r["kind"].startswith("element_local_")
    }
    ends = {slot: by_place["end_i", name]["value"] for name, slot in slots.items()}
    wire.exact([0.0] * 4, list(ends.values()), "unexpected loaded i component")
    changed = {}
    for loc, distance in (("end_i", 0), ("quarter_1", 1), ("midspan", 2), ("quarter_3", 3), ("end_j", 4)):
        cuts = {k: -v for k, v in ends.items()}
        cuts[4] = -(ends[4] + ends[2] * distance)
        # Why: Positive section properties and the positive MPa divisor preserve the zero sign.
        items = {"axial_normal_stress": 0, "bending_normal_stress_y": 4, "torsional_shear_stress": 3}
        if 0 < distance < 4:
            items.update(slots)
        for field, index in items.items():
            row = by_place[loc, field]
            wire.exact(cuts[index], row["value"], row["id"] + " historical cut")
            changed[row["id"]] = 0.0
    after = {r["id"]: r["value"] for r in current}
    wire.exact(changed, {k: after[k] for k in changed}, "certified zero signs")
    flips = {
        r["id"]
        for r in previous
        if r["value"] == after[r["id"]] == 0 and wire.render(r["value"]) != wire.render(after[r["id"]])
    }
    require(flips == set(changed) and len(flips) == 27, "unexplained zero transition")
    return flips


def passes(body):
    records = []
    for line in body.splitlines():
        if not line.startswith("PASS "):
            continue
        fixed, u, r = map(json.loads, re.findall(r"\[[^\]]*\]", line)[:3])
        require(
            int(line.split()[1]) == len(records) + 1 and " 0 true " in line, "unexpected refinement or residual"
        )
        records.append((fixed, u, r, line.split("state: ")[1].split()[0]))
    return records


def trajectory(trace, mode, case, states):
    require(
        ("ROUTE " + ("SparseInteractive" if mode == SPARSE else "DenseScrutiny") + " exact=true") in trace, "route"
    )
    require("4244000000000000 3f00d8ab1e2f9481 3f00d8ab1e2f9481" in trace, "formed constants")
    seq = passes(trace)
    require(
        [s[-1] for s in seq] == states and ("END true " in trace) == (len(seq) < 12), case + " iteration history"
    )
    return seq


def measures(seq):
    fixed, u, r, _ = seq[-1]

    def split(words, free):
        return [
            max(
                (abs(x) for i, x in enumerate(words) if (i % 6 < 3) == trans and (not free or i not in fixed)),
                default=0.0,
            )
            for trans in (True, False)
        ]

    delta = []
    if len(seq) == 2:
        for v, w in zip((u, r), seq[0][1:3], strict=True):
            delta.extend(split([x - y for x, y in zip(v, w, strict=True)], False))
        delta[0] *= 1000
    work = max(abs(x * y) for i, (x, y) in enumerate(zip(u, r, strict=True)) if i not in fixed)
    return delta + split(r, True) + [work]


def equilibrium(out, cid, seq):
    # Why: The product reports the final equilibrium evaluation, not the factor reaction vector.
    (msg,) = [x["message"] for x in out["diagnostics"] if x["id"] == "diagnostic:numerical-integrity:" + cid]
    report = msg.split("ProductEquilibriumReport {", 1)[1]

    def parse(kind, name):
        pairs = re.findall(kind + r" [{] global_dof: ([0-9]+), " + name + r": ([^,]+)", report)
        result = {int(i): float(x) for i, x in pairs}
        require(len(result) == len(pairs), "duplicate equilibrium row")
        return result

    residual = parse("ResidualRow", "residual")
    work = parse("WorkRow", "observed_work")
    fixed, u, _, _ = seq[-1]
    require(work.keys() == residual.keys() == set(range(len(u))) - set(fixed), "equilibrium coverage")
    require(all(abs(u[i] * r) == work[i] for i, r in residual.items()), "inconsistent work")
    dof = int(re.search(r"observed_governing_work_dof: Some[(]([0-9]+)[)]", report)[1])
    require(work[dof] == max(work.values()), "work governor")
    maxima = [max(abs(r) for i, r in residual.items() if (i % 6 < 3) == xyz) for xyz in (True, False)]
    return measures(seq)[:-3] + maxima + [work[dof]], dof


def check_original_diagnostics(earlier, mode, history):
    # Why: Replacing these entries from the released control would hide a wrong original decision.
    structural, equilibrium = reports(history)
    dofs = [f"node:{node}:{axis}" for node in ("A", "T") for axis in ("UX", "UY", "UZ", "RX", "RY", "RZ")]
    policy = "M03-PRODUCT-PREVIEW-EQUILIBRIUM-v1"
    loop = "diagnostic:nonlinear:load-BOUNDARY:"
    support = "support:LIFT"

    def check(name, code, severity, message, refs):
        (actual,) = [d for d in earlier["diagnostics"] if d["id"] == name]
        expected = dict(
            id=name, code=code, severity=severity, message=message, source="core/product_physics", affected_refs=refs
        )
        wire.exact(expected, actual, "original " + name)

    check(
        loop + "support-LIFT:state", "NONLINEAR_SUPPORT_STATE_REVIEW", "info",
        f"nonlinear support {support} ended in active state for load case {BOUNDARY}; {mode} preview loop evidence only",
        [support, BOUNDARY],
    )
    check(
        loop + "loop", "NONLINEAR_SUPPORT_LOOP_CONVERGED", "info",
        f"{mode} nonlinear support active-set preview completed 1 iteration(s); final residual count 0; "
        "accepted active-set-count policy_ref=DEC-046-CV-B-product-preview-active-set-count-v1; "
        f"prospective evaluated force/moment equilibrium policy_ref={policy}; "
        f"derived per-row residual-work policy_ref={policy}; "
        "historical general-energy alias is residual work, not total energy balance; "
        "historical policy_ref=DEC-046-CV-B-product-preview-general-energy-residual-v1; "
        "accepted displacement/reaction-delta policy_ref=DEC-046-CV-B-product-preview-displacement-reaction-"
        "delta-threshold-v1 for emitted product-preview delta rows; timing/RSS/hardware sparse evidence "
        "remains observational, not thresholded",
        [BOUNDARY, "DEC-046"],
    )
    check(
        "diagnostic:numerical-integrity:" + BOUNDARY, "NUMERICAL_INTEGRITY_SENSITIVE", "warning",
        f"M03-INTEGRITY-v1 represented original-equation structural evidence for load case {BOUNDARY}: "
        f"{structural}; global_dof_map={json.dumps(dofs)}. {policy} final same-state evaluated equilibrium "
        f"and derived residual-work evidence: {equilibrium}; residual units are N for global DOF%6<3 and N*m "
        "otherwise; work units N*m; observed maximum only, exact represented maximum not claimed; "
        "general-energy historical alias is residual work, not total energy balance; separate zero "
        "count/cap/contact/sliding checks passed No certified inertia, guaranteed forward accuracy, or "
        "pressure/component/stress engineering qualification is claimed. the converged support state is not "
        f"established at 128-bit precision (support {support}: contact force sign not established); "
        "member rows are binary64 recoveries",
        [BOUNDARY],
    )


def lift(k, mode, doc, earlier, companion, observed, seq):
    """Derive the only admissible transformation from the original LIFTED solution."""
    model = doc["model"]
    force, seat, anchor = (F(x["magnitude"]["value"]) for x in model["load_cases"][-1]["primitive_loads"])
    E = F(model["materials"][0]["elastic_modulus"]["value"])
    sec = model["pipe_segments"][0]["section"]
    ro = sec["outside_diameter"]["value"] / 2
    wall = sec["wall_thickness"]["value"]
    ri = ro - wall
    inertia = F((math.pi * wall) * (2 * ro - wall) * (ro * ro + ri * ri) * 0.25)
    stiffness = 3 * E * inertia / 64
    action = -force - stiffness * (anchor - seat)
    opening = -action / stiffness
    require(action == -F(15, 2**48) and opening == F(1, 4855632982847915008), "independent release")
    margin(seq[BEFORE], True, seat, action, False)
    require(margin(seq[AFTER], False, seat, opening, True) == seat, "rounded tip is not the seat")
    old = trajectory(seq[BEFORE], mode, BOUNDARY, ["Active"])
    new = trajectory(seq[AFTER], mode, BOUNDARY, ["Inactive", "Inactive"])
    require(old[0][0] == new[0][0] == [*range(6), 8] and new[1][0] == list(range(6)), "wrong free set")
    require(old[0][2][8] == 2**-43 and new[0][2][8] == action, "wrong sign evidence")
    wire.exact(old[0][1], new[0][1], "initial motions")
    fixed = old[0][2].copy()
    fixed[8] = float(action)
    wire.exact(fixed, new[0][2], "unrelated held residual")
    check_original_diagnostics(earlier, mode, seq[BEFORE])
    expected = deepcopy(earlier)

    def convert(section):
        text = wire.render(section)
        if k == SINGLE:
            text = text.replace("result:loadcase:load-LIFTED:", "result:")
        return json.loads(
            text.replace("11:load:LIFTED", "13:load:BOUNDARY")
            .replace("load:LIFTED", BOUNDARY)
            .replace("load-LIFTED", "load-BOUNDARY")
        )

    cases = companion["contract_evidence"]["exact_cases"]
    lifted = [r for r in companion["results"] if r["basis_ref"]["ref_id"] == "load:LIFTED"]
    rows = convert(lifted)
    require(len(rows) == 123 and [r["value"] for r in rows[1:4]] == [2.0, 0.0, 1.0], "lifted control")
    metrics, dof = equilibrium(observed, BOUNDARY, new)
    wire.exact([r["value"] for r in rows[8:11]], metrics[4:], "released equilibrium")
    require(f"observed_governing_global_dof=Some({dof});" in rows[10]["metadata"]["basis"], "wrong work governor")
    for r, value in zip(rows[4:8], metrics[:4], strict=True):
        r["value"] = value
    require(rows[14]["kind"] == "nonlinear_support_final_relative_displacement", "relative row")
    rows[14]["value"] = (float(seat + opening) - float(seat)) * 1000.0
    require([r["value"] for r in rows[11:15]] == [0.0, float(seat) * 1000, 0.0, 0.0], "release rows")
    previous = earlier["results"][-119:]
    wire.exact([1.0, 0.0, 1.0], [r["value"] for r in previous[1:4]], "original iteration and convergence")
    wire.exact([1.0, float(seat) * 1000, 2**-43, 0.0], [r["value"] for r in previous[7:11]], "original seat")
    require([r["id"] for r in previous] == [r["id"] for r in rows[:4] + rows[8:]], "old row identity")
    flips = signed_cuts(previous, rows)
    for old_support, new_support in zip(previous[7:11], rows[11:15], strict=True):
        require(
            "final_state=active" in old_support["metadata"]["basis"]
            and old_support["metadata"]["basis"].replace("final_state=active", "final_state=inactive")
            == new_support["metadata"]["basis"]
            and "final_state=inactive" in new_support["metadata"]["basis"],
            "wrong support-state metadata",
        )
    expected["results"][-119:] = rows
    ext = convert(cases[1]["pipe_stress_extrema"])
    expected["contract_evidence"]["exact_cases"][-1]["pipe_stress_extrema"] = ext
    top = ext[0]
    low, high = top["value_lower_pa"], top["value_upper_pa"]
    require(
        F(low) <= -4 * force * F(ro) / inertia <= F(high)
        and high == top["global_upper_bound_pa"]
        and top["certified_gap_pa"] == math.nextafter(high - low, math.inf),
        "stress enclosure",
    )
    best = min(
        (r for r in expected["results"] if r["kind"] == "pipe_elastic_normal_stress_maximum_v2"),
        key=lambda r: (-r["value"], r["basis_ref"]["ref_id"], r["entity_ref"]),
    )
    summary = expected["summary"]["max_open_formula_stress_nominal_section"]
    require(
        summary["result_ref"] == best["id"] == top["result_id"] and best["value"] == low + (high - low) / 2,
        "stress headline",
    )
    summary["value"] = best["value"]
    quality = expected["numerical_quality"]
    require(quality["status"] == quality["cases"][-1]["solve_quality"] == "sensitive", "old sensitivity")
    quality["status"] = quality["cases"][-1]["solve_quality"] = "checks_passed"
    changes = {}
    for diag in companion["diagnostics"]:
        if diag["id"] in (
            "diagnostic:numerical-integrity:load:LIFTED",
            "diagnostic:nonlinear:load-LIFTED:loop",
            "diagnostic:nonlinear:load-LIFTED:support-LIFT:state",
        ):
            target = convert(diag)
            changes[target["id"]] = target
    require(len(changes) == 3, "missing decision evidence")
    expected["diagnostics"] = [changes.get(r["id"], r) for r in earlier["diagnostics"]]
    wire.exact(expected, observed, "change beyond independently derived release")
    # Why: A second calculation checks mechanics without using any release rows from the solver.
    beam.compare_beam(doc, rows, inertia, mode)
    return flips


def refusal(env, trace):
    require(env["status"]["mechanics"] == "MODEL_INCOMPLETE" and env["results"] == [], "published cycling prop")
    blocking = [d for d in env["diagnostics"] if d["severity"] == "blocking"]
    require(
        [d["code"] for d in blocking] == BLOCKS
        and [d["affected_refs"] for d in blocking] == [[BOUNDARY, "active-set:support:PROP"], [BOUNDARY]],
        "missing nonconvergence or wrong blocking place",
    )
    require(
        blocking[0]["message"]
        == "solver did not converge after 12 iterations; residual 1 exceeds tolerance 0; "
        "active-set changed supports: support:PROP; active-set states: support:PROP=active"
        and blocking[1]["message"] == "nonlinear selected mechanics state is unavailable or did not converge",
        "wrong reason for prop refusal",
    )
    trajectory(trace, SPARSE, BOUNDARY, ["Inactive", "Active"] * 6)


def readings(doc, env, mode, cases, trace):
    """Use the evaluated equilibrium, distinct from the factor's reaction vector."""
    require(list(trace) == cases, "missing or reordered case observations")
    governors = {}
    for case in doc["model"]["load_cases"]:
        cid = case["id"]
        active = cid in ("load:ACTIVE", "load:ROT-ACTIVE")
        seq = trajectory(trace[cid], mode, cid, ["Active"] if active else ["Inactive"] * 2)
        prop_margin(doc["model"], case, trace[cid])
        metrics, governors[cid] = equilibrium(env, cid, seq)
        rows = [
            r
            for r in env["results"]
            if r["basis_ref"]["ref_id"] == cid and r["entity_ref"] == "nonlinear_supports"
        ]
        wire.exact(metrics, [r["value"] for r in rows[3:]], cid + " residuals and deltas")
        require(
            f"observed_governing_global_dof=Some({governors[cid]});" in rows[-1]["metadata"]["basis"],
            cid + " wrong residual-work governor",
        )
    return governors


def mode_text(text):
    return (
        text.replace("dense_scrutiny;", "sparse_interactive;")
        .replace("dense_scrutiny ", "sparse_interactive ")
        .replace("dense_scrutiny_active", "sparse_interactive_active")
        .replace("dense_structural", "sparse_structural")
    )


def prop(key, doc, prior, dense, out, history, control, after):
    cases = [lc["id"] for lc in doc["model"]["load_cases"]]
    refusal(prior, history[BOUNDARY])
    wire.exact(prior["professional_boundary"], out["professional_boundary"], "professional boundary")
    for mode, env in [(SPARSE, out), (DENSE, dense)]:
        beam.check(doc, key, mode, env, dense["results"])
    readings(doc, dense, DENSE, cases, control)
    governors = readings(doc, out, SPARSE, cases, after)
    # Why: The dense control binds identities and ordering independently of the sparse measurements.
    template = deepcopy(dense)
    for a, b in zip(template["results"], out["results"], strict=True):
        if "basis" in a.get("metadata", {}):
            basis = mode_text(a["metadata"]["basis"])
            if a["kind"] == "nonlinear_support_free_dof_work_residual":
                dof = governors[a["basis_ref"]["ref_id"]]
                basis = re.sub(r"Some[(][0-9]+[)]", f"Some({dof})", basis)
            a["metadata"]["basis"] = basis
        if a["value"] != b["value"]:
            a["value"] = b["value"]
    for finding in template["diagnostics"]:
        if finding["code"] == "NUMERICAL_INTEGRITY_CHECKS_PASSED":
            (cid,) = finding["affected_refs"]
            message = finding["message"]
            for old, new in zip(reports(control[cid]), reports(after[cid]), strict=True):
                require(message.count(old) == 1, "dense diagnostic disagrees with final pass")
                message = message.replace(old, new)
            require("positive skyline LDL" in message, "wrong sparse factor")
            finding["message"] = message
        else:
            finding["message"] = mode_text(finding["message"])
    for item in template["contract_evidence"].get("load_reference_states", []):
        item["solve"]["recovery_method"] = "ordinary_sparse_structural_v1"
        item["solve"]["requested_mode"] = SPARSE
    for u, v in zip(
        template["contract_evidence"]["exact_cases"], out["contract_evidence"]["exact_cases"], strict=True
    ):
        for a, b in zip(u["pipe_stress_extrema"], v["pipe_stress_extrema"], strict=True):
            for field in ("certified_gap_pa", "value_upper_pa", "global_upper_bound_pa"):
                a[field] = b[field]
    wire.exact(template, out, "unrelated changes in newly solved envelope")


def confirmed(doc, env, history):
    quality = env["numerical_quality"]
    ids = [case["id"] for case in doc["model"]["load_cases"]]
    require(
        env["status"]["mechanics"] == "MECHANICS_SOLVED"
        and not env["accepted_model_state_mutated"]
        and quality["status"] == "checks_passed"
        and list(history) == ids
        and [q["basis_ref"]["ref_id"] for q in quality["cases"]] == ids
        and all(
            q["solve_quality"] == "checks_passed" and q["accuracy_evidence"] == "not_claimed"
            for q in quality["cases"]
        ),
        "unjustified quality or incomplete cases",
    )
    for cid in ids:
        (d,) = [d for d in env["diagnostics"] if d["id"] == "diagnostic:numerical-integrity:" + cid]
        require(
            d["code"] == "NUMERICAL_INTEGRITY_CHECKS_PASSED"
            and d["severity"] == "info"
            and "established at 128-bit precision" in d["message"]
            and all(report in d["message"] for report in reports(history[cid]))
            and line(history[cid], "MARGIN").split()[1] == "true",
            "missing confirmation evidence",
        )
    by_id = {r["id"]: r for r in env["results"]}
    require(len(by_id) == len(env["results"]), "duplicate result")
    for case in env["contract_evidence"]["exact_cases"]:
        for e in case["pipe_stress_extrema"]:
            row = by_id[e["result_id"]]
            lo, hi = e["value_lower_pa"], e["value_upper_pa"]
            require(
                0 <= lo <= hi == e["global_upper_bound_pa"]
                and e["certified_gap_pa"] == math.nextafter(hi - lo, math.inf)
                and row["value"] == lo + (hi - lo) / 2
                and row["unit"] == "Pa"
                and row["entity_ref"] == e["pipe_id"]
                and row["basis_ref"]["ref_id"] == case["load_case_id"],
                "incorrect stress enclosure or extremum",
            )
    best = min(
        (
            r
            for r in by_id.values()
            if r["kind"] == "pipe_elastic_normal_stress_maximum_v2" and r["id"].endswith(":nominal_section")
        ),
        key=lambda r: (-r["value"], r["basis_ref"]["ref_id"], r["entity_ref"]),
    )
    headline = env["summary"]["max_open_formula_stress_nominal_section"]
    require(
        headline == dict(value=best["value"], unit="Pa", location_ref=best["entity_ref"], result_ref=best["id"]),
        "wrong governing elastic maximum",
    )


def verify(data, left, right, earlier, current):
    require(
        data.keys() == left.keys() == right.keys() == earlier.keys() == current.keys() == SLOTS,
        "missing or extra moving contact",
    )
    changed_signs = {}
    for slot in sorted(SLOTS):
        key, mode = slot
        doc = json.loads(data[slot][1])
        prior = traces(earlier[slot])
        trace = traces(current[slot])
        env = right[slot][1]
        confirmed(doc, env, trace)
        if key in (BOTH, SINGLE):
            changed_signs[slot] = lift(
                key,
                mode,
                doc,
                left[slot][1],
                left[BOTH, mode][1],
                env,
                {BEFORE: prior[BOUNDARY], AFTER: trace[BOUNDARY]},
            )
        elif key in (A1, S6) and mode == SPARSE:
            prop(key, doc, left[slot][1], left[key, DENSE][1], env, prior, traces(earlier[key, DENSE]), trace)
        else:
            require(left[slot][0] == right[slot][0], "changed dense or rotational reply")
    return changed_signs
