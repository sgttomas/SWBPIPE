"""Hold the warning about condition values that did not act to the request itself.

Derive each warning here, without the solver, and add it to the base's reply. The head's reply must
then be the same, byte for byte. Remove this once the base gives the warning.
"""
from decimal import Decimal
from hashlib import sha256
import json

from .expected.population import require

CODE = "OPERATING_CONDITION_VALUES_NOT_USED"
# Why: A pound-force is 4.4482216152605 N and an inch 0.0254 m, rounded as the product rounds them.
PSI = 4.4482216152605 / 0.00064516
PASCALS = {"Pa": 1.0, "kPa": 1e3, "MPa": 1e6, "GPa": 1e9, "bar": 1e5, "psi": PSI, "ksi": 1e3 * PSI}
SAME = 1e-12
NAMED = 10


def pascals(quantity):
    return float(quantity["value"]) * PASCALS[quantity["unit"]]


def equal(a, b):
    """Two pressures are the same when they agree to a part in 1e12 of the larger."""
    return None not in (a, b) and abs(a - b) <= SAME * max(abs(a), abs(b))


def clip(name):
    """A long name is cut to 64 bytes, as the support-law message cuts it."""
    raw = name.encode()
    return name if len(raw) <= 64 else raw[:61].decode(errors="ignore") + "..."


def named(texts, chosen):
    """The chosen cases by name and the others by number: one limit holds for the whole warning."""
    shown = [text for case, text in texts.items() if case in chosen]
    more, cases = len(texts) - len(shown), "load case" + "s" * (len(texts) != 1)
    return f"{cases} " + ", ".join(shown) + f" and {more} more" * (more > 0) if shown else f"{more} {cases}"


def places(cases, held, chosen):
    return named({case: f"`{clip(case)}` (" + (f"pipe `{clip(pipes[0])}`" if len(pipes) == 1 else f"{len(pipes)} of {held} pipes") + ")"
                  for case, pipes in cases.items()}, chosen)


def on(count):
    return f"on {count} pipe" + "s" * (count != 1)


def replaced(components):
    """The joint that takes the place of each pipe it replaces."""
    joints = {c["id"]: c["objective_connector"].get("topology") or {} for c in components if c.get("objective_connector")}
    return {topology["span_ref"]: joint for joint, topology in joints.items() if "span_ref" in topology}


def unpressed(case, held, joints):
    """The pipes that hold the pressure in the condition and do not get it from the case's regions."""
    acting = {}
    for region in case.get("pressure_regions") or []:
        for part in (region.get("member_pipe_ids") or []) + (region.get("member_connector_ids") or []):
            acting.setdefault(part, pascals(region["pressure"]) if region.get("pressure") else None)
    return [pipe for pipe, pressure in held.items() if not equal(acting.get(pipe, acting.get(joints.get(pipe), 0)), pressure)]


def generated(load):
    try:
        return "generated_payload" in json.loads(load.get("provenance") or "null")
    except (TypeError, ValueError):
        return False


def unfilled(case, held, joints, components):
    """The pipes whose contents a test case leaves out: contents enter only its own generated self-weight.

    A pipe replaced by a joint has none, and a valve or flange brings the whole weight of its body.
    """
    size = lambda text: len(text.encode())
    weights = {load["id"] for load in case.get("primitive_loads") or [] if generated(load)} if case.get("test_condition") else set()
    own = f"load:self-weight:{size(case['id'])}:{case['id']}:"
    applied = [load["id"] for load in case.get("primitive_loads") or []]
    if case.get("analysis_state"):
        applied = [source["source_ref"] for source in case["analysis_state"]["load_sources"] if source["source_ref"] in applied]
    bodies = {c["geometry"]["rigid_pipe_ref"] for c in components if (c.get("geometry") or {}).get("rigid_pipe_ref")
              and any(i.startswith(f"{own}component:{size(c['id'])}:{c['id']}:force:") for i in applied)}
    return [p for p in held if p not in joints and p not in bodies and f"{own}{size(p)}:{p}" not in weights]


def expected(request):
    model = request["model"]
    sets = {s["id"]: {c["key"]: c for c in s.get("conditions") or []} for s in model.get("condition_sets") or []}
    cases = {c["id"]: c for c in model["load_cases"]}
    components = model.get("components") or []
    joints = replaced(components)
    use = lambda name, key: [i for i, c in cases.items() if (c.get("condition_use") or {}).get(name) == key]
    found = []
    for key in sorted({key for conditions in sets.values() for key in conditions}):
        holding = {p["id"]: sets[p["condition_set_ref"]][key] for p in model["pipe_segments"]
                   if key in sets.get(p.get("condition_set_ref"), ())}
        temperature, contents, pressure = ({p: c[name] for p, c in holding.items() if c.get(name)}
                                           for name in ("temperature", "contents_density", "pressure"))
        heated, filled = use("temperature", key), use("contents_density", key)
        users = [i for i in cases if i in heated or i in filled]
        pressure = {p: pascals(q) for p, q in pressure.items()}
        gaps = {i: unpressed(c, pressure, joints) for i, c in cases.items()}
        dry = {i: gap for i in filled if (gap := unfilled(cases[i], contents, joints, components))}
        slack = {i: gaps[i] for i in users if gaps[i]}
        # Why: The cases that miss a value come before those that only use one.
        chosen = sorted(users, key=lambda i: i not in dry and i not in slack)[:NAMED]
        parts, entries = [], []
        if temperature and not heated:
            parts.append(f"Its temperature ({on(len(temperature))}) acts in no load case.")
            entries.append("a temperature load with the change from the installation temperature")
        if contents and not filled:
            parts.append(f"Its contents density ({on(len(contents))}) acts in no load case.")
            entries.append("a distributed load with the weight of the contents")
        elif dry:
            parts.append(f"Its contents density does not act in {places(dry, len(contents), chosen)}.")
            entries.append("generated self-weight on the pipe")
        if slack or (pressure and all(gaps.values())):
            if slack:
                parts.append(f"Its pressure does not act in {places(slack, len(pressure), chosen)}.")
            elif len(pressure) == 1:
                parts.append(f"Its pressure (pipe `{clip(next(iter(pressure)))}`) acts in no load case.")
            else:
                parts.append(f"No load case applies its pressure on all {len(pressure)} pipes that hold it.")
            entries.append("a pressure region with the same pressure")
        if not parts:
            continue
        text = f"Some values of operating condition `{clip(key)}` did not act."
        for who, value in ((heated, "temperature"), ([i for i in filled if i not in dry], "contents density")):
            if who:
                text += f" Its {value} is used in {named({i: f'`{clip(i)}`' for i in who}, chosen)}."
        text += (f" {' '.join(parts)} A load case takes such a value from an entry of its own: {', '.join(entries)}. "
                 "If the case already has an equal entry, do not add another.")
        found.append(dict(id=f"diagnostic:operating-condition:not-used:{len(key.encode())}:{key}", code=CODE, severity="warning",
                          message=text, source="core/product_physics", affected_refs=[key, *(i for i in users if i in chosen)]))
    return found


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


def envelope(reply):
    """The solve in a reply, from the typed entry or beside the admission of the value entry."""
    if isinstance(reply, list):
        reply = reply[1].get("Ok")
    return reply if isinstance(reply, dict) and reply.get("status", {}).get("mechanics") == "MECHANICS_SOLVED" else None


def warned(request, reply, what):
    """The base's reply with the warnings its request calls for, as the last findings of a solved result."""
    solve = envelope(json.loads(reply)) if request.get("model", {}).get("condition_sets") else None
    # Why: A base with the warnings is compared as it is.
    if not solve or any(finding["code"] == CODE for finding in solve["diagnostics"]):
        return reply
    wanted = expected(request)
    if not wanted:
        return reply
    text, last = reply.decode(), solve["diagnostics"][-1]
    write = lambda finding: json.dumps(finding, ensure_ascii=False, separators=(",", ":"))
    closed = [write(last) + "]" + after for after in (",\"", "}")]
    end, = [c for c in closed if text.count(c) == 1] or [None]
    require(end and sum(map(text.count, closed)) == 1, what + " has no single end of its findings")
    added = "".join("," + write(finding) for finding in wanted)
    text = text.replace(end, write(last) + added + end[len(write(last)):])
    if receipt := solve.get("source_block_recovery"):
        recorded = receipt["body"]["publication_sha256"], receipt["receipt_sha256"]
        require(sealed(solve) == recorded, what + " has a receipt that does not follow from its reply")
        for old, new in zip(recorded, sealed(envelope(json.loads(text))), strict=True):
            require(text.count(old) == 1, what + " repeats a receipt's hash")
            text = text.replace(old, new)
    return text.encode()
