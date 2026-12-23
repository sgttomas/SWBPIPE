"""Hold a reply whose numerical messages became short to the reports the base printed whole.

The base prints every equation of its two reports. Derive the short text from them here, without the
solver, and require every other byte to stay. Remove this once the base prints the short text.
"""
import json
import re

from . import replay
from .expected.population import require

ROW = re.compile(r"ResidualRow \{ global_dof: (\d+),[^}]*? guarded_ratio: ([^,]+), target: ([^,]+), passed")
CHECKED = re.compile(r"(M03-INTEGRITY-v1) represented original-equation structural evidence for load case (.+?): "
                     r"(StructuralReport \{.*?)\. (?:The contribution audit|M03-PRODUCT)(.*?)"
                     r"No certified inertia, .*? qualification is claimed\.", re.DOTALL)
EXACT = re.compile(r"(Load case .+?) selected represented-exact-ratio global .*?Ordinary structural precondition: (.*); "
                   r"selected-public-displacement equilibrium: (.*)", re.DOTALL)
UNPROVEN = re.compile(r"(Load case .+?) retains source-bound ordinary .*? is unavailable \((.*?)\)\. Ordinary original-system "
                      r".*?Ordinary structural report: (.*); ordinary selected-state equilibrium: (.*)", re.DOTALL)
LIMIT = ("These checks do not show how accurate the results are, or that any pipe, component or stress is acceptable.")
INSPECT = "Use the results of this case for inspection only."


def number(text):
    lead, power = f"{float(text):.2e}".split("e")
    return f"{lead}e{int(power)}"


def largest(text, nodes):
    rows = [(int(dof), ratio, target) for dof, ratio, target in ROW.findall(text)]
    if not rows:
        return "no free equation"
    dof, ratio, target = max(rows, key=lambda r: float(r[1]) / float(r[2]) if float(r[2]) > 0 else float(r[1]))
    return f"largest residual ratio {number(ratio)} at {nodes[dof // 6]}:{('UX', 'UY', 'UZ', 'RX', 'RY', 'RZ')[dof % 6]}, allowed {number(target)}"


def figures(report, equilibrium, nodes):
    quality, = re.findall(r"quality: (\w+),", report)
    estimate, = re.findall(r"reciprocal_condition_estimate: ([^,]+),", report)
    steps, = re.findall(r"refinement_attempts: (\d+),", report)
    text = (f"Structural solve quality: {quality}. Reciprocal condition estimate: {estimate}, sensitive below 1.49e-8. "
            f"Equations: {largest(report, nodes)}. Refinement steps: {steps}.")
    if "ProductEquilibriumReport {" in equilibrium:
        text += f" Equilibrium in the final support states: {largest(equilibrium, nodes)}."
    return text


def message(text, nodes):
    """The short form of one message, with anything the solver added before or after it."""
    text = CHECKED.sub(lambda m: f"{m[1]} numerical checks of load case {m[2]}. {figures(m[3], m[4], nodes)} {LIMIT}", text)
    text = EXACT.sub(lambda m: f"{m[1]} has a gap support whose open or closed state was decided by an exact comparison. "
                     "Displacements and support reactions follow that comparison. Member forces are recovered from the rounded "
                     f"displacements, so their accuracy is not established. {INSPECT} {figures(m[2], m[3], nodes)}", text)
    return UNPROVEN.sub(lambda m: f"{m[1]} has a gap support whose open or closed state could not be confirmed by an exact "
                        f"comparison ({m[2]}). The ordinary checks of equilibrium, support states, contact and sliding passed. "
                        f"{INSPECT} {figures(m[3], m[4], nodes)}", text)


def reports(value):
    if isinstance(value, dict):
        if str(value.get("id", "")).startswith("diagnostic:numerical-integrity:"):
            yield value["message"]
        value = list(value.values())
    for item in value if isinstance(value, list) else ():
        yield from reports(item)


def same(request, before, after, what):
    if before == after:
        return
    nodes = [n["id"] for n in request["model"].get("nodes", [])]
    text, changed = before.decode(), 0
    for old in set(reports(json.loads(before))):
        new = message(old, nodes)
        if new != old:
            require("Report {" not in new, what + " kept a whole report")
            text = text.replace(json.dumps(old, ensure_ascii=False), json.dumps(new, ensure_ascii=False))
            changed += 1
    require(changed, what + " changed")
    replay.same(text.encode(), after, what)
