//! Apply the invented four-span geometry and test contents through the live editor.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn each_of_four_connected_spans_has_its_own_test_assignment_and_keeps_its_size() {
    let earlier: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/hydrostatic_test/four_span_test_model.json"
    ))
    .unwrap();
    let pipes = earlier["pipe_segments"].as_array().unwrap();
    assert_eq!(pipes.len(), 4);
    assert_eq!(earlier["load_cases"], json!([]));
    let density = &earlier["condition_sets"][0]["conditions"][0]["contents_density"];
    let material = &earlier["materials"][0];
    let unit = earlier["project"]["units"]["length"].as_str().unwrap();
    trial(|t| {
        let mut steps = vec![create(
            "create_material",
            material["id"].as_str().unwrap(),
            json!({
            "elastic_modulus":material["elastic_modulus"],"poisson_ratio":material["poisson_ratio"],
            "constitutive_basis":material["constitutive_basis"],"density":pipes[0]["section"]["material_density"]}),
        )];
        for node in earlier["nodes"].as_array().unwrap() {
            let p = |key: &str| q(node["position"][key].as_f64().unwrap(), unit);
            steps.push(create(
                "create_node",
                node["id"].as_str().unwrap(),
                json!({"x":p("x"),"y":p("y"),"z":p("z")}),
            ));
        }
        for (i, pipe) in pipes.iter().enumerate() {
            let section = &pipe["section"];
            let name = format!("size-{i}");
            steps.push(create("create_section",&name,json!({"outside_diameter":section["outside_diameter"],
                "wall_thickness":section["wall_thickness"],"mill_tolerance":section["mill_tolerance"],
                "corrosion_allowance":section["corrosion_allowance"]})));
            let y = |k: &str| q(pipe["y_reference"][k].as_f64().unwrap(), "1");
            steps.push(create("connect_pipe_run",pipe["id"].as_str().unwrap(),json!({"from_node":pipe["from"],
                "to_node":pipe["to"],"material":pipe["material"],"section":name,
                "insulation_thickness":section["insulation_thickness"],"insulation_density":section["insulation_density"],
                "local_y_x":y("x"),"local_y_y":y("y"),"local_y_z":y("z")})));
        }
        let hydro = create(
            "create_load_case",
            "proof",
            json!({"category":"Water test","loads":[],"hydrostatic":true}),
        );
        let mut values = vec![];
        for (i, pipe) in pipes.iter().enumerate() {
            values.push(create(
                "assign_test_values",
                &format!("water-{i}"),
                json!({"case":"proof","element":pipe["id"],"contents_density":density}),
            ));
        }
        t.reject(values[0].clone());
        steps.push(hydro);
        steps.extend(values);
        t.apply(json!(steps));
        for (i, p) in pipes.iter().enumerate() {
            let key = format!("water-{i}");
            t.quantity(&key, "contents_density", 1015., "kg/m^3");
            assert_eq!(t.row(&key).text("element"), p["id"].as_str());
            assert_eq!(t.row(&key).text("case"), Some("proof"));
            assert_eq!(
                json!(t
                    .row(&format!("size-{i}"))
                    .quantity("wall_thickness")
                    .unwrap()),
                p["section"]["wall_thickness"]
            );
        }
        t.reject(call("delete_load_case", "proof"));
    });
}
