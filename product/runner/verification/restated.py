"""Hold a reply whose numerical messages became short to the reports the base printed whole.

The base prints every equation of its two reports. Derive the short text from them here, without the
solver, and require every other byte to stay. A source receipt charges for the messages and seals the
reply, so derive its four dependent fields too. Remove this once the base prints the short text.
"""
from decimal import Decimal
from hashlib import sha256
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


def canonical(value):
    """RFC 8785, as the receipt hashes it. Python and the product choose the same shortest digits."""
    if isinstance(value, dict):
        items = sorted(value.items(), key=lambda item: item[0].encode("utf-16-be"))
        return "{" + ",".join(f"{canonical(k)}:{canonical(v)}" for k, v in items) + "}"
    if isinstance(value, list):
        return "[" + ",".join(map(canonical, value)) + "]"
    if not isinstance(value, float):
        return json.dumps(value, ensure_ascii=False)
    if value == 0:
        return "0"
    sign, digits, power = Decimal(repr(value)).normalize().as_tuple()
    digits, point = "".join(map(str, digits)), len(digits) + power
    if len(digits) <= point <= 21:
        text = digits.ljust(point, "0")
    elif 0 < point <= 21:
        text = f"{digits[:point]}.{digits[point:]}"
    elif -6 < point <= 0:
        text = f"0.{'0' * -point}{digits}"
    else:
        text = digits[0] + ("." + digits[1:] if digits[1:] else "") + f"e{point - 1:+d}"
    return "-" * sign + text


def digest(domain, payload):
    return sha256(canonical(dict(domain=domain, payload=payload)).encode()).hexdigest()


def sealed(reply):
    """The publication and receipt hashes of one reply that carries a source receipt."""
    publication = {k: v for k, v in reply.items() if k != "source_block_recovery"}
    body = dict(reply["source_block_recovery"]["body"], publication_sha256=digest("source_blocks_publication_v1", publication))
    return body["publication_sha256"], digest("source_blocks_receipt_v1", body)


def replies(value):
    if isinstance(value, dict):
        if value.get("source_block_recovery"):
            yield value
        value = list(value.values())
    for item in value if isinstance(value, list) else ():
        yield from replies(item)


def receipts(text, before, what):
    """Reseal each receipt around the short text, after reproducing the hashes the base recorded."""
    for old, new in zip(replies(before), replies(json.loads(text)), strict=True):
        receipt = old["source_block_recovery"]
        recorded = receipt["body"]["publication_sha256"], receipt["receipt_sha256"]
        require(sealed(old) == recorded, what + " has a receipt that does not follow from its reply")
        saved = sum(len(a["message"].encode()) - len(b["message"].encode())
                    for a, b in zip(old["diagnostics"], new["diagnostics"], strict=True))
        work = new["source_block_recovery"]["body"]["invocation_work"]
        written = json.dumps(work, separators=(",", ":"))
        for name in ("charged", "publication_charged"):
            work[name] -= 12 * saved
        changes = [(written, json.dumps(work, separators=(",", ":"))), *zip(recorded, sealed(new), strict=True)]
        for wrote, writes in changes:
            require(text.count(wrote) == 1, what + " states a receipt field more than once")
            text = text.replace(wrote, writes)
    return text


def same(request, before, after, what):
    if before == after:
        return
    nodes = [n["id"] for n in request["model"].get("nodes", [])]
    text, changed = before.decode(), 0
    whole = json.loads(before)
    for old in set(reports(whole)):
        new = message(old, nodes)
        if new != old:
            require("Report {" not in new, what + " kept a whole report")
            text = text.replace(json.dumps(old, ensure_ascii=False), json.dumps(new, ensure_ascii=False))
            changed += 1
    require(changed, what + " changed")
    if '"source_block_recovery":{' in text:
        text = receipts(text, whole, what)
    replay.same(text.encode(), after, what)
