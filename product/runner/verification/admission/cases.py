"""Historical inventory, supplemental models, and neighbors of defensive checks."""
from copy import deepcopy
import json
import math
import sys

from product.reference.archive import identity, inventory
from product.reference.translator import typed_only

from .probes import HERE

# Why: Preserve input identities independently of archive order and compression.
POPULATION = "57191b66755497802609e144c7bab995f2d0c13e34f9465ea66b07e0a7d48a8d"
WITNESSES = json.loads((HERE / "witnesses.json").read_bytes())


def population(moved):
    ids = set()
    prefixes = set()
    controls = []
    for row in inventory(moved / "product/reference/baseline"):
        key, request = row["id"], row["request"]
        if identity(request) != key or key in ids or key[:12] in prefixes:
            raise ValueError(f"changed or ambiguous inventory identity {key}")
        ids.add(key)
        prefixes.add(key[:12])
        tag = typed_only.marker(request)
        if bool(tag) != (row.get("reason") == "typed only"):
            raise ValueError(f"wrong typed classification {key}")
        if tag:
            rule = typed_only.CONTROLS[tag[0]]
            if set(row["replay"]) != set(rule.modes):
                raise ValueError(f"wrong original modes {key}")
            controls.append(tag)
        yield row
    typed_only.check_population(controls)
    if identity(sorted(ids)) != POPULATION:
        raise ValueError("missing or extra DEL-02-01 request")


def alter(seed, edits):
    """Dot paths address request fields. Null removes a field and - appends."""
    request = deepcopy(seed)
    for path, value in edits.items():
        obj = request
        *steps, key = [int(k) if k.isdecimal() else k for k in path.split(".")]
        for step in steps:
            obj = obj[step]
        if key == "-":
            obj.append(value)
        elif value is None:
            del obj[key]
        else:
            obj[key] = value
    return request


def supplemental(earlier, seeds):
    for code, (seed, edits) in WITNESSES.items():
        yield code, alter(seeds[seed], edits)
    path = earlier / "core/loads/self_weight_wasm/tests/fixtures/applied_self_weight_v1.json"
    yield "SELF_WEIGHT_METHOD_REFRESH_REQUIRED", {"model": json.loads(path.read_bytes()), "materials": []}


def neighbors(seeds):
    """Exercise the actual entries on either side of earlier stops."""
    exact, state, preview = "28b67a540b28", "d0388608699c", "80cc1153701f"
    hanger = seeds["f989b4980985"]
    for value in ("other", " ", None, " spring_hanger ", " constant_effort_support "):
        yield f"hanger {value!r}", alter(hanger, {"model.supports.1.hanger.hanger_type": value})
    for end in ("from", "to"):
        yield f"absent {end}", alter(seeds[state], {f"model.pipe_segments.0.{end}": "node:absent"})
    for key in (state, exact):
        request = alter(seeds[key], {"model.pressure_contract.shear_model": "timoshenko_annulus_energy_v1"})
        yield "Timoshenko", request
        yield "missing nu", alter(request, {"model.materials.0.poisson_ratio": None})
        yield "missing material", alter(request, {"model.pipe_segments.0.material": "missing"})
        materials = deepcopy(request["model"]["materials"])
        del materials[0]["poisson_ratio"]
        yield "request override", alter(request, {"materials": materials})
        for nu in (-1., math.nextafter(-1., 0.), math.nextafter(.5, 0.), .5):
            yield f"nu {nu}", alter(request, {"model.materials.0.poisson_ratio.value": nu})
    yield "thin annulus", alter(seeds[exact], {
        "model.pressure_contract.shear_model": "timoshenko_annulus_energy_v1",
        "model.pipe_segments.0.section.wall_thickness.value": 1.e-20,
    })

    pressure = seeds["93021e8fa864"]
    region = "model.load_cases.0.pressure_regions.0.pressure"
    for bits in (typed_only.NAN, typed_only.POS, typed_only.NEG):
        marker = {"$binary64": bits}
        yield "nonfinite pressure", alter(pressure, {region + ".value": marker})
        for key in (exact, state, preview):
            yield "nonfinite node", alter(seeds[key], {"model.nodes.0.position.x": marker})
    for unit in ("Pa", "kPa", "MPa"):
        yield f"maximum {unit}", alter(pressure, {region + ".value": sys.float_info.max,
                                                  region + ".unit": unit})
    for unit in ("m", "mm", "in", "ft"):
        yield f"maximum {unit}", alter(seeds[preview], {"model.nodes.0.position.x": sys.float_info.max,
                                                       "model.project.units.length": unit})
