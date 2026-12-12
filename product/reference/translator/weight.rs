use open_pipe_stress_product_physics::self_weight::generate_self_weight_operations;
use serde_json::Value;
fn main() {
    let (m, r) = serde_json::from_reader(std::io::stdin()).unwrap();
    let plan = generate_self_weight_operations(&m, &r).unwrap();
    assert!(plan.warnings.is_empty());
    let loads: Vec<Value> = plan
        .changes
        .iter()
        .skip(1)
        .map(|c| serde_json::from_str(&c.after).unwrap())
        .collect();
    serde_json::to_writer(std::io::stdout(), &loads).unwrap();
}
