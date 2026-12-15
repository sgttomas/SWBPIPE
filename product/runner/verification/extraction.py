"""Compare the actual product entries on both sides of the model record move."""
from concurrent.futures import ThreadPoolExecutor

from product.checks import departures, structure
from product.reference.archive import encode
from . import held, numbers, replay
from .expected import live
from .expected.population import require


def closing(root, base, head):
    """Only the change closing D-1 has to preserve the pre-extraction solver exactly."""
    key = ("D-1", "DEL-05-01")
    before, after = (departures.parse(structure.source(root, revision))[key].state for revision in (base, head))
    require((before, after) in {("live", "live"), ("live", "closed"), ("closed", "closed")},
            f"unexpected D-1 transition {before} to {after}")
    return before != after


def check(pair, builds, metadata, records, stored=None):
    row, request = pair
    key = row["id"]
    try:
        counts = replay.solve(row, request, builds, metadata, records.get(key, {}), stored=stored)
        if "pressure_contract" in request["model"]:
            counts["declared"] += 1
        else:
            # Why: The original pressure-free route must also survive the move in dense mode.
            data = encode(request)
            left, right = (b.call("value", data, "dense_scrutiny") for b in builds)
            replay.same(left, right, "dense pressure-free admission or solve bytes")
            counts["undeclared"] += 1
        return counts
    except Exception as error:
        raise ValueError(f"{key}: {error}") from error


def compare(builds, jobs=2):
    """Exercise each bound case only once, with the public runner and the value entry paired."""
    old, new = builds
    require(not old.original and not new.original, "need two product solvers")
    rows = list(replay.population(new.root))
    replay.same(list(replay.population(old.root)), rows, "recorded input inventory")
    before, after = (replay.models(b.root, rows, b) for b in builds)
    replay.same(before, after, "regenerated reference requests")
    records = replay.bound_records(new.root, rows)
    metadata = live.present_metadata()
    typed, wire = replay.requests(rows, builds, after)
    replay.same(typed, 12, "typed nonfinite refusal controls")
    replay.same(len(wire), 4610, "wire requests")
    stored = numbers.compare(builds, rows)
    counts = replay.conversions(builds)
    counts.update(requests=len(records), typed_controls=typed)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for result in pool.map(lambda pair: check(pair, builds, metadata, records, stored[pair[0]["id"]]), wire):
            counts.update(result)
    for name, total in dict(requests=1839, cases=2155, values=1194056, json_requests=4610,
                            declared=2756, undeclared=1854, typed_alternatives=33,
                            dense_alternatives=3, stale=1).items():
        replay.same(counts[name], total, f"record extraction {name}")
    held.verify(rows, builds)
    return dict(counts)
