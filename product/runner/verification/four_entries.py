"""Check every base solve, admission and the published cases."""
from collections import Counter, defaultdict
from copy import deepcopy
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json

from product.reference.archive import attempts, encode, identity
from product.reference.raw.sources import MODES
from . import contact_change, gap_arm, moving_contact, replay, restated, restored_controls
from . import route_inventory
from .expected.live import present_metadata
from .expected import accounting
from .expected.combination.difference import form
from .expected.current import evaluate
from .expected.population import require
from .expected.support import skew
from .product_source import ProductBuild, exact, product_refusal

# Why: An omitted input, entry or mode on both sides would otherwise escape the comparison.
ENTRIES = "fef69a52836c2e0f78a2ad6bd6adb3188ff2da84fc31ded73a07653f6dd876da"
CANTILEVER = "174afabf7e3b521e6262a845f82e53c1d7d4d858042b747882c7333e9d8be7fb"


def entries(root, rows):
    by_id = {r["id"]: r for r in rows}
    calls = defaultdict(set)
    for row in rows:
        if row.get("reason") == "typed only":
            continue
        if "pressure_contract" not in row["request"]["model"]:
            calls[row["id"]].update(("value", mode) for mode in MODES)
        elif row.get("group"):
            calls[row["id"]].add(("value", "SparseInteractive"))
    for attempt in attempts(root / "product/reference/baseline"):
        if attempt["request"] is None:
            continue
        key = identity(attempt["request"])
        row = by_id[key]
        if row.get("reason") == "typed only":
            continue
        if ("pressure_contract" not in row["request"]["model"]
                or (row["packages"] and attempt["outcome"].get("mechanics") == "MECHANICS_SOLVED")):
            calls[key].add((attempt["entry"], attempt["mode"]))
    replay.same(identity(sorted((k, e, m) for k, uses in calls.items() for e, m in uses)),
                ENTRIES, "solver entries and modes")
    return calls


def blocking(rows):
    return [d["code"] for d in rows if d["severity"] == "blocking"]


def admission(raw):
    check, solve = json.loads(raw)
    env = solve["Ok"]
    return dict(formation=blocking(check["Ok"][0]), generation=blocking(check["Ok"][1]),
                solve=blocking(env["diagnostics"]), outcome=env["status"]["mechanics"]), env


def require_cases(label, entry, check, env):
    require(not any(check[k] for k in ("formation", "generation", "solve")), f"{label} refused {check}")
    exact(env, label)
    evidence = [r["load_case_id"] for r in env["contract_evidence"]["exact_cases"]]
    require(evidence == entry["cases"], f"{label} expected {entry['cases']}, solved {evidence}")
    results = env["results"]
    require(len({r["id"] for r in results}) == len(results), label + " duplicate result")
    present = {r["basis_ref"]["ref_id"] for r in results if r.get("basis_ref", {}).get("ref_type") == "load_case"}
    require(present == set(evidence), f"{label} missing case results {set(evidence) ^ present}")


def seismic_weight(request, raw):
    """The warning-only variants name at most ten generated loads with their members."""
    model = request["model"]
    case, = model["load_cases"]
    key = case["id"]
    sets = {c["id"] for c in model["condition_sets"] if "added_weight" in c}
    pipes = [p["id"] for p in model["pipe_segments"] if p["condition_set_ref"] in sets]
    named = [key]
    labels = []
    for member in pipes[:10]:
        load = f"load:condition-added-weight:{len(key)}:{key}:{len(member)}:{member}"
        named.extend((load, member))
        labels.append(f"{load} (member {member})")
    listing = ", ".join(labels)
    if len(pipes) > len(labels):
        listing += f" and {len(pipes) - len(labels)} more"
    admission, solved = json.loads(raw)
    entered = "EQUIVALENT_STATIC_SEISMIC_WEIGHT_LOAD_ENTERED"
    added = "EQUIVALENT_STATIC_SEISMIC_CONDITION_WEIGHT_ADDED"
    reports = []
    for findings in (sum(admission["Ok"], []), solved["Ok"]["diagnostics"]):
        warnings = [d for d in findings if d["code"] in (entered, added)]
        require(len(warnings) == 1 and warnings[0]["severity"] == "warning"
                and warnings[0]["code"] == added and warnings[0]["affected_refs"] == named,
                key + " missing or misattributed seismic weight warning")
        warning = warnings[0]
        summary, _, detail = warning.get("message", "").partition(" in the case: ")
        require(warning.get("id") == f"diagnostic:equivalent-static:{key}:seismic:model-check:condition-weight"
                and summary.startswith(f"seismic case {key}: {len(pipes)} added weight")
                and detail.partition(";")[0] == listing, key + " wrong seismic weight warning count or names")
        reports.append(warning)
    require(reports[0] == reports[1], key + " inconsistent seismic admission and solve warning")
    return dict(generated=len(pipes), named_members=pipes[:10], diagnostic=added)


def verify_bytes(label, request, before, after):
    require(after is not None, label + " absent at head")
    restated.same(request, before, after, label + " admission or solve bytes")


def typed_refusals():
    """The original typed solver's reasons, by input. Both recorded modes must agree."""
    reasons = {}
    for call in attempts():
        codes = {code for code, _ in call["outcome"].get("blocking", [])}
        if call["entry"] == "typed" and call["request"] and codes:
            key = identity(call["request"])
            require(reasons.setdefault(key, codes) == codes, key + " typed modes refuse for different reasons")
    return reasons


def check_typed_refusal(label, model, answer, reasons):
    # Why: Lifting a family's blanket refusal must leave the specific defect behind it.
    stopped = set(blocking(answer["diagnostics"]))
    product_refusal(model, answer, label)
    require(answer["status"]["mechanics"] == "MODEL_INCOMPLETE" and not answer["results"]
            and reasons and reasons <= stopped, f"{label} expected refusal {sorted(reasons)}, got {sorted(stopped)}")


def typed_controls(wire, base, head):
    """Score the typed solver even when the same input cannot enter through JSON."""
    refs = {v["name"]: v for v in skew.read(skew.NAME)["product"]["cases"]}
    refusals = typed_refusals()
    trials = {}
    for row, request in wire:
        if row.get("reason") != "runner refusal" or "pressure_contract" in request["model"]:
            continue
        key, data = row["id"], encode(request)
        solved = row["typed"] == "MECHANICS_SOLVED"
        modes = {}
        for mode in MODES.values():
            label = f"{key} typed {mode}"
            old = base.call("typed", data, mode)
            new = head.call("typed", data, mode)
            current = json.loads(new)
            verify_bytes(label, request, old, new)
            require(current["status"]["mechanics"] == row["typed"], label + " changed typed outcome")
            modes[mode] = dict(before=sha256(old).hexdigest(), after=sha256(new).hexdigest())
            if not solved:
                check_typed_refusal(label, request["model"], current, refusals.get(key, set()))
                modes[mode]["refused"] = sorted(refusals[key])
                continue
            exact(current, label)
            if skew.NAME in row["packages"]:
                case, = request["model"]["load_cases"]
                name = skew.reference_shape(request["model"], case)
                trial = skew.trial(row, [current], case, name, refs)
                observed, = trial.actual
                reading = evaluate(trial.expect, observed).head
                require(reading.passed and len(reading.measurements) == 16, label + " wrong inclined support")
                modes[mode].update(reference=trial.ref, case=case["id"], measurements=len(reading.measurements),
                                   answers=accounting.answers(observed))
        trials[key] = modes
    require(len(trials) == 26, "missing typed control")
    return trials


def examine(pair, calls, builds, entries, contact=None, motion=None):
    row, request = pair
    key = row["id"]
    data = encode(request)
    replay.same(data, encode(row["request"]), key + " translated request")
    base, head = builds
    declared = "pressure_contract" in request["model"]
    selected = key in entries
    weak = restored_controls.weak_references(row) if selected else {}
    counts = Counter(translated=1)
    for entry, original in sorted(calls.get(key, ())):
        if entry == "typed":
            label = f"{key} typed {original}"
            old, new = (tool.call(entry, data, MODES[original]) for tool in builds)
            if motion and motion.crossing:
                replay.same(old, new, label + " unrelated typed change")
            verify_bytes(label, request, old, new)
            if declared:
                exact(json.loads(new), label)
            counts["typed_calls"] += 1
    solved = {}
    trial = dict(modes={}) if selected else None
    for original, mode in MODES.items():
        label = f"{key} {mode}"
        before = base.call("value", data, mode)
        answer = json.loads(before)[1].get("Ok", {})
        solved_before = answer.get("status", {}).get("mechanics") == "MECHANICS_SOLVED"
        if declared and ("value", original) in calls.get(key, ()):
            exact(answer, label)
            counts["declared_calls"] += 1
        after = head.call("value", data, mode)
        counts["value_calls"] += 1
        if contact is not None:
            eligible, retained, observations = contact
            checked = contact_change.trial(row, request, mode, builds, before, after, eligible, retained)
            observations.update(checked)
        witnessed = motion is not None and (key, mode) in motion.replies
        if witnessed:
            motion.check((key, mode), before, after)
        elif motion and motion.crossing:
            replay.same(before, after, label + " unrelated admission or solve change")
        if solved_before:
            exact(answer, label)
            if not witnessed and (contact is None or "correction" not in checked[key, mode, "value"]):
                verify_bytes(label, request, before, after)
            solved[mode] = sha256(before).hexdigest()
        elif not witnessed:
            verify_bytes(label, request, before, after)
        if selected:
            check, env = admission(after)
            trial["modes"][mode] = dict(before=admission(before)[0], after=check)
            try:
                entry = entries[key]
                require_cases(label, entry, check, env)
                states = restored_controls.matching_states(entry["cases"], weak, env, answer)
                if states:
                    trial["modes"][mode]["support_states"] = states
                if weak:
                    trial["modes"][mode]["weak_contacts"] = restored_controls.weak_contacts(key, weak, env, answer)
                if key in restored_controls.ANCHOR_RISE:
                    trial["modes"][mode]["anchor_rise"] = restored_controls.anchor_rise(row, mode, env)
                if (entry["project"], tuple(entry["cases"])) in restored_controls.LAW_STUDIES:
                    trial["modes"][mode]["law_check"] = restored_controls.intact_law(row["request"], request, mode, env)
                if "seismic_component_weight" in entry["packages"]:
                    trial["modes"][mode]["weight_warning"] = seismic_weight(request, after)
                if "difference" in entry["kinds"]:
                    formed = form(row, env)
                    trial["modes"][mode]["formed"] = formed
            except (ValueError, KeyError) as exc:
                trial.setdefault("errors", []).append(f"{label} {exc}")
    return key, counts, solved, trial


def coverage(entries):
    totals = {}
    for entry in entries.values():
        for package in entry["packages"]:
            by_kind = totals.setdefault(package, {})
            for kind in route_inventory.DEFERRED.intersection(entry["kinds"]):
                counts = by_kind.setdefault(kind, [0, 0])
                counts[0] += 1
                counts[1] += len(entry["cases"])
    return totals


def product_call(build, request, mode):
    """Trace the same ordinary member through standalone admission and all solve callers."""
    data = encode(request)
    value = build.call("value", data, mode)
    admission, result = json.loads(value)
    require(not any(d["severity"] == "blocking" for part in admission["Ok"] for d in part),
            "admission refused the pressureless cantilever")
    exact(result["Ok"], "value")
    typed = build.call("typed", data, mode)
    exact(json.loads(typed), "typed")
    body = dict(request=present_metadata(), solve=dict(preview_model=request))
    status, reply = build.command("solve", body, "--solver-mode", mode)
    replay.same(status, 0, "runner exit")
    replay.same(encode(reply["mechanics_envelope"]), encode(result["Ok"]), "runner and value entry")
    return value, typed


def paired(build, plain):
    declared = deepcopy(plain)
    model = declared["model"]
    require("pressure_contract" not in model and all("pressure_regions" not in case for case in model["load_cases"]),
            "paired cantilever already declares pressure")
    model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
    for case in model["load_cases"]:
        case["pressure_regions"] = []
    for mode in MODES.values():
        replay.same(product_call(build, plain, mode), product_call(build, declared, mode),
                    mode + " pressureless admission or solve with declaration")


def inputs(base, head):
    rows = list(replay.population(base.root))
    replay.same(rows, list(replay.population(head.root)), "request inventory")
    models = replay.models(base.root, rows, base)
    replay.same(models, replay.models(head.root, rows, head), "generated models")
    for name in ("typed", "value", "openpipestress-runner"):
        require(not (base.profile / name).samefile(head.profile / name), f"shared solver program {name}")
    paired(head, models[CANTILEVER])
    counts = Counter(raw_refusals=replay.raw_refusals((base, head)), nonfinite=contact_change.nonfinite((base, head)))
    wire = [(r, models[r["id"]] if r["packages"] else replay.translate(r["request"]))
            for r in rows if r.get("reason") != "typed only"]
    return counts, wire, entries(base.root, rows)


def compare(tools, population, motion=None):
    base, head = builds = tuple(ProductBuild(replay.Build(t.root, t.bin, False)) for t in tools)
    counts, wire, calls = inputs(base, head)
    entries = {key: row for key, row in population["outside_con01"].items() if row["deferred"]}
    observed, successful, observations = {}, {}, {}
    _, seats = contact_change.population(wire)
    arms = gap_arm.population(wire)
    require(seats.isdisjoint(arms), "overlapping contact populations")
    contacts = seats | arms

    def compare_input(pair):
        results = {}
        contact = (set(), contacts, results) if pair[0]["id"] in contacts else None
        return examine(pair, calls, builds, entries, contact, motion), results

    with ThreadPoolExecutor(max_workers=3) as pool:
        for (key, uses, solved, trial), results in pool.map(compare_input, wire):
            require(all(k not in observations for k in results), "duplicate solver observation")
            observations.update(results)
            counts.update(uses)
            if solved:
                successful[key] = solved
            if trial is not None:
                require(key not in observed, key + " duplicate trial")
                observed[key] = dict(**entries[key], **trial)
                observed[key]["deferred_at_isolation"] = observed[key].pop("deferred")
    require(entries.keys() == observed.keys(), f"unexamined inputs {entries.keys() ^ observed.keys()}")
    require(restored_controls.ANCHOR_RISE <= observed.keys(), "missing V-2 anchor-rise request")
    require(coverage(entries) == coverage(observed), "changed package/kind totals")
    require(counts == dict(raw_refusals=195, nonfinite=12, translated=4610, declared_calls=3807,
                           value_calls=9220, typed_calls=581), f"missing entry or mode {counts}")
    require(observations.keys() == {(k, m, e) for k in contacts for m in MODES.values() for e in ("value", "typed")},
            "missing contact statics")
    require(entries.keys() <= successful.keys(), "base lost a restored solve")
    roster = {(k, mode) for k, modes in successful.items() for mode in modes}
    additions = moving_contact.ADDED if motion and motion.corrected[0] else set()
    require(roster & moving_contact.ADDED == additions and contact_change.ADDED in roster
            and identity(sorted(roster - {contact_change.ADDED} - additions)) == contact_change.ORIGINAL,
            "changed product solve population")
    return dict(requests=observed, by_package=coverage(observed), base_solves=successful, entries=counts,
                typed_controls=typed_controls(wire, base, head),
                preserved=len(successful), mode_pairs=sum(map(len, successful.values())),
                trial_differences=population["trial_differences"], by_kind=population["by_kind"])
