"""Hold a reply whose gap warning became short to the reports the base printed whole.

The base prints every equation of its two reports. Derive the short text from them here, without the
solver, and require every other byte to stay. Remove this once the base prints the short text.
"""
from collections import Counter
import json
import re

from . import replay, unused_conditions
from .expected.population import require
from .unused_conditions import clip

ROW = re.compile(r"ResidualRow \{ global_dof: (\d+),[^}]*? guarded_ratio: ([^,]+), target: ([^,]+), passed")
MARKS = (b"selected represented-exact-ratio global", b"retains source-bound ordinary binary64")
EXACT = re.compile(r"Load case (.+) selected represented-exact-ratio global .*?Ordinary structural precondition: (.*); "
                   r"selected-public-displacement equilibrium: (.*)", re.DOTALL)
UNPROVEN = re.compile(r"Load case (.+) retains source-bound ordinary .*? is unavailable \((.*?)\)\. Ordinary original-system "
                      r".*?Ordinary structural report: (.*); ordinary selected-state equilibrium: (.*)", re.DOTALL)
INSPECT = "Use the results of this case for inspection only."


def number(text):
    lead, power = f"{float(text):.2e}".split("e")
    return f"{lead}e{int(power)}"


def nearest(text, nodes):
    """The equation that uses most of its own allowance, which need not have the largest ratio."""
    rows = [(int(dof), ratio, target) for dof, ratio, target in ROW.findall(text)]
    if not rows:
        return "none, because no equation is free"
    dof, ratio, target = max(rows, key=lambda r: float(r[1]) / float(r[2]) if float(r[2]) > 0 else float(r[1]))
    return f"residual ratio {number(ratio)} of {number(target)} allowed, at {clip(nodes[dof // 6])}:{('UX', 'UY', 'UZ', 'RX', 'RY', 'RZ')[dof % 6]}"


def solve(report, nodes):
    quality, = re.findall(r"quality: (\w+),", report)
    estimate, = re.findall(r"reciprocal_condition_estimate: ([^,]+),", report)
    steps, = re.findall(r"refinement_attempts: (\d+),", report)
    return (f"Structural solve quality: {quality}. Reciprocal condition estimate: {estimate}, sensitive below 1.49e-8. "
            f"Equation nearest its allowance: {nearest(report, nodes)}. Refinement steps: {steps}.")


def balance(report, nodes):
    """The equilibrium sentence, and whatever the solver added after the report."""
    require(report.startswith("ProductEquilibriumReport {"), "a gap warning without its equilibrium report")
    depth = 0
    for at, letter in enumerate(report):
        depth += (letter == "{") - (letter == "}")
        if letter == "}" and not depth:
            break
    require(not depth, "an equilibrium report without an end")
    return f"Equilibrium in the final support states, equation nearest its allowance: {nearest(report[:at], nodes)}." + report[at + 1:]


def message(text, nodes):
    """The short form of one message, with anything the solver added before or after it."""
    text = EXACT.sub(lambda m: f"Load case {clip(m[1])} has a gap support whose open or closed state was decided by an exact comparison. "
                     "Displacements and support reactions follow that comparison. Member forces, moments and stresses are recovered "
                     f"from the rounded displacements, so their accuracy is not established. {INSPECT} Ordinary solve before that "
                     f"comparison: {solve(m[2], nodes)} Rounded displacements after it: {balance(m[3], nodes)}", text)
    return UNPROVEN.sub(lambda m: f"Load case {clip(m[1])} has a gap support whose open or closed state could not be confirmed by an "
                        f"exact comparison ({m[2]}). The ordinary checks of equilibrium, support states, contact and sliding passed. "
                        f"{INSPECT} {solve(m[3], nodes)} {balance(m[4], nodes)}", text)


def reports(value):
    """The numerical finding of each case, from the solves themselves and nowhere else in the reply."""
    if isinstance(value, dict):
        if isinstance(value.get("diagnostics"), list) and "results" in value:
            for finding in value["diagnostics"]:
                if str(finding.get("id", "")).startswith("diagnostic:numerical-integrity:"):
                    yield finding["message"]
        value = list(value.values())
    for item in value if isinstance(value, list) else ():
        yield from reports(item)


def same(request, before, after, what):
    """Require the product's reply to be the base's, with each whole gap report made short and each
    warning its request calls for."""
    require(after is not None, what + " gave no reply")
    after = unused_conditions.without(request, after, what)
    # Why: Once the base gives the warning, both sides hold it.
    if unused_conditions.CODE.encode() in before:
        before = unused_conditions.without(request, before, what + " at base")
    if any(mark in before for mark in MARKS):
        nodes = [n["id"] for n in request["model"]["nodes"]]
        text = before.decode()
        for old, count in Counter(reports(json.loads(before))).items():
            new = message(old, nodes)
            if new != old:
                written = json.dumps(old, ensure_ascii=False)
                # Why: The same words outside a case's own finding must not change with it.
                require(text.count(written) == count, what + " repeats a gap report outside its finding")
                text = text.replace(written, json.dumps(new, ensure_ascii=False))
        before = text.encode()
        require(not any(mark in before for mark in MARKS), what + " keeps a whole gap report")
    replay.same(before, after, what)
