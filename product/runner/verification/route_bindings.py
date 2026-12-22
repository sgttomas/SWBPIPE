"""Choose a comparison entry from the original input, before either build answers."""
from functools import lru_cache
import json

from product.reference.archive import identity, inventory
from .expected.population import require
from .expected.runtime import Build
from .route_inventory import by_request, classify, is_deferred


@lru_cache(maxsize=1)
def deferred():
    return frozenset(key for key, kinds in by_request().items() if is_deferred(kinds))


@lru_cache(maxsize=1)
def controls():
    """A refusal at the value entry need not prevent the original typed entry solving."""
    return frozenset(r["id"] for r in inventory() if r.get("reason") in {"runner refusal", "dense only"}
                     and "pressure_contract" not in r["request"]["model"]
                     and is_deferred(classify(r["request"]["model"])))


def isolated(root):
    return (root / "product/runner/verification/route_bindings.py").is_file()


def restored(root):
    return (root / "product/runner/verification/four_kinds.py").is_file()


def driver(tool):
    return Build(tool.root, tool.bin.parent / "historical/release", False)


class Routes:
    """Always exercise the ordinary caller, including worker and reader builds."""

    restored = False

    def __init__(self, tool):
        self.product = tool
        self.root, self.bin, self.earlier = tool.root, tool.bin, tool.earlier
        self.replay = driver(tool)
        self.family = None
        self.restored = restored(self.root)
        require((self.replay.bin / "value").is_file(), "missing isolated replay driver")

    def probe(self, *args, **kwargs):
        return self.product.probe(*args, **kwargs)

    def suite(self, *args, **kwargs):
        return self.product.suite(*args, **kwargs)

    def historical(self, body):
        if "pressure_contract" in body["model"]:
            return False
        if self.family in {"annular", "contact", "supplemental"}:
            return True
        if self.restored:
            return False
        key = identity(body)
        return key in deferred() or key in controls()

    def invoke(self, command, *args, data=None, timeout=600):
        output = self.product.invoke(command, *args, data=data, timeout=timeout)
        if command in {"value", "typed"} and self.historical(json.loads(data)):
            return self.replay.invoke(command, *args, data=data, timeout=timeout)
        return output

    def runner_solve(self, request, mode, metadata):
        output = self.product.runner_solve(request, mode, metadata)
        if self.historical(request):
            return self.replay.runner_solve(request, mode, metadata)
        return output
