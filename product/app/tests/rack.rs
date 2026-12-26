//! Open the generated file in a blank session, then read case and support identities from fresh solves.
#![cfg(feature = "native-smoke")]

pub mod support;
use std::{collections::BTreeSet, fs, process::Command};
use support::*;
use swbpipe_app::DocumentChoice;
use swbpipe_model_records::model::Record;
use swbpipe_project_store::Opened;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn generated() -> Folder {
    let mut random = [0; 16];
    getrandom::fill(&mut random).unwrap();
    let path = std::env::temp_dir().join(format!("rack-{:032x}", u128::from_ne_bytes(random)));
    fs::create_dir(&path).unwrap();
    let folder = Folder(path);
    assert!(
        Command::new("python3")
            .arg("-B")
            .arg(root().join("../reference/rack/rack_model.py"))
            .arg(&folder.0)
            .status()
            .unwrap()
            .success()
    );
    folder
}

fn open_file(path: &Path) -> Result<(Value, Model), String> {
    let list = catalogue();
    let session = start(&list, swbpipe_app::blank());
    let messages = session.subscribe();
    let receipt = session.native_smoke_document(
        "open_model",
        &request(json!({}), 1).to_string(),
        &|choice| {
            assert_eq!(choice, DocumentChoice::Open { unsaved: false });
            Ok(Some(path.to_owned()))
        },
    )?;
    let (revision, model) = session.current();
    assert_eq!(revision, 2);
    assert_eq!(receipt["revision"], revision);
    let event = messages.try_recv().unwrap();
    assert_eq!(event["event"], "view");
    assert_eq!(event["opened_at"], revision);
    assert_eq!(event["view"]["state"], model.state_id());
    assert_eq!(event["view"]["document"], json!(model.records()));
    assert!(
        messages.try_recv().is_err(),
        "opening published a solve event"
    );
    assert!(session.unsaved().is_empty());
    Ok((receipt["file"].clone(), model))
}

fn unchanged(path: &Path, generated: &Opened) -> Result<Model, String> {
    let (file, model) = open_file(path)?;
    if file != json!(generated.file)
        || model.state_id() != generated.model.state_id()
        || model.stored() != generated.model.stored()
        || model.records() != generated.model.records()
    {
        return Err("opened inputs differ from generator".into());
    }
    Ok(model)
}

fn rows<'a>(model: &'a Model, kind: &'a str) -> impl Iterator<Item = &'a Record> {
    model
        .records()
        .records
        .iter()
        .filter(move |r| r.kind == kind)
}

fn check_inputs(model: &Model) {
    assert_eq!(rows(model, "node").count(), 1000);
    let bends = rows(model, "bend")
        .map(|r| r.id.as_str())
        .collect::<BTreeSet<_>>();
    assert!(!bends.is_empty());
    let mut covered = BTreeSet::new();
    for pair in rows(model, "intensification") {
        assert_eq!(pair.text("place"), Some("whole_bend"));
        assert!(covered.insert(pair.text("element").unwrap()));
        assert!(pair.quantity("in_plane").is_some() && pair.quantity("out_of_plane").is_some());
    }
    assert_eq!(bends, covered);
    for family in ["gap", "friction", "rest"] {
        assert!(
            rows(model, "support").any(|s| {
                s.text("family") == Some(family)
                    && (family != "rest" || s.text("sense") == Some("positive"))
            }),
            "missing {family}"
        );
    }
    let cases: BTreeSet<_> = rows(model, "case").map(|c| c.id.as_str()).collect();
    let mut categories = rows(model, "case")
        .map(|c| {
            for field in [
                "temperature_condition",
                "pressure_condition",
                "contents_condition",
            ] {
                assert!(c.entered(field).is_none(), "{} selects {field}", c.id);
            }
            c.text("category").unwrap()
        })
        .collect::<Vec<_>>();
    categories.sort();
    assert_eq!(categories, ["operating", "operating", "sustained"]);
    let mut pairs = BTreeSet::new();
    for group in rows(model, "combination") {
        assert_eq!(group.text("method"), Some("algebraic"));
        let mut operands = BTreeSet::new();
        let mut factors = Vec::new();
        for term in rows(model, "term").filter(|t| t.text("combination") == Some(&group.id)) {
            let operand = term.text("operand").unwrap();
            assert!(cases.contains(operand) && operands.insert(operand));
            let factor = term.quantity("factor").unwrap();
            assert_eq!(factor.unit, "1");
            factors.push(factor.value);
        }
        factors.sort_by(f64::total_cmp);
        assert_eq!(factors, [-1.0, 1.0]);
        assert!(pairs.insert(operands), "repeated pair in {}", group.id);
    }
    assert_eq!(pairs.len(), 3);
    assert_eq!(rows(model, "term").count(), 6);
}

fn opened_rack() -> Model {
    let folder = generated();
    let fresh = folder.0.join("rack.json");
    let expected = swbpipe_project_store::open(&fresh).unwrap();
    let path = root().join("../reference/rack/generated/rack.json");
    let model = unchanged(&path, &expected).unwrap();
    check_inputs(&model);
    model
}

#[test]
fn opening_checks_the_inputs_even_when_counts_match() {
    let folder = generated();
    let path = folder.0.join("rack.json");
    let expected = swbpipe_project_store::open(&path).unwrap();
    let mut altered = expected.model.records().clone();
    let action = altered
        .records
        .iter_mut()
        .find(|r| r.kind == "distributed_load")
        .unwrap();
    let mut load = action.quantity("z").unwrap().clone();
    load.value *= 2.0;
    action
        .fields
        .get_mut("z")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .value = swbpipe_model_records::model::Datum::Quantity(load);
    let changed = Model::from_records(altered).unwrap();
    check_inputs(&changed);
    fs::write(&path, changed.stored()).unwrap();
    assert_eq!(
        unchanged(&path, &expected).unwrap_err(),
        "opened inputs differ from generator"
    );
    let mut attached = json!(expected.model.records());
    attached["results"] = json!([{"case":"load:RK-SUS","status":"solved"}]);
    fs::write(&path, attached.to_string()).unwrap();
    assert!(open_file(&path).is_err(), "a stored solve was admitted");
}

#[test]
fn opening_the_committed_file_preserves_every_input() {
    check_admission(&opened_rack());
}

fn check_admission(model: &Model) {
    let input = model.straight_static_input().unwrap();
    let report =
        swbpipe_case_solving::LinearStaticPreviewRequest::solve_input_checks_value(input).unwrap();
    for finding in report.findings() {
        assert_ne!(finding.severity, "blocking", "{finding:?}");
    }
}

#[test]
fn editing_the_opened_rack_preserves_its_geometry_and_identifies_every_weight() {
    let model = opened_rack();
    let list = catalogue();
    let bend = rows(&model, "bend").next().unwrap();
    let pipe = rows(&model, "pipe").next().unwrap();
    let weights = model
        .records()
        .records
        .iter()
        .filter(|r| matches!(r.kind.as_str(), "point_load" | "distributed_load"))
        .map(|r| r.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(weights.len(), 3213);
    let edits = json!({"changes":[
        {"id":"flex","operation":"set_field","arguments":{
            "target":bend.id,"record":"bend","values":{"flexibility_in_plane":q(4.5,"1")}}},
        {"id":"section","operation":"choose_bare_weight","arguments":{
            "target":pipe.id,"basis":"from_section","gravity":q(9.80665,"m/s^2")}},
        {"id":"up","operation":"set_model_setting","arguments":{
            "target":model.records().project.id,"values":{"up":"+Y"}}}
    ]});
    for assistant in [false, true] {
        let session = start(&list, model.clone());
        let client = session.begin("client", "R").unwrap();
        let change = command(
            &session,
            assistant.then_some(&client),
            "apply_changes",
            &request(edits.clone(), 1),
        )
        .unwrap();
        assert_eq!(change["changes"][2]["affected_loads"], json!(weights));
        let (revision, current) = session.current();
        assert_eq!(revision, 2);
        let after = Model::open(current.stored()).unwrap();
        assert_eq!(after.records().project.text("up"), Some("+Y"));
        assert!(after.get(&bend.id).unwrap().entered("angle").is_none());
        assert_eq!(
            after
                .get(&bend.id)
                .unwrap()
                .quantity("flexibility_in_plane")
                .unwrap()
                .value,
            4.5
        );
        assert_eq!(
            after.get(&pipe.id).unwrap().text("conversion_basis"),
            Some("mass_per_length")
        );
        assert!(
            after
                .get(&pipe.id)
                .unwrap()
                .entered("section_weight")
                .is_none()
        );
        for row in &model.records().records {
            if row.id != bend.id && row.id != pipe.id {
                assert_eq!(
                    after.get(&row.id),
                    Some(row),
                    "unexpected edit to {}",
                    row.id
                );
            }
        }
        check_admission(&after);
    }
}

#[test]
fn mirroring_after_an_up_change_keeps_each_flange_couple_with_its_weight() {
    let rack = opened_rack();
    // Why: One pipe cannot be copied out of a pressure region, so the copy leaves pressure aside.
    let mut unpressurised = rack.records().clone();
    unpressurised
        .records
        .retain(|r| !["pressure_region", "end"].contains(&r.kind.as_str()));
    for case in unpressurised
        .records
        .iter_mut()
        .filter(|r| r.kind == "case")
    {
        case.fields.remove("pressure_regions");
    }
    let unpressurised = Model::from_records(unpressurised).unwrap();
    let list = catalogue();
    let pipe = "pipe:RK-B000-05";
    let flange = "pipe:RK-B000-04";
    // Why: A pipe cannot turn beside a flange left out, so a plain pipe with the same loads takes its place.
    let mut plain = rack.records().clone();
    let fields = &rack.get(pipe).unwrap().fields;
    let row = plain.records.iter_mut().find(|r| r.id == flange).unwrap();
    assert_eq!(row.kind, "flange");
    row.kind = "pipe".into();
    row.fields.retain(|key, _| fields.contains_key(key));
    let plain = Model::from_records(plain).unwrap();
    let run = |copy: bool| {
        let mut run = json!({"mode":"in_place","pipes":[pipe],"transform":{"kind":"mirror",
            "origin":{"x":0,"y":0,"z":6,"unit":"m"},"normal":{"x":0,"y":0,"z":1}}});
        if copy {
            run["mode"] = json!("copy");
            run["identities"] = json!({pipe:"C","node:RK-B000-04":"C4","node:RK-B000-05":"C5"});
        }
        json!({"id":"mirror","operation":"transform_pipe_run","arguments":{"target":pipe,"run":run}})
    };
    let cases = ["SUS", "OPE1", "OPE2"];
    let couple = |case: &str| format!("load:RK-{case}-W-FB000-MX");
    let up = json!({"id":"up","operation":"set_model_setting","arguments":{
        "target":rack.records().project.id,"values":{"up":"+Y"}}});
    for (copy, refused, model) in [
        (false, true, &rack),
        (false, false, &plain),
        (true, false, &unpressurised),
    ] {
        for assistant in [false, true] {
            for batch in [false, true] {
                // Why: Each client sends both the separate and the combined couple in each mode.
                let combined = assistant != batch;
                let mut edits = vec![up.clone()];
                if combined {
                    edits.extend(cases.map(|case| {
                        json!({"id":case,"operation":"update_load","arguments":{
                    "target":couple(case),"values":{"force_z":q(-220.,"N")}}})
                    }));
                }
                let session = start(&list, model.clone());
                let client = session.begin("client", "R").unwrap();
                let who = assistant.then_some(&client);
                let mut steps = edits;
                let mut revision = 1;
                if !batch {
                    let first = request(json!({"changes":steps}), 1);
                    command(&session, who, "apply_changes", &first).unwrap();
                    revision = 2;
                    steps.clear();
                }
                steps.push(run(copy));
                let last = request(json!({"changes":steps}), revision);
                let start = session.current().1;
                if refused {
                    let mut answers = ["check_changes", "apply_changes"]
                        .map(|name| command(&session, who, name, &last))
                        .to_vec();
                    if !batch {
                        answers.push(apply(&session, who, run(copy), revision));
                    }
                    for answer in answers {
                        let reason = answer.unwrap_err();
                        let left = format!("in place would leave flange {flange} as it was");
                        assert!(reason.contains(&left), "{reason}");
                    }
                    let (now, model) = session.current();
                    assert_eq!((now, model.stored()), (revision, start.stored()));
                    continue;
                }
                command(&session, who, "check_changes", &last).unwrap();
                assert_eq!(session.current().1.stored(), start.stored());
                if batch {
                    command(&session, who, "apply_changes", &last).unwrap();
                } else {
                    apply(&session, who, run(copy), revision).unwrap();
                }
                let after = Model::open(session.current().1.stored()).unwrap();
                assert_eq!(after.records().project.text("up"), Some("+Y"));
                if !copy {
                    // Why: The mirrored loads equal the entered ones, so only local y shows the mirror.
                    let local = [model, &after]
                        .map(|m| m.get(pipe).unwrap().quantity("local_y_z").unwrap().value);
                    assert_eq!(local, [1., -1.]);
                }
                for case in cases {
                    let id = couple(case);
                    let id = if copy { format!("C:{id}") } else { id };
                    let load = after.get(&id).unwrap();
                    // Why: The 220 N weight stays 0.075 m from the node along negative Y.
                    let moment = load.quantity("moment_x").unwrap();
                    assert_eq!((moment.value, moment.unit.as_str()), (16.5, "N*m"));
                    assert!(load.quantity("moment_y").is_none_or(|m| m.value == 0.));
                    assert!(load.quantity("moment_z").is_none_or(|m| m.value == 0.));
                    let force = id.replace("-MX", if combined { "-MX" } else { "-FZ" });
                    let force = after.get(&force).unwrap().quantity("force_z").unwrap();
                    assert_eq!(force.value, -220.);
                }
            }
        }
    }
}

// Why: Run all four solves in release and in the optimised hosted check that keeps debug assertions.
#[cfg(any(not(debug_assertions), swbpipe_rack))]
mod mechanics {
    use super::*;
    use std::collections::BTreeMap;
    use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};
    use swbpipe_model_records::model::Datum;

    #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
    enum Property {
        GapClosed,
        RestLifted,
        FrictionSliding,
    }

    use Property::*;

    const PROPERTIES: [Property; 3] = [GapClosed, RestLifted, FrictionSliding];

    fn property(support: &Record) -> Option<Property> {
        match support.text("family")? {
            "gap" => Some(GapClosed),
            "rest" if support.text("sense") != Some("both") => Some(RestLifted),
            "friction" => Some(FrictionSliding),
            _ => None,
        }
    }

    fn check_states(model: &Model) -> Result<BTreeSet<String>, Vec<Property>> {
        let answer = solve_straight_model(model, PreviewSolverMode::SparseInteractive).unwrap();
        let mut warnings = BTreeMap::new();
        for d in &answer.diagnostics {
            // Why: Every saved solve keeps its messages, and a person reads them. Their length must not follow the model's.
            assert!(d.message.len() < 4_000, "{} has {} bytes", d.code, d.message.len());
            match d.severity.as_str() {
                "info" => (),
                "warning" => {
                    assert!(!d.code.trim().is_empty() && !d.message.trim().is_empty());
                    *warnings.entry(&d.code).or_insert(0) += 1;
                }
                _ => panic!("{} {}", d.code, d.message),
            }
        }
        assert_eq!(answer.status.mechanics, "MECHANICS_SOLVED");
        assert_eq!(answer.formulation_basis.profile_id, "exact_pressure_v3");
        println!("Warnings {warnings:?}");
        let mut found = BTreeSet::new();
        let mut lifted = BTreeSet::new();
        let mut converged = BTreeSet::new();
        let mut pending = BTreeMap::new();
        for case in rows(model, "case") {
            for support in rows(model, "support") {
                if let Some(effect) = property(support) {
                    pending.insert((case.id.as_str(), support.id.as_str()), effect);
                }
            }
        }
        let mut counts = BTreeMap::new();
        for row in &answer.results {
            let is_state = match row.kind.as_str() {
                "nonlinear_support_active_set_state_code" => true,
                "nonlinear_support_active_set_converged_flag" => false,
                _ => continue,
            };
            let basis = row.basis_ref.as_ref().unwrap();
            assert_eq!(basis.ref_type, "load_case");
            let case = basis.ref_id.as_str();
            if !is_state {
                assert_eq!(row.value, 1.0, "{case} did not converge");
                assert!(converged.insert(case));
                continue;
            }
            let key = (case, row.entity_ref.as_str());
            let effect = pending
                .remove(&key)
                .unwrap_or_else(|| panic!("unexpected or repeated state {key:?}"));
            assert_eq!(row.unit, "state_code");
            let occurred = match (effect, row.value) {
                (GapClosed, 1.0) | (RestLifted, 0.0) | (FrictionSliding, 3.0) => true,
                (GapClosed, 0.0) | (RestLifted, 1.0) | (FrictionSliding, 2.0) => false,
                _ => panic!("unknown state for {key:?} {effect:?} {}", row.value),
            };
            if occurred {
                if effect == RestLifted {
                    lifted.insert(row.entity_ref.clone());
                }
                found.insert(effect);
                *counts.entry((case, effect)).or_insert(0) += 1;
            }
        }
        assert_eq!(
            converged,
            rows(model, "case").map(|c| c.id.as_str()).collect()
        );
        assert!(pending.is_empty(), "missing support states {pending:?}");
        println!("Converged {converged:?}, observed {counts:?}");
        let missing: Vec<_> = PROPERTIES
            .into_iter()
            .filter(|p| !found.contains(p))
            .collect();
        if missing.is_empty() {
            Ok(lifted)
        } else {
            Err(missing)
        }
    }

    fn control(model: &Model, target: Property, lifted: &BTreeSet<String>) -> Model {
        let mut data = model.records().clone();
        let mut changed = 0;
        for row in &mut data.records {
            if row.kind != "support" || property(row) != Some(target) {
                continue;
            }
            let (field, replacement) = match target {
                GapClosed | FrictionSliding => {
                    let (field, value) = if target == GapClosed {
                        ("gap", 1.0)
                    } else {
                        ("friction_coefficient", 1e6)
                    };
                    let mut q = row.quantity(field).unwrap().clone();
                    q.value = value;
                    (field, Datum::Quantity(q))
                }
                RestLifted => {
                    // Why: The valve weight keeps a one-way rest seated even when its loop grows upward.
                    if !lifted.contains(&row.id) {
                        continue;
                    }
                    let node = model.get(row.text("node").unwrap()).unwrap();
                    let x = node.quantity("x").unwrap().value;
                    let upstream = rows(model, "valve")
                        .map(|v| model.get(v.text("to_node").unwrap()).unwrap())
                        .filter(|n| n.quantity("x").unwrap().value < x)
                        .max_by(|a, b| {
                            a.quantity("x")
                                .unwrap()
                                .value
                                .total_cmp(&b.quantity("x").unwrap().value)
                        })
                        .unwrap();
                    ("node", Datum::Text(upstream.id.clone()))
                }
            };
            row.fields
                .get_mut(field)
                .unwrap()
                .entered
                .as_mut()
                .unwrap()
                .value = replacement;
            changed += 1;
        }
        assert!(changed > 0);
        if target == RestLifted {
            assert_eq!(changed, lifted.len());
        }
        model.changed(data).unwrap()
    }

    #[test]
    fn three_cases_and_physical_controls() {
        let rack = opened_rack();
        let lifted = check_states(&rack).unwrap();
        for target in PROPERTIES {
            println!("Preventing {target:?}");
            let copy = control(&rack, target, &lifted);
            check_inputs(&copy);
            assert_eq!(check_states(&copy), Err(vec![target]));
        }
    }
}
