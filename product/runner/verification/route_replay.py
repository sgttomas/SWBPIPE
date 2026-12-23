"""Compare the one-route product and the isolated D-4 build with the same base."""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
import subprocess

from product.reference.archive import attempts, encode, identity
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only
from . import held, replay
from .expected.live import present_metadata
from .expected.population import require

# Why: An omitted input, entry or mode on both sides would otherwise escape the comparison.
ENTRIES = "fef69a52836c2e0f78a2ad6bd6adb3188ff2da84fc31ded73a07653f6dd876da"
CANTILEVER = "174afabf7e3b521e6262a845f82e53c1d7d4d858042b747882c7333e9d8be7fb"
EARLIER = "openpipestress.result_semantics/0.3.0/preview-physics-2"
EXACT = {"openpipestress.result_semantics/0.3.0/" + name for name in ("pressure-3", "pressure-source-1")}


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


def identities(model):
    """The producer an ordinary build names. It follows the input, never the reply."""
    contract = model.get("pressure_contract")
    current = contract is None or (contract.get("version"), contract.get("mode")) == ("3.0.0", "exact_pressure_v3")
    return EXACT if model.get("schema_version") == "0.9.0" and current else {EARLIER}


def product_refusal(model, envelope, label):
    # Why: Historical replay refuses most of these inputs with the same codes and places.
    found = envelope["producer"]["semantic_contract_id"]
    require(found in identities(model), f"{label} refusal is not the product's, but from {found}")


def exact(envelope, label):
    require(envelope["status"]["mechanics"] == "MECHANICS_SOLVED" and envelope["results"]
            and envelope["producer"]["semantic_contract_id"] in EXACT, label + " missing exact solve")


def check(pair, calls, base, candidate, historical, *, replay_values=None):
    row, request = pair
    key = row["id"]
    data = encode(request)
    replay.same(data, encode(row["request"]), key + " translated request")
    declared = "pressure_contract" in request["model"]
    target = candidate if declared else historical
    route = "exact" if declared else "replay"
    counts = Counter(translated=1)
    for entry, original in sorted(calls.get(key, ())):
        mode = MODES[original]
        label = f"{key} {route} {entry} {mode}"
        before = base.call(entry, data, mode)
        after = target.call(entry, data, mode)
        replay.same(before, after, label + " admission or result bytes")
        if replay_values is not None and not declared and entry == "value":
            replay_values[mode] = after
        if declared:
            result = json.loads(after)
            exact(result[1]["Ok"] if entry == "value" else result, label)
        if entry == "value" and original == "SparseInteractive":
            counts[route] += 1
        counts[f"{route}_{entry}_calls"] += 1
    return counts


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


def symbols(binary, historical):
    """Check the linked callers, including a positive control for each replay-only symbol."""
    table = subprocess.check_output(["nm", binary])
    require(b"run_linear_static_preview_observed_inner" in table, f"{binary} missing solve symbols")
    for name in (b"solve_held_combinations", b"held_status10held_solve", b"preview_physics6render"):
        require((name in table) == historical, f"{binary} unexpected replay linkage for {name.decode()}")


def product_nonfinite(candidate, rows):
    """An exact admission veto can precede the historical diagnostic. No entry can publish."""
    count = 0
    for row in rows:
        if row.get("reason") != "typed only":
            continue
        name, bits = typed_only.marker(row["request"])
        for mode in row["replay"]:
            raw = candidate.call("typed", encode(row["request"]), MODES[mode], bits, name)
            result = json.loads(raw)
            require(result["status"]["mechanics"] == "MODEL_INCOMPLETE" and result["results"] == []
                    and any(d["severity"] == "blocking" for d in result["diagnostics"]),
                    f"{row['id']} {mode} missing product nonfinite refusal")
            count += 1
    return count


def prepare(base, candidate, historical, previous=None):
    """Candidate and historical use one source export and distinct product and replay binaries."""
    require(base.root != candidate.root == historical.root and not any(
        b.original for b in (base, candidate, historical)), "need the product base and both candidate builds")
    rows = list(replay.population(base.root))
    replay.same(rows, list(replay.population(candidate.root)), "route request inventory")
    calls = entries(base.root, rows)
    before, after = (replay.models(b.root, rows, b) for b in (base, candidate))
    replay.same(before, after, "generated reference models")
    for name in ("typed", "value", "openpipestress-runner"):
        old, new, driver = (b.profile / name for b in (base, candidate, historical))
        require(not old.samefile(driver) and not old.samefile(new), f"base artifact reused for {name}")
        symbols(driver, True)
        symbols(new, False)
    paired(candidate, before[CANTILEVER])
    try:
        paired(historical, before[CANTILEVER])
    except ValueError as exc:
        require("missing exact solve" in str(exc), "unexpected fallback control failure")
    else:
        raise ValueError("historical fallback passed the production entry check")
    if previous is not None:
        require(previous.root == base.root and previous.profile != base.profile, "missing separate base replay")
        symbols(previous.profile / "value", True)
    prior = previous or base
    counts = Counter(raw_refusals=replay.raw_refusals((prior, historical)),
                     product_raw_refusals=replay.raw_refusals((base, candidate)))
    # Why: Only the typed probe can restore the nonfinite bits and reproduce the original refusals.
    typed, wire = replay.requests(rows, (prior, historical), after)
    counts["typed_nonfinite"] = typed
    counts["product_nonfinite"] = product_nonfinite(candidate, rows)
    held.verify(rows, (prior, historical), isolated=True, replay_base=previous is not None)
    return counts, wire, calls


def compare(base, candidate, historical, *, jobs=2):
    counts, wire, calls = prepare(base, candidate, historical)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for result in pool.map(lambda pair: check(pair, calls, base, candidate, historical), wire):
            counts.update(result)
    replay.same(dict(counts), dict(raw_refusals=195, product_raw_refusals=195, typed_nonfinite=12, product_nonfinite=12,
                translated=4610, exact=1925, replay=1854, exact_value_calls=3807, replay_value_calls=3708,
                exact_typed_calls=234, replay_typed_calls=347), "route comparison population")
    return dict(counts)
