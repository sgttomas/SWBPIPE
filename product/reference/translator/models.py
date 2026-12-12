"""Check coverage from the inventory, independent of both model trees."""
from ..archive import identity
from . import translate
from .typed_only import marker


def generated(items):
    for item in items:
        if item.get("reason") != "typed only":
            yield item["id"], translate(item["request"])


def check(items, models):
    remaining = {}
    for item in items:
        key = item["id"]
        typed = marker(item["request"]) is not None
        if typed != (item.get("reason") == "typed only"):
            raise ValueError(f"wrong translation population for {key}")
        if not typed:
            remaining[key] = item
    for key, model in models:
        if key not in remaining:
            raise ValueError(f"unexpected or duplicate translation {key}")
        source = remaining.pop(key)["request"]
        if identity(model) != identity(translate(source)):
            raise ValueError(f"translation changed for {key}")
        if [c["id"] for c in model["model"]["load_cases"]] != [c["id"] for c in source["model"]["load_cases"]]:
            raise ValueError(f"translated cases changed for {key}")
    if remaining:
        raise ValueError(f"missing translations {sorted(remaining)}")
