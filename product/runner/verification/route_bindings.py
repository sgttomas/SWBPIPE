"""Choose a comparison entry from the original input, before either build answers."""
from functools import lru_cache
import json

from product.reference.archive import identity, inventory
from .expected.population import require
from .expected.runtime import Build
from .product_source import ProductBuild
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


def direct_entries(builds):
    """Check the original direct references separately, ending with the product's own results."""
    if len(builds) == 1 and isinstance(builds[0], Routes):
        return [((builds[0].replay,), False), ((builds[0].product,), True)]
    return [(builds, False)]


def deferred_refusal(body, envelope, admission=None):
    reasons = {"motion": "EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED",
               "skew": "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED",
               "difference": "LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED",
               "condition": "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"}
    expected = {reasons[k] for k in classify(body["model"]) if k in reasons}
    blocked = {d["code"] for d in envelope["diagnostics"] if d["severity"] == "blocking"}
    require(envelope["status"]["mechanics"] == "MODEL_INCOMPLETE" and not envelope["results"]
            and blocked & expected, identity(body) + " replay would mask a changed product response")
    if admission is not None:
        stopped = {d["code"] for stage in admission["Ok"] for d in stage if d["severity"] == "blocking"}
        require(stopped & blocked & expected, identity(body) + " missing deferred admission refusal")


class Routes:
    """Always exercise the ordinary caller, including worker and reader builds."""

    restored = False

    def __init__(self, tool):
        self.product = ProductBuild(tool)
        self.root, self.bin, self.earlier = tool.root, tool.bin, tool.earlier
        self.replay = driver(tool)
        self.restored = restored(self.root)
        require((self.replay.bin / "value").is_file(), "missing isolated replay driver")

    def probe(self, *args, **kwargs):
        return self.product.probe(*args, **kwargs)

    def suite(self, *args, **kwargs):
        return self.product.suite(*args, **kwargs)

    def historical(self, body):
        if "pressure_contract" in body["model"]:
            return False
        if self.restored:
            return False
        key = identity(body)
        return key in deferred() or key in controls()

    def invoke(self, command, *args, data=None, timeout=600):
        output = self.product.invoke(command, *args, data=data, timeout=timeout)
        if command not in {"value", "typed"}:
            return output
        body = json.loads(data)
        if not self.historical(body):
            return output
        if command == "typed":
            deferred_refusal(body, json.loads(output))
        else:
            admission, result = json.loads(output)
            if "Err" in result:
                require(identity(body) in controls() and admission == result
                        and result["Err"].startswith("CHECKED-JSON-UNSAFE-"), "unexpected pre-parse refusal")
                require(self.replay.invoke(command, *args, data=data, timeout=timeout) == output,
                        "changed pre-parse refusal")
                return output
            deferred_refusal(body, result["Ok"], admission)
        return self.replay.invoke(command, *args, data=data, timeout=timeout)

    def runner_solve(self, request, mode, metadata):
        output = self.product.runner_solve(request, mode, metadata)
        if self.historical(request):
            deferred_refusal(request, output)
            return self.replay.runner_solve(request, mode, metadata)
        return output
