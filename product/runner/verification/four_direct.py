"""Read the product on the direct cases whose previous expectations use D-4."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from .expected import annular, generated_frames, live, plane_factors, supplemental
from .expected.current import evaluate
from .expected.population import require
from .expected.support import contact, snubber


def contact_trials():
    rows = []
    for name in (contact.LIFT, contact.GAP):
        source = contact.read(name)
        for case in source["cases"]:
            body = contact.request(name, source, case, False)
            for mode in annular.MODES:
                answers = contact.answers(body, mode, True)
                expected, actual = contact.measurements(name, case, body, answers)
                decision = evaluate(expected, *actual).head
                require(decision.passed, f"{name} {case['id']} {mode} {decision.failures}")
                rows.append(dict(name=name, case=case["id"], mode=mode, assertion=case["assertion"],
                                 measurements=len(decision.measurements), states=answers[0].states))
    require(len(rows) == 28 and sum(r["measurements"] for r in rows) == 894, "missing dry contacts")
    return rows


def check(tool):
    """The other direct inputs already use product solves in the full expected-value reader."""
    os.chdir(tool.root)
    with TemporaryDirectory() as folder:
        live.start((tool,), None, Path(folder))
        trials = supplemental.Trials()
        return dict(contact=contact_trials(), annular=annular.check(annular.inventory(), product_route=True),
                    generated=generated_frames.check(trials, product_route=True), snubber=snubber.check(trials),
                    runs=list(trials.runs.values()), unequal_factors=plane_factors.check(tool))


def reconcile(before, after):
    annular.reconcile(before["annular"], after["annular"], True)
    require(before["contact"] == after["contact"], "changed undeclared contact coverage or state")
    for side in (before, after):
        runs = side["runs"]
        require(len(runs) == len({(r["name"], r["mode"]) for r in runs}) == 744, "direct trial omitted")
    require(before["runs"] == after["runs"], "direct frame or snubber control changed")
