//! Check model contents independently of any solver result.
#[path = "support/cantilever.rs"]
mod cantilever;
#[path = "support/connector.rs"]
mod connector;
use cantilever::*;
use open_pipe_stress_canonical_json::model::*;
use serde_json::{json, Value};

fn input(data: Draft) -> Result<Value, String> {
    Model::from_records(data).unwrap().straight_static_input()
}

#[test]
fn all_supplied_properties_and_associations_reach_their_exact_solver_members() {
    let baseline = loaded(1000.);
    let request = input(baseline.clone()).unwrap();
    let point = |axis: &str, f: f64| {
        json!({
        "target":{"type":"node","node":"tip"},"category":"concentrated_force",
        "provenance":"tip-action","dimension":"force","direction":format!("global_{axis}"),
        "magnitude":{"value":f,"unit":"N"},"id":format!("action:4:case:10:tip-action:force_{axis}")})
    };
    let expected = json!({
        "materials":[],
        "model":{
            "schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model",
            "analysis_status":{"mechanics":"ready_for_preview_diagnostics",
                "professional_acceptance":"not_provided","rule_check":"not_performed_user_rule_inputs_missing"},
            "project":{"id":"cantilever","units":{"length":"m","angle":"rad","stress":"Pa","pressure":"Pa","force":"N","temperature":"degC"}},
            "pressure_contract":{"mode":"exact_pressure_v3","version":"3.0.0","shear_model":"euler_bernoulli"},
            "nodes":[{"id":"root","provenance":"root","position":{"x":0.0,"y":0.0,"z":0.0}},
                     {"id":"tip","provenance":"tip","position":{"x":2.0,"y":0.0,"z":0.0}}],
            "supports":[{"id":"anchor","node":"root","provenance":"anchor","family":"anchor",
                         "restraints":["UX","UY","UZ","RX","RY","RZ"]}],
            "pipe_segments":[{"id":"pipe","provenance":"pipe","from":"root","to":"tip","material":"material",
                "y_reference":{"x":0.0,"y":1.0,"z":0.0},"section":{"outside_diameter":{"value":0.2,"unit":"m"},
                    "wall_thickness":{"value":0.01,"unit":"m"},"corrosion_allowance":{"value":0.0,"unit":"m"}}}],
            "materials":[{"id":"material","provenance":"material","elastic_modulus":{"value":200000000000.0,"unit":"Pa"},
                "poisson_ratio":{"value":0.3,"unit":"1"},"constitutive_basis":"homogeneous_isotropic_E_nu_v1"}],
            "load_cases":[{"id":"case","provenance":"case","pressure_regions":[],"primitive_loads":[point("y",1000.),point("z",-400.)]}]
        }
    });
    assert_eq!(request, expected);
    let mut decorated = baseline;
    decorated.records.extend([
        row("spectrum", "response"),
        row("spectrum_point", "reading"),
        row("intended_finding", "finding"),
        row("import_frame", "map"),
        row("line", "line"),
    ]);
    for rec in &mut decorated.records {
        text(rec, "name", "renamed");
        list(rec, "tags", &["checked"]);
        text(rec, "notes", "local note");
        if matches!(rec.kind.as_str(), "support" | "pipe" | "case" | "node") {
            text(rec, "number", "7");
        }
    }
    get(&mut decorated, "tip").fields.insert(
        "number".to_string(),
        Field {
            offered: Some(Datum::Text("9".into())),
            entered: None,
        },
    );
    assert_eq!(input(decorated).unwrap(), expected);
}

#[test]
fn editing_one_component_does_not_change_axes_or_units_on_the_others() {
    let mut data = loaded(1000.);
    set(
        get(&mut data, "tip-action"),
        "occasional",
        Datum::Flag(true),
    );
    q(get(&mut data, "tip"), "y", 2., "in");
    q(get(&mut data, "tip"), "z", 75., "mm");
    q(get(&mut data, "pipe"), "local_y_x", 0.5, "1");
    q(get(&mut data, "pipe"), "local_y_z", -0.25, "1");
    for (f, v) in [
        ("force_x", 1.),
        ("moment_x", 4.),
        ("moment_y", 5.),
        ("moment_z", 6.),
    ] {
        q(
            get(&mut data, "tip-action"),
            f,
            v,
            if f.starts_with("moment") { "N*m" } else { "N" },
        );
    }
    let request = input(data).unwrap();
    let model = &request["model"];
    assert_eq!(
        model["nodes"][1]["position"],
        json!({"x":2.0,"y":0.0508,"z":0.075})
    );
    assert_eq!(
        model["pipe_segments"][0]["y_reference"],
        json!({"x":0.5,"y":1.0,"z":-0.25})
    );
    let loads = model["load_cases"][0]["primitive_loads"]
        .as_array()
        .unwrap();
    assert_eq!(loads.len(), 6);
    for (row, (component, amount)) in loads.iter().zip([
        ("global_x", 1.),
        ("global_y", 1000.),
        ("global_z", -400.),
        ("rotation_x", 4.),
        ("rotation_y", 5.),
        ("rotation_z", 6.),
    ]) {
        assert_eq!(row["direction"], component);
        assert_eq!(row["magnitude"]["value"], amount);
        if component.starts_with("rotation") {
            assert_eq!(row["magnitude"]["unit"], "N*m");
            assert_eq!(row["category"], "concentrated_moment");
            assert_eq!(row["dimension"], "moment");
        }
    }
}

#[test]
fn the_solver_cut_does_not_fill_missing_member_data() {
    for data in [properties(), geometry(properties())] {
        assert_eq!(
            input(data).unwrap_err(),
            "project[cantilever].load_cases is missing"
        );
    }
    let good = loaded(1000.);
    for (id, fields) in [
        ("cantilever", "up shear_model"),
        ("material", "elastic_modulus poisson_ratio"),
        ("section", "outside_diameter wall_thickness"),
        ("tip", "x y z"),
        (
            "pipe",
            "from_node to_node local_y_x local_y_y local_y_z section material",
        ),
        ("anchor", "node family restraints"),
        ("case", "loads"),
        ("tip-action", "node"),
    ] {
        for field in fields.split_whitespace() {
            let mut trial = good.clone();
            let row = get(&mut trial, id);
            row.fields.remove(field).unwrap();
            let expected = format!("{}[{id}].{field} is missing", row.kind);
            assert_eq!(input(trial).unwrap_err(), expected);
        }
    }
    let mut data = good.clone();
    q(get(&mut data, "tip"), "z", f64::from_bits(1), "mm");
    assert!(input(data).unwrap_err().contains("underflows"));
    let mut empty = good;
    let load = get(&mut empty, "tip-action");
    load.fields.remove("force_y");
    load.fields.remove("force_z");
    assert_eq!(
        input(empty).unwrap_err(),
        "point_load[tip-action].force or moment is missing"
    );
}

#[test]
fn unanswered_dry_fields_stay_absent_without_changing_the_stored_model() {
    let mut draft = loaded(1000.);
    for (id, field, path) in [
        (
            "cantilever",
            "pressure_treatment",
            "/model/pressure_contract",
        ),
        (
            "material",
            "constitutive_basis",
            "/model/materials/0/constitutive_basis",
        ),
        (
            "section",
            "corrosion_allowance",
            "/model/pipe_segments/0/section/corrosion_allowance",
        ),
        (
            "case",
            "pressure_regions",
            "/model/load_cases/0/pressure_regions",
        ),
    ] {
        let mut trial = loaded(1000.);
        let row = get(&mut trial, id);
        row.fields.remove(field).unwrap();
        let reason = format!("{}[{id}].{field} is missing", row.kind);
        let model = Model::from_records(trial.clone()).unwrap();
        let reopened = Model::open(model.stored()).unwrap();
        assert!(
            reopened
                .straight_static_input()
                .unwrap()
                .pointer(path)
                .is_none(),
            "{field}"
        );
        assert_eq!(reopened.weight_plan_model().unwrap_err(), reason);
        assert_eq!(reopened.records(), &trial);
        get(&mut draft, id).fields.remove(field).unwrap();
    }
    get(&mut draft, "material").fields.remove("poisson_ratio");
    assert_eq!(
        input(draft.clone()).unwrap_err(),
        "material[material].poisson_ratio is missing"
    );
    q(get(&mut draft, "material"), "shear_modulus", 80., "GPa");
    let model = Model::from_records(draft.clone()).unwrap();
    let request = model.straight_static_input().unwrap();
    assert_eq!(
        request["model"]["model_settings"],
        json!({"shear_model":"euler_bernoulli"})
    );
    assert_eq!(
        request["model"]["materials"][0],
        json!({
            "id":"material", "provenance":"material",
            "elastic_modulus":{"value":200000000000.0,"unit":"Pa"},
            "shear_modulus":{"value":80.0,"unit":"GPa"}
        })
    );
    assert_eq!(model.records(), &draft);
    text(
        get(&mut draft, "material"),
        "constitutive_basis",
        "homogeneous_isotropic_E_nu_v1",
    );
    assert_eq!(
        input(draft).unwrap_err(),
        "material[material].poisson_ratio is missing"
    );
}

#[test]
fn unresolved_pressure_inputs_are_never_projected_as_a_dry_point_case() {
    let mut draft = loaded(1000.);
    draft.project.fields.remove("pressure_treatment");
    get(&mut draft, "section")
        .fields
        .remove("corrosion_allowance");
    get(&mut draft, "case").fields.remove("pressure_regions");
    let mut direct = draft.clone();
    direct.records.push(row("pressure_load", "pressure"));
    list(
        get(&mut direct, "case"),
        "loads",
        &["tip-action", "pressure"],
    );
    assert_eq!(
        input(direct).unwrap_err(),
        "This model cannot be solved while it holds pressure load pressure. \
         Pressure is read from pressure regions, not from pressure loads. \
         Before deleting the load, make sure a pressure region holds this pressure \
         and is listed in every case that should carry it."
    );
    let mut assigned = draft.clone();
    assigned.records.push(row("condition", "operating"));
    text(
        get(&mut assigned, "case"),
        "pressure_condition",
        "operating",
    );
    assert_eq!(
        input(assigned).unwrap_err(),
        "case[case].pressure_condition has no static mapping yet"
    );
    draft.records.push(row("pressure_region", "region"));
    list(get(&mut draft, "case"), "pressure_regions", &["region"]);
    assert_eq!(
        input(draft).unwrap_err(),
        "case[case].pressure_regions requires pressure inputs"
    );
}

#[test]
fn an_unused_wind_profile_is_stored_without_changing_the_static_request() {
    let base = Model::from_records(loaded(1000.)).unwrap();
    let expected = base.straight_static_input().unwrap();
    let mut data = base.records().clone();
    let mut profile = row("wind_profile", "hill");
    q(&mut profile, "datum_elevation", 5., "ft");
    data.records.insert(0, profile);
    data.records.push(row("wind_profile", "valley"));
    let with_profile = base.changed(data.clone()).unwrap();
    q(get(&mut data, "hill"), "datum_elevation", 12., "ft");
    let edited = with_profile.changed(data).unwrap();
    assert_ne!(base.state_id(), with_profile.state_id());
    assert_ne!(with_profile.state_id(), edited.state_id());
    for (model, elevation) in [(with_profile, 5.), (edited, 12.)] {
        let reopened = Model::open(model.stored()).unwrap();
        let datum = reopened
            .get("hill")
            .unwrap()
            .quantity("datum_elevation")
            .unwrap();
        assert_eq!((datum.value, datum.unit.as_str()), (elevation, "ft"));
        assert_eq!(reopened.straight_static_input().unwrap(), expected);
        assert_eq!(
            reopened.weight_plan_model().unwrap_err(),
            "wind_profile[hill] requires a separate solver mapping"
        );
    }
}

#[test]
fn a_wind_level_or_load_keeps_its_profile_in_the_mapping_check() {
    for kind in ["wind_level", "wind_load"] {
        let mut data = loaded(1000.);
        let spare = row("wind_profile", "hill");
        let linked = row("wind_profile", "hill-2");
        let mut reference = row(kind, "east");
        text(&mut reference, "profile", &linked.id);
        data.records.splice(0..0, [spare, linked, reference]);
        assert_eq!(
            input(data.clone()).unwrap_err(),
            "wind_profile[hill-2] requires a separate solver mapping"
        );
        data.records.swap(1, 2);
        let expected = if kind == "wind_load" {
            "This model cannot be solved while it holds wind load east. The solver has no input for this kind of load."
        } else {
            "wind_level[east] requires a separate solver mapping"
        };
        assert_eq!(input(data).unwrap_err(), expected);
    }
}

#[test]
fn a_load_without_solver_input_is_named_the_same_wherever_it_is_stored() {
    let static_kinds = [
        ("pressure_load", "pressure load"),
        ("weight_load", "weight load"),
        ("imposed_motion", "imposed motion"),
        ("wind_load", "wind load"),
        ("seismic_load", "seismic load"),
        ("occasional_load", "occasional load"),
    ];
    // Why: The planner also has no input for two loads that a static solve accepts.
    let plan_kinds = [
        ("distributed_load", "distributed load"),
        ("temperature_load", "temperature load"),
    ];
    for (kind, words) in static_kinds.into_iter().chain(plan_kinds) {
        for (name, shown) in [
            (None, "L-7"),
            (Some("L-7"), "L-7"),
            (Some("Header test"), "\"Header test\" (L-7)"),
        ] {
            for (first, used) in [(true, true), (false, true), (true, false), (false, false)] {
                let mut data = loaded(1000.);
                let mut load = row(kind, "L-7");
                if let Some(name) = name {
                    text(&mut load, "name", name);
                }
                if used {
                    list(get(&mut data, "case"), "loads", &["tip-action", "L-7"]);
                }
                let at = if first { 0 } else { data.records.len() };
                data.records.insert(at, load);
                let model = Model::from_records(data).unwrap();
                let ends = |solver: &str| match (kind, solver) {
                    ("pressure_load", "solver") => {
                        "Pressure is read from pressure regions, not from pressure loads. \
                         Before deleting the load, make sure a pressure region holds this pressure \
                         and is listed in every case that should carry it."
                            .to_string()
                    }
                    ("pressure_load", _) => "The self-weight plan accepts no pressure, \
                         neither as a pressure load nor in a pressure region."
                        .to_string(),
                    _ => format!("The {solver} has no input for this kind of load."),
                };
                let at = format!("{kind} name={name:?} first={first} used={used}");
                if static_kinds.contains(&(kind, words)) {
                    assert_eq!(
                        model.straight_static_input().unwrap_err(),
                        format!(
                            "This model cannot be solved while it holds {words} {shown}. {}",
                            ends("solver")
                        ),
                        "{at}"
                    );
                }
                assert_eq!(
                    model.weight_plan_model().unwrap_err(),
                    format!(
                        "Self-weight cannot be planned for this model while it holds {words} {shown}. {}",
                        ends("self-weight plan")
                    ),
                    "{at}"
                );
            }
        }
    }
}

#[test]
fn an_unmapped_mechanical_input_cannot_fall_out_of_a_straight_solve() {
    let mut hydro = loaded(1000.);
    set(get(&mut hydro, "case"), "hydrostatic", Datum::Flag(true));
    assert_eq!(
        input(hydro).unwrap_err(),
        "case[case].hydrostatic has no static mapping yet"
    );
    let mut load = loaded(1000.);
    text(get(&mut load, "tip-action"), "axes", "local");
    assert!(input(load)
        .unwrap_err()
        .contains("requires model coordinates"));
    let mut other = loaded(1000.);
    other.records.insert(0, row("valve", "V"));
    assert!(input(other)
        .unwrap_err()
        .contains("requires a separate solver mapping"));
    let mut gravity = loaded(1000.);
    gravity.records.push(row("weight_load", "g"));
    list(get(&mut gravity, "case"), "loads", &["g"]);
    assert_eq!(
        input(gravity).unwrap_err(),
        "This model cannot be solved while it holds weight load g. \
         The solver has no input for this kind of load."
    );
    let mut pressurized = loaded(1000.);
    pressurized.records.push(row("pressure_region", "r"));
    list(get(&mut pressurized, "case"), "pressure_regions", &["r"]);
    assert!(input(pressurized)
        .unwrap_err()
        .contains("requires pressure inputs"));
    for family in ["guide", "line_stop", "rest"] {
        let mut next = loaded(1000.);
        text(get(&mut next, "anchor"), "family", family);
        let result = input(next);
        if family == "rest" {
            assert!(result
                .unwrap_err()
                .contains("has no straight static mapping"));
        } else {
            assert_eq!(result.unwrap()["model"]["supports"][0]["family"], family);
        }
    }
}

#[test]
fn the_straight_input_keeps_the_entered_mill_tolerance_in_its_original_unit() {
    for (amount, unit) in [(0., "mm"), (0.5, "mm"), (0.01, "in")] {
        let mut draft = loaded(1000.);
        q(get(&mut draft, "section"), "mill_tolerance", amount, unit);
        let model = Model::from_records(draft).unwrap();
        let input = model.straight_static_input().unwrap();
        assert_eq!(
            input["model"]["pipe_segments"][0]["section"]["mill_tolerance"],
            json!({"value":amount,"unit":unit})
        );
        assert_eq!(
            model.weight_plan_model().unwrap_err(),
            "section[section].mill_tolerance has no static mapping yet"
        );
    }
}

#[test]
fn no_active_member_is_silently_stripped_from_a_limited_projection() {
    use open_pipe_stress_canonical_json::model::definition::MODEL;
    let node_fields: Vec<_> = MODEL.records["node"]
        .fields
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        node_fields,
        [
            "name",
            "notes",
            "number",
            "source_frame",
            "tags",
            "x",
            "y",
            "z"
        ]
    );
    for (id, name, unit) in [
        ("anchor", "gap", "mm"),
        ("pipe", "coating_thickness", "mm"),
        ("section", "mill_tolerance", "1"),
        ("pipe", "centre_of_gravity_z", "in"),
        ("material", "density", "kg/m^3"),
    ] {
        let mut data = loaded(1000.);
        q(get(&mut data, id), name, 1., unit);
        let err = input(data).unwrap_err();
        assert!(
            err.contains(name) && err.contains(id) && err.contains("no static mapping"),
            "{err}"
        );
    }
}

#[test]
fn offered_category_does_not_affect_the_load_case_or_its_result_basis() {
    let mut data = loaded(1000.);
    let expected = input(data.clone()).unwrap();
    get(&mut data, "case").fields.insert(
        "category".into(),
        Field {
            entered: None,
            offered: Some(Datum::Text("operating".into())),
        },
    );
    assert_eq!(input(data).unwrap(), expected);
}

#[test]
fn each_hanger_needs_an_entered_setting_for_each_case_in_any_record_order() {
    let mut data = suspended("spring_hanger");
    let mut other = get(&mut data, "case").clone();
    other.id = "other".into();
    let mut second = get(&mut data, "hanger").clone();
    second.id = "second".into();
    data.records.extend([other, second]);
    for support in ["hanger", "second"] {
        for case in ["case", "other"] {
            let key = format!("{case}-{support}");
            data.records
                .push(behaviour(&key, case, support, "as_designed"));
        }
    }
    let request = input(data.clone()).unwrap();
    assert_eq!(request["model"]["supports"].as_array().unwrap().len(), 3);
    assert_eq!(request["model"]["load_cases"].as_array().unwrap().len(), 2);
    data.records.rotate_right(4);
    assert_eq!(input(data.clone()).unwrap(), request);
    for support in ["hanger", "second"] {
        for case in ["case", "other"] {
            let mut missing = data.clone();
            missing
                .records
                .retain(|r| r.id != format!("{case}-{support}"));
            let issue = input(missing).unwrap_err();
            assert_eq!(
                issue,
                format!("case[{case}].support[{support}].behaviour is missing")
            );
        }
    }
}

#[test]
fn an_offer_or_unmapped_choice_never_authorises_a_hanger_solve() {
    for family in [
        "spring_hanger",
        "variable_spring_hanger",
        "constant_effort_support",
    ] {
        let mut data = suspended(family);
        let missing = "case[case].support[hanger].behaviour is missing";
        assert_eq!(input(data.clone()).unwrap_err(), missing);
        let mut setting = behaviour("choice", "case", "hanger", "as_designed");
        setting.fields.insert(
            "behaviour".into(),
            Field {
                offered: Some(Datum::Text("as_designed".into())),
                entered: None,
            },
        );
        data.records.push(setting);
        assert_eq!(input(data.clone()).unwrap_err(), missing);
        for answer in ["locked", "left_out"] {
            text(get(&mut data, "choice"), "behaviour", answer);
            assert_eq!(
                input(data.clone()).unwrap_err(),
                format!(
                    "case[case].support[hanger].behaviour {answer} has no straight static mapping"
                )
            );
        }
        text(get(&mut data, "choice"), "behaviour", "as_designed");
        assert!(input(data.clone()).is_ok());
        for key in ["case", "support"] {
            let mut incomplete = data.clone();
            get(&mut incomplete, "choice").fields.remove(key);
            assert_eq!(
                input(incomplete).unwrap_err(),
                format!("support_choice[choice].{key} is missing")
            );
        }
        set(
            get(&mut data, "choice"),
            "friction_override",
            Datum::Flag(false),
        );
        assert_eq!(
            input(data).unwrap_err(),
            "support_choice[choice].friction_override has no static mapping yet"
        );
    }
    let mut unsupported = loaded(1000.);
    unsupported
        .records
        .push(behaviour("wrong", "case", "anchor", "as_designed"));
    assert_eq!(
        input(unsupported).unwrap_err(),
        "support_choice[wrong] is not a hanger setting"
    );
}

#[test]
fn a_rigid_family_never_replaces_a_hanger_or_supplies_its_missing_properties() {
    for kind in [
        "spring_hanger",
        "variable_spring_hanger",
        "constant_effort_support",
    ] {
        let mut data = suspended(kind);
        data.records
            .push(behaviour("setting", "case", "hanger", "as_designed"));
        let constant = kind == "constant_effort_support";
        let request = input(data.clone()).unwrap();
        let row = &request["model"]["supports"][1];
        assert_eq!(row["family"], kind);
        let hanger = &row["hanger"];
        assert_eq!(hanger["hanger_type"], kind);
        assert_eq!(hanger["source_reference"], "invented suspension");
        assert_eq!(hanger["travel_range"], json!({"value":0.25,"unit":"m"}));
        let mut keys = vec!["hanger_type", "source_reference"];
        if constant {
            assert!(hanger.get("stiffness").is_none());
            assert_eq!(hanger["constant_load"], json!({"value":125.0,"unit":"N"}));
            keys.push("constant_load");
        } else {
            assert!(hanger.get("constant_load").is_none());
            for (name, n) in [
                ("installed_load", 250.),
                ("cold_load", 220.),
                ("hot_load", 190.),
            ] {
                assert_eq!(hanger[name], json!({"value":n,"unit":"N"}));
                keys.push(name);
            }
            assert_eq!(
                hanger["stiffness"],
                json!({"dof":"UZ","value":{"value":14200.0,"unit":"N/m"}})
            );
            keys.extend(["stiffness_axis", "spring_stiffness"]);
        }
        for key in keys {
            let mut missing = data.clone();
            get(&mut missing, "hanger").fields.remove(key).unwrap();
            assert_eq!(
                input(missing).unwrap_err(),
                format!("support[hanger].{key} is missing")
            );
        }
        let row = get(&mut data, "hanger");
        row.fields.remove("travel");
        q(row, "movement_limit", 40., "mm");
        text(row, "hardware", "test hardware");
        text(row, "load_side_review_reference", "review");
        let alternative = input(data).unwrap();
        let hanger = &alternative["model"]["supports"][1]["hanger"];
        assert!(hanger.get("travel_range").is_none());
        assert_eq!(hanger["movement_limit"], json!({"value":40.0,"unit":"mm"}));
        assert_eq!(hanger["manufacturer_reference"], "test hardware");
        assert_eq!(hanger["load_side_review_reference"], "review");
    }
}

#[test]
fn display_units_and_imported_support_names_do_not_change_loads_or_geometry() {
    let mut data = loaded(1000.);
    let expected = input(data.clone()).unwrap();
    data.records.push(row("import_frame", "axes"));
    let support = get(&mut data, "anchor");
    text(support, "source_frame", "axes");
    text(support, "source_name", "before import");
    text(support, "source_symbol", "X3");
    for (dim, unit) in [
        ("length", "ft"),
        ("force", "lbf"),
        ("moment", "lbf*in"),
        ("pressure", "psi"),
        ("stress", "psi"),
        ("angle", "rad"),
        ("temperature", "degF"),
    ] {
        text(&mut data.project, &format!("display_{dim}"), unit);
    }
    assert_eq!(input(data).unwrap(), expected);
}

#[test]
fn no_eccentric_force_can_turn_into_a_centred_one() {
    for axis in ["x", "y", "z"] {
        let mut data = loaded(1000.);
        let key = format!("eccentricity_{axis}");
        q(get(&mut data, "tip-action"), &key, -3., "in");
        let issue = input(data).unwrap_err();
        assert!(
            issue.contains("tip-action") && issue.contains(&key),
            "{issue}"
        );
    }
}

#[test]
fn invalid_aggregate_operands_are_editable_and_do_not_change_a_case_input() {
    let mut data = loaded(1000.);
    let model = Model::from_records(data.clone()).unwrap();
    let mut range = row("envelope", "E");
    list(&mut range, "operands", &["case"]);
    let mut term = row("term", "T");
    text(&mut term, "combination", "C");
    text(&mut term, "operand", "E");
    q(&mut term, "factor", 1.25, "1");
    data.records.extend([range, row("combination", "C"), term]);
    for method in ["algebraic", "absolute", "srss"] {
        text(get(&mut data, "C"), "method", method);
        let state = model.changed(data.clone()).unwrap();
        let reopened = Model::open(state.stored()).unwrap();
        assert_eq!(reopened.get("T").unwrap().text("operand"), Some("E"));
        assert_ne!(model.state_id(), reopened.state_id());
        assert_eq!(
            model.straight_static_input().unwrap(),
            reopened.straight_static_input().unwrap()
        );
    }
}

#[test]
fn the_straight_solver_cannot_discard_a_material_selection() {
    for selection in ["modulus_basis", "modulus_basis_temperature"] {
        let mut data = loaded(1000.);
        if selection == "modulus_basis" {
            data.records.push(row("material_basis", "operating"));
            text(get(&mut data, "case"), selection, "operating");
        } else {
            q(get(&mut data, "case"), selection, 175., "degC");
        }
        assert_eq!(
            input(data).unwrap_err(),
            format!("case[case].{selection} has no static mapping yet")
        );
    }
}

#[test]
fn a_direct_load_and_operating_assignment_cannot_trigger_a_silent_choice() {
    for (member, kind, field, direct, selected, unit) in [
        (
            "pressure_condition",
            "pressure_load",
            "pressure",
            2.0,
            1.0,
            "MPa",
        ),
        (
            "temperature_condition",
            "temperature_load",
            "temperature",
            35.,
            60.,
            "degC",
        ),
    ] {
        let mut data = loaded(1000.);
        let mut values = row("operating_values", "assignment");
        text(&mut values, "condition", "operating");
        text(&mut values, "element", "pipe");
        q(&mut values, field, selected, unit);
        let mut load = row(kind, "direct");
        list(&mut load, "elements", &["pipe"]);
        q(&mut load, field, direct, unit);
        let c = get(&mut data, "case");
        text(c, member, "operating");
        list(c, "loads", &["tip-action", "direct"]);
        data.records
            .extend([row("condition", "operating"), values, load]);
        let model = Model::from_records(data).unwrap();
        assert_eq!(
            model.get("direct").unwrap().quantity(field).unwrap().value,
            direct
        );
        assert_eq!(
            model
                .get("assignment")
                .unwrap()
                .quantity(field)
                .unwrap()
                .value,
            selected
        );
        assert_eq!(
            model.straight_static_input().unwrap_err(),
            format!("case[case].{member} has no static mapping yet")
        );
    }
}

#[test]
fn a_member_station_never_turns_into_a_nodal_load() {
    let mut data = loaded(1000.);
    get(&mut data, "tip-action").fields.remove("node");
    for position in ["element", "distance", "both"] {
        let mut trial = data.clone();
        let action = get(&mut trial, "tip-action");
        if position != "distance" {
            text(action, "element", "pipe");
        }
        if position != "element" {
            q(action, "distance", 100., "mm");
        }
        assert!(input(trial).unwrap_err().contains("member-station mapping"));
    }
}

#[test]
fn only_a_single_translation_and_a_consumable_force_can_reach_the_straight_input() {
    let mut base = suspended("constant_effort_support");
    base.records
        .push(behaviour("setting", "case", "hanger", "as_designed"));
    for direction in ["UX", "UY", "UZ"] {
        let mut valid = base.clone();
        let support = get(&mut valid, "hanger");
        list(support, "restraints", &[direction]);
        q(support, "constant_load", 0.0005, "kN");
        let projected = input(valid).unwrap();
        let row = &projected["model"]["supports"][1];
        assert_eq!(row["restraints"], json!([direction]));
        assert_eq!(
            row["hanger"]["constant_load"],
            json!({"value":0.0005,"unit":"kN"})
        );
    }
    for axes in [
        &[][..],
        &["RY"][..],
        &["RX", "UZ"][..],
        &["UX", "UY"][..],
        &["UX", "UY", "UZ"][..],
    ] {
        let mut draft = base.clone();
        list(get(&mut draft, "hanger"), "restraints", axes);
        let saved = Model::from_records(draft).unwrap();
        let reopened = Model::open(saved.stored()).unwrap();
        let reason = reopened.straight_static_input().unwrap_err();
        assert!(reason.contains("support[hanger].restraints"), "{reason}");
    }
    for load in [Some(0.0), Some(-1.0), Some(1e308), None] {
        let mut draft = base.clone();
        let row = get(&mut draft, "hanger");
        if let Some(v) = load {
            q(row, "constant_load", v, "kN");
        } else {
            row.fields.remove("constant_load");
        }
        assert!(input(draft)
            .unwrap_err()
            .contains("support[hanger].constant_load"));
    }
}

#[test]
fn a_hanger_cannot_hide_a_second_restraint_in_a_successful_input() {
    for family in [
        "constant_effort_support",
        "variable_spring_hanger",
        "spring_hanger",
    ] {
        let mut base = suspended(family);
        base.records
            .push(behaviour("setting", "case", "hanger", "as_designed"));
        for axis in ["UX", "UY", "UZ"] {
            let mut mixed = base.clone();
            let support = get(&mut mixed, "hanger");
            list(support, "restraints", &["RX", axis]);
            if family != "constant_effort_support" {
                text(support, "stiffness_axis", axis);
            }
            let stored = Model::from_records(mixed).unwrap();
            let reopened = Model::open(stored.stored()).unwrap();
            assert_eq!(
                reopened.get("hanger").unwrap().list("restraints").unwrap(),
                ["RX", axis]
            );
            assert!(reopened
                .straight_static_input()
                .unwrap_err()
                .contains("support[hanger].restraints"));
        }
        if family != "constant_effort_support" {
            let mut explicit = base.clone();
            list(get(&mut explicit, "hanger"), "restraints", &["UZ"]);
            assert_eq!(
                input(explicit).unwrap()["model"]["supports"][1]["hanger"]["stiffness"]["dof"],
                "UZ"
            );
            let mut wrong = base.clone();
            list(get(&mut wrong, "hanger"), "restraints", &["UX"]);
            assert!(input(wrong)
                .unwrap_err()
                .contains("support[hanger].restraints"));
            get(&mut base, "hanger").fields.remove("stiffness_axis");
            assert_eq!(
                input(base).unwrap_err(),
                "support[hanger].stiffness_axis is missing"
            );
        }
    }
}

#[path = "static_input/study.rs"]
mod study;
