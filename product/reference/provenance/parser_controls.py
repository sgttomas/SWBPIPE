"""Source reconstruction for the pre-typed parser controls at a47e75ffc9."""


def parser_inputs():
    # core/product_physics/src/b7b_admission_tests.rs:5–24
    model = {"schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
             "project": {"id": "project:b7b"},
             "analysis_status": {"mechanics": "MODEL_INCOMPLETE", "rule_check": "RULE_INPUTS_INCOMPLETE",
                                 "professional_acceptance": "HUMAN_REVIEW_REQUIRED"},
             "nodes": [], "pipe_segments": [], "supports": []}
    contract = {"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"}
    # Lines 42–51, 68–79, 83–98, 282–294. Each runs in both modes.
    for v in (None, [], list(contract.values()), False, 1, "exact_pressure_v3", contract | {"version": 3},
              contract | {"extra": 1}):
        yield {"model": model | {"pressure_contract": v}}
    for v in (None, "euler_bernoulli", False, {}):
        yield {"model": model | {"shear_model": v}}
        yield {"model": model | {"shear_model": v, "pressure_contract": contract}}
    for v in (None, [], [0.0, "m"], 0, {"value": 0.0}, {"value": "0", "unit": "m"}):
        section = {"outside_diameter": {"value": 0.2, "unit": "m"},
                   "wall_thickness": {"value": 0.01, "unit": "m"}, "corrosion_allowance": v}
        pipe = {"id": "pipe:b7b", "from": "node:a", "to": "node:b", "material": "material:b7b", "section": section}
        yield {"model": model | {"pipe_segments": [pipe]}}
    for v in (None, False, 1, "connector:x", {}, [None], [1]):
        case = {"id": "case:b7b", "primitive_loads": [], "pressure_regions": [{"member_connector_ids": v}]}
        yield {"model": model | {"pressure_contract": contract, "load_cases": [case]}}
