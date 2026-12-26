"""Examine six assigned request groups and their independent source families."""

from collections import Counter

from .. import live
from ..live import pairs
from . import generation, hydro, identities, rs, t3
from .system_common import NAMES, ref, require, validate_population

OBLIGATIONS = {
    "RS/static": (105, 46565),
    "RS/material": (32, 9600),
    "RS/generated": (4, 113),
    "RS/algebra": (18, 64194),
    "hydrostatic_test": (42, 5653),
    "t3/G1": (124, 8869),
    "t3/none": (42, 3327),
}


def supplements(refs):
    full = refs["full"]
    arr = refs["arr"]
    require(full["key_values"] == arr["key_values"], "arrangement weights")
    for source in (refs["ce"]["key_values"], refs["ope"]["eq1_eq2"]["key_values"]):
        for name, entry in source.items():
            require(entry == full["key_values"]["operating"][name], ("RS binding", name))
    old = ref("reference_system_generated_loads")
    current = refs["gen"]
    for name, work in current["cases"].items():
        require(work["generated_loads"] == old["cases"][name]["generated_loads"], name + " generated r1/r2")
        term = work["EQ-6"]["term"]
        pending = refs["pending"]["key_values"]["full"][name]
        record = full["EQ-6"]["combination:" + term]
        for k, v in [
            ("force_resultant_N", "support_action_force_N"),
            ("moment_resultant_about_origin_N_m", "support_action_moment_about_origin_N_m"),
        ]:
            require(
                work["EQ-6"]["expected_reaction_" + k]
                == pending["expected_" + term + "_reaction_" + k]
                == record[v],
                name + " EQ6",
            )


def controls(exp, *observations):
    new = observations[-1]
    require(live.judge(exp, *observations[:-1], new).passed, "control must start clean")
    require(exp["values"], "control source empty")
    key = exp["values"][0]["id"]
    dropped = dict(new, values=[r for r in new["values"] if r["id"] != key])
    omission = live.judge(exp, *observations[:-1], dropped)
    require(not omission.passed and key + " missing" in omission.head.issues, "accepted missing " + key)
    wrong = dict(exp, values=[dict(v) for v in exp["values"]])
    wrong["values"][0]["value"] = float(exp["values"][0]["value"]) * 3 + 1e6
    require(not live.judge(wrong, *observations).passed, "accepted perturbed source " + key)
    changed = dict(new, values=[dict(v) for v in new["values"]])
    changed["values"][0]["value"] = 3 * new["values"][0]["value"] + 1e6
    require(not live.judge(exp, *observations[:-1], changed).passed, "accepted perturbed output " + key)
    require(
        not live.judge(exp, *observations[:-1], dict(new, states={"extra": "active"})).passed,
        "accepted different states",
    )
    require(
        not live.judge(exp, *observations[:-1], dict(new, case="missing")).passed,
        "accepted case substitution",
    )


def check_missing_hydrostatic_model():
    sample = next(pairs({"hydrostatic_test"}))
    try:
        list(validate_population({"hydrostatic_test"}, [sample]))
    except ValueError as e:
        require("missing requests" in str(e), str(e))
    else:
        raise ValueError("accepted missing model")


def check(*, reporter=None, negatives=True, check_case=identities.held_case):

    tables = rs.tables()
    supplements(tables)
    h = ref("hydrostatic_test")
    table = {c["id"]: c for c in h["cases"]}
    require(len(table) == 14 and sum(len(c["rows"]) for c in table.values()) == 232, "hydrostatic population")
    rows = ref("t3_r1/REFERENCES")["cases"]
    counters = Counter()
    by_name = Counter()
    held = Counter()
    audited = set()
    claims = []
    unmatched = []
    state_parity = []

    def collect(name, item, result):
        exp, observations = result
        change = live.compare(name, exp, *observations)
        count = len(exp["values"])
        require(all(len(r["values"]) == count for r in observations), (name, item["id"], "row count"))
        if negatives and name not in audited and change.passed:
            controls(exp, *observations)
            audited.add(name)
        counters[name + "/checks"] += 1
        counters[name + "/values"] += count
        if reporter:
            reporter(item, exp, *observations, change)
        if not all(r.passed for r in live.reports(change)):
            claims.append(
                (
                    item["id"],
                    exp["reference"],
                    exp["case"],
                    *(len(r.failures) for r in live.reports(change)),
                    change.passed,
                )
            )

    for r, envs in validate_population(NAMES, pairs(NAMES)):
        (package,) = r["packages"]
        by_name[package] += 1
        counters["requests"] += 1
        counters["cases"] += len(r["request"]["model"]["load_cases"])
        if package == "t3_r1":
            note = t3.control_reason(r)
            if note:
                unmatched.append((r["id"], note))
                continue
            for row in t3.cases(r, envs, rows):
                collect("t3/" + r["group"], r, row)
        elif package == "hydrostatic_test":
            for case, result in hydro.cases(r, envs, table):
                held[case] += 1
                collect(package, r, result)
        else:
            for result in rs.measure(r, envs, tables):
                exp = result[0]
                if envs[0].states[exp["case"]]:
                    state_parity.append((r["id"], exp["case"], envs[0].states[exp["case"]]))
                collect("RS/static", r, result)
            if len(r["request"]["model"]["load_cases"]) > 1:
                for result in identities.material(r, envs, tables):
                    collect("RS/material", r, result)
                for result in identities.combo(r, envs, tables, check_case=check_case):
                    collect("RS/algebra", r, result)
            if package == "reference_system_full":
                for result in generation.check(r, envs, tables):
                    collect("RS/generated", r, result)
    require(set(held) >= table.keys(), "hydrostatic cases missing")
    require(counters["requests"] == 215 and counters["cases"] == 298, "request population")
    require(
        by_name
        == Counter(
            {
                "t3_r1": 170,
                "hydrostatic_test": 28,
                "reference_system": 10,
                "reference_system_arrangement": 5,
                "reference_system_full": 1,
                "fixtures/reference_system": 1,
            }
        ),
        by_name,
    )
    require(len(unmatched) == 5, "different secondary variants")
    for name, (count, values) in OBLIGATIONS.items():
        require(
            counters[name + "/checks"] == count and counters[name + "/values"] == values,
            name + " lost or duplicated comparison",
        )
    if negatives:
        require(len(audited) == 7, audited)
        check_missing_hydrostatic_model()
    return dict(
        counts=dict(counters),
        packages=dict(by_name),
        changes=claims,
        non_reference_inputs=unmatched,
        **{
            (
                "nonlinear_state_sets_parity_only"
                if len(live.builds) == 2
                else "nonlinear_state_sets_without_independent_answers"
            ): state_parity
        },
        negative_families=sorted(audited),
        passed=not any(not row[-1] for row in claims),
    )
