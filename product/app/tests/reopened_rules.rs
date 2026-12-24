//! A rule pack says the same of a solve read back from the project file as of the fresh one.
use std::{path::Path, sync::Arc};

use serde_json::{Value, json};
use swbpipe_model_records::model::*;
use swbpipe_project_store::{
    CaseEnd, CaseOutcome, Lease, Memory, Need, NewSolve, Project, Solver,
};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds, Metadata, Row};
use swbpipe_rules::rule_check_runner::{RunInput, evaluate_rule_pack};

const KIND: &str = "element_local_axial_normal_stress";

#[derive(Debug)]
struct Unmetered;
impl Lease for Unmetered {
    fn shrink_to(&mut self, _: u64) {}
}
impl Memory for Unmetered {
    fn reserve(&self, _: &str, _: u64) -> Result<Box<dyn Lease>, String> {
        Ok(Box::new(Unmetered))
    }
}

fn record(kind: &str, id: &str, fields: &[(&str, &str)]) -> Record {
    let source = || Attribution {
        origin: Origin::Entered {},
        author: Author::Person,
        pending: false,
        confirmation: None,
        note: None,
    };
    let field = |text: &str| Field {
        entered: Some(Entry { value: Datum::Text(text.into()), source: source() }),
        offered: None,
    };
    Record {
        id: id.into(),
        kind: kind.into(),
        source: source(),
        fields: fields.iter().map(|(name, text)| (name.to_string(), field(text))).collect(),
        kept: Vec::new(),
    }
}

fn model() -> Model {
    let case = |kind, id| record(kind, id, &[("name", id), ("category", "x")]);
    let term = |id, operand| record("term", id, &[("combination", "SUM"), ("operand", operand)]);
    let records = vec![
        case("case", "COLD"),
        case("case", "HOT"),
        case("combination", "SUM"),
        term("t1", "COLD"),
        term("t2", "HOT"),
        record("pipe", "P1", &[]),
        record("pipe", "P2", &[]),
        record("pipe", "P3", &[]),
    ];
    let project = record("project", "invented", &[("up", "+Z")]);
    Model::from_records(Draft { schema_version: "1.0.0".into(), project, records }).unwrap()
}

// Why: P2 has no number and P3 has no result, so both kinds of absence are read back.
fn rows(kinds: &Kinds) -> Vec<Row> {
    let mut rows = Vec::new();
    for (ty, case, value) in [("load_case", "COLD", 0.1 + 0.2), ("load_case", "HOT", 90.0), ("combination", "SUM", 110.0)] {
        for (pipe, value) in [("P1", Some(value)), ("P2", None)] {
            let mut row = kinds.get(KIND).unwrap().example.clone();
            row.id = format!("result:{case}:{pipe}");
            row.entity_ref = pipe.into();
            row.value = value;
            row.unit = "MPa".into();
            row.basis_ref = Some(Basis::new(ty, case));
            row.metadata = Some(Metadata {
                component: "axial_normal_stress".into(),
                coordinate_system: "element_local".into(),
                location: "end_i".into(),
                basis: "invented".into(),
                sign_convention: "tension positive".into(),
            });
            rows.push(row);
        }
    }
    rows
}

fn context() -> String {
    let give = |code: &str, refs: Value| json!({"id": code, "code": code, "severity": "warning", "message": "Invented. ".repeat(1000), "affected_refs": refs});
    let given = json!([
        give("NAMES_A_CASE", json!(["HOT"])),
        give("NAMES_A_RESULT", json!(["result:COLD:P1"])),
        give("NAMES_NOTHING", json!([])),
    ]);
    json!({"model_ref": "invented", "status": {}, "diagnostics": given}).to_string()
}

fn pack() -> Value {
    let refer = |id: &str, kind: &str| json!({"ref_id": id, "ref_type": kind});
    json!({
        "grammar_version": "1.1.0",
        "metadata": {"rule_pack_id": "invented", "name": "Invented"},
        "required_inputs": [{
            "input_id": "stress", "source_kind": "solver_result", "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"},
            "solver_result_ref": {"result_kind": KIND, "record_kind": "pipe", "locations": ["end_i"], "component": "axial_normal_stress"}
        }],
        "required_load_cases": [{"required_load_case_id": "every", "model_category": "x"}],
        "load_case_mappings": [{"category_ref": refer("limit", "stress_category"), "required_load_case_refs": [refer("every", "required_load_case")]}],
        "formula_declarations": [{
            "formula_id": "limit", "input_refs": [refer("stress", "required_input")],
            "declaration_payload": {"expression_ast": {"node": "variable_ref", "variable_id": "stress"}}
        }],
        "value_slots": [{"slot_id": "limit", "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"}, "supplied_value": {"value": 100.0, "unit_ref": "MPa"}}],
        "check_definitions": [{
            "check_id": "limit", "category_ref": refer("limit", "stress_category"), "acceptability_relation": "less_than_or_equal",
            "required_input_refs": [refer("stress", "required_input")], "formula_ref": refer("limit", "formula"), "value_slot_refs": [refer("limit", "value_slot")]
        }]
    })
}

fn said(model: &Model, results: &Held) -> Result<(Value, Vec<String>), String> {
    let pack = pack();
    let run = evaluate_rule_pack(RunInput { pack: &pack, model, results, library_values: &[] })?;
    Ok((serde_json::to_value(&run).unwrap(), run.summary().statements()))
}

#[test]
fn a_reopened_project_gives_the_same_outcomes_and_warnings_as_the_fresh_solve() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/results/kinds");
    let kinds = Arc::new(Kinds::discover(&folder).unwrap());
    let (model, context, rows) = (model(), context(), rows(&kinds));
    let project = Project::new().unwrap();
    let state = project.record_state(&model, &Unmetered).unwrap();
    let mut builder = Builder::with_context(rows.len(), usize::MAX, context).unwrap();
    for row in &rows {
        builder.push(row.clone()).unwrap();
    }
    let identity = Identity { solve: "run".into(), state: state.clone(), revision: 0 };
    let fresh = Held::new(identity, Frame::open(builder.finish().unwrap()).unwrap(), kinds.clone()).unwrap();
    let expected = said(&model, &fresh).unwrap();
    // Why: The comparison below would also hold between two evaluations that said nothing.
    assert_eq!(expected.1, [
        "Greatest ratio found: 1.1 (exceeding), limit, SUM, at 1 of 3 places: P1 at end_i",
        "Solved with a warning: COLD (NAMES_A_RESULT); HOT (NAMES_A_CASE)",
        "Warnings of the solve that name no case: NAMES_NOTHING",
        "Without an outcome, 6: limit, COLD, at 2 of 3 places: P2 at end_i, P3 at end_i (RULE_SOLVER_RESULT_ROW_MISSING); \
         limit, HOT, at 2 of 3 places: P2 at end_i, P3 at end_i (RULE_SOLVER_RESULT_ROW_MISSING); \
         limit, SUM, at 2 of 3 places: P2 at end_i, P3 at end_i (RULE_SOLVER_RESULT_ROW_MISSING)",
        "Invented: 2 within, 1 exceeding",
    ]);

    let end = |ty: &str, id: &str| CaseOutcome { basis: ty.into(), id: id.into(), result: CaseEnd::Solved {} };
    let solve = NewSolve {
        state: &state,
        model: &model,
        table: &fresh,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: vec![end("load_case", "COLD"), end("load_case", "HOT"), end("combination", "SUM")],
    };
    project.record_solve(solve, &Unmetered).unwrap();
    let place = std::env::temp_dir().join(format!("reopened rules {}.swbpipe", std::process::id()));
    project.save(&place, &model, &Unmetered).unwrap();
    drop(project);

    let opened = Project::open(&place, &Unmetered).unwrap();
    let reopened = opened.project.model(&state, &Unmetered).unwrap();
    let table = opened.project.table("run").unwrap();
    let read = |need| table.read(kinds.clone(), 0, need, &Unmetered, |held| said(&reopened, held));
    let groups = [("load_case", "COLD"), ("load_case", "HOT"), ("combination", "SUM")];
    let groups = groups.map(|(ty, id)| (Some(Basis::new(ty, id)), KIND.to_owned()));
    let found = read(Need::Evaluation(groups.into()));
    // Why: Without the messages the solve must not look like one without warnings.
    let unasked = read(Need::Search(1000));
    drop(opened);
    std::fs::remove_file(&place).unwrap();
    assert_eq!(found.unwrap(), expected);
    assert!(unasked.unwrap_err().to_string().contains("did not ask"));
}
