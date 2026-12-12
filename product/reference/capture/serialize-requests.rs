use open_pipe_stress_product_physics::{capture_request, LinearStaticPreviewRequest};
use std::io::BufRead;

#[path = "../../../../product_physics/tests/common/current_model.rs"]
mod current_model;
#[path = "../../../../product_physics/tests/common/pressure_elongation.rs"]
mod pressure_elongation;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let mut doc: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        if doc["reauthor"] == true {
            doc = current_model::reauthor_request(doc);
        }
        if doc["name_elongation"] == true {
            doc = pressure_elongation::with_elongation_if_pressurised(&doc);
        }
        let value = serde_json::from_value::<LinearStaticPreviewRequest>(doc)
            .ok().map(|request| capture_request(&request));
        println!("{}", serde_json::to_string(&value).unwrap());
    }
}
