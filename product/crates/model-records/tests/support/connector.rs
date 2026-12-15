//! Storage of the coupled expansion joint in the public invented reference system.
use super::cantilever::{list, properties, q, row, set, text};
use open_pipe_stress_canonical_json::model::{Datum, Model, Record};
use serde_json::Value;

fn quantity(record: &mut Record, name: &str, data: &Value) {
    q(
        record,
        name,
        data["value"].as_f64().unwrap(),
        data["unit"].as_str().unwrap(),
    );
}

fn vector(record: &mut Record, name: &str, data: &Value) {
    for axis in ["x", "y", "z"] {
        q(
            record,
            &format!("{name}_{axis}"),
            data[axis].as_f64().unwrap(),
            data["unit"].as_str().unwrap(),
        );
    }
}

fn reference() -> Value {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../reference/fixtures/reference_system/reference_system.json"
    ))
    .unwrap();
    data["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "component:RS-EJ1")
        .unwrap()["objective_connector"]
        .clone()
}

#[test]
fn coupled_frame_and_rod_inputs_keep_their_values_units_and_identities() {
    let mut data = properties();
    let input = reference();
    let mut item = row("expansion_joint", "component:RS-EJ1");
    let span_id = input["topology"]["span_ref"].as_str().unwrap();
    text(&mut item, "replaces_span", span_id);
    let mut span = row("pipe", span_id);
    for (end, field) in [("end_i", "from_node"), ("end_j", "to_node")] {
        let key = input[end]["node_ref"].as_str().unwrap();
        data.records.push(row("node", key));
        text(&mut item, field, key);
        text(&mut span, field, key);
        vector(
            &mut item,
            &format!("{end}_offset"),
            &input[end]["offset_local"],
        );
    }
    data.records.push(span);
    for (field, frame) in [
        ("end_i_axes", &input["end_i"]["initial_node_axes_global"]),
        ("end_j_axes", &input["end_j"]["initial_node_axes_global"]),
        ("joint_axes", &input["connector_axes_global"]),
    ] {
        let mut axes = row("joint_axes", field);
        for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
            for (j, component) in ["x", "y", "z"].into_iter().enumerate() {
                q(
                    &mut axes,
                    &format!("{axis}{component}"),
                    frame[i][j].as_f64().unwrap(),
                    "1",
                );
            }
        }
        text(&mut item, field, field);
        data.records.push(axes);
    }
    let matrix = &input["stiffness"];
    let order = ["tx", "ty", "tz", "rx", "ry", "rz"];
    assert_eq!(matrix["coordinate_order"], serde_json::json!(order));
    let upper = matrix["upper_triangle"].as_array().unwrap();
    let mut at = 0;
    for (i, first) in order.iter().enumerate() {
        for second in &order[i..] {
            q(
                &mut item,
                &format!("work_{first}_{second}"),
                upper[at].as_f64().unwrap(),
                matrix["coefficient_unit"].as_str().unwrap(),
            );
            at += 1;
        }
    }
    assert_eq!(at, 21);
    assert_eq!(upper.len(), at);
    for key in ["translation_scale", "rotation_scale"] {
        quantity(&mut item, key, &matrix[key]);
    }
    for key in ["translation", "rotation"] {
        vector(&mut item, &format!("reference_{key}"), &input["q_ref"][key]);
    }
    quantity(
        &mut item,
        "installed_reference_temperature",
        &input["installed_reference_temperature"],
    );
    let pressure = &input["pressure_model"];
    quantity(&mut item, "effective_area", &pressure["effective_area"]);
    for (field, value) in [
        ("motion_basis", &input["motion_basis"]),
        (
            "temperature_applicability",
            &input["temperature_applicability"],
        ),
        ("reference_state", &input["reference_state"]),
        ("stiffness_representation", &matrix["representation"]),
        ("pressure_model", &pressure["kind"]),
        ("thrust_basis", &pressure["pressure_basis"]),
        ("pressure_thrust_reference", &pressure["source_reference"]),
        ("calibration", &input["calibration"]["kind"]),
        (
            "installed_geometry",
            &input["calibration"]["installed_geometry"],
        ),
        ("hardware", &input["hardware"]["kind"]),
        (
            "validity_statement",
            &input["provenance"]["validity_statement"],
        ),
    ] {
        text(&mut item, field, value.as_str().unwrap());
    }
    set(
        &mut item,
        "includes_pressure_dependent_tangent",
        Datum::Flag(
            input["calibration"]["includes_pressure_dependent_tangent"]
                .as_bool()
                .unwrap(),
        ),
    );
    for key in [
        "measurement_restraints",
        "basis_transform_reference",
        "source_reference",
    ] {
        text(&mut item, key, input["provenance"][key].as_str().unwrap());
        text(
            &mut item,
            &format!("stiffness_{key}"),
            matrix["provenance"][key].as_str().unwrap(),
        );
    }
    let mut ids = Vec::new();
    for rod in input["hardware"]["rods"].as_array().unwrap() {
        let id = rod["id"].as_str().unwrap();
        ids.push(id);
        let mut r = row("tie_rod", id);
        for key in ["law", "source_reference"] {
            text(&mut r, key, rod[key].as_str().unwrap());
        }
        for key in ["stiffness", "reference_extension"] {
            quantity(&mut r, key, &rod[key]);
        }
        for end in ["offset_i", "offset_j"] {
            for axis in ["x", "y", "z"] {
                quantity(&mut r, &format!("{end}_{axis}"), &rod[end][axis]);
            }
        }
        data.records.push(r);
    }
    assert_eq!(ids.len(), 2);
    list(&mut item, "rods", &ids);
    data.records.push(item);
    let model = Model::from_records(data.clone()).unwrap();
    let opened = Model::open(model.stored()).unwrap();
    assert_eq!(opened.records(), &data);
    assert_eq!(opened.state_id(), model.state_id());
    let joint = opened.get("component:RS-EJ1").unwrap();
    assert_eq!(joint.list("rods").unwrap(), ids);
    assert!(joint.quantity("axial").is_none());
    assert_eq!(joint.quantity("work_tx_tx").unwrap().unit, "N*m");
    assert_eq!(joint.quantity("effective_area").unwrap().value, 0.049);
    let mut changed = data.clone();
    q(
        changed.records.last_mut().unwrap(),
        "work_tx_rz",
        -147.25,
        "N*m",
    );
    let edited = model.changed(changed.clone()).unwrap();
    assert_ne!(edited.state_id(), model.state_id());
    assert_eq!(Model::open(edited.stored()).unwrap().records(), &changed);
    for (field, unit) in [
        ("work_tx_ry", "m"),
        ("reference_rotation_z", "N"),
        ("end_i_offset_x", "rad"),
    ] {
        let mut altered = data.clone();
        q(altered.records.last_mut().unwrap(), field, 1., unit);
        let refused = model.changed(altered).unwrap_err();
        assert_eq!(
            refused[0].path,
            format!("expansion_joint[component:RS-EJ1].{field}")
        );
    }
    let mut wrong = data.clone();
    list(wrong.records.last_mut().unwrap(), "rods", &[span_id]);
    assert_eq!(model.changed(wrong).unwrap_err()[0].code, "MODEL-VALUE");
    let mut untied = data;
    text(untied.records.last_mut().unwrap(), "hardware", "untied");
    assert_eq!(
        model.changed(untied.clone()).unwrap_err()[0].code,
        "MODEL-RODS"
    );
    list(untied.records.last_mut().unwrap(), "rods", &[]);
    model.changed(untied).unwrap();
}
