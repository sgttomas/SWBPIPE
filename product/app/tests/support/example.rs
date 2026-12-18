use serde_json::{Value, json};
use swbpipe_model_records::model::Model;

pub fn request(args: Value, revision: u64) -> Value {
    json!({"id":"edit","request":"R","expected":{"model":revision},"arguments":args})
}

pub fn step(name: &str, target: &str, values: Value) -> Value {
    json!({"id":target,"operation":name,"arguments":{"target":target,"position":0,"values":values}})
}

pub fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

pub fn properties() -> Model {
    let mut data = super::blank().records().clone();
    data.project.id = "cantilever".into();
    let source = data.project.source.clone();
    let field = |value: Value| json!({"entered":{"source":source,"value":value}});
    let mut doc = json!(data);
    doc["project"]["fields"] = json!({"up":field(json!("+Z")),"pressure_treatment":field(json!("exact_pressure_v3")),
        "shear_model":field(json!("euler_bernoulli")),"invented_values_statement":field(json!("All values in this test are invented."))});
    doc["records"] = json!([
        {"kind":"material","id":"material","source":source,"fields":{
            "constitutive_basis":field(json!("homogeneous_isotropic_E_nu_v1")),
            "elastic_modulus":field(q(200e9,"Pa")),"poisson_ratio":field(q(0.3,"1"))}},
        {"kind":"section","id":"section","source":source,"fields":{
            "outside_diameter":field(q(0.2,"m")),"wall_thickness":field(q(0.01,"m")),"corrosion_allowance":field(q(0.,"m"))}}
    ]);
    Model::open(&doc.to_string()).unwrap()
}

pub fn construction() -> Value {
    let mut pull = json!({"id":"pull","operation":"create_primitive_load","arguments":{"position":0,"case":"case","target":"pull",
        "values":{"node":"tip","axes":"model","force_y":q(1.,"kN"),"force_z":q(-400.,"N")}}});
    pull["id"] = json!("apply-load");
    let mut steps = json!([
        {"operation":"create_node","id":"root","arguments":{"target":"root","position":0,"values":{"x":q(0.,"m"),"y":q(0.,"m"),"z":q(0.,"m")}}},
        {"operation":"create_node","id":"tip","arguments":{"target":"tip","position":0,"values":{"x":q(2000.,"mm"),"y":q(0.,"m"),"z":q(0.,"in")}}},
        {"operation":"connect_pipe_run","id":"pipe","arguments":{"target":"pipe","position":0,"values":{"from_node":"root","to_node":"tip",
            "local_y_x":q(0.,"1"),"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1"),"material":"material","section":"section"}}},
        {"operation":"create_support","id":"anchor","arguments":{"target":"anchor","position":0,
            "values":{"node":"root","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"]}}},
        {"operation":"create_load_case","id":"case","arguments":{"target":"case","position":0,
            "values":{"category":"Cantilever check","loads":[],"pressure_regions":[]}}}
    ]);
    steps.as_array_mut().unwrap().push(pull);
    request(json!({"changes":steps}), 1)
}
