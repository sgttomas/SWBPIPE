"""The moved solver initially reads the captured request format (DEL-02-01).

Update this mapping with the model records. A translation is a complete
solver input, including any materials supplied outside the model.
"""
from copy import deepcopy

from .typed_only import marker


def translate(request):
    if set(request) != {"model", "materials"} or "load_cases" not in request["model"]:
        raise ValueError("expected a serialized solver request")
    if marker(request):
        raise ValueError("typed-only refusal has no JSON model")
    return deepcopy(request)
