"""Check that a reply read as the product's names the producer its input calls for."""
import json
import re

from . import programs
from .expected.population import require

EARLIER = "openpipestress.result_semantics/0.3.0/preview-physics-2"
EXACT = {"openpipestress.result_semantics/0.3.0/" + name for name in ("pressure-3", "pressure-source-1")}
PRODUCER = re.compile(rb'"producer":\{"component_name":"[^"]*","component_version":"[^"]*",'
                      rb'"semantic_contract_id":"([^"]*)"\}')


def identities(model):
    """The producer an ordinary build names. It follows the input, never the reply."""
    contract = model.get("pressure_contract")
    current = contract is None or (contract.get("version"), contract.get("mode")) == ("3.0.0", "exact_pressure_v3")
    return EXACT if model.get("schema_version") == "0.9.0" and current else {EARLIER}


def check_producer(model, found, label):
    # Why: Historical replay often gives the same values, and most of the same refusals and places.
    require(found in identities(model), f"{label} is not the product's reply, but from {found}")


def product_refusal(model, envelope, label):
    check_producer(model, envelope["producer"]["semantic_contract_id"], label)


def check_reply(entry, data, reply):
    """Read the producer without parsing the results. Only an error before the solve may lack one."""
    found = PRODUCER.findall(reply)
    if not found:
        error = json.loads(reply)
        require(entry == "value" and "Err" in error[1], f"{entry} reply names no producer")
        return
    require(len(found) == 1, f"{entry} reply names {len(found)} producers")
    check_producer(json.loads(data)["model"], found[0].decode(), entry + " reply")


class ProductBuild:
    """Forward to an ordinary build and check each solver reply before a comparison can read it."""

    def __init__(self, build):
        self.build = build.build if isinstance(build, ProductBuild) else build
        # Why: The reply cannot show its source on inputs where both builds name the same producer.
        programs.product(self.build.root, getattr(self.build, "bin", None) or self.build.profile)

    def __getattr__(self, name):
        if name == "build":
            raise AttributeError(name)
        return getattr(self.build, name)

    def invoke(self, command, *args, data=None, **options):
        reply = self.build.invoke(command, *args, data=data, **options)
        if command in ("value", "typed"):
            check_reply(command, data, reply)
        return reply

    def call(self, entry, data, *args):
        reply = self.build.call(entry, data, *args)
        if entry in ("value", "typed"):
            check_reply(entry, data, reply)
        return reply

    def runner_solve(self, request, mode, metadata):
        envelope = self.build.runner_solve(request, mode, metadata)
        product_refusal(request["model"], envelope, "runner reply")
        return envelope
