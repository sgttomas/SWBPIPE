"""Exact compact JSON for the contact probes. Preserve the order of the Rust structs."""

import json
import math
import re
from decimal import Decimal

from ..contact_change import unique
from ..expected.population import require


def render(value):
    if isinstance(value, dict):
        return "{" + ",".join(render(k) + ":" + render(v) for k, v in value.items()) + "}"
    if isinstance(value, list):
        return "[" + ",".join(map(render, value)) + "]"
    if type(value) is float:
        require(math.isfinite(value), "nonfinite contact value")
        text = repr(value)
        if text.endswith("e-05"):
            return format(Decimal(text), "f")
        return re.sub(r"e([+-])0", r"e\1", text)
    return json.dumps(value, ensure_ascii=False, allow_nan=False)


def exact(expected, observed, label):
    require(render(expected) == render(observed), label)


def load(raw, label):
    value = json.loads(raw, object_pairs_hook=unique)
    require(render(value).encode() == raw, label + " changed spelling or order")
    return value
