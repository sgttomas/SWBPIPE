"""Reconcile the additional typed-only successes without treating them as value-entry solves."""

import json
import math
import struct
import subprocess
from collections import Counter, defaultdict
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from pathlib import Path

from product.reference.archive import DATA, encode, identity, inventory, lines

from ..live import bins, roots

HERE = Path(__file__).parent
A4 = "rt_a4_combinations"
W16 = "w16_exact_combinations"
WITHHELD = "LOAD_COMBINATION_ROW_WITHHELD"
MISSING = "LOAD_COMBINATION_SOURCE_RESULT_MISSING"
INSTALLED = "COMBINATION_INSTALLED_REFERENCE_REQUIRES_SOLVE"
TABLE = "product/reference/validation/references/w16_exact_combinations/references.json"
CRITERIA = {
    "0d736cba": "A4 unsigned magnitude overflow, PF, tests/rt_a4_combinations.rs:918-963",
    "384e74a5": "A4 unsigned magnitude overflow, EX, tests/rt_a4_combinations.rs:918-963",
    "637673e8": "A4 dependent support and tip withholding, tests/rt_a4_combinations.rs:1289-1311",
    "d738ed0e": "A4 flat unsigned row overflow, tests/rt_a4_combinations.rs:878-892",
    "a91fea78": "A4 nested unsigned missing sources, tests/rt_a4_combinations.rs:1355-1375",
    "2899d1f0": "A4 nested unsigned missing sources, tests/test_rt_a4_pf_reader_tampers.py:409-430",
    "4158f5c0": "A4 nested mechanics missing sources, tests/test_rt_a4_pf_reader_tampers.py:432-449",
    "cda063b7": "A4 envelope over missing sources, tests/test_rt_a4_pf_reader_tampers.py:349-370",
    "969f325c": "W16 zero installed reference, tests/w16_exact_combinations.rs:426-487",
    "b7bc4bca": "W16 prestressed installed reference, tests/w16_exact_combinations.rs:426-487",
}


def need(ok, *why):
    if not ok:
        raise ValueError(why)


def bits(x):
    return struct.pack(">d", x).hex()


def table():
    path = Path(TABLE)
    raw = path.read_bytes()
    need(
        sha256(raw).hexdigest() + "  references.json"
        in path.with_name("SHA256SUMS").read_text().splitlines(),
        "W16 table hash",
    )
    sets = json.loads(raw)["factor_sets"]
    need(len(sets) == len({r["id"] for r in sets}) == 10, "factor population")
    return {"comb:" + s["id"]: s for s in sets}


def norm(inputs, actual):
    if not actual >= 0 or bits(actual).startswith("8"):
        return False
    s = sum(Fraction(x) ** 2 for x in inputs)
    if s == 0:
        return bits(actual) == bits(0.0)
    value = Fraction(actual)
    lo = (Fraction(math.nextafter(actual, -math.inf)) + value) / 2
    upper = math.nextafter(actual, math.inf)
    hi = (Fraction(upper if math.isfinite(upper) else 2**1024) + value) / 2
    even = int(bits(actual), 16) % 2 == 0
    return lo**2 < s < hi**2 or even and s in (lo**2, hi**2)


def arithmetic(c, entry, rows):
    key = entry["id"]
    sources = [rows[id] for id in entry.get("source_result_refs", [])]
    if entry["kind"] == "combination_modulus_basis_record":
        need(c["basis"] == "range_envelope" and not sources and entry["unit"] == "record", key, "modulus")
        return "modulus_record"
    value = entry["value"]
    need(
        math.isfinite(value) and sources and all(s["unit"] == entry["unit"] for s in sources),
        key,
        "invalid sources",
    )
    if c["basis"] == "range_envelope":
        need(
            c["mode"] == "max_abs" and set(c["operand_ids"]) == {q["basis_ref"]["ref_id"] for q in sources},
            key,
            "range source",
        )
        win = min(sources, key=lambda s: (-abs(s["value"]), s["basis_ref"]["ref_id"]))
        need(bits(value) == bits(win["value"]), key, "max_abs", value, win["value"])
        return "max_abs"
    if "magnitude" in entry["kind"]:
        need(
            len(sources) == 3 and all(s["basis_ref"]["ref_id"] == c["id"] for s in sources),
            key,
            "magnitude source",
        )
        need(norm([q["value"] for q in sources], value), key, "magnitude", value)
        return "magnitude"
    operands = {q["basis_ref"]["ref_id"]: q["value"] for q in sources}
    terms = {t.get("load_case", t.get("combination")): t["factor"] for t in c["terms"]}
    need(
        len(operands) == len(sources) == len(c["terms"]) and operands.keys() == terms.keys(),
        key,
        "operand mismatch",
        operands,
        terms,
    )
    terms = [Fraction(v) * Fraction(terms[k]) for k, v in operands.items()]
    if c["basis"] == "srss":
        need(norm([float(x) for x in terms], value), key, "srss", value)
    else:
        answer = float(sum(map(abs, terms)) if c["basis"] == "absolute_sum" else sum(terms))
        need(bits(value) == bits(answer), key, c["basis"], value, answer)
    return c["basis"]


def inspect(request, model, env):
    key = request[:8]
    need(env["status"]["mechanics"] == "MECHANICS_SOLVED", key, "not solved")
    rows = {r["id"]: r for r in env["results"]}
    need(len(rows) == len(env["results"]), key, "duplicate result identity")
    cases = [r["id"] for r in model["load_cases"]]
    need(
        set(cases)
        == {
            r["basis_ref"]["ref_id"]
            for r in rows.values()
            if r.get("basis_ref", {}).get("ref_type") == "load_case"
        },
        key,
        "missing case",
    )
    need(all("nonlinear" not in s for s in model["supports"]), key, "unexpected support state")
    facts = env["contract_evidence"]
    exact = {c["combination_id"]: c for c in facts.get("exact_combinations", [])}
    gates = (
        {k: v["gate"] for k, v in exact.items()}
        if exact
        else {c["combination_id"]: c for c in facts["combination_gates"]}
    )
    need(gates.keys() == {c["id"] for c in model["combinations"]}, key, "gate population")
    is_connector = key in ("969f325c", "b7bc4bca")
    profile = CRITERIA[key]
    if is_connector:
        groups = table()
        need(set(gates) == groups.keys(), key, "unexpected factor set")
        connector = model["components"][0]["objective_connector"]
        installed = connector["q_ref"]["translation"]["x"]
        need(installed == (0 if key == "969f325c" else 0.001), key, "q_ref", installed)
    else:
        need(
            all(c["id"] not in ("case:EQX", "case:EQY", "case:EQZ") for c in model["load_cases"]),
            key,
            "V5 oracle",
        )
    stats = Counter()
    outcomes = []
    for c in model["combinations"]:
        name = c["id"]
        gate = gates[name]
        members = [
            z for z in rows.values() if z.get("basis_ref") == dict(ref_type="combination", ref_id=name)
        ]
        held = [d for d in env["diagnostics"] if d["code"] == WITHHELD and d["affected_refs"][0] == name]
        missing = [d for d in env["diagnostics"] if d["code"] == MISSING and d["affected_refs"][0] == name]
        if is_connector:
            group = groups[name]
            need(
                [bits(t["factor"]) for t in c["terms"]] == group["factors_binary64_hex"],
                key,
                name,
                "factor mismatch",
            )
            need([t["load_case"] for t in c["terms"]] == cases[: len(c["terms"])], key, name, "case order")
            gated = bool(installed) and not group["unit_sum_admitted"]
            need(gate == {"withheld": gated, "reason": INSTALLED if gated else None}, key, name, "wrong gate")
            need(bool(members) != gated, key, name, "row population")
            need(
                gated or any(z["kind"] == "connector_generalized_force_v1" for z in members),
                key,
                name,
                "empty connector",
            )
            evidence = exact[name]["rows"]
            need([z["result_id"] for z in evidence] == [z["id"] for z in members], key, name, "source list")
            for reading, entry in zip(evidence, members, strict=True):
                if reading["sources"]:
                    need(
                        [a["result_id"] for a in reading["sources"]] == entry["source_result_refs"],
                        key,
                        name,
                        "source refs",
                    )
            stats["withheld" if gated else "published"] += 1
        else:
            need(not gate["withheld"] and gate["reason"] is None and members, key, name, "gate")
            need(len(held) == 1, key, name, "row withheld count")
            if name in ("support", "tip", "srss-support", "huge"):
                need("(load-case algebra refused)" in held[0]["message"], key, name, "arithmetic refusal")
            if name in ("support", "srss-support", "sup-n"):
                need(
                    not any(q["entity_ref"] == "support:root" for q in members), key, name, "partial support"
                )
            if name in ("tip", "env-n"):
                need(
                    not any(
                        q["kind"] == "displacement_magnitude" and q["entity_ref"] == "node:tip"
                        for q in members
                    ),
                    name,
                    "overflow",
                )
            if name == "tip":
                need(
                    any(
                        q["kind"] == "displacement_magnitude"
                        and q["entity_ref"] == "node:root"
                        and q["value"] == 0
                        for q in members
                    ),
                    key,
                    name,
                    "root magnitude",
                )
            if name in ("srss-huge", "sus+huge", "env-huge", "env-n"):
                need(missing, key, name, "missing-source diagnostic")
            if name == "huge":
                need(not any(q["entity_ref"] == "support:a" for q in members), key, name, "partial anchor")
            stats["overflow_events"] += len(held)
            stats["missing_source_events"] += len(missing)
        for member in members:
            mode = arithmetic(c, member, rows)
            stats[mode] += 1
        outcomes.append(
            dict(
                id=name,
                gate=gate,
                rows=len(members),
                factors=[t["factor"] for t in c["terms"]],
                held=len(held),
                missing=len(missing),
            )
        )
    if is_connector:
        need(
            sum(d["code"] == INSTALLED for d in env["diagnostics"]) == stats["withheld"], key, "unstated gate"
        )
    return dict(criterion=profile, cases=cases, criteria_counts=dict(stats), combinations=outcomes)


def adverse(request, model, env):
    def must_reject(trial, marker):
        try:
            inspect(request, model, trial)
        except ValueError as error:
            need(marker in str(error), request, "wrong rejection", str(error))
        else:
            raise ValueError((request, "accepted broken control", marker))

    bad = deepcopy(env)
    row = next(
        x
        for x in bad["results"]
        if x.get("basis_ref", {}).get("ref_type") == "combination" and x["kind"] == "global_nodal_rotation_x"
    )
    row["value"] = 1.0 if row["value"] == 0 else 0.0
    must_reject(bad, row["id"])
    bad = deepcopy(env)
    if request[:8] in {"969f325c", "b7bc4bca"}:
        bad["contract_evidence"]["exact_combinations"][0]["gate"]["withheld"] = True
        must_reject(bad, "wrong gate")
    else:
        event = next(d for d in bad["diagnostics"] if d["code"] == WITHHELD)
        bad["diagnostics"].remove(event)
        must_reject(bad, "row withheld count")
    return 2


def run(supplements):
    manifest = [r for r in supplements if r["packages"] in (W16, A4)]
    inputs = {
        r["id"]: r
        for r in inventory()
        if r["packages"] in ([W16], [A4])
        and r.get("reason") == "runner refusal"
        and r.get("typed") == "MECHANICS_SOLVED"
    }
    need(
        len(manifest) == len(inputs) == 10 and {r["request"] for r in manifest} == inputs.keys(),
        "supplement membership",
        len(manifest),
        len(inputs),
    )
    calls = defaultdict(list)
    for call in lines(DATA / "calls.jsonl.gz"):
        if call["request"] in inputs:
            calls[call["request"]].append(call)
    answer = []
    values = []
    for row in manifest:
        key = row["request"]
        r = inputs[key]
        need(
            identity(r["request"]) == key
            and r["diagnostics"][0][1].startswith("CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT:"),
            key,
            "original request",
        )
        need(
            calls[key]
            and all(
                x["entry"] == "typed" and x["outcome"]["mechanics"] == "MECHANICS_SOLVED" for x in calls[key]
            ),
            key,
            "entry",
        )
        for mode in sorted({q["mode"] for q in calls[key]}):
            label = {"SparseInteractive": "sparse_interactive", "DenseScrutiny": "dense_scrutiny"}[mode]
            raw = [
                subprocess.check_output(
                    [bin / "typed", label], input=encode(r["request"]), cwd=root, timeout=120
                )
                for bin, root in zip(bins, roots, strict=True)
            ]
            need(raw[0] == raw[1], key, mode, "bytes")
            digest = sha256(raw[0]).hexdigest()
            if label == row["supplement_mode"]:
                need(digest == row["paired_sha256"], key, "supplement hash")
            readings = [inspect(key, r["request"]["model"], json.loads(data)) for data in raw]
            need(readings[0] == readings[1], key, "comparison difference")
            old, head = map(json.loads, raw)
            checks = adverse(key, r["request"]["model"], head)
            if label == row["supplement_mode"]:
                need(len(old["results"]) == int(row["rows"]), key, "row count")
            descriptions = {c["id"]: c for c in r["request"]["model"]["combinations"]}
            rowmap = {x["id"]: x for x in old["results"]}
            for a, b in zip(old["results"], head["results"], strict=True):
                if a.get("basis_ref", {}).get("ref_type") != "combination":
                    continue
                name = a["basis_ref"]["ref_id"]
                rule = arithmetic(descriptions[name], a, rowmap)
                values.append(
                    (
                        key,
                        mode,
                        name,
                        a["id"],
                        a["unit"],
                        a["value"],
                        b["value"],
                        bits(a["value"]),
                        bits(b["value"]),
                        rule,
                    )
                )
            reason = (
                "W16 connector, no A/B/C model answer; frozen factor admission and exact supplied-operand arithmetic"
                if row["packages"] == W16
                else "A4 overflow or downstream reader control; no EQX/Y/Z model or V1 vector, no independent physical values"
            )
            answer.append(
                dict(
                    controls=checks,
                    numerical_scope=reason,
                    package=row["packages"],
                    request=key,
                    mode=mode,
                    rows=len(json.loads(raw[0])["results"]),
                    digest=digest,
                    input_origin=[c["python"] or c["site"] for c in calls[key] if c["mode"] == mode],
                    **readings[0],
                )
            )
    return answer
