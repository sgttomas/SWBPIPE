use serde_json::{Value, json};

pub const KIND: &str = "displacement_magnitude";

// Why: One rule every node keeps, and one the loaded end passes.
pub fn pack() -> Value {
    let refer = |id: &str, kind: &str| json!({"ref_id":id,"ref_type":kind});
    let rules = [("generous", 1000.0), ("tight", 0.001)];
    let each = |make: &dyn Fn(&str, f64) -> Value| rules.iter().map(|(id, value)| make(id, *value)).collect::<Vec<_>>();
    let intent = json!({"dimension":"length","unit_ref":"mm"});
    json!({
        "grammar_version": "1.1.0",
        "metadata": {"rule_pack_id":"invented","name":"My invented limits"},
        "required_inputs": [{"input_id":"moved","source_kind":"solver_result","quantity_intent":intent,
            "solver_result_ref":{"result_kind":KIND,"record_kind":"node"}}],
        "required_load_cases": [{"required_load_case_id":"every","model_category":"Cantilever check"}],
        "load_case_mappings": [{"category_ref":refer("all","stress_category"),"required_load_case_refs":[refer("every","required_load_case")]}],
        "formula_declarations": [{"formula_id":"moved","input_refs":[refer("moved","required_input")],
            "declaration_payload":{"expression_ast":{"node":"variable_ref","variable_id":"moved"}}}],
        "value_slots": each(&|id, value| json!({"slot_id":id,"quantity_intent":intent,"supplied_value":{"value":value,"unit_ref":"mm"}})),
        "check_definitions": each(&|id, _| json!({
            "check_id":id,"category_ref":refer("all","stress_category"),"acceptability_relation":"less_than_or_equal",
            "required_input_refs":[refer("moved","required_input")],"formula_ref":refer("moved","formula"),"value_slot_refs":[refer(id,"value_slot")]
        })),
    })
}
