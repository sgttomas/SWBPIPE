"""Keep partial measurements visible when an ordinary solve cannot supply a certified peak."""
import json
import os
from dataclasses import asdict

from product.reference.archive import inventory
from product.reference.comparison import compare_recorded
from .expected import components, live
from .expected.__main__ import dispatch
from .expected.fittings import check as fittings
from .expected.fittings.common import Compare
from .expected.population import require
from .expected.systems import check as systems
from .expected.systems.identities import held_case

MAXIMUM = "pipe_elastic_normal_stress_maximum_v2"
DIRECTIONAL = "curved_bend_directional_intensified_bending_maximum_v1"


class Arc(components.Case):
    absent_place = None

    def add(self, name, unit, value, observed, **extra):
        view, = self.views
        try:
            super().add(name, unit, value, observed, **extra)
        except (ValueError, TypeError, KeyError) as error:
            require(self.expected["values"][-1]["id"] == name, "missing peak expectation")
            if name.startswith("headline/"):
                tag = name.split("/")[1]
                summary = view.env["summary"]
                if tag == "preview_single_section":
                    tag = view.section(None, self.headline_pipe)
                field = "max_open_formula_stress" + ("_" + tag if tag else "")
                if summary.get(field) is not None:
                    raise
            elif name == self.absent_place:
                pipe, section, field, _ = name.split("/")
                basis = view.section(None if section == "preview_single_section" else section, pipe)
                case, = view.env["contract_evidence"]["exact_cases"]
                if any(r["pipe_id"] == pipe and r.get("section_basis", "") == basis and
                       (field == "pipe_stress_extrema" or "approximation" in r) for r in case.get(field, [])):
                    raise
                self.absent_place = None
            else:
                cause, = error.args
                if not (isinstance(cause, tuple) and len(cause) == 6 and cause[0] in (MAXIMUM, DIRECTIONAL)
                        and cause[-1] == 0):
                    raise
                kind, pipe, _, _, basis, _ = cause
                self.headline_pipe = pipe
                field = "pipe_stress_extrema" if kind == MAXIMUM else "intensified_measures"
                tag = name.split("/")[-1]
                self.absent_place = "/".join((pipe, "preview_single_section" if tag == "-" else basis, field, "place"))


class Reducer(Compare):
    def verify(self, adverse=False):
        result = super().verify(adverse=adverse)
        if self.pkg == "rt_a3_constant_effort" and self.label == "CE2" and adverse:
            actual, = self.actual
            published = {row["id"] for row in actual["values"]}
            missing = self.seen - published
            require({m.result for m in result.head.measurements} == published and
                    set(result.head.issues) == {key + " missing" for key in missing},
                    "CE2 surviving operand or missing peak not accounted for")
            first, *others = actual["values"]
            wrong = dict(first, value=first["value"] + max(1, abs(first["value"])) * 1e8)
            changed = live.judge(self.expected, dict(actual, values=[wrong, *others])).head
            require({m.result for m in changed.measurements if not m.passed} == {first["id"]} and
                    set(changed.issues) == set(result.head.issues), "CE2 operand error masked by missing peaks")
        return result

    def add(self, value, unit, *selector, key=None, read=None, **extra):
        try:
            super().add(value, unit, *selector, key=key, read=read, **extra)
        except ValueError as error:
            cause, = error.args
            if not (isinstance(cause, tuple) and len(cause) == 7 and cause[1] == MAXIMUM and cause[-1] == 0):
                raise
            require(len(self.actual) == 1, "two-sided peak measurement")


def component_readings():
    items = list(inventory())
    for name in [*components.CHECKS, "t4_i12_preload"]:
        components.sums(name)
    details, discrepancies = [], []
    for name in components.CHECKS:
        pairs = live.all_pairs({name})
        if components.CHECKS[name] not in (components.u4b, components.frozen, components.i8):
            components.check(name, items, pairs, details=details, discrepancies=discrepancies)
            continue
        seen, mapped, count, values = set(), set(), 0, 0
        for item, envelope in pairs:
            seen.add(item["id"])
            components.verify_publication(item, envelope)
            for case in components.CHECKS[name](name, item, [envelope], observe=Arc):
                mapped.add(item["id"])
                case.do()
                values += len(case.expected["values"])
                count += 1
        components.covered(name, seen, (len(mapped), count, values), components.scope(name, items))
    return details


def fitting_readings():
    tests = fittings.input_rows()
    details = {}
    for name in fittings.FAMILIES:
        if name not in ("rt_a3_reducer_2b", "rt_a3_constant_effort"):
            details[name] = fittings.run(name, tests)[0]
            continue
        fittings.digest(name)
        inputs = list(fittings.check_inputs(name, live.all_pairs({name})))
        base, extra = ((fittings.bind, fittings.additional) if name == "rt_a3_reducer_2b" else
                       (fittings.bind_ce, fittings.ce_controls))
        jobs = [*base(name, inputs, tests, observe=Reducer), *extra(name, inputs, tests, observe=Reducer)]
        fittings.population(name, jobs)
        for job in jobs:
            job.verify()
        details[name] = dict(requests=len(inputs), blocks=len(jobs))
    return details


def operands(record, actual, rows, *, difference):
    result = compare_recorded(record, actual)
    if result.passed:
        return held_case(record, actual, rows)
    held = {json.loads(row["id"])[-1] for row in record["values"] if row["required"]}
    require(record["rcond"] >= 1.5e-8 and {r["id"] for r in rows.values()} <= held, "unbound operand")
    live.report.issues.append(dict(request=record["request"], case=record["case"], entry="RS/algebra", difference=difference,
                                   reason="operand fails recorded comparison", contributing=sorted(r["id"] for r in rows.values()),
                                   failures=[m if isinstance(m, str) else asdict(m) for m in result.failures]))


def disabled(name, report, tools, inputs, work, prepared):
    if name == "loads":
        report.without_search = "p" in os.environ["SWBPIPE_OFF"]
    if name == "components":
        return component_readings()
    if name == "fittings":
        return fitting_readings()
    if name == "alternate":
        from functools import partial
        from .expected import alternate
        from .expected.fittings import supplement
        return alternate.check(fitting_reader=partial(supplement.check, observe=Reducer))
    if name == "systems":
        return systems.check(check_case=operands)
    if name == "combination":
        from .expected.combination import check, observe
        comparison = check.check(observe.probe(work), pairs=live.pairs, ordinary=True)
        return dict(counts=comparison.stats, uses=comparison.exercised, shared_actions=comparison.additional)
    return dispatch(name, report, tools, inputs, work, prepared)
