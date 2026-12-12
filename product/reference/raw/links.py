"""Relate the two refusal populations without manufacturing a solver call."""
from collections import defaultdict
from copy import deepcopy
import json
import subprocess

from ..archive import DATA, encode, identity, inventory, lines


def paired_inputs(data=DATA, serializer=None):
    """Compare only to real, separately captured typed inputs refused on replay."""
    typed = {r["id"] for r in inventory(data) if r.get("reason") == "runner refusal"}
    inputs = {r["id"]: r["input"] for r in lines(data / "inputs.jsonl.gz")}
    raw, callers = {}, defaultdict(set)
    for event in lines(data / "calls.jsonl.gz"):
        site = tuple(event[k] for k in ("binary", "test", "python", "mode"))
        key = event["request"]
        if key is None:
            raw[event["input"]] = inputs[event["input"]]
            callers[event["input"]].add(site)
        elif key in typed and event["entry"] == "typed":
            callers[key].add(site)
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
            if not callers[key] or callers[key] != callers[other]:
                raise ValueError(f"different callers or modes for {key} and {other}")
            result[key] = other
    if len(result) != 5 or len(set(result.values())) != len(result):
        raise ValueError(f"changed overlap between refusal populations: {result}")
    return result


def _defaults(value):
    # In each of the five overlaps the historical reader fills only these
    # four empty lists. Check complete input identity with no fuzzy matching.
    raw = deepcopy(value)
    model = raw["model"]
    for key in ("sections", "spectra", "condition_sets"):
        model.setdefault(key, [])
    for material in model.get("materials", []):
        material.setdefault("temperature_points", [])
    return raw


def check_links(links, data=DATA):
    if paired_inputs(data) != links:
        raise ValueError("lost or mispaired raw refusal")
