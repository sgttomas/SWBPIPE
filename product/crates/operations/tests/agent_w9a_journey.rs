//! Rebuild the W9-A input from the published geometry and constitutive data using one direct batch per writer.
#[path = "support/native.rs"]
pub mod native;
use native::*;
const FIXTURE: &str = include_str!("../../../../fixtures/model_operations/agent_w9a_journey.json");
const REFERENCES: &str =
    include_str!("../../../reference/validation/references/w9_benchmarks/references.json");
fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture parses")
}
fn reference() -> Value {
    let refs: Value = serde_json::from_str(REFERENCES).expect("references parse");
    let id = fixture()["reference"]["case"].clone();
    refs["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .expect("reference case")
        .clone()
}
fn input_f64(text: &Value) -> f64 {
    let s = text.as_str().unwrap_or_else(|| panic!("input text {text}"));
    match s.split_once('/') {
        Some((p, q)) => p.parse::<f64>().unwrap() / q.parse::<f64>().unwrap(),
        None => s.parse().unwrap(),
    }
}
fn after(route: &str, change_kind: &str, target: &str) -> Value {
    let f = fixture();
    let op = f["routes"][route]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["change"]["change_kind"] == change_kind && o["target"]["ref"] == target)
        .unwrap_or_else(|| panic!("{route}: no {change_kind} {target}"));
    serde_json::from_str(op["change"]["after"].as_str().unwrap()).unwrap()
}

#[test]
fn fixture_inputs_are_the_w9a_reference_inputs() {
    let r = reference();
    let (g, s, t) = (
        &r["inputs"]["geometry"],
        &r["inputs"]["section"],
        &r["inputs"]["thermal"],
    );
    for route in ["PF", "EX"] {
        for (id, xyz) in g["nodes"].as_object().unwrap() {
            let node = after(route, "create_node", id);
            let xyz: Vec<f64> = xyz
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(
                [
                    node["position"]["x"].as_f64().unwrap(),
                    node["position"]["y"].as_f64().unwrap(),
                    node["position"]["z"].as_f64().unwrap()
                ],
                xyz[..],
                "{route} {id}"
            );
        }
        for (id, pipe) in g["pipes"].as_object().unwrap() {
            let p = after(route, "connect_pipe_run", id);
            assert_eq!(
                (&p["from"], &p["to"]),
                (&pipe["from"], &pipe["to"]),
                "{route} {id}"
            );
            let y: Vec<f64> = pipe["y_reference"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(
                [
                    p["y_reference"]["x"].as_f64().unwrap(),
                    p["y_reference"]["y"].as_f64().unwrap(),
                    p["y_reference"]["z"].as_f64().unwrap()
                ],
                y[..]
            );
            assert_eq!(
                p["section"]["outside_diameter"],
                json!({"value": input_f64(&s["outside_diameter_m"]), "unit": "m"})
            );
            assert_eq!(
                p["section"]["wall_thickness"],
                json!({"value": input_f64(&s["wall_thickness_m"]), "unit": "m"})
            );
        }
        for (id, support) in g["supports"].as_object().unwrap() {
            let a = after(route, "create_support", id);
            assert_eq!(
                (&a["node"], &a["restraints"], &a["family"]),
                (&support["node"], &support["restraints"], &json!("anchor"))
            );
        }
        let m = after(route, "create_material", "material:w9");
        assert_eq!(
            m["elastic_modulus"]["value"].as_f64().unwrap(),
            input_f64(&s["elastic_modulus_Pa"])
        );
        assert_eq!(
            m["thermal_expansion_coefficient"]["value"]
                .as_f64()
                .unwrap(),
            input_f64(&t["alpha_per_K"])
        );
        // A kelvin interval and a degree-Celsius interval are the same size.
        assert_eq!(m["thermal_expansion_coefficient"]["unit"], "1/degC");
        if route == "PF" {
            assert_eq!(
                m["shear_modulus"]["value"].as_f64().unwrap(),
                input_f64(&s["shear_modulus_Pa_preview_route"])
            );
        } else {
            assert_eq!(
                m["poisson_ratio"]["value"].as_f64().unwrap(),
                input_f64(&s["poisson_ratio_exact_route"])
            );
        }
        let applied: Vec<&str> = t["applied_to"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        for pipe in &applied {
            let f = fixture();
            let load = f["routes"][route]["operations"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|o| o["change"]["change_kind"] == "create_primitive_load")
                .map(|o| {
                    serde_json::from_str::<Value>(o["change"]["after"].as_str().unwrap()).unwrap()
                })
                .find(|l| l["target"]["pipe"] == *pipe)
                .unwrap_or_else(|| panic!("{route}: no thermal load on {pipe}"));
            assert_eq!(
                (&load["category"], &load["magnitude"]["unit"]),
                (&json!("thermal"), &json!("degC"))
            );
            assert_eq!(
                load["magnitude"]["value"].as_f64().unwrap(),
                input_f64(&t["delta_T_K"])
            );
        }
    }
}

#[test]
fn create_the_reference_spans_supports_and_thermal_actions_with_both_material_bases() {
    let r = reference();
    let inputs = &r["inputs"];
    let geo = &inputs["geometry"];
    let section = &inputs["section"];
    let thermal = &inputs["thermal"];
    for route in ["PF", "EX"] {
        trial(|t| {
            let mut changes = vec![enter(
                "set_model_setting",
                "project",
                json!({"shear_model":"euler_bernoulli"}),
            )];
            if route == "PF" {
                changes.push(t.example("clear_load_case_test_condition"));
                let mut clear = call("clear_model_setting", "project");
                clear["arguments"]["field"] = json!("pressure_treatment");
                changes.push(clear);
            }
            let mut material = json!({"elastic_modulus":q(input_f64(&section["elastic_modulus_Pa"]),"Pa"),
                "expansion_coefficient":q(input_f64(&thermal["alpha_per_K"]),"1/degC")});
            if route == "PF" {
                material["shear_modulus"] =
                    q(input_f64(&section["shear_modulus_Pa_preview_route"]), "Pa");
            } else {
                material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
                material["poisson_ratio"] =
                    q(input_f64(&section["poisson_ratio_exact_route"]), "1");
            }
            changes.push(create("create_material", "material:w9", material));
            changes.push(create(
                "create_section",
                "section:w9",
                json!({
                "outside_diameter":q(input_f64(&section["outside_diameter_m"]),"m"),
                "wall_thickness":q(input_f64(&section["wall_thickness_m"]),"m"),
                "corrosion_allowance":q(0.,"m")}),
            ));
            for (id, point) in geo["nodes"].as_object().unwrap() {
                let xyz = |i: usize| q(point[i].as_f64().unwrap(), "m");
                changes.push(create(
                    "create_node",
                    id,
                    json!({"x":xyz(0),"y":xyz(1),"z":xyz(2)}),
                ));
            }
            for (id, pipe) in geo["pipes"].as_object().unwrap() {
                let y = |i: usize| q(pipe["y_reference"][i].as_f64().unwrap(), "1");
                changes.push(create("connect_pipe_run",id,json!({"from_node":pipe["from"],"to_node":pipe["to"],
                    "material":"material:w9","section":"section:w9","local_y_x":y(0),"local_y_y":y(1),"local_y_z":y(2)})));
            }
            for (id, support) in geo["supports"].as_object().unwrap() {
                changes.push(create("create_support",id,json!({"node":support["node"],"family":"anchor","restraints":support["restraints"]})));
            }
            changes.push(create(
                "create_load_case",
                "case:w9",
                json!({"category":"Thermal","loads":[],"pressure_regions":[]}),
            ));
            for (i, element) in thermal["applied_to"].as_array().unwrap().iter().enumerate() {
                let mut action = create(
                    "create_primitive_load",
                    &format!("heat-{i}"),
                    json!({"elements":[element],"interval":q(input_f64(&thermal["delta_T_K"]),"K")}),
                );
                action["arguments"]["record"] = json!("temperature_load");
                action["arguments"]["case"] = json!("case:w9");
                changes.push(action);
            }
            let mut invalid = changes.clone();
            invalid.last_mut().unwrap()["arguments"]["values"]["interval"] = q(100., "kN");
            t.reject(json!(invalid));
            t.apply(json!(changes));
            assert_eq!(
                t.row("case:w9").list("loads").unwrap(),
                ["heat-0", "heat-1"]
            );
            assert_eq!(
                t.row("pipe:a-c").text("to_node"),
                t.row("pipe:c-d").text("from_node")
            );
            assert_eq!(
                t.row("project").text("shear_model"),
                Some("euler_bernoulli")
            );
            assert_eq!(
                t.row("project").entered("pressure_treatment").is_some(),
                route == "EX"
            );
            for id in ["heat-0", "heat-1"] {
                t.quantity(id, "interval", 100., "K");
            }
            t.quantity("node:c", "x", 4., "m");
            t.quantity("node:d", "y", 3., "m");
        });
    }
}
