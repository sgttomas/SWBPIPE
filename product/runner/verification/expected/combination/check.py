"""Compare assigned case and combination references at their independent entries."""

import json
import math
import struct
import subprocess
import tempfile
from collections import Counter, defaultdict
from copy import deepcopy
from fractions import Fraction
from functools import lru_cache
from hashlib import sha256
from pathlib import Path

from product.reference.archive import encode, identity, inventory

from .. import binding, live
from ..live import bins
from .difference import Difference

ROOT = Path("product/reference/validation/references")
HERE = Path(__file__).resolve().parent
W16, NL, PRELOAD, A4, OP, ES, GI = (
    "w16_exact_combinations w16_nonlinear_motion w16_nonlinear_motion_preload rt_a4_combinations op1b_difference_basis exact_load_state_equivalent_static exact_load_state_generated_interactions".split()
)
POPULATION = {W16: (16, 45), NL: (129, 183), A4: (35, 100), OP: (17, 37), ES: (4, 32), GI: (8, 24)}
STATES = {0.0: "inactive", 1.0: "active", 2.0: "sticking", 3.0: "sliding"}
KIND = {
    None: "lift_off_factor",
    "m": "displacement",
    "rad": "rotation",
    "N": "force",
    "N*m": "moment",
    "Pa": "stress",
}
PARTS = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
DOFS = ("ux", "uy", "uz", "rx", "ry", "rz")


OBLIGATIONS = {
    W16: (28, 4986),
    NL: (164, 10408),
    PRELOAD: (6, 189),
    OP: (32, 96),
    A4: (14, 192),
    ES: (32, 1728),
    GI: (38, 3176),
    A4 + "/direct": (54, 106),
}


def need(condition, *reason):
    if not condition:
        raise ValueError(reason)


@lru_cache(None)
def reference(package, path="references.json"):
    directory = ROOT / package
    raw = (directory / path).read_bytes()
    digest = sha256(raw).hexdigest()
    expected = f"{digest}  {Path(path).name}"
    need(expected in (directory / Path(path).parent / "SHA256SUMS").read_text().splitlines(), package, path)
    return json.loads(raw)


def as_si(row, unit):
    observed = binding.source(row)["value"]
    if unit == row["unit"]:
        return observed
    if row["unit"] == "mm" and unit == "m":
        return observed / 1000.0
    if row["unit"] == "MPa" and unit == "Pa":
        return observed * 1e6
    raise ValueError(("wrong unit", row["id"], row["unit"], unit))


def section(meta):
    return meta.get("basis", "").partition("; section_basis=")[2] or None


def unique(rows, *reason):
    need(len(rows) == 1, reason, len(rows))
    return rows[0]


class Output:
    def __init__(self, envelope, key, combination):
        need(envelope["status"]["mechanics"] == "MECHANICS_SOLVED", "unsolved", key)
        tag = dict(ref_id=key, ref_type="combination" if combination else "load_case")
        self.rows = [r for r in envelope["results"] if r.get("basis_ref") == tag]
        self.key = key
        self.index = defaultdict(list)
        self.states = {}
        for r in self.rows:
            self.index[r["entity_ref"], r["kind"]].append(r)
            if r["kind"] == "nonlinear_support_active_set_state_code":
                need(
                    r["unit"] == "state_code" and r["entity_ref"] not in self.states,
                    "bad support state",
                    r["id"],
                )
                self.states[r["entity_ref"]] = STATES[r["value"]]

    def find(self, entity, kind, component=None, location=None, basis=None):
        matches = []
        for r in self.index[entity, kind]:
            meta = r.get("metadata") or {}
            if component is not None and meta.get("component") != component:
                continue
            if location is not None and meta.get("location") != location:
                continue
            if section(meta) != basis:
                continue
            matches.append(r)
        return unique(matches, self.key, entity, kind, component, location, basis)

    def get(self, entity, kind, unit, component=None, location=None, basis=None):
        return as_si(self.find(entity, kind, component, location, basis), unit)

    def motion(self, entity, dof):
        linear = dof[0] == "u"
        return self.get(
            entity,
            "global_nodal_" + ("displacement_" if linear else "rotation_") + dof[1],
            "m" if linear else "rad",
        )

    def reaction(self, entity, slot):
        return self.get(entity, "support_reaction_component_v2", "N" if slot[0] == "F" else "N*m", slot)


def bits(x):
    return struct.pack(">d", x)


def equal_bits(x, y):
    return bits(x) == bits(y)


def readings(package, request, key, values, states, outputs, *, combination=False):
    """Read every point of one case or combination from each output."""
    record = dict(request=request, case=key, reference=package, combination=combination, values=[])
    if isinstance(states, list):
        record["readings"] = [{"states": s, "values": []} for s in states]
    else:
        record["states"] = states
    actual = [
        dict(request=request, case=key, solved=True, combination=combination, states=o.states, values=[])
        for o in outputs
    ]
    for label, unit, answer, query, criterion in values:
        row = dict(id=label, kind=KIND[unit], unit=unit)
        for observed, output in zip(actual, outputs, strict=True):
            with binding.capture() as sources:
                observed_value = query(output)
            observed["values"].append(dict(row, value=observed_value, published=sources))
        exp = dict(row, value=answer)
        if criterion:
            exp.update(origin="supplied_cases" if combination else "without_solve", criterion=criterion)
        record["values"].append(exp)
    need(record["values"] or record.get("readings"), "empty check", package, key)
    return record, actual


class Run:
    def __init__(self):
        self.stats = defaultdict(Counter)
        self.failures = []
        self.checked = defaultdict(set)
        self.exercised = defaultdict(dict)
        self.coverage = defaultdict(set)
        self.examples = {}
        self.additional = []

    def check(self, package, request, key, values, states, outputs, *, combination=False):
        self.compare(*readings(package, request, key, values, states, outputs, combination=combination))

    def compare(self, record, actual):
        pkg = record["reference"]
        entry = (
            "preload difference"
            if [v["id"] for v in record["values"]] == ["preload difference"]
            else "combinations"
        )
        decision = live.compare(entry, record, *actual)
        self.checked[pkg].add(record["request"])
        self.stats[pkg].update(
            items=1, values=len(record["values"]), measurements=len(decision.head.measurements)
        )
        if not all(r.passed for r in live.reports(decision)):
            self.failures.append(
                (
                    pkg,
                    record["request"],
                    record["case"],
                    *([str(x) for x in r.failures] for r in live.reports(decision)),
                )
            )
        elif record["values"]:
            self.examples.setdefault(pkg, (record, actual))

    def controls(self):
        for pkg, (record, observations) in self.examples.items():
            new = observations[-1]
            for defect in ("missing", "wrong", "states"):
                other = deepcopy(new)
                if defect == "missing":
                    other["values"].pop(0)
                if defect == "wrong":
                    other["values"][0]["value"] += 1e30
                if defect == "states":
                    other["states"]["spurious"] = "active"
                verdict = live.judge(record, *observations[:-1], other)
                need(
                    not verdict.passed
                    and all(r.passed for r in live.reports(verdict)[:-1])
                    and not verdict.head.passed,
                    pkg,
                    defect,
                )
                self.stats[pkg]["controls"] += 1
            damaged = deepcopy(record)
            damaged["values"][0]["value"] += 1e30
            v = live.judge(damaged, *observations)
            need(not v.passed and not any(r.passed for r in live.reports(v)), pkg, "perturbed expectation")
            self.stats[pkg]["controls"] += 1


def outputs(values, key, combo=False):
    return [Output(y, key, combo) for y in values]


def point(id, unit, answer, query, criterion=None):
    return id, unit, answer, query, criterion


def unsigned(run):
    cases = reference(A4)["cases"]
    need(len(cases) == len({c["id"] for c in cases}) == 59, "table population")
    wire = "".join(" ".join(x for pair in c["terms"] for x in pair) + "\n" for c in cases).encode()
    with tempfile.TemporaryDirectory(dir=live.work) as temp:
        tables = []
        for side, folder in enumerate(bins):
            deps = folder / "deps"
            (lib,) = deps.glob("libopen_pipe_stress_load_case_algebra-*.rlib")
            binary = Path(temp) / str(side)
            subprocess.run(
                [
                    "rustc",
                    "--edition=2021",
                    HERE / "unsigned.rs",
                    "-L",
                    f"dependency={deps}",
                    "--extern",
                    f"open_pipe_stress_load_case_algebra={lib}",
                    "-o",
                    binary,
                ],
                check=True,
            )
            tables.append(subprocess.check_output([binary], input=wire).decode().splitlines())
            gates = reference(W16)["factor_sets"]
            need(len(gates) == len({g["id"] for g in gates}) == 10, "factor population")
            factors = "".join(" ".join(g["factors_binary64_hex"]) + "\n" for g in gates).encode()
            actual = subprocess.check_output([binary, "factors"], input=factors).decode().splitlines()
            need(
                actual == [f"{i} {str(g['unit_sum_admitted']).lower()}" for i, g in enumerate(gates)],
                "factor gate",
                side,
            )
        run.stats[W16]["factor_sets"] = len(gates)
    for i, (c, *outputs) in enumerate(zip(cases, *tables, strict=True)):
        actual = [x.split() for x in outputs]
        need(all(a[0] == str(i) and len(a) == 3 for a in actual), i)
        record = dict(
            reference=A4 + "/direct", request=c["id"], case=c["id"], combination=True, values=[], states={}
        )
        rows = [dict(record, solved=True, values=[]) for _ in actual]
        for j, label in enumerate(("absolute_sum", "srss"), 1):
            target = c[label]
            if target == "non_representable":
                need(all(x[j] == target for x in actual), c["id"], label, "no refusal")
                run.stats[A4 + "/direct"]["refusals"] += 1
                continue

            def parse(hex_text):
                return struct.unpack(">d", bytes.fromhex(hex_text[2:]))[0]

            attrs = dict(id=label, kind="force", unit="N")
            record["values"].append(
                dict(attrs, value=parse(target), origin="supplied_cases", criterion=equal_bits)
            )
            for row, x in zip(rows, actual, strict=True):
                row["values"].append(binding.direct(dict(attrs, value=parse(x[j]))))
        if record["values"]:
            run.compare(record, rows)
        run.stats[A4 + "/direct"]["vectors"] += 1


def generation(ref, case, m, env):
    key = case["id"]
    definition = unique([q for q in env["contract_evidence"]["exact_cases"] if q["load_case_id"] == key], key)
    record = definition.get("equivalent_static", {})
    observed = record.get("generated_load_ids", [])
    members = [x["id"] for x in m["pipe_segments"]]
    if key.startswith("CEF-") and ref["generated_loads"]:
        listed = ref["load_sources"]["generated"]
        need(
            [(g["source"], g["factor"]) for g in listed]
            == [(g["source"], 1) for g in ref["generated_loads"]],
            key,
            "declared generation order",
        )
    ids = []
    for load in ref["generated_loads"]:
        body = load.get("identity", load)
        kind = "wind" if "wind" in load["source"] else "seismic"
        need(load["factor"] == 1, key, load["source"])
        for axis, quantity in zip("xyz", load.get("intensity_N_per_m", load.get("force_N", [])), strict=True):
            if quantity["value"] == 0:
                continue
            prefix = f"{key}:generated:{kind}:global-{axis}:"
            if "member" in body:
                value = prefix + "element-" + str(members.index(body["member"]))
                a, b = (float(Fraction(body[k])) for k in ("start_fraction", "end_fraction"))
                if (a, b) != (0, 1):
                    value += f":extent-{a:g}-{b:g}"
                ids.append(value)
            else:
                comp = body["component"]
                prefix += f"component:{len(comp)}:{comp}:"
                ids.append(prefix + "force")
                for direction, moment in zip("xyz", load["moment_about_node_N_m"], strict=True):
                    if moment["value"] != 0:
                        ids.append(prefix + "moment:" + direction)
    need(len(ids) == len(set(ids)) and sorted(observed) == sorted(ids), key, ids, observed)
    if case.get("analysis_state"):
        info = unique(
            [x for x in env["contract_evidence"]["load_reference_states"] if x["load_case_id"] == key], key
        )
        entries = [x for x in info["contributions"] if x["classification"] == "generated_applied"]
        need(sorted(x["source_id"] for x in entries) == sorted(ids), key, "generated ledger")
        need(
            all(
                x["factor"] == 1
                and x["owner_kind"] == "generated_equivalent_static"
                and x["generation_kind"] in ("seismic", "wind")
                and ":generated:" + x["generation_kind"] + ":" in x["source_id"]
                for x in entries
            ),
            key,
            "factor or kind",
        )
        if key.startswith("CEF-"):
            need(observed == ids == [x["source_id"] for x in entries], key, "generation order")
    return len(ids)


def generated_row(row, mode, combo, ref, expected):
    code = row["id"]
    unit = row["unit"]
    need(KIND[unit] == {"translation": "displacement"}.get(row["family"], row["family"]), code)
    family, entity, *args = code.split("/")
    field = (
        "expected"
        if row.get("pressure_elongation") != "dependent"
        else "expected_pressure_elongation_" + mode
    )
    answer = row[field]["value"]
    if family == "motion":
        query = lambda o: o.motion(entity, args[0])
    elif family == "reaction":
        query = lambda o: o.reaction(entity, args[0])
    elif family == "member_end":
        kind = "element_global_end_" + ("force" if args[1][0] == "F" else "moment") + "_v1"
        query = lambda o: o.get(entity, kind, unit, args[1], "end_" + args[0])
        if unit == "N" and expected.get("pressure_regions") == "as the model":
            model = ref["models"][expected["model"]]
            if entity in [m for region in model["pressure_regions"] for m in region["member_pipe_ids"]]:
                member = unique([m for m in model["members"] if m["id"] == entity], entity)
                area = ref["derived"]["sections"][member["section"]]["A_i_m2"]["value"]
                p = float(Fraction(ref["inputs"]["p"]["exact"]))
                ix = "xyz".index(args[1][1])
                u, v = [Fraction(model["nodes"][member[end]][ix]) for end in ("end_i", "end_j")]
                direction = float((v - u) / Fraction(member["length_m"]))
                answer += (-1 if args[0] == "i" else 1) * p * area * direction
    elif family == "constant_effort":
        need(args == ["Fz"], code)
        query = lambda o: o.get(entity, "constant_effort_support_applied_load", unit)
    elif family == "nonlinear_support":
        need(args[0] in {"reaction_Fz", "relative_uz"}, code)
        if combo:
            node = ref["models"]["LO"]["lift_off_supports"][entity]["node"]
            if args[0] == "reaction_Fz":
                query = lambda o: o.reaction(entity, "Fz")
            else:
                query = lambda o: o.motion(node, "uz")
        elif args[0] == "reaction_Fz":
            query = lambda o: o.get(entity, "nonlinear_support_final_reaction", "N")
        else:
            query = lambda o: o.get(entity, "nonlinear_support_final_displacement", "m")
    else:
        raise ValueError(code)
    return point(code, unit, answer, query)


def generated(run, n, r, envs):
    m = r["request"]["model"]
    ref = reference(n)
    cases = {x["id"]: x for x in ref["cases"]}
    combos = {x["id"]: x for k in ("terms", "combinations") for x in ref.get(k, [])}
    operating = m.get("model_settings", {}).get("pressure_elongation", {}).get("operating_load_cases", [])
    for combo, source in [(False, m["load_cases"]), (True, m["combinations"])]:
        for case in source:
            key = case["id"]
            expected = (combos if combo else cases)[key]
            if combo:
                for e in envs:
                    gate = unique(
                        [
                            x
                            for x in e["contract_evidence"]["exact_combinations"]
                            if x["combination_id"] == key
                        ],
                        key,
                    )["gate"]
                    reason = {
                        "CEF-EQ-SRSS-OF-CASES": "CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND",
                        "CEF-EQ-SIGNED-SUM": "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE",
                    }.get(key)
                    need(gate == dict(withheld=not expected["rows"], reason=reason), key, gate)
                    if gate["withheld"]:
                        need(not Output(e, key, True).rows, "withheld rows", key)
                if not expected["rows"]:
                    run.stats[n]["withheld"] += 1
                    run.coverage[n].add(key)
                    continue
            else:
                if key == "JR-EQ" and case.get("primitive_loads"):
                    need(
                        len(case["primitive_loads"]) == 1
                        and cases["JR-EQ-UNLISTED-PRIMITIVE"]["rows_equal"] == key,
                        key,
                        "unlisted",
                    )
                    run.coverage[n].add("JR-EQ-UNLISTED-PRIMITIVE")
                counts = [generation(expected, case, m, e) for e in envs]
                need(live.agreed(counts), key)
                run.stats[n]["generated_identities"] += counts[0]
            if combo:
                for e in envs:
                    count = arithmetic(e, expected)
                run.stats[n]["binary64_arithmetic"] += count
            mode = "on" if key in operating else "off"
            values = [generated_row(x, mode, combo, ref, expected) for x in expected["rows"]]
            states = {}
            if "state_test" in expected:
                st = expected["state_test"]
                need(st["seated"]["qualifies"] != st["lifted"]["qualifies"], key)
                states = {"support:lo-b": "active" if st["seated"]["qualifies"] else "inactive"}
            paired = outputs(envs, key, combo)
            if not combo and key.startswith("LO-"):
                for row in expected["rows"]:
                    if row["id"].startswith("nonlinear_support/"):
                        label, unit, target, query, criterion = generated_row(row, mode, True, ref, expected)
                        values.append(point("as-published/" + label, unit, target, query))
                if key == "LO-EQZ-SEATED":
                    k = float(Fraction(ref["inputs"]["LO_k_seated"]["exact"]))
                    for o, env in zip(paired, envs, strict=True):
                        o.sustained = Output(env, "LO-SUS", False)

                    def threshold(o):
                        args = ("support:lo-b", "nonlinear_support_final_reaction", "N")
                        r0 = o.sustained.get(*args)
                        return -r0 / ((o.get(*args) - r0) / k)

                    values.append(
                        (
                            "lift-off threshold",
                            None,
                            ref["lift_off_threshold"]["g_factor_z"]["value"],
                            threshold,
                            None,
                        )
                    )
            if not combo and key.startswith("CEF-EQ"):
                load = unique([x for x in expected["generated_loads"] if "component" in x], key, "component")
                for o, env in zip(paired, envs, strict=True):
                    case_record = unique(
                        [x for x in env["contract_evidence"]["exact_cases"] if x["load_case_id"] == key], key
                    )
                    detail = unique(
                        case_record["equivalent_static"]["component_forces"], key, "component force"
                    )
                    need(
                        detail["component_ref"] == load["component"] and detail["node_ref"] == load["node"],
                        key,
                        "component reference",
                    )
                    o.generated = {detail["axis"]: binding.generated_load(detail["force"], "N")}
                    for moment in detail["moments"]:
                        need(moment["axis"] not in o.generated, key, "duplicate moment")
                        o.generated[moment["axis"]] = binding.generated_load(moment, "N*m")
                    need(len(o.generated) == 3, key, "missing generated force or couple")
                for axis, force, moment in zip(
                    "xyz", load["force_N"], load["moment_about_node_N_m"], strict=True
                ):
                    need((force["value"] == 0) != (moment["value"] == 0), key, "axis")
                    f = force["value"] != 0
                    values.append(
                        point(
                            "generated/" + axis,
                            "N" if f else "N*m",
                            (force if f else moment)["value"],
                            lambda o, a=axis: binding.source(o.generated["global_" + a])["value"],
                            lambda exp, got: abs(exp - got) <= abs(exp) * 1e-9,
                        )
                    )
            run.check(n, r["id"], key, values, states, paired, combination=combo)
            run.coverage[n].add(key)


def v5(run, r, envs):
    refs = reference(A4, "v5/v5_cantilever.json")
    model = r["request"]["model"]
    if model["project"]["id"] != "project:rt-a4-v5" or [x["id"] for x in model["load_cases"]] != [
        c["id"] for c in refs["cases"]
    ]:
        return
    fields = {q["name"]: (q["entity"], q["kind_or_component"]) for q in refs["quantities"]}
    fields.update(
        tip_displacement_magnitude=("node:tip", "displacement_magnitude"),
        anchor_force_magnitude=("support:root", "support_reaction_force_magnitude_v2"),
        anchor_moment_magnitude=("support:root", "support_reaction_moment_magnitude_v2"),
    )

    def row(label, answer, signed):
        entity, kind = fields[label]
        slot = None
        if kind in PARTS:
            slot = kind
            kind = "support_reaction_component_v2"
        unit = (
            "m"
            if label.startswith(("tip_u", "tip_displacement"))
            else "rad"
            if label.startswith("tip_r")
            else "N"
            if label.startswith("anchor_f")
            else "N*m"
        )

        def query(o):
            v = o.get(entity, kind, unit, slot)
            if signed:
                need(math.copysign(1, v) > 0, "negative unsigned", label)
            return v if signed else abs(v)

        return point(label, unit, answer["binary64"], query)

    for group, field in [("cases", "unsigned_values"), ("combinations", "rows")]:
        combo = group == "combinations"
        for rec in refs[group]:
            key = rec["id"]
            values = [row(label, ans, combo) for label, ans in rec[field].items()]
            run.check(A4, r["id"], key, values, {}, outputs(envs, key, combo), combination=combo)
            run.coverage[A4].add((bool(model.get("pressure_contract")), key))


def w16_point(row):
    kind, entity, unit, comp, loc, basis = (
        row[x] for x in ("kind", "entity", "unit", "component", "location", "section_basis")
    )
    name = "/".join(x or "-" for x in (entity, kind, loc, comp, basis))
    return point(name, unit, row["value"], lambda o: o.get(entity, kind, unit, comp, loc, basis))


def w16(run, r, envs, base):
    ref = reference(W16)
    m = deepcopy(r["request"]["model"])
    combos = m.pop("combinations")
    if m != base:
        return
    cases = {c["id"]: c for c in m["load_cases"]}
    terms = {c["id"]: c for c in combos}
    recovered = {}
    for c in ref["cases"]:
        active = {
            value for region in cases[c["id"]]["pressure_regions"] for value in region["member_pipe_ids"]
        }
        for x in c["rows"]:
            if x["kind"].startswith("pipe_") and x["entity"] not in active:
                recovered[
                    c["id"], x["kind"], x["entity"], x["component"], x["location"], x["section_basis"]
                ] = x
    need(len(recovered) == 124, "recovered population")
    for cat, group in [(False, "cases"), (True, "combinations")]:
        for rec in ref[group]:
            key = rec["id"]
            if cat and key not in terms:
                continue
            values = []
            if not cat:
                targets = {q for region in cases[key]["pressure_regions"] for q in region["member_pipe_ids"]}
            for row in rec["rows"]:
                if not cat and row["kind"].startswith("pipe_") and row["entity"] not in targets:
                    run.stats[W16]["implicit_pressure_free_operands"] += 1
                    continue
                values.append(w16_point(row))
            actual = outputs(envs, key, cat)
            if cat:
                ids = []
                for o, e in zip(actual, envs, strict=True):
                    evidence = unique(
                        [
                            x
                            for x in e["contract_evidence"]["exact_combinations"]
                            if x["combination_id"] == key
                        ],
                        key,
                    )
                    need(evidence["gate"] == dict(withheld=False, reason=None), "unexpected gate", key)
                    o.recoveries = {}
                    need(
                        len(evidence["missing_sources"]) == rec["expected_missing_sources"],
                        "missing operand count",
                        key,
                    )
                    for w in evidence["recoveries"]:
                        identity = tuple(
                            w[x]
                            for x in (
                                "load_case_id",
                                "kind",
                                "pipe_id",
                                "component",
                                "location",
                                "section_basis",
                            )
                        )
                        need(
                            identity in recovered
                            and identity not in o.recoveries
                            and w["method"] == "pressure_free_operand_recovery",
                            "invalid recovery",
                            identity,
                        )
                        o.recoveries[identity] = w["value"]
                    ids.append(set(o.recoveries))
                need(live.agreed(ids) and len(ids[0]) == rec["expected_recovery_witnesses"], key, "witnesses")
                for witness in sorted(ids[0], key=str):
                    row = recovered[witness]
                    values.append(
                        point(
                            "recovery/" + str(witness),
                            row["unit"],
                            row["value"],
                            lambda o, w=witness, u=row["unit"]: binding.field(str(w), u, o.recoveries[w]),
                        )
                    )
                run.stats[W16]["recovered_operands"] += len(ids[0])
            run.check(W16, r["id"], key, values, {}, actual, combination=cat)
            run.coverage[W16].add(key)


def bar_rows(data):
    return [
        point("u", "m", float.fromhex(data["u"]), lambda o: o.motion("node:b", "ux")),
        point(
            "N",
            "N",
            float.fromhex(data["N"]),
            lambda o: o.get("pipe:a-b", "element_local_axial_force", "N", location="end_j"),
        ),
        point("stop_fx", "N", float.fromhex(data["stop_fx"]), lambda o: o.reaction("support:gap", "Fx")),
    ]


def v2_rows(data, p):
    """The tip, prop and anchor of the four-metre A-1 cantilever."""
    return [
        point("u_tip", "m", float.fromhex(data["u_tip"]), lambda o: o.motion("node:T", "uz")),
        point("R", "N", p * float.fromhex(data["R_over_P"]), lambda o: o.reaction("support:PROP", "Fz")),
        point("My", "N*m", p * 4 * float.fromhex(data["My_over_PL"]), lambda o: o.reaction("support:ANCHOR", "My")),
    ]


def op1b(run, r, envs):
    def subtraction(key):
        combo = unique([c for c in m["combinations"] if c["id"] == key], r["id"], key)
        # Why: The product publishes an ordinary subtraction, so forming that one here would hide a wrong row.
        if "difference_basis" not in combo:
            return outputs(envs, key, True)
        return [Difference(env, combo) for env in envs]

    m = r["request"]["model"]
    table = reference(OP)
    cases = m["load_cases"]
    parent = m["project"]["id"]
    if parent == "project:op1b":
        if any("modulus_basis_ref" in c for c in cases):
            return
        sustained, operating = [c["primitive_loads"] for c in cases]
        if len(sustained) != 1 or len(operating) != 2 or operating[1]["magnitude"]["value"] != 16:
            return
        if sustained[0]["magnitude"] != operating[0]["magnitude"]:
            return
        gap = unique([s for s in m["supports"] if s["id"] == "support:gap"], "gap")["nonlinear"]["gap"][
            "value"
        ]
        force = sustained[0]["magnitude"]["value"]
        ref = unique(
            [q for q in table["v1"] if float.fromhex(q["c"]) == gap and float.fromhex(q["F"]) == force],
            "bar",
            gap,
            force,
        )
        for key, data in [("case:S", "sustained"), ("case:O", "operating")]:
            states = {"support:gap": "active" if float.fromhex(ref[data]["stop_fx"]) else "inactive"}
            run.check(OP, r["id"], key, bar_rows(ref[data]), states, outputs(envs, key))
        for combo in m["combinations"]:
            key = combo["id"]
            if (
                key not in ("comb:o-s", "comb:plain")
                or combo.get("subtrahend_support_state") == "minuend_final"
            ):
                continue
            run.check(
                OP, r["id"], key, bar_rows(ref["difference"]), {}, subtraction(key), combination=True
            )
            run.coverage[OP].add(ref["name"])
    elif parent == "project:w16nl-a1":
        p = abs(cases[0]["primitive_loads"][0]["magnitude"]["value"])
        for ref in table["v2"]:
            lift = ref["name"] == "lift"
            for combo, name, key in [
                (False, "operating", "case:O-LIFT" if lift else "case:O-ACT"),
                (True, "difference", "comb:lift" if lift else "comb:act"),
            ]:
                values = v2_rows(ref[name], p)
                states = {} if combo else {"support:PROP": "inactive" if lift else "active"}
                run.check(OP, r["id"], key, values, states, subtraction(key) if combo else outputs(envs, key), combination=combo)
            run.coverage[OP].add(ref["name"])


def w16_base():
    ids = [c["id"] for c in reference(W16)["combinations"]]
    templates = [
        r["request"]["model"]
        for r in inventory()
        if W16 in r["packages"]
        and r.get("group")
        and [k["id"] for k in r["request"]["model"]["combinations"]] == ids
    ]
    model = deepcopy(unique(templates, "W16 anchor"))
    model.pop("combinations")
    return model


def canonical(request):
    doc = deepcopy(request)
    model = doc["model"]
    need(model["schema_version"] in ("0.8.0", "0.9.0"), "unknown motion format")
    for field in ("condition_sets", "spectra", "sections"):
        model.setdefault(field, [])
    for mat in model["materials"]:
        mat.setdefault("temperature_points", [])
    for field in ("name", "description"):
        model["project"].pop(field, None)
    model["schema_version"] = "0.9.0"
    model.pop("combinations", None)
    return doc


@lru_cache(None)
def motion_docs():
    out = {}
    for name, desc in reference(NL)["requests"].items():
        raw = (ROOT / NL / desc["request"]).read_bytes()
        need(sha256(raw).hexdigest() == desc["request_sha256"], "input identity", name)
        doc = canonical(json.loads(raw))
        pid = doc["model"]["project"]["id"]
        need(pid not in out, "duplicate project", pid)
        out[pid] = (name, doc)
    return out


def motion_case(doc, key):
    selected = deepcopy(doc)
    selected["model"]["load_cases"] = [r for r in selected["model"]["load_cases"] if r["id"] == key]
    return selected


def middle(interval):
    a, b = interval
    need(a <= b and math.isfinite(a) and math.isfinite(b), "invalid interval", interval)
    return a if a == b else 0.5 * a + 0.5 * b


def support_point(entity, slot, bound):
    return point(
        f"signed/{entity}/{slot}",
        "N" if slot.startswith("F") else "N*m",
        middle(bound),
        lambda o: o.reaction(entity, slot),
    )


def motion_point(entity, dof, bound):
    return point(
        f"motion/{entity}/{dof}",
        "m" if dof.startswith("u") else "rad",
        middle(bound),
        lambda o: o.motion(entity, dof),
    )


def physical_group(output, key):
    entity, place, kind = key
    if entity.startswith("support:"):
        force = "force" in kind
        unit = "N" if force else "N*m"
        if kind.endswith("_magnitude"):
            return output.get(entity, kind.replace("support_", "support_reaction_") + "_v2", unit)
        return math.hypot(*(output.reaction(entity, c) for c in (PARTS[:3] if force else PARTS[3:])))
    # Why: An unloaded span has equal end-action and end-section norms even without certified groups.
    tokens = {
        "axial": ("axial_force",),
        "torsion": ("torsional_moment",),
        "bending": ("bending_moment_y", "bending_moment_z"),
        "shear": ("shear_force_y", "shear_force_z"),
    }
    unit = "N" if kind in ("axial", "shear") else "N*m"
    return math.hypot(
        *(
            output.get(entity, "element_local_" + field, unit, location=place.replace("cut_", "end_"))
            for field in tokens[kind]
        )
    )


def group_point(member, place, kind, bound, gap):
    code = (member, place, kind)
    unit = "N*m" if "moment" in kind or kind in ("torsion", "bending") else "N"
    return point(
        "group/" + "/".join(code),
        unit,
        middle(bound),
        lambda o: physical_group(o, code) if gap else binding.field("/".join(code), unit, o.groups[code]),
    )


def shared_actions(run, request, key, output, state, shared, values):
    """D-4 withheld the signed rows. The product publishes them in addition to the internal groups."""
    from ..current import evaluate

    points = [support_point(entity, part, bound) for entity in sorted(shared)
              for part, bound in zip(PARTS, state["signed"][entity]["components"], strict=True)]
    # Why: CON-02 scales a zero by the largest expected value in the whole case, not among these supports alone.
    record, (actual,) = readings(NL, request, key, [*values, *points], state["states"], [output])
    result = evaluate(record, actual)
    labels = {label for label, *_ in points}
    measured = [m for m in result.head.measurements if m.result in labels]
    need(result.passed and len(measured) == len(points) == len(labels), request, key, result.head.failures)
    run.additional.append(dict(request=request, case=key, reference=NL, combination=False, measurements=len(points)))


def check_guide_normal(name, output):
    """A derived normal in the intact friction controls repeats the guide's own Y reaction in magnitude."""
    if name == "c7" or (name == "b3" and output.key == "load:STICK"):
        normal = output.get("support:NL-F", "nonlinear_support_friction_normal_reaction_derived", "N")
        guide = output.reaction("support:N", "Fy")
        need(equal_bits(normal, abs(guide)), name, output.key, "friction normal differs from its guide", normal, guide)


def measure_motion(run, r, envs, observations, *, ordinary=False):
    doc = canonical(r["request"])
    m = doc["model"]
    name, source = motion_docs()[m["project"]["id"]]
    package = PRELOAD if name == "c1_hanger" else NL
    table = reference(package)["requests"][name]
    need(table["request_sha256"] == reference(NL)["requests"][name]["request_sha256"], "preload source")
    for case in m["load_cases"]:
        key = case["id"]
        if motion_case(source, key) != motion_case(doc, key):
            run.stats[NL]["variant_cases"] += 1
            continue
        run.coverage[package].add((name, key))
        rec = table["cases"][key]
        pair = outputs(envs, key)
        ground = rec["ground_motion"]
        ids = [q["id"] for q in m["nodes"]]
        for o, observer in zip(pair, observations, strict=True):
            records = [item for item in observer[r["id"]] if item[1] == key]
            _, _, o.solve, o.published = unique(
                [row for row in records if row[0] == "displacements"], name, key
            )
            need(len(o.published) == len(o.solve) == 6 * len(ids), name, key)
            o.groups = {}
            for group in (row for row in records if row[0] == "group"):
                _, _, member, place, kind, observed = group
                code = (member, place, kind)
                need(code not in o.groups, name, key, "duplicate", code)
                o.groups[code] = observed
            need(len(records) == 1 + len(o.groups), name, key, "extra observation")
            relative = [x for x in o.rows if x["kind"] == "nonlinear_support_final_relative_displacement"]
            need(len(relative) == len(ground), name, key, "relative rows")
            for support, target in ground.items():
                record = unique([s for s in m["supports"] if s["id"] == support], name, support)
                dof = record["nonlinear"]["dof"].lower()
                unit = "mm" if dof[0] == "u" else "rad"
                index = ids.index(record["node"]) * 6 + DOFS.index(dof)
                value = o.get(support, "nonlinear_support_final_relative_displacement", unit)
                expected = (o.published[index] - middle(target)) * (1000 if unit == "mm" else 1)
                need(equal_bits(value, expected), name, key, "moved ground")
        values = []
        for label, bound in rec["base_prescribed"].items():
            dof, node = label.split("@")
            i = ids.index(node) * 6 + DOFS.index(dof.lower())
            unit = "m" if dof[0] == "U" else "rad"
            need(equal_bits(*bound), "inexact prescription", name, key)
            for attr in ("published", "solve"):
                values.append(
                    point(
                        f"{attr}/{label}",
                        unit,
                        bound[0],
                        lambda o, attr=attr, i=i, u=unit, label=label: binding.field(
                            f"{attr}/{label}", u, getattr(o, attr)[i]
                        ),
                        equal_bits,
                    )
                )
        if rec["weak_states"]:
            need(not rec["strict_states"], "mixed alternatives", name, key)
            run.check(package, r["id"], key, values, rec["weak_states"], pair)
            run.stats[package]["weak_readings"] += 1
            continue
        state = unique(rec["strict_states"], name, key)
        for entity, bounds in state["displacements"].items():
            for dof, bound in zip(DOFS, bounds, strict=True):
                values.append(motion_point(entity, dof, bound))
        withheld = {"c6": {"support:K", "support:VS"}, "c7": {"support:KY", "support:N"}}.get(name, set())
        attributed = []
        for o, e in zip(pair, envs, strict=True):
            diagnosed = {
                x["affected_refs"][0]
                for x in e["diagnostics"]
                if x["code"] == "SUPPORT_ACTION_ATTRIBUTION_WITHHELD"
            }
            exact = e["producer"]["semantic_contract_id"].endswith(("/pressure-3", "/pressure-source-1"))
            if exact:
                check_guide_normal(name, o)
            if withheld and exact:
                need(not diagnosed, name, key, diagnosed)
                attributed.append(o)
                continue
            need(diagnosed == withheld, name, key, diagnosed, withheld)
            need(
                not any(o.index[s, "support_reaction_component_v2"] for s in withheld),
                "published ambiguous row",
            )
        for entity, signed in state["signed"].items():
            if entity in withheld:
                run.stats[package]["withheld_signed_supports"] += 1
                continue
            for component, bound in zip(PARTS, signed["components"], strict=True):
                values.append(support_point(entity, component, bound))
            if "slot" in signed:
                unit = "N" if signed["slot"][0] == "U" else "N*m"
                values.append(
                    point(
                        "slot/" + entity,
                        unit,
                        middle(signed["value"]),
                        lambda o, s=entity, u=unit: o.get(s, "nonlinear_support_final_reaction", u),
                    )
                )
            if "relative_displacement" in signed:
                unit = "m" if signed["slot"][0] == "U" else "rad"
                values.append(
                    point(
                        "relative/" + entity,
                        unit,
                        middle(signed["relative_displacement"]),
                        lambda o, s=entity, u=unit: o.get(
                            s, "nonlinear_support_final_relative_displacement", u
                        ),
                    )
                )
        gap = ordinary or name.startswith("b2")
        targets = set()
        for entity, locations in state["groups"].items():
            for place, quantities in locations.items():
                for family, bound in quantities.items():
                    targets.add((entity, place, family))
                    values.append(group_point(entity, place, family, bound, gap))
                    if entity in withheld:
                        run.stats[package]["internal_shared_groups"] += 1
        for o in pair:
            need(
                set(o.groups) == (set() if gap else targets),
                name,
                key,
                "group population",
                len(o.groups),
                len(targets),
            )
        if name == "c1_hanger":
            current = reference(PRELOAD)["preload"][name][key]
            applied = current["applied_force"]["support:K"]
            need(applied["dof"] == "UX" and equal_bits(*applied["value"]), "cold load")
            values.append(
                point(
                    "cold-load",
                    "N",
                    applied["value"][0],
                    lambda o: o.get("support:K", "variable_spring_hanger_applied_load", "N"),
                    equal_bits,
                )
            )
            values.append(
                point(
                    "hanger-force",
                    "N",
                    middle(current["hanger_support_force"]["support:K"]["value"]),
                    lambda o: o.reaction("support:K", "Fx"),
                )
            )
        if name in ("c1", "c1_hanger"):
            run.twins[name, key] = r["id"], pair
        for o in attributed:
            shared_actions(run, r["id"], key, o, state, withheld, values)
        run.check(package, r["id"], key, values, state["states"], pair)


def arithmetic(env, ref):
    """The frozen combination entry also requires exact arithmetic on the actual published operands."""
    from decimal import Decimal, localcontext

    def physical(key, combo):
        rows = Output(env, key, combo)
        visible = {}
        for row in rows.rows:
            k = row["kind"]
            if not k.startswith(("global_nodal_displacement_", "global_nodal_rotation_")) and k not in (
                "support_reaction_component_v2",
                "element_global_end_force_v1",
                "element_global_end_moment_v1",
                "constant_effort_support_applied_load",
            ):
                continue
            token = (
                k,
                row["entity_ref"],
                row["metadata"]["location"],
                row["metadata"]["component"],
                row["unit"],
            )
            need(token not in visible, key, "duplicate", token)
            visible[token] = row["value"]
        return visible

    if ref["basis"] == "result_state_subtraction":
        terms = [(ref["minuend"], 1), (ref["subtrahend"], -1)]
    else:
        terms = list(zip(ref["operands"], ref["factors"], strict=True))
    operands = [(physical(key, "-dEQ" in key), factor) for key, factor in terms]
    combined = physical(ref["id"], True)
    need(len(combined) >= len(ref["rows"]), ref["id"], "incomplete arithmetic")
    for key, actual in combined.items():
        values = [Fraction(rows[key]) * factor for rows, factor in operands]
        if ref["basis"] == "srss":
            square = sum(Fraction(float(value)) ** 2 for value in values)
            with localcontext() as ctx:
                ctx.prec = 100
                answer = float((Decimal(square.numerator) / Decimal(square.denominator)).sqrt())
        elif ref["basis"] == "absolute_sum":
            answer = float(sum(map(abs, values)))
        else:
            answer = float(sum(values))
        need(equal_bits(answer, actual), ref["id"], key, "arithmetic", answer, actual)
    return len(combined)


PROP_SOURCES = (
    "nonlinear_integration/lib.rs",
    "nonlinear_integration/structural_adapter.rs",
    "structural.rs",
    "structural/contact.rs",
    "structural/sparse.rs",
)


def translated_prop_repaired(tool):
    """Select the reviewed side from the exported solver before reading either answer."""
    from product.checks.changeset import git
    from ... import moving_contact

    if tool.earlier:
        return False
    kernel = Path("product/crates/solver-kernel/src")
    if tool.revision is None:
        # Why: Single builds have no history. Identify the original solver and both examined contact revisions.
        parts = []
        for name in PROP_SOURCES:
            path = tool.root / kernel / name
            need(path.is_file() and not path.is_symlink(), "missing contact source", name)
            parts.append(sha256(path.read_bytes()).hexdigest() + "\n")
        digest = sha256("".join(parts).encode()).hexdigest()
        sides = {
            "40d208bbc9cebfb1a7a01433399d8ac665a30ea56a52958491be606989db3427": False,
            "a7cf2c2c75bc73f52dd85abb99cb6e5d39c5cbc4361cb22eb112d649a2d733f4": True,
            "f8146eba47e1494c3bf07c4c447723f5b281d2172091f02267742f815690eb1a": True,
        }
        need(digest in sides, "unverified contact sources")
        return sides[digest]

    repo, revision = tool.revision
    repaired, _ = moving_contact.sides(repo, revision, revision)
    for name in PROP_SOURCES:
        path = kernel / name
        actual = tool.root / path
        if not git(repo, "ls-tree", revision, "--", str(path)):
            need(not repaired and not actual.exists(), "unexpected contact source", name)
            continue
        need(actual.is_file() and not actual.is_symlink()
             and actual.read_bytes() == git(repo, "show", f"{revision}:{path}"),
             "wrong contact source", name)
    return repaired


def refusal_cases(run):
    """Check the two original sparse A-1 controls on their own build sides."""
    from ... import moving_contact as motion, restored_controls
    from ...moving_contact import beam
    from ...moving_contact.challenge import reject

    matched = set()
    tools = [(tool, translated_prop_repaired(tool)) for tool in live.builds]
    need(tools, "no sparse A-1 calls")
    expected = {motion.BOUNDARY: motion.A1, "load:ROT-BOUNDARY": motion.ROT}
    for r in inventory():
        if NL not in r["packages"] or r.get("group"):
            continue
        doc = canonical(r["request"])
        name, source = motion_docs()[doc["model"]["project"]["id"]]
        if name != "a1" or len(doc["model"]["load_cases"]) != 1:
            continue
        key = doc["model"]["load_cases"][0]["id"]
        if key not in expected or doc != motion_case(source, key):
            continue
        need((name, key) not in matched and identity(r["request"]) == r["id"] == expected[key],
             key, "wrong or duplicate sparse A-1 input")
        for tool, repaired in tools:
            data = tool.invoke("value", data=encode(r["request"]), timeout=120)
            admission, result = json.loads(data)
            outcome = result["Ok"]
            if not tool.earlier and (key == "load:ROT-BOUNDARY" or repaired):
                need(outcome["status"]["mechanics"] == "MECHANICS_SOLVED", key)
                restored_controls.boundary(r, outcome, key)
                if key == motion.BOUNDARY:
                    need(admission == {"Ok": [[], []]} and not any(
                        d["severity"] == "blocking" for d in outcome["diagnostics"]
                    ), key, "blocked sparse A-1")
                    beam.check(r["request"], motion.A1, motion.SPARSE, outcome, outcome["results"])
                    for kind, bad in [("nonlinear_support_final_reaction", 1.0),
                                      ("nonlinear_support_active_set_state_code", 1.0),
                                      ("nonlinear_support_final_displacement", -1e-13)]:
                        row, = [r for r in outcome["results"] if r["kind"] == kind]
                        wrong = dict(row, value=bad)
                        damaged = dict(outcome, results=[wrong if v is row else v for v in outcome["results"]])
                        reject(beam.check, r["request"], motion.A1, motion.SPARSE, damaged, outcome["results"])
            else:
                need(outcome["status"]["mechanics"] == "MODEL_INCOMPLETE" and not outcome["results"], key)
                need([d["code"] for d in outcome["diagnostics"] if d["severity"] == "blocking"] == motion.BLOCKS, key)
        matched.add((name, key))
    need(matched == {("a1", key) for key in expected}, "sparse A-1 population", matched)
    run.stats[NL]["boundary_controls"] = len(matched)
    return matched


def preload_difference(run, twins):
    """The signed hanger delta is held to CON-02 separately from its exact cold load."""
    for key, ref in reference(PRELOAD)["preload"]["c1_hanger"].items():
        rid, holder = twins["c1_hanger", key]
        _, spring = twins["c1", key]
        original = reference(NL)["requests"]["c1"]["cases"][key]["strict_states"][0]["signed"]["support:K"][
            "components"
        ][0]
        answer = middle(ref["hanger_support_force"]["support:K"]["value"]) - middle(original)
        for o, twin in zip(holder, spring, strict=True):
            need(
                not twin.index["support:K", "variable_spring_hanger_applied_load"],
                key,
                "spring applied force",
            )
            o.spring = twin

        def delta(o):
            return o.reaction("support:K", "Fx") - o.spring.reaction("support:K", "Fx")

        run.check(PRELOAD, rid, key, [point("preload difference", "N", answer, delta)], {}, holder)


def membership(n, r):
    """Name the test families that exercise the solver without a separate oracle row."""
    if n == OP:
        return "reader/forgery, alternative load, or condition/basis control outside V-1 and V-2"
    if n == W16:
        return (
            "arithmetic, pressure-gate, identity, connector or edited-load control outside the reference line"
        )
    if n == A4:
        return "operand, gate, tampering or repetition control outside the two V-5 solves"
    if n == NL:
        return "edited motion or topology, no exact match to an authored oracle case"
    raise ValueError(("unexpected unmapped input", n, r["id"]))


def expected_coverage():
    targets = {}
    for n in (ES, GI, W16):
        targets[n] = {
            r["id"] for field in ("cases", "terms", "combinations") for r in reference(n).get(field, [])
        }
    targets[A4] = {
        (route, r["id"])
        for route in (False, True)
        for field in ("cases", "combinations")
        for r in reference(A4, "v5/v5_cantilever.json")[field]
    }
    targets[OP] = {x["name"] for source in reference(OP).values() for x in source}
    targets[NL] = {
        (name, key)
        for name, r in reference(NL)["requests"].items()
        if name != "c1_hanger"
        for key in r["cases"]
    }
    targets[PRELOAD] = {("c1_hanger", key) for key in reference(PRELOAD)["requests"]["c1_hanger"]["cases"]}
    return targets


def require_coverage(run):
    for n, keys in expected_coverage().items():
        need(keys == run.coverage[n], n, "missing/extra targets", keys ^ run.coverage[n])
    for n, (count, cases) in POPULATION.items():
        seen = run.exercised[n]
        need(
            len(seen) == count and sum(len(rec["cases"]) for rec in seen.values()) == cases,
            n,
            "changed inventory",
        )
    totals = OBLIGATIONS
    for n, (count, values) in totals.items():
        need(
            run.stats[n]["items"] == count and run.stats[n]["values"] == values,
            n,
            "changed answer coverage",
            run.stats[n],
        )
    need(run.stats[A4 + "/direct"]["refusals"] == 12, "refusal population")
    need(run.stats[W16]["recovered_operands"] == 1798, "missing recovered operand")
    need(run.stats[NL]["internal_shared_groups"] == 40, "missing internal reading")
    need(run.stats[NL]["weak_readings"] == 26, "missing weak case")
    need(
        run.stats[ES]["generated_identities"] == 48 and run.stats[GI]["generated_identities"] == 100,
        "source completeness",
    )
    need(run.stats[GI]["binary64_arithmetic"] == 1286, "combination arithmetic coverage")
    need(run.stats[GI]["withheld"] == 4, "withheld combination population")


def adverse(run):
    run.controls()
    for n, targets in run.coverage.items():
        removed = targets.pop()
        try:
            try:
                require_coverage(run)
            except ValueError as cause:
                need(cause.args[0][0] == n and cause.args[0][1] == "missing/extra targets", str(cause))
                run.stats[n]["controls"] += 1
            else:
                raise AssertionError("accepted omitted reference")
        finally:
            targets.add(removed)
    for n in POPULATION:
        key, data = run.exercised[n].popitem()
        try:
            try:
                require_coverage(run)
            except ValueError as cause:
                need(cause.args[0][0] == n and cause.args[0][1] == "changed inventory", str(cause))
                run.stats[n]["controls"] += 1
            else:
                raise AssertionError("accepted omitted identity")
        finally:
            run.exercised[n][key] = data
    require_coverage(run)


def check(observations, pairs, *, ordinary=False):
    run = Run()
    run.twins = {}
    unsigned(run)
    base = w16_base()
    seen = set()
    for item, *both in pairs(POPULATION.keys()):
        rid = item["id"]
        need(rid == identity(item["request"]) and rid not in seen, "duplicate or changed input", rid)
        seen.add(rid)
        for n in set(item["packages"]) & POPULATION.keys():
            keys = [c["id"] for c in item["request"]["model"]["load_cases"]]
            need(keys and len(keys) == len(set(keys)), n, rid, "unknown cases")
            for env in both:
                need(env["status"]["mechanics"] == "MECHANICS_SOLVED", n, rid, "did not solve")
                present = {
                    r["basis_ref"]["ref_id"]
                    for r in env["results"]
                    if r.get("basis_ref", {}).get("ref_type") == "load_case"
                }
                need(set(keys) == present, n, rid, "changed load cases", set(keys) ^ present)
            if n in (GI, ES):
                generated(run, n, item, both)
            elif n == A4:
                v5(run, item, both)
            elif n == W16:
                w16(run, item, both, base)
            elif n == OP:
                op1b(run, item, both)
            elif n == NL:
                measure_motion(run, item, both, observations, ordinary=ordinary)
            else:
                raise ValueError(n)
            measured = rid in run.checked[n] or n == NL and rid in run.checked[PRELOAD]
            run.exercised[n][rid] = dict(
                cases=keys, disposition="frozen expected rows" if measured else membership(n, item)
            )
            run.stats[n]["solved_inputs"] += 1
            run.stats[n]["solved_cases"] += len(keys)
            if not measured:
                run.stats[n]["controls_without_frozen_rows"] += 1
    preload_difference(run, run.twins)
    run.coverage[NL].update(refusal_cases(run))
    require_coverage(run)
    adverse(run)
    return run
