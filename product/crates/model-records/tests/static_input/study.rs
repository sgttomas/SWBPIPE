//! Small invented studies exercise the same opened-input path as a full model.
use super::*;

fn reopened(data: Draft) -> Result<Value, String> {
    let original = Model::from_records(data).unwrap();
    let opened = Model::open(original.stored()).unwrap();
    let input = opened.straight_static_input()?;
    assert_eq!(original.state_id(), opened.state_id());
    assert_eq!(original.records(), opened.records());
    Ok(input["model"].clone())
}

fn pressurised() -> Draft {
    let mut data = loaded(230.);
    let mut region = row("pressure_region", "inside");
    text(&mut region, "pressure_basis", "gauge");
    q(&mut region, "pressure", 75., "psi");
    list(&mut region, "members", &["pipe"]);
    list(&mut region, "terminals", &["inlet", "outlet"]);
    list(get(&mut data, "case"), "pressure_regions", &["inside"]);
    for (id, node) in [("inlet", "root"), ("outlet", "tip")] {
        let mut end = row("end", id);
        text(&mut end, "node", node);
        text(&mut end, "element", "pipe");
        text(&mut end, "kind", "closed");
        data.records.push(end);
    }
    data.records.push(region);
    data
}

#[test]
fn pressure_needs_an_explicit_treatment_and_two_closed_terminals_on_the_region() {
    let data = pressurised();
    let model = reopened(data.clone()).unwrap();
    assert_eq!(
        model["load_cases"][0]["pressure_regions"],
        json!([{
            "id":"inside","provenance":"inside","member_pipe_ids":["pipe"],
            "pressure_basis":"internal_differential_zero_external_v1",
            "pressure":{"value":75.,"unit":"psi"},
            "terminals":[
                {"node_ref":"root","closure_transfer":"transfers_to_wall","provenance":"inlet"},
                {"node_ref":"tip","closure_transfer":"transfers_to_wall","provenance":"outlet"}
            ]
        }])
    );
    for (id, field) in [
        ("cantilever", "pressure_treatment"),
        ("inside", "pressure_basis"),
        ("inside", "pressure"),
        ("inside", "terminals"),
        ("inside", "members"),
        ("outlet", "node"),
        ("inlet", "kind"),
    ] {
        let mut bad = data.clone();
        get(&mut bad, id).fields.remove(field).unwrap();
        assert!(reopened(bad).is_err(), "{field}");
    }
    for (id, field, choice) in [
        ("inside", "pressure_basis", "absolute"),
        ("outlet", "kind", "open"),
        ("inlet", "kind", "equipment"),
    ] {
        let mut bad = data.clone();
        text(get(&mut bad, id), field, choice);
        assert!(reopened(bad).unwrap_err().contains(id));
    }
    let mut bad = data;
    let mut unrelated = get(&mut bad, "pipe").clone();
    unrelated.id = "other".into();
    bad.records.push(unrelated);
    text(get(&mut bad, "outlet"), "element", "other");
    assert!(reopened(bad).unwrap_err().contains("outlet"));
}

#[test]
fn only_cases_with_an_entered_yes_take_the_lengthening_from_pressure() {
    let mut data = pressurised();
    let original = reopened(data.clone()).unwrap();
    let key = "pressure_elongation";
    let case = get(&mut data, "case");
    set(case, key, Datum::Flag(false));
    assert_eq!(reopened(data.clone()).unwrap(), original);
    let mut unanswered = get(&mut data, "case").clone();
    unanswered.id = "unanswered".into();
    unanswered.fields.remove(key).unwrap();
    data.records.push(unanswered);
    for id in ["running", "restart"] {
        let mut selected = get(&mut data, "case").clone();
        selected.id = id.into();
        set(&mut selected, key, Datum::Flag(true));
        data.records.push(selected);
    }
    data.records.reverse();
    let model = reopened(data.clone()).unwrap();
    assert_eq!(
        model["model_settings"],
        json!({"pressure_elongation":{"operating_load_cases":["restart","running"]}})
    );
    for case in model["load_cases"].as_array().unwrap() {
        assert!(case.get(key).is_none());
        assert_eq!(
            case["pressure_regions"],
            original["load_cases"][0]["pressure_regions"]
        );
    }
    for id in ["running", "restart"] {
        get(&mut data, id).fields.remove(key);
    }
    assert!(reopened(data).unwrap().get("model_settings").is_none());
}

#[test]
fn a_dry_line_cannot_drop_a_request_for_pressure_lengthening() {
    let mut data = loaded(230.);
    data.project.fields.remove("pressure_treatment").unwrap();
    let key = "pressure_elongation";
    let dry = reopened(data.clone()).unwrap();
    set(get(&mut data, "case"), key, Datum::Flag(false));
    assert_eq!(reopened(data.clone()).unwrap(), dry);
    set(get(&mut data, "case"), key, Datum::Flag(true));
    let reason = reopened(data).unwrap_err();
    assert!(
        reason.contains("case[case].pressure_elongation") && reason.contains("pressure treatment")
    );
}

#[test]
fn temperature_intervals_and_absolute_modulus_selection_travel_separately() {
    let mut data = pressurised();
    for (name, t, e) in [("cold", 20., 210.), ("hot", 120., 190.)] {
        let mut point = row("material_point", name);
        text(&mut point, "material", "material");
        q(&mut point, "temperature", t, "degC");
        q(&mut point, "elastic_modulus", e, "GPa");
        q(&mut point, "poisson_ratio", 0.28, "1");
        q(&mut point, "expansion_coefficient", 1.2e-5, "1/K");
        data.records.push(point);
    }
    let mut thermal = row("temperature_load", "change");
    list(&mut thermal, "elements", &["pipe"]);
    q(&mut thermal, "interval", 90., "degF");
    let mut other = get(&mut data, "case").clone();
    other.id = "run".into();
    q(&mut other, "modulus_basis_temperature", 70., "degC");
    list(&mut other, "loads", &["change", "tip-action"]);
    data.records.extend([thermal, other]);
    data.records.reverse();
    let model = reopened(data.clone()).unwrap();
    let cases = &model["load_cases"];
    assert_eq!(cases[0]["id"], "run");
    assert_eq!(
        cases[0]["modulus_basis_temperature"],
        json!({"value":70.,"unit":"degC"})
    );
    assert!(cases[1].get("modulus_basis_temperature").is_none());
    let loads = &cases[0]["primitive_loads"];
    assert_eq!(loads[0]["category"], "thermal");
    assert_eq!(loads[0]["target"], json!({"type":"element","pipe":"pipe"}));
    assert_eq!(loads[0]["dimension"], "temperature_interval");
    assert_eq!(loads[0]["magnitude"], json!({"value":90.,"unit":"degF"}));
    assert_ne!(loads[1]["id"], cases[1]["primitive_loads"][0]["id"]);
    let point = &model["materials"][0]["temperature_points"][0];
    assert_eq!(point["id"], "hot");
    assert_eq!(point["elastic_modulus"], json!({"value":190.,"unit":"GPa"}));
    assert_eq!(
        point["thermal_expansion_coefficient"],
        json!({"value":1.2e-5,"unit":"1/K"})
    );
    assert_eq!(point["poisson_ratio"]["value"], 0.28);
    for key in ["temperature", "poisson_ratio", "elastic_modulus"] {
        let mut bad = data.clone();
        get(&mut bad, "cold").fields.remove(key);
        assert!(reopened(bad).unwrap_err().contains(key));
    }
    q(get(&mut data, "change"), "temperature", 70., "degC");
    assert!(reopened(data).unwrap_err().contains("temperature"));
}

#[test]
fn explicit_weight_never_generates_a_second_load_or_reclassifies_an_applied_force() {
    let mut data = loaded(18.);
    let mut plain = data.clone();
    set(
        get(&mut plain, "tip-action"),
        "is_weight",
        Datum::Flag(false),
    );
    assert_eq!(reopened(plain).unwrap(), reopened(data.clone()).unwrap());
    q(get(&mut data, "material"), "density", 7900., "kg/m^3");
    let pipe = get(&mut data, "pipe");
    text(pipe, "bare_basis", "from_section");
    text(pipe, "conversion_basis", "mass_per_length");
    q(pipe, "conversion_gravity", 9.8, "m/s^2");
    q(pipe, "insulation_thickness", 1., "in");
    q(pipe, "insulation_density", 155., "kg/m^3");
    let mut values = row("operating_values", "fluid");
    text(&mut values, "element", "pipe");
    text(&mut values, "condition", "running");
    q(&mut values, "contents_density", 789., "kg/m^3");
    let mut uniform = row("distributed_load", "uniform");
    text(&mut uniform, "element", "pipe");
    text(&mut uniform, "axes", "model");
    q(&mut uniform, "z", -18., "N/m");
    set(&mut uniform, "is_weight", Datum::Flag(true));
    let mut force = row("point_load", "body");
    text(&mut force, "node", "tip");
    text(&mut force, "axes", "model");
    q(&mut force, "force_z", -8., "lbf");
    q(&mut force, "moment_x", 9., "N*m");
    set(&mut force, "is_weight", Datum::Flag(true));
    list(
        get(&mut data, "case"),
        "loads",
        &["uniform", "body", "tip-action"],
    );
    data.records
        .extend([uniform, force, row("condition", "running"), values]);
    let model = reopened(data.clone()).unwrap();
    let pipe = &model["pipe_segments"][0];
    assert_eq!(pipe["section"]["material_density"]["value"], 7900.);
    assert_eq!(pipe["section"]["insulation_thickness"]["unit"], "in");
    assert_eq!(pipe["section"]["insulation_density"]["value"], 155.);
    assert!(pipe["section"].get("contents_density").is_none());
    let set_record = &model["condition_sets"][0];
    assert_eq!(pipe["condition_set_ref"], set_record["id"]);
    assert_eq!(
        set_record["conditions"][0],
        json!({"key":"running","contents_density":{"unit":"kg/m^3","value":789.}})
    );
    let case = &model["load_cases"][0];
    assert!(case.get("condition_use").is_none());
    let loads = case["primitive_loads"].as_array().unwrap();
    assert_eq!(loads.len(), 5);
    for (load, (source, direction, category, amount, unit)) in loads.iter().zip([
        ("uniform", "global_z", "weight", -18., "N/m"),
        ("body", "global_z", "weight", -8., "lbf"),
        ("body", "rotation_x", "weight", 9., "N*m"),
        ("tip-action", "global_y", "concentrated_force", 18., "N"),
        ("tip-action", "global_z", "concentrated_force", -400., "N"),
    ]) {
        assert_eq!(load["provenance"], source);
        assert_eq!(load["category"], category);
        assert_eq!(load["direction"], direction);
        assert_eq!(load["magnitude"], json!({"unit":unit,"value":amount}));
    }
    assert_ne!(loads[1]["id"], loads[2]["id"]);
    for (id, key) in [
        ("pipe", "bare_basis"),
        ("pipe", "conversion_basis"),
        ("pipe", "conversion_gravity"),
        ("pipe", "insulation_density"),
        ("material", "density"),
    ] {
        let mut bad = data.clone();
        get(&mut bad, id).fields.remove(key);
        assert!(reopened(bad).is_err(), "{key}");
    }
    for key in ["start", "end"] {
        let mut bad = data.clone();
        q(get(&mut bad, "uniform"), key, 1., "m");
        assert!(reopened(bad).unwrap_err().contains(key));
    }
    let mut selected = data.clone();
    text(get(&mut selected, "case"), "contents_condition", "running");
    assert!(reopened(selected)
        .unwrap_err()
        .contains("contents_condition"));
    get(&mut data, "uniform").fields.remove("is_weight");
    let applied = reopened(data.clone()).unwrap();
    assert_eq!(
        applied["load_cases"][0]["primitive_loads"][0]["category"],
        "distributed_force"
    );
    set(get(&mut data, "uniform"), "is_weight", Datum::Flag(false));
    assert_eq!(applied, reopened(data).unwrap());
}

fn contacts() -> Draft {
    let mut data = loaded(20.);
    text(&mut data.project, "up", "-Y");
    let pipe = get(&mut data, "pipe");
    q(pipe, "local_y_y", 0., "1");
    q(pipe, "local_y_z", -1., "1");
    text(pipe, "to_node", "mid");
    let mut second = pipe.clone();
    second.id = "tail".into();
    text(&mut second, "from_node", "mid");
    text(&mut second, "to_node", "tip");
    let mut middle = get(&mut data, "tip").clone();
    middle.id = "mid".into();
    q(&mut middle, "x", 1., "m");
    data.records.extend([middle, second]);
    for (name, family, axis, sense) in [
        ("slide", "friction", "UX", None),
        ("base", "rest", "UY", Some("both")),
        ("lift", "rest", "UY", Some("negative")),
        ("stop", "gap", "UZ", Some("positive")),
    ] {
        let mut support = row("support", name);
        text(&mut support, "family", family);
        text(
            &mut support,
            "node",
            if name == "lift" { "mid" } else { "tip" },
        );
        list(&mut support, "restraints", &[axis]);
        if let Some(sense) = sense {
            text(&mut support, "sense", sense);
        }
        data.records.push(support);
    }
    let friction = get(&mut data, "slide");
    text(friction, "normal_support", "base");
    q(friction, "friction_coefficient", 0.27, "1");
    q(get(&mut data, "stop"), "gap", 3., "mm");
    data
}

#[test]
fn signed_contact_laws_use_the_named_translation_regardless_of_up_or_local_y() {
    let mut data = contacts();
    let model = reopened(data.clone()).unwrap();
    let supports = &model["supports"];
    assert_eq!(
        model["pipe_segments"][0]["y_reference"],
        json!({"x":0.,"y":0.,"z":-1.})
    );
    assert_eq!(
        supports[1]["nonlinear"],
        json!({
            "behavior":"friction","initial_state":"sticking","dof":"UX",
            "friction_coefficient":{"unit":"1","value":0.27},
            "normal_reaction_source":{"support_ref":"base","dof":"UY"}
        })
    );
    assert_eq!(supports[2]["family"], "guide");
    assert_eq!(supports[2]["restraints"], json!(["UY"]));
    assert_eq!(
        supports[3]["nonlinear"],
        json!({
            "behavior":"lift_off","dof":"UY","contact_when":"negative_reaction","initial_state":"active"
        })
    );
    assert_eq!(
        supports[4]["nonlinear"],
        json!({
            "behavior":"gap","dof":"UZ","closes_when":"positive_displacement","initial_state":"inactive","gap":{"value":3.,"unit":"mm"}
        })
    );
    for i in [1, 3, 4] {
        assert_eq!(supports[i]["restraints"], json!([]));
        assert_eq!(supports[i]["family"], "nonlinear");
    }
    let loads = &model["load_cases"][0]["primitive_loads"];
    assert_eq!(loads[0]["direction"], "global_y");
    assert_eq!(loads[0]["magnitude"]["value"], 20.);
    assert_eq!(loads[1]["direction"], "global_z");
    assert_eq!(loads[1]["magnitude"]["value"], -400.);
    text(&mut data.project, "up", "+X");
    assert_eq!(reopened(data.clone()).unwrap(), model);
    text(get(&mut data, "stop"), "sense", "negative");
    text(get(&mut data, "lift"), "sense", "positive");
    let other = reopened(data).unwrap();
    assert_eq!(
        other["supports"][3]["nonlinear"]["contact_when"],
        "positive_reaction"
    );
    assert_eq!(
        other["supports"][4]["nonlinear"]["closes_when"],
        "negative_displacement"
    );
}

#[test]
fn a_bilateral_rest_uses_a_rigid_family_that_accepts_its_translation() {
    for (axis, family) in [("UX", "guide"), ("UY", "guide"), ("UZ", "vertical_support")] {
        let mut data = contacts();
        data.records.retain(|r| r.id != "slide" && r.id != "stop");
        list(get(&mut data, "base"), "restraints", &[axis]);
        let model = reopened(data).unwrap();
        let bearing = &model["supports"][1];
        assert_eq!(bearing["id"], "base");
        assert_eq!(bearing["provenance"], "base");
        assert_eq!(bearing["family"], family);
        assert_eq!(bearing["restraints"], json!([axis]));
        assert!(bearing.get("nonlinear").is_none());
    }
}

#[test]
fn ambiguous_contact_properties_cannot_become_rigid_restraints() {
    let data = contacts();
    for id in ["slide", "base", "lift", "stop"] {
        for axes in [&[][..], &["RX"], &["UX", "UY"]] {
            let mut bad = data.clone();
            list(get(&mut bad, id), "restraints", axes);
            assert!(reopened(bad).unwrap_err().contains(id));
        }
    }
    for (id, key) in [
        ("stop", "gap"),
        ("stop", "sense"),
        ("lift", "sense"),
        ("slide", "friction_coefficient"),
        ("slide", "normal_support"),
    ] {
        let mut bad = data.clone();
        get(&mut bad, id).fields.remove(key);
        assert!(reopened(bad).is_err(), "{id} {key}");
    }
    for (id, key, choice) in [
        ("stop", "sense", "both"),
        ("slide", "normal_support", "lift"),
        ("base", "node", "root"),
    ] {
        let mut bad = data.clone();
        text(get(&mut bad, id), key, choice);
        assert!(reopened(bad).is_err(), "{id} {key}");
    }
    let mut bearing = data.clone();
    text(get(&mut bearing, "base"), "sense", "negative");
    assert_eq!(
        reopened(bearing).unwrap()["supports"][1]["nonlinear"]["normal_reaction_source"]
            ["support_ref"],
        "base"
    );
    let mut bad = data;
    list(get(&mut bad, "slide"), "restraints", &["UY"]);
    assert!(reopened(bad).unwrap_err().contains("normal_support"));
}

fn fitting(kind: &str) -> Draft {
    let mut data = pressurised();
    let member = get(&mut data, "pipe");
    member.kind = kind.into();
    text(member, "geometry_source", "invented dimensions");
    text(member, "modifier_source", "invented modifiers");
    if kind == "bend" {
        q(member, "radius", 2., "m");
        q(member, "flexibility_in_plane", 1.2, "1");
        q(member, "flexibility_out_of_plane", 1.6, "1");
        let mut factors = row("intensification", "pair");
        text(&mut factors, "element", "pipe");
        text(&mut factors, "place", "whole_bend");
        q(&mut factors, "in_plane", 2.1, "1");
        q(&mut factors, "out_of_plane", 1.9, "1");
        data.records.insert(0, factors);
    } else {
        set(member, "use_pipe_section", Datum::Flag(true));
        q(member, "component_weight", 55., "lbf");
        q(member, "stiffness_scale", 9., "1");
        text(member, "stiffness_behaviour_reference", "invented scaling");
        q(member, "rigid_body_length", 2000., "mm");
        q(member, "end_a_size", 200., "mm");
        q(member, "end_b_size", 0.2, "m");
        q(member, "centre_of_gravity_x", -1., "m");
        q(member, "centre_of_gravity_y", 2., "in");
        q(member, "centre_of_gravity_z", -35., "mm");
    }
    data
}

#[test]
fn bend_plane_factors_and_whole_arc_intensification_belong_to_one_physical_member() {
    let mut data = fitting("bend");
    let model = reopened(data.clone()).unwrap();
    let c = &model["components"][0];
    assert_eq!(c["kind"], "bend");
    assert_eq!(c["node"], "root");
    assert_eq!(c["provenance"], "pipe");
    assert_ne!(c["id"], "pipe");
    assert_eq!(
        c["geometry"]["bend_pipe_ref"],
        model["pipe_segments"][0]["id"]
    );
    assert_eq!(
        c["mechanics_interface"]["solver_consumption"],
        "curved_bend_macro_element"
    );
    assert_eq!(
        c["modifiers"],
        json!({
            "source_reference":"invented modifiers",
            "flexibility_in_plane":{"value":1.2,"unit":"1"},
            "flexibility_out_of_plane":{"value":1.6,"unit":"1"},
            "sif_in_plane_user_value":{"value":2.1,"unit":"1"},
            "sif_out_of_plane_user_value":{"value":1.9,"unit":"1"}
        })
    );
    text(get(&mut data, "pipe"), "number", "new number");
    text(get(&mut data, "pipe"), "name", "new description");
    assert_eq!(reopened(data.clone()).unwrap(), model);
    for (id, key) in [
        ("pipe", "flexibility_out_of_plane"),
        ("pipe", "geometry_source"),
        ("pipe", "radius"),
        ("pair", "in_plane"),
    ] {
        let mut bad = data.clone();
        get(&mut bad, id).fields.remove(key);
        assert!(reopened(bad).unwrap_err().contains(key));
    }
    for place in ["start", "end", "along"] {
        let mut local = data.clone();
        text(get(&mut local, "pair"), "place", place);
        if place == "along" {
            q(get(&mut local, "pair"), "distance", 0.6, "m");
        }
        let refusal = reopened(local).unwrap_err();
        assert!(refusal.contains("intensification[pair].place") && refusal.contains("whole_bend"));
    }
    assert!(c["geometry"].get("bend_angle").is_none());
    q(get(&mut data, "pipe"), "angle", 60., "deg");
    let explicit = reopened(data).unwrap();
    assert_eq!(
        explicit["components"][0]["geometry"]["bend_angle"],
        json!({"value":60.,"unit":"deg"})
    );
}

#[test]
fn body_offsets_are_measured_from_the_far_node_and_never_add_a_load() {
    for kind in ["flange", "valve"] {
        let data = fitting(kind);
        let model = reopened(data.clone()).unwrap();
        let c = &model["components"][0];
        assert_eq!(c["kind"], kind);
        assert_eq!(c["node"], "tip");
        assert_eq!(c["geometry"]["rigid_pipe_ref"], "pipe");
        assert_eq!(c["geometry"]["weight"], json!({"value":55.,"unit":"lbf"}));
        assert_eq!(
            c["geometry"]["center_of_gravity"],
            json!({"unit":"m","x":-1.,"y":0.0508,"z":-0.035})
        );
        assert_eq!(c["modifiers"]["stiffness_scaling_user_value"]["value"], 9.);
        assert_eq!(
            model["load_cases"][0]["primitive_loads"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        for key in [
            "use_pipe_section",
            "centre_of_gravity_y",
            "modifier_source",
            "stiffness_scale",
        ] {
            let mut bad = data.clone();
            get(&mut bad, "pipe").fields.remove(key);
            assert!(reopened(bad).unwrap_err().contains(key));
        }
        let mut no_section = data.clone();
        set(
            get(&mut no_section, "pipe"),
            "use_pipe_section",
            Datum::Flag(false),
        );
        assert!(reopened(no_section)
            .unwrap_err()
            .contains("use_pipe_section"));
        for (key, unit) in [
            ("rigid_body_length", "m"),
            ("end_a_size", "mm"),
            ("end_b_size", "mm"),
            ("component_weight", "N"),
            ("stiffness_scale", "1"),
        ] {
            for invalid in [0., -1.] {
                let mut bad = data.clone();
                q(get(&mut bad, "pipe"), key, invalid, unit);
                assert!(reopened(bad).unwrap_err().contains(key));
            }
        }
        let mut mass = data;
        q(get(&mut mass, "pipe"), "component_weight", 55., "kg");
        assert!(reopened(mass).unwrap_err().contains("component_weight"));
    }
}

#[test]
fn derived_component_identity_cannot_alias_an_unrelated_record() {
    for kind in ["bend", "valve", "flange"] {
        let file = Model::from_records(fitting(kind)).unwrap();
        let id = "component:4:pipe";
        assert!(file.get(id).is_none());
        assert_eq!(file.solved_record(id), file.get("pipe"));
        for unrelated in ["component:04:pipe", "component:3:pipe", "component:4:root"] {
            assert!(file.solved_record(unrelated).is_none());
        }
    }
    let mut data = fitting("bend");
    let model = reopened(data.clone()).unwrap();
    let id = model["components"][0]["id"].as_str().unwrap();
    data.records.push(row("line", id));
    assert!(reopened(data).unwrap_err().contains(id));
}

#[test]
fn a_shared_material_cannot_choose_another_members_weight_basis() {
    let mut data = loaded(9.);
    let mut other = get(&mut data, "pipe").clone();
    other.id = "next".into();
    text(&mut other, "bare_basis", "from_section");
    text(&mut other, "conversion_basis", "mass_per_length");
    q(&mut other, "conversion_gravity", 9.7, "m/s^2");
    q(get(&mut data, "material"), "density", 7750., "kg/m^3");
    data.records.push(other);
    assert!(reopened(data)
        .unwrap_err()
        .contains("pipe[pipe].bare_basis"));
}
