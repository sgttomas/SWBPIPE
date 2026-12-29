"""Check the two separate changes resolving an axial seat on a cantilever with an overhang."""
from hashlib import sha256
import json

from product.checks.changeset import git
from product.reference.archive import encode, identity
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only
from . import contact_bytes, overhang, replay, support_states
from .expected.population import require

REPAIR = "5e183634b2fa6f3eba193e0d7b1adbdd32b69c3a"
BASE = "5e2298865e984ffe473848c7bb40bb4114dbc600"
TIE = "326cf013db9cd4e3a37870229c395ec8426ba84034e0e0dab96a35aad1707672"
ADDED = TIE, "sparse_interactive"
# Why: The two earlier measurements must agree independently of the single additional call.
ORIGINAL = "204b200c320389a2e5b137fb0e8d62c33a5d31828ec3946d2ef251a2387ff9bb"
TYPED = "774f458f6af88df952764ccfd1c4e1bf739173b56adad00bb4e8e2976e0c93c6"
INPUTS = "b52a98e6c7c7b584f9a454f8e74b0cb9ba55c4c5aa1b46edeac7f76eeb25bc5c"
GROUPS = "7a8802840e621967d7e94b30ff4e447054d00188306e8033522d72e7eb7624e6"
OVERHANGS = "c7570697738d91a840f4e2c4a7f889529e0de74f0db4de8c45a8a9e1b472fe33"


def crossing(root, old, new):
    return introduces(root, old, new, (BASE, REPAIR))


def introduces(root, old, new, pair):
    if not pair or old != pair[0]:
        return False
    repair = pair[1]
    if repair.encode() not in git(root, "rev-list", f"{old}..{new}").splitlines():
        return False
    git(root, "merge-base", "--is-ancestor", old, repair)
    # Why: Joining the verifier must leave the examined solver tree intact.
    return not git(root, "diff", "--name-only", repair, new, "--", ".", ":(exclude)product/runner/verification/**")


def population(wire):
    """Establish the domain of the hand calculation from original inputs alone."""
    groups, eligible = {}, set()
    for row, request in wire:
        key, model = row["id"], request["model"]
        require(key not in groups and identity(request) == key, key + " duplicate or changed input")
        groups[key] = row.get("group")
        if (model["project"]["id"] in ("project:law", "project:g") and len(model["nodes"]) == 3
                and any((s.get("nonlinear") or {}).get("behavior") in ("one_way", "lift_off") for s in model["supports"])
                and all((s.get("nonlinear") or {}).get("behavior") in ("one_way", "lift_off", "gap")
                        for s in model["supports"][1:])):
            require(not groups[key] and not row["packages"] and row["reason"] == "no carried package",
                    key + " a carried request cannot enter the contact correction")
            eligible.add(key)
    require(identity(sorted(groups.items())) == GROUPS and identity(sorted(eligible)) == OVERHANGS,
            "incomplete contact inventory or changed groups")
    return groups, eligible


def nonfinite(builds):
    count = 0
    for row in replay.population(builds[0].root):
        if row.get("reason") != "typed only":
            continue
        name, bits = typed_only.marker(row["request"])
        for mode in row["replay"]:
            left, right = (build.call("typed", encode(row["request"]), MODES[mode], bits, name) for build in builds)
            require(left and left == right, f"{row['id']} {mode} changed nonfinite typed reply")
            result = json.loads(left)
            require(result["status"]["mechanics"] == "MODEL_INCOMPLETE" and result["results"] == []
                    and any(d["severity"] == "blocking" for d in result["diagnostics"]),
                    f"{row['id']} {mode} missing product nonfinite refusal")
            count += 1
    require(count == 12, "missing nonfinite contact control")
    return count


def successes(before, after):
    require(len(before) == 7632 and identity(sorted(before)) == ORIGINAL, "original value solves changed")
    require(after == before | {ADDED} and ADDED not in before,
            f"wrong additional solve or lost original {after ^ (before | {ADDED})}")


def preserved(entry, before, after):
    """Both sides of the second correction already include the additional sparse solve."""
    digest = ORIGINAL if entry == "value" else TYPED
    require(before == after and ADDED in before and identity(sorted(before - {ADDED})) == digest,
            entry + " lost or substituted solve after contact repair")


def rosters(groups, observations, *, added):
    """Count comparisons where made. Missing both sides must fail too."""
    results = {}
    for entry in ("value", "typed"):
        counts = [k[:2] for k in observations if k[2] == entry]
        require(identity(sorted(counts)) == INPUTS, entry + " missing request or mode")
    for entry in ("value", "typed"):
        calls = {(key, mode): result for (key, mode, source), result in observations.items() if source == entry}
        before = {pair for pair, item in calls.items() if item["before"]}
        after = {pair for pair, item in calls.items() if item["after"]}
        if added:
            preserved(entry, before, after)
        elif entry == "value":
            successes(before, after)
        else:
            require(len(before) == 7684 and identity(sorted(before)) == TYPED, "original typed solves changed")
            require(after == before | {ADDED} and ADDED not in before, "unexpected typed solve change")
        results[entry] = dict(calls=len(calls), solved_before=len(before), solved_after=len(after),
                              before_identity=identity(sorted(before)), after_identity=identity(sorted(after)))
        for group in ("G1", "G2", "G3"):
            pairs = [key for key in calls if groups[key[0]] == group]
            results[entry][group] = dict(calls=len(pairs), solves=sum(pair in before for pair in pairs),
                                         states=sum(calls[pair]["states"] for pair in pairs))
        require(results[entry]["G3"]["calls"] == 2158 and results[entry]["G3"]["solves"] == 2158,
                entry + " missing G3 solve")
    require(len(observations) == 18440, "unexpected contact entry")
    return results


def account(groups, eligible, observations, retained=None):
    results = rosters(groups, observations, added=retained is not None)
    changed = {" ".join(k): v["correction"] for k, v in observations.items() if "correction" in v}
    expected = {f"{key} {mode} {entry}" for key in eligible for mode in MODES.values() for entry in ("value", "typed")}
    require(expected == changed.keys(), f"unexpected or missing contact correction {expected ^ changed.keys()}")
    for entry in ("value", "typed"):
        if retained is None:
            metadata = [changed[f"{TIE} {mode} {entry}"]["metadata"] for mode in MODES.values()]
        else:
            metadata = [observations[TIE, mode, entry]["metadata"] for mode in MODES.values()]
        require(len(set(metadata)) == 1, entry + " inconsistent new-solve metadata")
    totals = {name: sum(record[name] for record in changed.values()) for name in ("measurements", "deltas")}
    totals.update(replies=len(changed), states=sum(len(r["states"]) for r in changed.values()),
                  prior_misses=sum(len(r.get("prior_misses", [])) for r in changed.values()),
                  prior_contact=sum(len(r.get("prior_contact", [])) for r in changed.values()),
                  largest_use=max(r["max_use"] for r in changed.values()))
    expected_counts = (79876, 488, 576)
    if retained is not None:
        prior = {k: r["retained"] for k, r in observations.items() if "retained" in r}
        require(prior.keys() == {(key, mode, entry) for key in retained for mode in MODES.values()
                                for entry in ("value", "typed")}, "incomplete original overhang checks")
        require(tuple(map(sum, zip(*prior.values(), strict=True))) == expected_counts, "lost original overhang readings")
        totals["preserved_replies"] = len(prior)
        for name in ("contact_checks", "shear_checks"):
            require(all(r.get(name) == 15 for r in changed.values()), "incorrect per-reply " + name)
            totals[name] = sum(r[name] for r in changed.values())
        totals["prior_shear"] = sum(len(r["prior_shear"]) for r in changed.values())
        expected_counts = (14784, 64, 128)
    require((totals["measurements"], totals["states"], totals["deltas"]) == expected_counts,
            "incomplete contact or iteration comparisons")
    replayed = {" ".join(key): r["replay"] for key, r in observations.items() if "replay" in r}
    require(len(replayed) == (86 if retained is None else 102), "missing historical overhang replay")
    return dict(entries=results, totals=totals, corrections=changed, typed_replay=replayed)


def admitted(check):
    groups = check.get("Ok") if isinstance(check, dict) else None
    require(isinstance(groups, list) and len(groups) == 2 and len(check) == 1
            and all(isinstance(group, list) for group in groups)
            and all(isinstance(d, dict) and d.get("severity") in ("info", "warning") for group in groups for d in group),
            "blocked or missing admission")


def trial(row, request, mode, builds, left, right, eligible, retained=None):
    """Value includes admission. Each typed solve is a separate call to its own build."""
    key = row["id"]
    data = encode(request)
    found = {}
    for entry in ("value", "typed"):
        label = f"{key} {mode} {entry}"
        if entry == "typed":
            left, right = (tool.call(entry, data, mode) for tool in builds)
        require(left and right, label + " missing reply")
        keep = retained is not None and key in retained
        old = json.loads(left, object_pairs_hook=unique if keep else None)
        if entry == "value":
            if keep:
                admitted(old[0])
            old = old[1].get("Ok", {})
        solved = old.get("status", {}).get("mechanics") == "MECHANICS_SOLVED"
        result = dict(before=solved, after=solved, states=len(support_states.states(old)) if solved else 0)
        if left != right:
            require(key in eligible, label + " unrelated reply changed")
            try:
                result["correction"] = correction(request, entry, mode, left, right)
            except (ValueError, KeyError, TypeError, IndexError) as error:
                raise ValueError(f"{label} {error}") from error
            result["after"] = True
        elif keep:
            # Why: Byte equality lets one complete reading check both sides of the second repair.
            head, movement = checked_reply(request, mode, old)
            result["retained"] = len(head.measurements), result["states"], len(movement.measurements)
            if key == TIE:
                result["metadata"] = contact_bytes.signature(right, across_modes=True)
        found[key, mode, entry] = result
    return found


def checked_reply(request, mode, new, *, counts=None):
    contact_bytes.inspect(request, mode, new)
    head, contacts = overhang.compare(request, new, counts=counts)
    require(head.passed and not contacts, f"failed overhang statics {head.failures[:2]} {contacts[:2]}")
    movement = overhang.deltas(request, new)
    require(movement.passed, f"incorrect iteration deltas {movement.failures[:2]}")
    return head, movement


def correction(request, entry, mode, left, right):
    key = identity(request)
    previous, current = (json.loads(raw, object_pairs_hook=unique) for raw in (left, right))
    if entry == "value":
        old, new = previous[1]["Ok"], current[1]["Ok"]
        require(previous[0] == current[0] and "Ok" in current[0]
                and not any(d["severity"] == "blocking" for group in current[0]["Ok"] for d in group),
                "changed or blocked admission")
    else:
        old, new = previous, current
    result = dict(before=sha256(left).hexdigest(), after=sha256(right).hexdigest(),
                  states=sorted((list(k), v) for k, v in support_states.states(new).items()))
    head, movement = checked_reply(request, mode, new, counts=result)
    checked = head.measurements + movement.measurements
    result.update(measurements=len(head.measurements), deltas=len(movement.measurements),
                  max_use=max(float(m.error / m.allowance) for m in checked))
    if key == TIE:
        # Why: The sparse refusal contains no metadata for the new result rows.
        result["metadata"] = contact_bytes.signature(right, across_modes=True)
    if (key, mode) == ADDED:
        require(old["status"]["mechanics"] == "MODEL_INCOMPLETE" and old["results"] == []
                and "NONLINEAR_SUPPORT_NONCONVERGENCE" in {d["code"] for d in old["diagnostics"]},
                "missing original sparse refusal")
        contact_bytes.new_solve(old, new)
        result["new_solve"] = True
        return result

    require(old["status"]["mechanics"] == "MECHANICS_SOLVED" and
            support_states.states(old) == support_states.states(new), "lost solve or changed support state")
    require(contact_bytes.signature(left, original=True) == contact_bytes.signature(right),
            "unrelated reply byte changed")
    base, prior_contact = overhang.compare(request, old)
    if "shear_checks" in result:
        result["prior_shear"] = [r for r in prior_contact if r.get("check") == "shear"]
        prior_contact = [r for r in prior_contact if "check" not in r]
    prior = overhang.deltas(request, old)
    require(not base.issues and not prior.issues, f"incomplete original reading {base.issues} {prior.issues}")
    result.update(prior_misses=[dict(result=m.result, actual=m.actual, criterion=m.criterion)
                                for m in base.failures + prior.failures],
                  prior_contact=prior_contact)
    improved = 0
    for before, after in zip(base.measurements + prior.measurements, checked, strict=True):
        require(before.result == after.result and before.criterion == after.criterion, "changed statics criterion")
        improved += after.error < before.error
    require(improved or prior_contact, "no independently measured improvement")
    result["improved"] = improved
    return result


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate reply field")
    return obj
