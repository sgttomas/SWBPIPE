"""Reconstruct six raw calls from the two original input/result/applied fixture triples."""
from copy import deepcopy
import json


def four_span_sources(read, identity):
    """read(path) returns the pinned source bytes. Return input id -> (origin, expected raw)."""
    expected = {}
    for suffix in ("", "_constant"):
        names = {k: f"hanger_sizing_{k}_four_span{suffix}.json" for k in ("input", "result", "applied")}
        seed, result, applied = (json.loads(read("fixtures/results/" + name)) for name in names.values())
        if applied["source"] != {"input": names["input"], "result": names["result"]}:
            raise ValueError("broken four-span source triple")
        sizing = result["inputs"]["sizing_request"]
        if (sizing["weight_case"], sizing["design_operating_case"], sizing["check_operating_cases"]) != (
            "load:W", "load:O1", []
        ):
            raise ValueError("unexpected four-span sizing cases")
        for case in ("load:W", "load:O1"):
            model = deepcopy(applied["batch_after_model"])
            model["load_cases"] = [c for c in model["load_cases"] if c["id"] == case]
            raw = {"model": model, "materials": seed["request"]["materials"]}
            expected[identity(raw)] = (names["applied"], case, "as applied"), raw
            if suffix:
                continue
            d, = [v for v in result["result"]["candidates"] if v["outcome"] == "no_record_fits"]
            assumed = deepcopy(raw)
            model = assumed["model"]
            model["supports"] = [s for s in model["supports"] if s["id"] != d["support"]]
            model["load_cases"][0]["primitive_loads"].append({
                "id": "load:test-assumption:support:D", "category": "concentrated_force",
                "target": {"type": "node", "node": d["node"]}, "direction": "global_z",
                "magnitude": {"value": d["verification_assumption"]["force_n"], "unit": "N"},
                "dimension": "force",
                "provenance": "test-only: the run's stated verification assumption for the unfitted candidate",
            })
            expected[identity(assumed)] = (names["applied"], case, "D assumed"), assumed
    if len(expected) != 6:
        raise ValueError("expected six distinct four-span inputs")
    return expected


def verify_four_span(read, identity, calls, inputs):
    expected = four_span_sources(read, identity)
    callers = [(r["input"], r["mode"]) for r in calls if r["binary"] == "applied_agreement"]
    if sorted(callers) != sorted((i, m) for i in expected for m in ("DenseScrutiny", "SparseInteractive")):
        raise ValueError("missing or substituted four-span call")
    found = {r["id"] for r in inputs if r["id"] in expected and identity(r["input"]) == r["id"]}
    if found != expected.keys():
        raise ValueError("missing or changed four-span input")
    return {key: value[0] for key, value in sorted(expected.items())}
