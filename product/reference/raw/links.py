"""Relate the two refusal populations without manufacturing a solver call."""
from collections import Counter, defaultdict
from copy import deepcopy
import json
import subprocess

from ..archive import DATA, encode, identity, inventory, lines


def paired_inputs(data=DATA, serializer=None):
    """Compare only to real, separately captured typed inputs refused on replay."""
    typed = {r["id"] for r in inventory(data) if r.get("reason") == "runner refusal"}
    inputs = {r["id"]: r["input"] for r in lines(data / "inputs.jsonl.gz")}
    raw, callers = {}, defaultdict(Counter)
    for event in lines(data / "calls.jsonl.gz"):
        site = tuple(event[k] for k in ("binary", "test", "python", "mode"))
        key = event["request"]
        if key is None:
            raw[event["input"]] = inputs[event["input"]]
            callers[event["input"]][site] += 1
        elif key in typed and event["entry"] == "typed":
            callers[key][site] += 1
    if serializer:
        # This reads copies after capture. The original refusal remains
        # pre-parse and has no request, record or group assigned to it.
        output = subprocess.check_output([serializer], input=b"".join(encode(x) + b"\n" for x in raw.values()))
        parsed = map(json.loads, output.splitlines())
    else:
        parsed = map(_defaults, raw.values())
    result = {}
    for key, readback in zip(raw, parsed, strict=True):
        other = identity(readback)
        if other in typed:
            # Every raw attempt needs a typed counterpart from the same
            # test in the same mode. Three RF-CANCEL inputs also appear
            # separately in typed-only T4/T11 guard checks.
            if not callers[key] or callers[key] - callers[other]:
                raise ValueError(f"different callers or modes for {key} and {other}")
            result[key] = other
    if len(result) != 16 or len(set(result.values())) != len(result):
        raise ValueError(f"changed overlap between refusal populations: {result}")
    return result


def _defaults(value):
    # Reproduce only the historical reader's field-level conversions in
    # the overlapping population. Require the complete resulting identity.
    raw = deepcopy(value)
    model = raw["model"]
    for key in ("sections", "spectra", "condition_sets"):
        model.setdefault(key, [])
    for material in model.get("materials", []):
        material.setdefault("temperature_points", [])
    if model.get("project", {}).get("id", "").startswith("invented:t3-s11f:RF-CANCEL-"):
        model.setdefault("components", [])
        for case in model["load_cases"]:
            for ignored in ("label", "kind"):
                case.pop(ignored, None)
        for pipe in model["pipe_segments"]:
            for name, number in pipe.get("y_reference", {}).items():
                pipe["y_reference"][name] = float(number)
    return raw


def check_links(links, data=DATA):
    if paired_inputs(data) != links:
        raise ValueError("lost or mispaired raw refusal")
