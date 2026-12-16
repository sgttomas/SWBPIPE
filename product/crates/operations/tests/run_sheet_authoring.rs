//! Run sheet coordinates keep the stored bits through creation, preview and reopening.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn every_issued_sheet_keeps_all_coordinates_or_refuses_the_batch() {
    let sheets: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/model_operations/run_sheet_authoring.json"
    ))
    .unwrap();
    let cases = sheets["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let mut accepted = 0;
    for case in cases {
        if case["refused"] == true {
            assert_eq!(case["id"], "refused-last-step");
            assert!(case["expected_applied_model"].is_null());
            trial(|t| {
                let mut node = t.example("create_node");
                node["arguments"]["target"] = json!("origin");
                t.reject(json!([t.example("connect_pipe_run"), node]));
                assert!(t.model().get("span").is_none());
            });
            continue;
        }
        let expected = &case["expected_applied_model"];
        let unit = expected["project"]["units"]["length"].as_str().unwrap();
        let nodes = expected["nodes"].as_array().unwrap();
        assert!(!nodes.is_empty());
        let calls: Vec<_> = nodes
            .iter()
            .map(|n| {
                let xyz = |key: &str| q(n["position"][key].as_f64().unwrap(), unit);
                create(
                    "create_node",
                    n["id"].as_str().unwrap(),
                    json!({"x":xyz("x"),"y":xyz("y"),"z":xyz("z")}),
                )
            })
            .collect();
        trial(|t| {
            t.apply(json!(calls));
            for node in nodes {
                for key in ["x", "y", "z"] {
                    t.quantity(
                        node["id"].as_str().unwrap(),
                        key,
                        node["position"][key].as_f64().unwrap(),
                        unit,
                    );
                }
            }
        });
        accepted += 1;
    }
    assert_eq!(accepted, 11);
}
