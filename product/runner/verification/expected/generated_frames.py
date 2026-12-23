"""Exercise the annular reference's generated L frames as supplied and with document fields."""

from copy import deepcopy
from itertools import product
import math
import sys

from product.reference.archive import encode, identity

from . import annular
from .combination.check import reference
from .population import require

PROVENANCE = "invented_annular_L_original_input"
REFUSAL = {"Err": "request: missing field `id`"}


def retains(source, document):
    if isinstance(source, dict):
        return isinstance(document, dict) and all(k in document and retains(v, document[k]) for k, v in source.items())
    if isinstance(source, list):
        return isinstance(document, list) and len(source) == len(document) and all(
            retains(a, b) for a, b in zip(source, document))
    return encode(source) == encode(document)


def document(source):
    body = annular.request(source, "timoshenko")
    model = body["model"]
    units = dict(length="m", angle="rad", force="N", temperature="degC", stress="Pa", pressure="Pa")
    model.update(document_kind="openpipestress.product_preview.model", schema_version="0.9.0",
                 project=dict(id="annular:L", units=units), condition_sets=[], sections=[], spectra=[], combinations=[],
                 analysis_status=dict(mechanics="ready_for_preview_diagnostics", professional_acceptance="not_provided",
                                      rule_check="not_performed_user_rule_inputs_missing"))
    for field in source:
        for item in model[field]:
            item["provenance"] = PROVENANCE
    bend, = model["components"]
    bend.update(id="component:BEND", node="b2", label="Invented bend")
    bend["geometry"].update(bend_angle=dict(value=math.pi / 2, unit="rad"),
                            bend_geometry_source_reference=PROVENANCE, bend_plane_orientation="global_xy_preview")
    for case in model["load_cases"]:
        for index, load in enumerate(case["primitive_loads"]):
            thermal = load["category"] == "thermal"
            load.update(id=f"{case['id']}:{index}", dimension="temperature_interval" if thermal else "force",
                        provenance=PROVENANCE)
            if thermal:
                load["direction"] = "global_x"
            load["target"]["type"] = "element" if thermal else "node"
    require(retains(source, model), "changed physical input in generated annular frame")
    return body


def generator():
    # Why: The standalone generator prepends its own directory to import its companion calculations.
    paths = sys.path.copy()
    try:
        from product.reference.validation.references.annular_bend_elasticity.generators import annular_reference
    finally:
        sys.path[:] = paths
    return annular_reference


def sources():
    annular_reference = generator()
    inputs = reference("annular_bend_elasticity", "figures.json")["inputs"]
    require(inputs["l_bend_angle_deg"] == 90 and inputs["l_equal_legs"], "unexpected L geometry")
    grid = product(*(inputs[k] for k in ("legs_over_D", "R_over_D", "D_over_t", "f1_factors")))
    for length, radius, ratio, factor in grid:
        yield annular_reference.lmodel(float(length), radius, ratio, factor)


def check(trials, *, product_route=False):
    from product.reference.validation.references.annular_bend_elasticity.generators import frame_solver

    names = set()
    largest = 0
    for source in sources():
        original = dict(model=source, materials=[])
        name = "annular/L/" + identity(original)
        require(name not in names, "duplicate generated L frame")
        names.add(name)
        body = document(source)
        truth = frame_solver.solve(deepcopy(source), straight="timoshenko", arc="thin")["cases"]
        require(set(truth) == {"thermal", "outplane"}, "incomplete L reference")
        for mode in annular.MODES:
            raw = trials.observe(name + "/original", original, mode)
            require(raw == [REFUSAL, REFUSAL], "unadapted L refusal changed")
            envelope = trials.solve(name + "/document", body, mode, ("BEND_USER_MODIFIER_INPUT_MISSING",))
            observed = annular.reactions(envelope, source, "timoshenko", mode, product_route=product_route)
            for case, data in truth.items():
                largest = max(largest, annular.compare(body, case, data["reactions"], observed))
    require(len(names) == 150, "incomplete generated frame grid")
    return dict(frames=len(names), cases=2 * len(names), refusals=len(names) * len(annular.MODES),
                reactions_per_mode=len(names) * 24, maximum_use=largest)
