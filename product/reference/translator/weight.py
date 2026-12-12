"""Prepare P-66 product generation from the entered selection and gravity."""
import json
from pathlib import Path


FIXTURE = Path(__file__).resolve().parents[1] / "fixtures/reference_system"


def settings():
    authoring = json.loads((FIXTURE / "authoring.json").read_bytes())["self_weight"]
    base = json.loads((FIXTURE / "reference_system.json").read_bytes())
    labels = {c["id"]: c["label"] for c in base["load_cases"]}
    if len(base["nodes"]) != 27 or list(labels) != authoring["cases"] or len(labels) != 5:
        raise ValueError("unexpected P-66 nodes or cases")
    pipes = [p["id"] for p in base["pipe_segments"] if p["id"] != "pipe:RS-P180"]
    if (pipes != authoring["pipe_refs"] or len(set(pipes)) != 25
            or authoring["gravity"] != {"axis": "global_z", "value": -9.80665, "unit": "m/s^2"}):
        raise ValueError("P-66 self-weight inputs changed")
    return authoring, labels


def plan(model, labels, *, stale=False):
    """Replace only generated primitives and their links, never a factor or case."""
    authored, fixture_labels = settings()
    instructions = []
    for case in model["load_cases"]:
        key = case["id"]
        loads = case["primitive_loads"]
        ids = [load["id"] for load in loads]
        if len(ids) != len(set(ids)) or not loads:
            raise ValueError(f"{key} missing or duplicate loads")
        material = [json.loads(load["provenance"]) for load in loads]
        if not all(load["id"].startswith(f"load:self-weight:{len(key)}:{key}:")
                   and evidence["gravity"] == authored["gravity"]
                   and evidence["request_provenance"] == case["provenance"]
                   and evidence["source_model_hash"] == material[0]["source_model_hash"]
                   for load, evidence in zip(loads, material)):
            raise ValueError(f"{key} inconsistent self-weight source")
        if key in fixture_labels and labels[key] != fixture_labels[key]:
            raise ValueError(f"{key} changed label")
        request = dict(case_id=key, label=labels[key], pipe_refs=authored["pipe_refs"],
                       gravity=authored["gravity"], provenance=case["provenance"],
                       source_model_hash=material[0]["source_model_hash"])
        # In the stale-input control alone the historical test generates
        # without the reducer, then restores the reducer before solving.
        instructions.append(request)
        case["primitive_loads"] = []
        if "analysis_state" in case:
            state = case["analysis_state"]
            if state["load_sources"] != [{"source_ref": i, "factor": 1.0} for i in ids]:
                raise ValueError(f"{key} load-state links changed")
            state["load_sources"] = []
    return {"requests": instructions, "generate_without": ["component:RS-R1"] if stale else []}


def check_loads(source, request, loads):
    """One distributed load per plain span and a force/couple pair per weighted part."""
    key = request["case_id"]
    prefix = f"load:self-weight:{len(key)}:{key}:"
    plain = set(request["pipe_refs"])
    components = {}
    for item in source["components"]:
        geometry = item.get("geometry", {})
        pipe = geometry.get("rigid_pipe_ref")
        if pipe in plain and "weight" in geometry and "center_of_gravity" in geometry:
            plain.remove(pipe)
            components[item["id"]] = geometry["center_of_gravity"]
    expected = {prefix + f"{len(pipe)}:{pipe}" for pipe in plain}
    for component, center in components.items():
        base = prefix + f"component:{len(component)}:{component}"
        expected.add(base + ":force:z")
        for arm, axis in (("y", "x"), ("x", "y")):
            if center[arm] != 0:
                expected.add(base + ":moment:" + axis)
    actual = [load["id"] for load in loads]
    if len(set(actual)) != len(actual) or set(actual) != expected:
        raise ValueError(f"{key} weight identities differ for {expected ^ set(actual)}")


def materialize(document, generator):
    """Use the supplied product generator. Never consult the archived loads."""
    from copy import deepcopy
    if "self_weight" not in document:
        return document
    result = deepcopy(document)
    plan = result.pop("self_weight")
    model = result["model"]
    source = dict(model, load_cases=[], combinations=[])
    excluded = plan["generate_without"]
    source["components"] = [c for c in model["components"] if c["id"] not in excluded]
    for case, request in zip(model["load_cases"], plan["requests"], strict=True):
        key = case["id"]
        if key != request["case_id"] or case["primitive_loads"]:
            raise ValueError(f"wrong case or duplicated weights for {key}")
        generated = generator(source, request)
        ids = [load["id"] for load in generated]
        check_loads(source, request, generated)
        case["primitive_loads"] = generated
        if "analysis_state" in case:
            state = case["analysis_state"]
            if state["load_sources"]:
                raise ValueError(f"duplicate load-state sources for {key}")
            state["load_sources"] = [{"source_ref": i, "factor": 1.0} for i in ids]
    return result
