"""Compare six families at the original and moved entries, retaining every invocation identity."""

from collections import Counter, defaultdict
from contextlib import closing
from copy import copy
from hashlib import sha256

from product.reference.archive import identity, inventory

from .. import binding, live
from ..live import all_pairs
from ..support.base import Rows
from .common import FAMILIES, MOTION, ROOT, UNIT, input_rows, reference, require
from .effort import bind_ce, ce_controls
from .fitting import additional, bind
from .special import bind_g5, bind_s6, s6_inputs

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


def s6_row(value, output, model):
    """The one published row a quantity's own name identifies, independently of what its reader selected."""
    rows = [r for group in output.rows.values() for r in group]
    name = value["id"]
    kind, _, entity = name.partition("/")
    if kind == "tie-rod":
        rods = output.rows["connector_tie_rod_force_v1", "component:JOINT"]
        found = [r for r in rods if r["id"].endswith(":tie_rod:" + entity.replace(":", "-") + ":t_r")]
    else:
        if kind == "fixed-ground":
            # Why: A support on fixed ground moves by the displacement of its node along its own direction.
            (support,) = [s for s in model["supports"] if s["id"] == entity]
            slot = ("UX", "UY", "UZ", "RX", "RY", "RZ").index(support["nonlinear"]["dof"])
            name = MOTION[slot] + "/" + support["node"]

        def spellings(row):
            meta = row.get("metadata", {})
            place, part = meta.get("location"), meta.get("component")
            stem = (row["kind"], row["entity_ref"])
            return {"/".join((*stem, *rest)) for rest in ((), (place,), (part,), (place, part)) if None not in rest}

        found = [r for r in rows if name in spellings(r)]
    require(len(found) == 1, value["id"], "named row", len(found))
    return found[0]


def s6_operands(value, output, model, rods):
    """Return the exact rows this value must come from and the SI value they give."""
    if value["id"] != "joint/area-difference":
        row = s6_row(value, output, model)
        require(row["unit"] in UNIT and UNIT[row["unit"]][:2] == (value["kind"], value["unit"]),
                value["id"], "operand unit")
        return [row], row["value"] * UNIT[row["unit"]][2]
    found = output.rows["connector_tie_rod_force_v1", "component:JOINT"]
    named = [s6_row({"id": rod}, output, model)["id"] for rod in rods]
    require(sorted(named) == sorted(r["id"] for r in found), "tie rod population", len(named), len(found))
    joint = output.row("connector_generalized_force_v1", "component:JOINT", None, "gt_x")
    wall = output.row("pipe_wall_axial_force_v2", "pipe:L", "end_j")
    rows = [joint, *found, wall]
    require(all(r["unit"] == "N" for r in rows), value["id"], "operand unit")
    return rows, joint["value"] + sum(r["value"] for r in found) - wall["value"]


def s6_evidence(inputs, jobs):
    """Bind even the calls without packet values, before any comparison can pass."""
    pkg = "rt_a3_s6"
    packets = s6_inputs(pkg, reference(pkg))
    measured = {job.expected["request"] for job in jobs}
    models = {item["id"]: item["request"]["model"] for item, *_ in inputs}
    calls = models.keys()
    require(measured == calls & packets.keys() and len(calls - measured) == 5,
            pkg, "wrong caller-only inputs")
    for item, *answers in inputs:
        require(answers, pkg, item["id"], "missing observation")
        model = models[item["id"]]
        supports = {s["id"] for s in model["supports"] if s.get("nonlinear") is not None}
        for answer in answers:
            for case in model["load_cases"]:
                rows = Rows(answer, case["id"])
                require(rows.states.keys() == supports, pkg, item["id"], case["id"], "state population")

    require(sum(len(job.expected["states"]) for job in jobs) == 69, pkg, "state obligations")
    for job in jobs:
        model = models[job.expected["request"]]
        rods = [v["id"] for v in job.expected["values"] if v["id"].startswith("tie-rod/")]
        for output, actual in zip(job.outputs, job.actual, strict=True):
            for value in actual["values"]:
                rows, number = s6_operands(value, output, model, rods)
                require(binding.publication(value) == list(map(binding.published, rows)),
                        pkg, job.label, value["id"], "changed operand, unit or original bits")
                # Why: repr separates the two zeros, which compare equal.
                require(repr(value["value"]) == repr(number), pkg, job.label, value["id"], "value from another row")


def s6_controls(inputs, jobs):
    """A lost caller state or a substituted operand matters even with the same measured values."""
    measured = {job.expected["request"] for job in jobs}
    missing = list(inputs)
    index = next(i for i, (item, *_) in enumerate(inputs) if item["id"] not in measured)
    item, *prior, last = missing[index]
    kept = [row for row in last["results"] if row["kind"] != "nonlinear_support_active_set_state_code"]
    missing[index] = (item, *prior, dict(last, results=kept))
    rejected(lambda: s6_evidence(missing, jobs), "state population")

    def trial(job, place, reason, *, extra=None, **change):
        rows = job.actual[-1]["values"]
        changed = copy(job)
        actual = dict(job.actual[-1], values=[*rows[:place], dict(rows[place], **change), *rows[place + 1:]])
        changed.actual = [*job.actual[:-1], actual]
        if extra:
            output = changed.outputs[-1]
            altered = copy(output)
            altered.rows = defaultdict(list, output.rows)
            key = extra["kind"], extra["entity_ref"]
            altered.rows[key] = [*output.rows[key], extra]
            changed.outputs = [*job.outputs[:-1], altered]
        rejected(lambda: s6_evidence(inputs, [changed if j is job else j for j in jobs]), reason)

    substitution = "changed operand"
    job, place, row = next((job, place, row) for job in jobs for place, row in enumerate(job.actual[-1]["values"])
                           if len(row["published"]) > 2)
    joint, rod, *others = row["published"]
    # Why: The last hexadecimal digit is one bit of the original number, and the first holds its sign.
    bits = rod["binary64"]
    sign = f"{int(bits[0], 16) ^ 8:x}{bits[1:]}"
    last = f"{bits[:-1]}{int(bits[-1], 16) ^ 1:x}"
    for sources in ([joint, *others], [joint, joint, *others], [joint, dict(rod, binary64=sign), *others],
                    [joint, dict(rod, binary64=last), *others], [joint, dict(rod, unit="kN"), *others]):
        trial(job, place, substitution, published=sources)
    rods = job.outputs[-1].rows["connector_tie_rod_force_v1", "component:JOINT"]
    for unit in ("kN", "N"):
        extra = dict(rods[0], id="result:invented-extra-rod", value=0.0, unit=unit)
        # Why: Even a reader that repeats the extra row faithfully must fail.
        found = [joint, *map(binding.published, [*rods, extra]), row["published"][-1]]
        trial(job, place, "tie rod population", extra=extra, published=found)

    # Why: These rows exist in the same reply, so checking existence alone admits them.
    def zero(kind):
        for job in jobs:
            rows = [r for group in job.outputs[-1].rows.values() for r in group]
            others = [r for r in rows if kind(r)]
            for place, row in enumerate(job.actual[-1]["values"]):
                (source, *rest) = row["published"]
                if not rest and source["unit"] == "mm":
                    for other in others:
                        same = other["id"] != source["id"] and repr(other["value"]) == repr(row["value"])
                        if same:
                            return job, place, other
        raise ValueError("S6 had no equal row to substitute")

    for kind in (lambda r: r["unit"] == "mm", lambda r: r["unit"] == "count"):
        job, place, other = zero(kind)
        trial(job, place, substitution, published=[binding.published(other)])
    job = jobs[0]
    place, row = next((p, r) for p, r in enumerate(job.actual[-1]["values"]) if len(r["published"]) == 1)
    other = next(r for group in job.outputs[-1].rows.values() for r in group
                 if r["unit"] == row["published"][0]["unit"] and r["value"] not in (0, row["value"]))
    trial(job, place, substitution, published=[binding.published(other)])
    trial(job, place, "value from another row", value=other["value"])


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
    if pkg == "rt_a3_s6":
        s6_evidence(inputs, jobs)
        s6_controls(inputs, jobs)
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
