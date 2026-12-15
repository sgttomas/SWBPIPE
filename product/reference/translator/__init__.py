"""Translate complete comparison requests to MOD-02's solver input.

Refusals and inputs without a pressure declaration stay reproducible.
A captured input does not establish a valid editable project.
"""
from copy import deepcopy

from .typed_only import marker


def translate(request):
    if set(request) != {"model", "materials"} or "load_cases" not in request["model"]:
        raise ValueError("expected a serialized solver request")
    if marker(request):
        raise ValueError("typed-only refusal has no JSON model")
    translated = deepcopy(request)
    # Why: An integral spelling still denotes a binary64 factor, even in the earlier receipt comparison.
    combinations = translated["model"].get("combinations")
    for group in combinations if isinstance(combinations, list) else ():
        terms = group.get("terms") if isinstance(group, dict) else None
        for term in terms if isinstance(terms, list) else ():
            if isinstance(term, dict) and type(term.get("factor")) is int:
                term["factor"] = float(term["factor"])
    return translated
