"""Compare six families at the original and moved entries, retaining every invocation identity."""

from collections import Counter, defaultdict
from contextlib import closing
from copy import copy
from hashlib import sha256

from product.reference.archive import identity, inventory

from .. import live
from ..live import all_pairs
from .common import FAMILIES, ROOT, input_rows, require
from .effort import bind_ce, ce_controls
from .fitting import additional, bind
from .special import bind_g5, bind_s6

# Why: Incidental and adverse model invocations need separate counts from numerical comparisons.
MEMBERSHIP = ((76, 76), (129, 129), (37, 37), (64, 79), (23, 31), (19, 49))
SITES = ((32, 3978), (34, 18174), (15, 965), (71, 2605), (46, 2298), (8, 66))


def digest(package):
    folder = ROOT / package
    sums = (folder / "SHA256SUMS").read_text().splitlines()
    pins = {row.split()[1]: row.split()[0] for row in sums}
    for name in ("references.json",):
        require(
            name in pins and sha256((folder / name).read_bytes()).hexdigest() == pins[name], package, name
        )


def check_inputs(pkg, source):
    expected = {r["id"]: r for r in inventory() if pkg in r["packages"] and r.get("group")}
    require(
        (len(expected), sum(len(i["request"]["model"]["load_cases"]) for i in expected.values()))
        == MEMBERSHIP[FAMILIES.index(pkg)],
        pkg,
        "membership",
    )
    seen = set()
    for item, *envs in source:
        id = item["id"]
        require(id not in seen and expected.get(id) == item and identity(item["request"]) == id, pkg, id)
        seen.add(id)
        cases = {q["id"] for q in item["request"]["model"]["load_cases"]}
        for out in envs:
            ids = [row["id"] for row in out["results"]]
            require(len(ids) == len(set(ids)), pkg, id, "duplicate result IDs")
            require(
                out["status"]["mechanics"] == "MECHANICS_SOLVED"
                and {
                    q["basis_ref"]["ref_id"]
                    for q in out["results"]
                    if q.get("basis_ref", {}).get("ref_type") == "load_case"
                }
                == cases,
                pkg,
                id,
                "case population",
            )

        def signature(out):
            return {
                r["id"]: (r["kind"], r["entity_ref"], r["unit"], r.get("basis_ref")) for r in out["results"]
            }

        require(live.agreed([signature(out) for out in envs]), pkg, id, "changed result identity")
        yield item, *envs
    require(seen == set(expected), pkg, "omitted", sorted(expected.keys() - seen))


def physical_checks(pkg, rows, tests):
    if pkg in FAMILIES[:3]:
        yield from bind(pkg, rows, tests)
        yield from additional(pkg, rows, tests)
    if pkg == FAMILIES[3]:
        yield from bind_s6(pkg, rows, tests)
    if pkg == FAMILIES[4]:
        yield from bind_ce(pkg, rows, tests)
        yield from ce_controls(pkg, rows, tests)
    if pkg == FAMILIES[5]:
        yield from bind_g5(pkg, rows, tests)


def population(pkg, checks):
    observed = len(checks), sum(len(c.expected["values"]) for c in checks)
    require(observed == SITES[FAMILIES.index(pkg)], pkg, "comparison population", observed)
    names = {(c.label, c.expected["request"], c.expected["case"]) for c in checks}
    require(len(names) == len(checks), pkg, "duplicate case")


def rejected(check, reason):
    try:
        check()
    except ValueError as error:
        if reason not in str(error):
            raise
    else:
        raise ValueError(f"attack bypassed {reason}")


def run(pkg, tests, detail=False):
    digest(pkg)
    with closing(all_pairs({pkg})) as responses:
        inputs = list(check_inputs(pkg, responses))
    jobs = list(physical_checks(pkg, inputs, tests))
    population(pkg, jobs)
    rejected(lambda: population(pkg, jobs[:-1]), "comparison population")
    rejected(lambda: list(check_inputs(pkg, inputs[:-1])), "omitted")
    first = copy(jobs[0])
    first.expected = dict(first.expected, values=first.expected["values"][1:])
    rejected(lambda: population(pkg, [first, *jobs[1:]]), "comparison population")
    item, *observed = inputs[0]
    if len(observed) == 2:
        missing = dict(observed[-1], results=observed[-1]["results"][:-1])
        rejected(
            lambda: list(check_inputs(pkg, [(item, observed[0], missing), *inputs[1:]])),
            "changed result identity",
        )
    else:
        missing = dict(observed[0], results=[])
        rejected(lambda: list(check_inputs(pkg, [(item, missing), *inputs[1:]])), "case population")
    counts = Counter(
        requests=len(inputs),
        cases=sum(len(r["request"]["model"]["load_cases"]) for r, *_ in inputs),
        omission_controls=4,
    )
    covered = defaultdict(list)
    fail = []
    for c in jobs:
        result = c.verify(adverse=True)
        counts.update(
            blocks=1,
            states=len(c.expected["states"]),
            values=len(c.expected["values"]),
            adverse=6 + int(any(q.get("origin") == "stress_place" for q in c.expected["values"])),
        )
        covered[c.expected["request"]].append(c.label + "/" + c.expected["case"])
        if not all(r.passed for r in live.reports(result)):
            fail.append(
                (
                    c.label,
                    c.expected["request"],
                    c.expected["case"],
                    *(r.failures for r in live.reports(result)),
                )
            )
        if detail:
            print(
                "binding",
                pkg,
                c.expected["request"],
                c.label,
                c.expected["case"],
                len(c.seen),
                len(c.expected["states"]),
            )
    counts["bound_requests"] = len(covered)
    counts["without_packet_values"] = len(inputs) - len(covered)
    require(len(covered) == (32, 34, 15, 59, 23, 8)[FAMILIES.index(pkg)], pkg, "reference-bearing requests")
    for item, *_ in inputs:
        ident = item["id"]
        require(tests[ident], "missing historical caller", ident)
        if detail and ident not in covered:
            print("caller-only", pkg, ident, sorted(tests[ident]))
    print(pkg, dict(counts), "misses", len(fail), flush=True)
    for m in fail:
        print("miss", m)
    return counts, fail


def check_all():
    tests = input_rows()
    return {pkg: run(pkg, tests)[0] for pkg in FAMILIES}
