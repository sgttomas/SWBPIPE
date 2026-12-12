"""Only the non-JSON refusal vectors constructed by these three Rust tests."""
from collections import Counter
from dataclasses import dataclass

from ..archive import encode

NAN = "7ff8000000000000"
POS = "7ff0000000000000"
NEG = "fff0000000000000"
SPARSE = "SparseInteractive"
DENSE = "DenseScrutiny"


@dataclass(frozen=True)
class Control:
    path: tuple
    bits: tuple
    modes: tuple
    diagnostic: str
    site: str


CONTROLS = {
    "seismic_component_weight": Control(
        ("load_cases", 1, "equivalent_static", "seismic", "g_factor_y", "value"),
        (NAN, NAN), (SPARSE, DENSE), "EQUIVALENT_STATIC_INPUT_INVALID",
        "tests/seismic_component_weight.rs:1540"),
    "w16_exact_combinations": Control(
        ("combinations", 0, "terms", 1, "factor"), (NAN, POS, NEG),
        (SPARSE, DENSE), "LOAD_COMBINATION_FACTOR_INVALID",
        "tests/w16_exact_combinations.rs:517"),
    "w16_imposed_motion": Control(
        ("load_cases", 0, "primitive_loads", 0, "magnitude", "value"),
        (NAN, POS), (SPARSE,), "IMPOSED_DISPLACEMENT_DIMENSION_INVALID",
        "tests/w16_imposed_motion.rs:557"),
}


def marker(request):
    """Reject collisions, including a lookalike object in a metadata field."""
    count = encode(request).count(b'"$binary64":')
    if not count:
        return None
    for name, rule in CONTROLS.items():
        field = request["model"]
        try:
            for step in rule.path:
                field = field[step]
        except (KeyError, TypeError, IndexError):
            continue
        if count == 1 and isinstance(field, dict) and set(field) == {"$binary64"}:
            bits = field["$binary64"]
            if bits in rule.bits:
                return name, bits
    raise ValueError("unexpected capture-only binary64 marker")


def validate(item, calls):
    tag = marker(item["request"])
    if not tag:
        if item.get("reason") == "typed only":
            raise ValueError(f"representable request excluded: {item['id']}")
        return None
    name, bits = tag
    control = CONTROLS[name]
    for call in calls:
        outcome = call["outcome"]
        if (call["binary"] != name or call["site"] != control.site or call["entry"] != "typed"
                or outcome["mechanics"] != "MODEL_INCOMPLETE" or outcome.get("published_rows") != 0
                or not outcome.get("diagnostics")
                or [code for code, _ in outcome["blocking"]] != [control.diagnostic]):
            raise ValueError(f"wrong typed refusal for {item['id']}")
    if Counter(c["mode"] for c in calls) != Counter(control.modes):
        raise ValueError(f"missing or extra original mode: {item['id']}")
    return name, bits


def check_population(tags):
    expected = Counter((name, bits) for name, control in CONTROLS.items() for bits in control.bits)
    if Counter(tags) != expected:
        raise ValueError("typed-only population differs from the original Rust controls")
