//! The same invented inputs for the editor comparison and the unopened file trial.
use super::desktop;
use serde_json::{Value, json};
use std::sync::OnceLock;
use swbpipe_app::{Capabilities, Desktop, Session, SolveJobRegistry};

fn with_inputs<T: Default>(open: impl FnOnce(T) -> Desktop, fill: impl FnOnce(&mut T)) -> Desktop {
    let mut value = T::default();
    fill(&mut value);
    open(value)
}

pub fn prepared() -> Desktop {
    static LIST: OnceLock<Capabilities> = OnceLock::new();
    let start = desktop().current().1;
    let mut document: Value = serde_json::from_str(start.stored()).unwrap();
    let person = document["project"]["source"].clone();
    let entry = |value: Value| json!({"entered":{"value":value,"source":person}});
    let q = |value: f64, unit: &str| json!({"value":value,"unit":unit});
    let node = |x: f64, y: f64| json!({"x":q(x,"m"),"y":q(y,"m"),"z":q(0.,"m")});
    let run = |from: &str, to: &str| {
        json!({"section":"layout-section","material":"layout-material",
        "from_node":from,"to_node":to,"local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1")})
    };
    let section = json!({"outside_diameter":q(200.,"mm"),"wall_thickness":q(10.,"mm")});
    let material = json!({"elastic_modulus":q(200.,"GPa"),"shear_modulus":q(77.,"GPa")});
    document["project"]["fields"] = json!({"up":entry(json!("+Z")),"near_node_distance":entry(q(4.,"mm")),
        "pressure_treatment":entry(json!("exact_pressure_v3"))});
    let mut rows = Vec::new();
    for (kind, id, values) in [
        ("node", "node", node(1., 1.)),
        ("node", "end", node(2., 0.)),
        ("node", "origin", node(0., 0.)),
        ("node", "unused-node", node(3., 1.)),
        ("node", "bend-start", node(0., 4.)),
        ("node", "bend-end", node(2., 4.)),
        ("node", "turn", node(5., 0.)),
        ("node", "turn-far", node(5., 6.)),
        ("material", "material", material.clone()),
        ("material", "layout-material", material),
        ("section", "section", section.clone()),
        ("section", "layout-section", section),
        (
            "section",
            "bound-size",
            json!({"outside_diameter":q(180.,"mm"),"wall_thickness":q(8.,"mm")}),
        ),
        (
            "pipe",
            "pipe",
            json!({"from_node":"node","to_node":"end","line":"line",
            "imported_weight":q(6.,"kg/m"),"section_weight":q(70.,"N/m")}),
        ),
        ("pipe", "spare-pipe", json!({})),
        ("pipe", "bound-pipe", json!({"section":"bound-size"})),
        ("pipe", "leg-in", run("origin", "turn")),
        ("pipe", "leg-out", run("turn", "turn-far")),
        ("pipe", "next-row", run("origin", "end")),
        (
            "wind_span",
            "wind-extent",
            json!({"element":"bound-pipe","start_fraction":q(0.,"1"),"end_fraction":q(0.5,"1")}),
        ),
        ("support", "support", json!({"node":"node"})),
        ("line", "line", json!({"elements":["pipe"]})),
        ("material_basis", "spare-basis", json!({"name":"Spare"})),
        (
            "material_point",
            "spare-point",
            json!({"material":"layout-material",
            "temperature":q(50.,"degC"),"elastic_modulus":q(180.,"GPa")}),
        ),
        (
            "support",
            "example-spring",
            json!({"node":"end","family":"linear_spring",
            "restraints":["UY"],"stiffness_axis":"UY","spring_stiffness":q(10.,"N/mm")}),
        ),
        (
            "support_choice",
            "spare-choice",
            json!({"case":"base-case",
            "support":"example-spring","behaviour":"as_designed"}),
        ),
        (
            "end",
            "inlet-end",
            json!({"node":"node","element":"pipe","kind":"closed"}),
        ),
        (
            "end",
            "outlet-end",
            json!({"node":"end","element":"pipe","kind":"closed"}),
        ),
        (
            "end",
            "spare-end",
            json!({"node":"end","element":"next-row","kind":"open"}),
        ),
        (
            "pressure_region",
            "spare-region",
            json!({"members":["pipe"],
            "terminals":["inlet-end","outlet-end"],"pressure":q(1.,"bar"),"pressure_basis":"gauge"}),
        ),
        (
            "envelope",
            "spare-envelope",
            json!({"operands":["base-case","run-case"]}),
        ),
        ("condition", "hot", json!({"name":"Hot run"})),
        ("condition", "unused-condition", json!({"name":"Spare"})),
        ("case", "case", json!({"loads":["load"]})),
        ("case", "base-case", json!({"loads":[]})),
        (
            "case",
            "run-case",
            json!({"temperature_condition":"hot","use_added_weight":false}),
        ),
        ("case", "test-case", json!({"hydrostatic":true})),
        (
            "point_load",
            "load",
            json!({"node":"end","axes":"model","force_y":q(1000.,"N")}),
        ),
        ("combination", "total", json!({"method":"algebraic"})),
        (
            "term",
            "first-term",
            json!({"combination":"total","operand":"base-case","factor":q(2.,"1")}),
        ),
        ("joint_axes", "spare-frame", json!({})),
        (
            "bend",
            "fitting",
            json!({"from_node":"bend-start","to_node":"bend-end","radius":q(1.,"m"),
            "angle":q(180.,"deg"),"geometry_source":"Example bend","modifier_source":"Earlier entry",
            "flexibility_in_plane":q(1.2,"1"),"flexibility_out_of_plane":q(1.1,"1")}),
        ),
        (
            "intensification",
            "original-factors",
            json!({"element":"fitting","place":"start","in_plane":q(1.25,"1"),"out_of_plane":q(1.35,"1")}),
        ),
        (
            "rule_pack_ref",
            "earlier-pack",
            json!({"name":"Example pack","version":"1","checksum":"a".repeat(64),
            "redistribution_status":"invented_non_engineering_example"}),
        ),
        (
            "support",
            "example-bearing",
            json!({"node":"end","family":"guide","restraints":["UZ"]}),
        ),
        (
            "support",
            "example-friction",
            json!({"node":"end","family":"friction","restraints":["UY"],
            "normal_support":"example-bearing","friction_coefficient":q(0.3,"1")}),
        ),
    ] {
        let mut fields = serde_json::Map::new();
        for (name, value) in values.as_object().unwrap() {
            fields.insert(name.clone(), entry(value.clone()));
        }
        if id == "node" {
            fields.insert("number".to_owned(), json!({"offered":"23"}));
            fields["x"]["entered"]["source"] = json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},
                "pending":true,"note":"First survey"});
        }
        if id == "pipe" {
            fields["imported_weight"]["entered"]["source"]["origin"] =
                json!({"kind":"imported","file":"trial.pcf","record":"pipe:1"});
        }
        rows.push(json!({"kind":kind,"id":id,"source":person,"fields":fields}));
    }
    document["records"] = Value::Array(rows);
    let model = start.changed_text(&document.to_string()).unwrap();
    with_inputs(
        |sources| {
            Session::open(
                LIST.get_or_init(|| Capabilities::installed().unwrap()),
                model,
                swbpipe_app::WorkingPack::default(),
                sources,
                SolveJobRegistry::native().unwrap(),
                Default::default(),
            )
            .unwrap()
        },
        |sources| {
            sources.layout(&["bound-pipe", "next-row"]).unwrap();
            let library = json!({"version":"trial-4","records":{"bend-factors":{"kind":"bend","values":{
                "flexibility_in_plane":q(1.75,"1"),"flexibility_out_of_plane":q(1.45,"1"),
                "modifier_source":"Invented library curve"}}}});
            sources
                .add_library(
                    "sample",
                    "opened-library.json",
                    library.to_string().as_bytes(),
                )
                .unwrap();
        },
    )
}
