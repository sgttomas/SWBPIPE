"""Check every base solve, the new cases, admission, and the independent D-4 route."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json

from product.reference.archive import attempts, encode, identity
from product.reference.raw.sources import MODES
from . import contact_change, gap_arm, notice_transition, replay, restated, restored_controls
from . import route_bindings, route_inventory, route_replay
from .expected import accounting
from .expected.combination.difference import form
from .expected.current import evaluate
from .expected.population import require
from .expected.support import skew
from .product_source import ProductBuild, product_refusal

# Why: Both runs could miss the same formerly solved input. Bind the base by model and mode.
BASE_SOLVES = "115000763c1c1507e869d475cc1ec7873c1a77bd9c9282bdad8e33f1737b3026"


def blocking(rows):
    return [d["code"] for d in rows if d["severity"] == "blocking"]


def admission(raw):
    check, solve = json.loads(raw)
    env = solve["Ok"]
    return dict(formation=blocking(check["Ok"][0]), generation=blocking(check["Ok"][1]),
                solve=blocking(env["diagnostics"]), outcome=env["status"]["mechanics"]), env


def require_cases(label, entry, check, env):
    require(not any(check[k] for k in ("formation", "generation", "solve")), f"{label} refused {check}")
    route_replay.exact(env, label)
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


def typed_controls(wire, base, head, transition, crossing=False):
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
            previous, current = json.loads(old), json.loads(new)
            if crossing and key[:12] in notice_transition.TYPED:
                replay.same(notice_transition.expected(key, request, old), new, label + " bend notice")
            elif not (transition and key in route_bindings.controls()):
                verify_bytes(label, request, old, new)
            else:
                require(previous["status"]["mechanics"] == "MODEL_INCOMPLETE" and not previous["results"]
                        and blocking(previous["diagnostics"]), label + " missing base refusal")
            require(current["status"]["mechanics"] == row["typed"], label + " changed typed outcome")
            modes[mode] = dict(before=sha256(old).hexdigest(), after=sha256(new).hexdigest())
            if not solved:
                check_typed_refusal(label, request["model"], current, refusals.get(key, set()))
                modes[mode]["refused"] = sorted(refusals[key])
                continue
            route_replay.exact(current, label)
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


def examine(pair, calls, builds, entries, transition, crossing=False, contact=None, notices=None):
    require(crossing == (notices is not None) and not (crossing and (transition or contact is not None)),
            "missing or conflicting notice checks")
    row, request = pair
    key = row["id"]
    data = encode(request)
    base, head, previous, historical = builds
    declared = "pressure_contract" in request["model"]
    uses = calls.get(key, set())
    # Why: Product value calls below cover both modes, even for inputs omitted from the old exact list.
    if declared:
        uses = {(entry, mode) for entry, mode in uses if entry != "value"}
    selected = key in entries
    weak = restored_controls.weak_references(row) if selected else {}
    replay_values = {} if selected else None
    counts = route_replay.check(pair, {key: uses}, base if declared else previous, head, historical,
                                replay_values=replay_values)
    solved = {}
    trial = dict(modes={}) if selected else None
    for original, mode in MODES.items():
        label = f"{key} {mode}"
        before = base.call("value", data, mode)
        answer = json.loads(before)[1].get("Ok", {})
        exact = answer.get("status", {}).get("mechanics") == "MECHANICS_SOLVED"
        if declared and ("value", original) in calls.get(key, ()):
            route_replay.exact(answer, label)
            counts["exact_value_calls"] += 1
        if not (exact or selected or contact is not None or crossing):
            continue
        after = head.call("value", data, mode)
        if crossing:
            overhangs, observations = notices
            observed = notice_transition.observe(row, request, mode, builds, before, after, overhangs, uses)
            require(observations.keys().isdisjoint(observed), label + " duplicate observation")
            observations.update(observed)
        if contact is not None:
            eligible, retained, observations = contact
            checked = contact_change.trial(row, request, mode, (base, head), before, after, eligible, retained)
            if not declared and (key in eligible or (retained is not None and key in retained)):
                # Why: The existing replay loop covers the original value calls but omits these typed calls.
                require(("value", original) in uses, label + " missing original value replay")
                old = previous.call("typed", data, mode)
                require(old and old == historical.call("typed", data, mode), label + " changed typed replay")
                checked[key, mode, "typed"]["replay"] = sha256(old).hexdigest()
            observations.update(checked)
        if exact:
            route_replay.exact(answer, label)
            if not crossing and (contact is None or "correction" not in checked[key, mode, "value"]):
                verify_bytes(label, request, before, after)
            solved[mode] = sha256(before).hexdigest()
        if selected:
            check, env = admission(after)
            trial["modes"][mode] = dict(before=admission(before)[0], after=check)
            if transition:
                require(not exact and trial["modes"][mode]["before"]["solve"] and not answer["results"],
                        label + " absent base refusal")
            try:
                entry = entries[key]
                require_cases(label, entry, check, env)
                require(mode in replay_values, label + " missing replay")
                replayed = admission(replay_values[mode])[1]
                states = restored_controls.matching_states(entry["cases"], weak, env, replayed)
                if states:
                    trial["modes"][mode]["support_states"] = states
                if weak:
                    trial["modes"][mode]["weak_contacts"] = restored_controls.weak_contacts(key, weak, env, replayed)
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


def compare(tools, population, transition, crossing=False, repair=False, gap=False):
    require(sum((transition, crossing, repair, gap)) <= 1, "overlapping solver comparisons")
    builds = tuple(replay.Build(t.root, t.bin, False) for t in (*tools, *map(route_bindings.driver, tools)))
    base, head, previous, historical = builds = (*map(ProductBuild, builds[:2]), *builds[2:])
    counts, wire, calls = route_replay.prepare(base, head, historical, previous)
    if crossing:
        groups, prior, arms = notice_transition.domains(wire)
        checked = prior | arms
    entries = {key: row for key, row in population["outside_con01"].items() if row["deferred"]}
    observed, successful, observations = {}, {}, {}
    if repair or gap:
        groups, eligible = contact_change.population(wire)
        retained = None
        if gap:
            retained, eligible = eligible, gap_arm.population(wire)
            require(retained.isdisjoint(eligible), "overlapping contact corrections")
        overhangs = eligible | (retained or set())
        replay_keys = {row["id"] for row, request in wire if row["id"] in overhangs
                       and "pressure_contract" not in request["model"]}

    def compare_input(pair):
        results = {}
        contact = (eligible, retained, results) if repair or gap else None
        notices = (checked, results) if crossing else None
        return examine(pair, calls, builds, entries, transition, crossing, contact, notices), results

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
    require(counts == dict(raw_refusals=195, product_raw_refusals=195, typed_nonfinite=12, product_nonfinite=12,
                           translated=4610, replay=1854, exact_value_calls=3807, replay_value_calls=3708,
                           exact_typed_calls=234, replay_typed_calls=347), f"missing entry or mode {counts}")
    if transition:
        require(identity([[k, sorted(v)] for k, v in successful.items()]) == BASE_SOLVES,
                "base exact-route population changed")
    else:
        require(entries.keys() <= successful.keys(), "base lost a restored solve")
    extra = {}
    if crossing:
        extra["notice_preservation"] = notice_transition.account(groups, prior, arms, observations)
        extra["notice_preservation"]["nonfinite"] = contact_change.nonfinite((base, head))
    if repair or gap:
        report = contact_change.account(groups, eligible, observations, retained)
        require(report["typed_replay"].keys() == {f"{key} {mode} typed" for key in replay_keys for mode in MODES.values()},
                "wrong historical overhang replay calls")
        report["nonfinite"] = contact_change.nonfinite((base, head))
        extra["contact_correction"] = report
    return dict(**extra, requests=observed, by_package=coverage(observed), base_solves=successful, entries=counts,
                typed_controls=typed_controls(wire, base, head, transition, crossing),
                preserved=len(successful), mode_pairs=sum(map(len, successful.values())),
                trial_differences=population["trial_differences"], by_kind=population["by_kind"])
