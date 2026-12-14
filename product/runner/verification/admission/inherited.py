"""Check the earlier defects at the actual entries without scoring them as refusals."""
from copy import deepcopy
import json

from product.reference.archive import identity
from product.reference.raw.sources import MODES

from .cases import alter


UNWITNESSED = {
    "NODE_INPUT_INVALID",
    "PRESSURE_REGION_PRESSURE_INVALID",
    "EXACT_PRESSURE_SHEAR_FACTOR_UNAVAILABLE",
    "SPRING_HANGER_TYPE_INVALID",
    "LOAD_STATE_MEMBER_MATERIAL_MISSING",
}


def endpoints(seeds):
    for end in ("from", "to"):
        yield alter(seeds["d0388608699c"], {f"model.pipe_segments.0.{end}": "node:absent"})


def expected_stops(seeds):
    return {(identity(request), entry, mode)
            for request in endpoints(seeds) for entry in ("value", "typed") for mode in MODES.values()}


def parse_controls(seeds, earlier, moved):
    """A dangling node ID reaches formation. A missing or null field fails parsing."""
    for end in ("from", "to"):
        for absent in (False, True):
            request = deepcopy(seeds["d0388608699c"])
            pipe = request["model"]["pipe_segments"][0]
            if absent:
                del pipe[end]
                reason = f"request: missing field `{end}`"
            else:
                pipe[end] = None
                reason = "request: invalid type: null, expected a string"
            for mode in MODES.values():
                original = earlier("full", mode, request)
                if (original != moved("full", mode, request) or original[0] != original[1]
                        or json.loads(original[0]) != {"Err": reason}):
                    raise ValueError(f"parse refusal changed for {end} at {mode}")


def outcome(caller, request, mode, entry):
    if entry == "typed":
        (data,) = caller("raw", mode, request)
        return data, json.loads(data)
    check, data = caller("full", mode, request)
    if json.loads(check) != {"Ok": [[], []]}:
        raise ValueError("earlier empty admission lists changed")
    return data, json.loads(data)["Ok"]


def defects(seeds, earlier, moved):
    original_hanger = seeds["f989b4980985"]
    full = alter(original_hanger, {
        "model.supports.1.restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"],
        "model.load_cases.0.primitive_loads.0.direction": "global_x",
        "model.load_cases.0.primitive_loads.0.magnitude.value": 1000.0,
    })
    for mode in MODES.values():
        for entry in ("value", "typed"):
            for request in endpoints(seeds):
                original, result = outcome(earlier, request, mode, entry)
                if (original != outcome(moved, request, mode, entry)[0]
                        or result["status"]["mechanics"] != "MODEL_INCOMPLETE"
                        or result["results"] or result["diagnostics"]):
                    raise ValueError(f"unnamed endpoint stop changed at {identity(request)} {entry} {mode}")
            for sample, family in ((original_hanger, "guide"), (full, "anchor")):
                malformed = alter(sample, {"model.supports.1.hanger.hanger_type": "other"})
                explicit = alter(sample, {"model.supports.1.family": family, "model.supports.1.hanger": None})
                expected, result = outcome(earlier, explicit, mode, entry)
                if result["status"]["mechanics"] != "MECHANICS_SOLVED" or len(result["results"]) != 109:
                    raise ValueError(f"explicit {family} did not produce its earlier rows")
                for caller in (earlier, moved):
                    for model in (sample, malformed, explicit):
                        if outcome(caller, model, mode, entry)[0] != expected:
                            raise ValueError(f"unknown hanger and explicit {family} differ at {entry} {mode}")


def hanger_table(seeds, earlier, moved):
    """Compare the four malformed hanger records that produced guide reactions in the original tests."""
    for key, name in (("5bcb1418b6ab", "K8"), ("45170c9bc74c", "K17"),
                      ("f989b4980985", "K18"), ("3e97c894bc69", "K19")):
        original = seeds[key]
        declared = deepcopy(original)
        model = declared["model"]
        support = model["supports"][1]
        if support["id"] != f"support:{name}" or "pressure_contract" in model:
            raise ValueError(f"unexpected hanger input {name}")
        material, = model["materials"]
        if material.pop("shear_modulus") != {"value": material["elastic_modulus"]["value"] / 2.6, "unit": "Pa"}:
            raise ValueError(f"unexpected material basis at {name}")
        # Why: Supply the equivalent isotropic basis for a separate zero-pressure trial.
        material.update(constitutive_basis="homogeneous_isotropic_E_nu_v1", poisson_ratio={"value": 0.3, "unit": "1"})
        model["pipe_segments"][0]["section"]["corrosion_allowance"] = {"value": 0.0, "unit": "m"}
        model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
        model["load_cases"][0]["pressure_regions"] = []
        for sample, count in ((original, 109), (declared, 145)):
            guide = alter(sample, {"model.supports.1.family": "guide", "model.supports.1.hanger": None})
            for entry in ("value", "typed"):
                for mode in MODES.values():
                    expected, result = outcome(earlier, guide, mode, entry)
                    if result["status"]["mechanics"] != "MECHANICS_SOLVED" or len(result["results"]) != count:
                        raise ValueError(f"missing guide reactions at {name} {entry} {mode}")
                    for caller, record in ((earlier, sample), (moved, sample), (moved, guide)):
                        if outcome(caller, record, mode, entry)[0] != expected:
                            raise ValueError(f"changed guide fallback at {name} {entry} {mode}")


def conflicting_families(seeds, earlier, moved):
    """Expose the inherited priority of the hanger object over an inconsistent family."""
    for key, index, kind in (("014fa4e907bf", 2, "variable_spring_hanger"),
                             ("06226ee7a808", 1, "constant_effort_support")):
        valid = seeds[key]
        support = valid["model"]["supports"][index]
        if support["family"] != kind or support["hanger"]["hanger_type"] != kind:
            raise ValueError("unexpected hanger control")
        for mode in MODES.values():
            for entry in ("full", "raw"):
                original = earlier(entry, mode, valid)
                raw = json.loads(original[-1])
                envelope = raw if entry == "raw" else raw["Ok"]
                if envelope["status"]["mechanics"] != "MECHANICS_SOLVED" or not envelope["results"]:
                    raise ValueError(f"unusable control for {kind}")
                for family in ("guide", "anchor"):
                    conflict = alter(valid, {f"model.supports.{index}.family": family})
                    if earlier(entry, mode, conflict) != original or moved(entry, mode, conflict) != original:
                        raise ValueError(f"{kind} and {family} conflict changed at {entry} {mode}")


def transfer(codes, witnessed, silent, seeds):
    missing = codes.keys() - witnessed
    if missing != UNWITNESSED or any(codes[code] != "formation" for code in missing):
        raise ValueError(f"changed unwitnessed codes {sorted(missing)}")
    if silent != expected_stops(seeds):
        raise ValueError("missing, extra or misplaced unnamed stop")
