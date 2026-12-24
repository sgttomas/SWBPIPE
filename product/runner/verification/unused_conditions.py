"""Hold the warning about condition values that no case applied to the request itself.

Derive each warning here, without the solver, and take it out of a reply. What is left must equal the
base's reply. Remove this once the base gives the warning.
"""
from fractions import Fraction
import json

from .expected.population import require

CODE = "OPERATING_CONDITION_VALUES_NOT_USED"
PASCALS = {"Pa": 1, "kPa": 1000, "MPa": 1000000}
NAMED = 10


def pascals(quantity):
    return Fraction(repr(float(quantity["value"]))) * PASCALS[quantity["unit"]]


def clip(name):
    """A long name is cut to 64 bytes, as the support-law message cuts it."""
    raw = name.encode()
    return name if len(raw) <= 64 else raw[:61].decode(errors="ignore") + "..."


def pipes(count):
    return f"on {count} pipe" + "s" * (count != 1)


def missing(case, held):
    """The pipes that hold the pressure in the condition and do not get it from the case's regions."""
    acting = {}
    for region in case.get("pressure_regions") or []:
        for pipe in region["member_pipe_ids"]:
            acting.setdefault(pipe, pascals(region["pressure"]))
    return [pipe for pipe, pressure in held.items() if acting.get(pipe, 0) != pressure]


def expected(request):
    model = request["model"]
    sets = {s["id"]: {c["key"]: c for c in s.get("conditions") or []} for s in model.get("condition_sets") or []}
    cases = [(c["id"], c.get("condition_use") or {}, c) for c in model["load_cases"]]
    found = []
    for key in dict.fromkeys(key for conditions in sets.values() for key in conditions):
        held = {p["id"]: sets[p["condition_set_ref"]][key] for p in model["pipe_segments"]
                if key in sets.get(p.get("condition_set_ref"), ())}
        having = {name: [p for p, c in held.items() if c.get(name)] for name in ("temperature", "contents_density", "pressure")}
        taking = {name: [i for i, use, _ in cases if use.get(name) == key] for name in ("temperature", "contents_density")}
        parts = []
        for name, words, advice in (
                ("temperature", "temperature", "To apply one, enter the change from the installation temperature as a temperature load in the load case."),
                ("contents_density", "contents density", "To include the weight of the contents, enter it as a distributed load in the load case.")):
            if having[name] and not taking[name]:
                parts.append(f"No load case took its {words} ({pipes(len(having[name]))}). {advice}")
        pressure = {p: pascals(held[p]["pressure"]) for p in having["pressure"]}
        users = {i for ids in taking.values() for i in ids}
        gaps = {i: missing(case, pressure) for i, _, case in cases}
        without = [i for i in gaps if i in users and gaps[i]]
        named = without[:NAMED]
        if without or (pressure and all(gaps.values())):
            only = len(pressure) == 1
            start = "No load case applied its pressure " + (f"(pipe `{clip(next(iter(pressure)))}`)." if only else
                                                            f"on all {len(pressure)} pipes that hold it.")
            if without:
                rest = f" and {len(without) - NAMED} more" if len(without) > NAMED else ""
                where = {i: f"pipe `{clip(gaps[i][0])}`" if len(gaps[i]) == 1 else f"{len(gaps[i])} of {len(pressure)} pipes" for i in named}
                start = (f"Its pressure was not applied in load case{'s' * (len(without) > 1)} "
                         + ", ".join(f"`{clip(i)}` ({where[i]})" for i in named) + rest + ", which used the condition's other values.")
            parts.append(start + " To apply it, enter the same pressure in a pressure region that the load case lists.")
        if parts:
            found.append(dict(id=f"diagnostic:operating-condition:{key.replace(':', '-')}:not-used", code=CODE, severity="warning",
                              message=f"Operating condition `{clip(key)}` holds values that are not in these results. " + " ".join(parts),
                              affected_refs=[key, *named]))
    return found


def lists(value):
    """Every list of findings in a reply, with the envelope that holds it, if any."""
    if isinstance(value, dict):
        if isinstance(value.get("diagnostics"), list):
            yield value["diagnostics"], value
        value = [v for k, v in value.items() if k != "diagnostics"]
    if isinstance(value, list):
        if value and all(isinstance(v, dict) and "severity" in v for v in value):
            yield value, None
        for item in value:
            yield from lists(item)


def without(request, reply, what):
    """The reply less its derived warnings. A solved reply must hold each of them once."""
    wanted = expected(request) if request.get("model", {}).get("condition_sets") else []
    text = reply.decode()
    if not wanted:
        require(CODE not in text, what + " warns of a condition value without cause")
        return reply
    spelled = set()
    for findings, envelope in lists(json.loads(reply)):
        stated = [d for d in findings if d["code"] == CODE]
        fields = [{k: d[k] for k in wanted[0]} for d in stated]
        if stated or (envelope and envelope["status"]["mechanics"] == "MECHANICS_SOLVED"):
            require(fields == wanted, what + " does not name the condition values it left out")
        spelled.update(json.dumps(d, ensure_ascii=False, separators=(",", ":")) for d in stated)
    for one in spelled:
        text = text.replace("," + one, "").replace(one + ",", "").replace(one, "")
    require(CODE not in text, what + " spells a warning in another way")
    return text.encode()
