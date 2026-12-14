"""Compare the seven nonlinear-support reference families and check denominator loss."""

from collections import Counter, defaultdict
from copy import deepcopy

from product.reference.archive import DATA, inventory, lines
from product.reference.comparison import compare_change

from . import friction, kd5, rt, shared, skew
from .base import NAMES, model

EXPECTED = {
    NAMES[0]: (1118, 21928, 3440, 0, 624),
    NAMES[1]: (33, 544, 0, 7, 0),
    NAMES[2]: (37, 3901, 37, 3, 0),
    NAMES[3]: (56, 3210, 56, 20, 0),
    NAMES[4]: (10, 1068, 10, 3, 0),
    NAMES[5]: (19, 728, 38, 0, 0),
    NAMES[6]: (12, 108, 24, 0, 0),
}


def enforce_population(name, counts):
    actual = tuple(
        (counts[k] for k in ("comparisons", "measurements", "states", "variants", "range_endpoints"))
    )
    if actual != EXPECTED[name]:
        raise ValueError(("wrong reference population", name, actual, EXPECTED[name]))


from functools import lru_cache

POPULATION = dict(
    zip(NAMES, [(1118, 1118), (36, 37), (34, 40), (58, 76), (11, 13), (18, 18), (6, 12)], strict=True)
)


def population():
    input_rows = {p: [] for p in NAMES}
    for r in inventory():
        if r.get("group"):
            for p in set(NAMES).intersection(r["packages"]):
                input_rows[p].append(r)
    for p, (n, total) in POPULATION.items():
        q = input_rows[p]
        if (
            len(q) != n
            or len(set((r["id"] for r in q))) != n
            or sum((len(model(i)["load_cases"]) for i in q)) != total
        ):
            raise ValueError(f"{p} changed solved population")
    return input_rows


@lru_cache
def calls():
    users = defaultdict(set)
    for r in lines(DATA / "calls.jsonl.gz"):
        if set(r["packages"]).intersection(NAMES):
            users[r["request"]].add(r["python"] or r["test"])
    return users


def reader_only(key, case, reason):
    users = calls()[key]
    permitted = {
        "altered gap reference loads": ("inactive_residuals_support_nodes_and_standings",),
        "axis scaling or altered boundary conditions": (
            "a_skewed_restraint_counts_in_the_checks_as_in_the_solve",
            "the_checks_are_the_solves_leading_diagnostics",
            "the_solve_input_checks_agree_with_the_solve",
            "power_of_two_rescaled_directions_publish_their_twins_rows_bit_for_bit",
            "the_combinations_reader_fixture_is_the_product_output",
        ),
        "changed support population": (
            "kd5_twin_section_constants_differ_from_pf_in_the_last_place",
            "the_k1_bound_refuses_its_controls",
        ),
        "wall perturbation": ("the_k1_bound_refuses_its_controls",),
        "changed loads": ("the_k1_bound_refuses_its_controls",),
        "gap instead of one-way": (
            "every_kd5_control_twin_is_within_the_k1_bound",
            "kd5_twin_section_constants_differ_from_pf_in_the_last_place",
            "gap_cases_keep_their_recovery_basis_branch",
            "every_kd5_control_keeps_its_states_counts_and_standing_on_its_exact_twin",
            "the_k1_bound_refuses_its_controls",
        ),
    }[reason]
    if not users or not all((any((k in user for k in permitted)) for user in users)):
        raise ValueError(("review altered variant", key, case, users))
    return sorted(users)


def expected_keys(rows, p):
    keys = {(i["id"], c["id"]) for i in rows[p] for c in model(i)["load_cases"]}
    extra = [
        r
        for r in inventory()
        if p in r["packages"]
        and (not r.get("group"))
        and (r.get("reason") == "dense only" or r.get("typed") == "MECHANICS_SOLVED")
    ]
    for i in extra:
        keys.update(((i["id"], c["id"]) for c in model(i)["load_cases"]))
    return keys


def reconcile(want, seen):
    if len(seen) != len(set(seen)) or want != set(seen):
        raise ValueError("duplicate, extra or missing expected case")


def negative(case):
    if not case.seen:
        raise ValueError("empty mutation subject")
    if not compare_change(case.expect, *case.actual).passed:
        raise ValueError("unmodified control failed")
    for mode in ("case", "row", "unit", "value", "states"):
        actual = deepcopy(case.actual[1])
        if mode == "case":
            actual = None
        if mode == "row":
            actual["values"] = []
        if mode == "unit":
            for v in actual["values"]:
                v["unit"] = "invalid"
        if mode == "value":
            for v in actual["values"]:
                v["value"] = 1e16
        if mode == "states":
            actual["states"]["unlisted"] = "active"
        if compare_change(case.expect, case.actual[0], actual).passed:
            raise ValueError(f"{mode} mutation survived {case.ref}")


def execute():
    rows = population()
    sources = [
        (NAMES[0:1], lambda q, u: shared.cases(q)),
        (NAMES[1:2], skew.cases),
        (NAMES[2:3], rt.cases),
        (NAMES[3:5], kd5.cases),
        (NAMES[5:6], lambda q, u: friction.one_way_cases(q)),
        (NAMES[6:7], lambda q, u: friction.demo_cases(q)),
    ]
    statistics = defaultdict(Counter)
    unscored = []
    details = []
    failures = []
    peaks = {}
    for group, mapper in sources:
        targets = [r for p in group for r in rows[p]]
        family = {r["id"]: p for p in group for r in rows[p]}
        seen = defaultdict(list)
        omitted = []
        tested_ranges = False
        for case in mapper(targets, omitted):
            k = case.input["id"]
            p = family.get(k, group[0])
            seen[p].append((k, case.base["case"]))
            change = case.verdict()
            for measured in change.head.measurements:
                if measured.allowance and measured.rule == "CON-02":
                    portion = float(measured.error / measured.allowance)
                    if p not in peaks or peaks[p][0] < portion:
                        peaks[p] = (portion, k, case.base["case"], case.ref, measured.result)
            if not change.base.passed or not change.passed:
                failures.append(
                    (
                        case.ref,
                        k,
                        case.base["case"],
                        str(change.base.failures[:1]),
                        str(change.head.failures[:1]),
                    )
                )
            c = statistics[p]
            c["comparisons"] += 1
            if case.upper:
                c["second_bounds"] += len(case.upper)
            if p == NAMES[0] and case.ref.endswith("/F-FF-BETWEEN-LOW") and (not tested_ranges):
                bad = deepcopy(case.actual[1])
                for v in bad["values"]:
                    if v["id"].startswith("support:friction-1/"):
                        v["value"] = 600
                    if v["id"].startswith("support:friction-2/"):
                        v["value"] = -3100
                if compare_change(case.expect, case.actual[0], bad).passed:
                    raise ValueError("out of range shares accepted")
                no_total = deepcopy(case.actual[1])
                no_total["values"] = [v for v in no_total["values"] if v["id"] != "sum"]
                if compare_change(case.expect, case.actual[0], no_total).passed:
                    raise ValueError("missing total accepted")
                impossible = deepcopy(case.actual[1])
                impossible["states"] = {s: "sliding" for s in impossible["states"]}
                if compare_change(case.expect, case.actual[0], impossible).passed:
                    raise ValueError("joint state attack survived")
                tested_ranges = True
                c["joint_adverse"] += 3
            c["measurements"] += len(change.head.measurements)
            c["states"] += len(case.actual[1]["states"])
            c["state_only"] += int(not case.seen)
            c["readings"] += len(case.expect.get("readings", []))
            c["range_endpoints"] += sum(
                (" low " in x.criterion or " high " in x.criterion for x in change.head.measurements)
            )
            if change.passed and case.seen and (not c["adverse"]):
                negative(case)
                c["adverse"] += 5
            details.append(
                (
                    p,
                    k,
                    case.base["case"],
                    case.ref,
                    len(change.head.measurements),
                    len(case.actual[1]["states"]),
                )
            )
        for k, c, reason in omitted:
            p = family[k]
            users = reader_only(k, c, reason)
            seen[p].append((k, c))
            statistics[p]["variants"] += 1
            unscored.append((p, k, c, reason, users))
        for p in group:
            want = expected_keys(rows, p)
            reconcile(want, seen[p])
            try:
                reconcile(want, seen[p][1:])
            except ValueError:
                statistics[p]["adverse"] += 1
            else:
                raise ValueError("omission went undetected")
            statistics[p]["request_ids"] = len({key for key, _ in seen[p]})
            if p == NAMES[0] and (not tested_ranges):
                raise ValueError("range control absent")
            enforce_population(p, statistics[p])
            thin = statistics[p].copy()
            thin["measurements"] -= 1
            try:
                enforce_population(p, thin)
            except ValueError:
                statistics[p]["adverse"] += 1
            else:
                raise ValueError("missing reference value accepted")
            print(p, dict(statistics[p]), flush=True)
    if failures:
        raise ValueError(failures[:6])
    return dict(statistics=statistics, unscored=unscored)
