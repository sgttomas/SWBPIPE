//! Compare the groups named before evaluation with the groups IF-04 actually requests.

mod common;

use common::*;
use open_pipe_stress_canonical_json::model::Model;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use swbpipe_results::reader::{Basis, Counts, Held, Kinds, Query, Row, Rows, Wanted};
use swbpipe_rules::pack_file::{Pack, Run, decode, encode};
use swbpipe_rules::rule_check_runner::Standing;

const STRESS: &str = "invented_stress";
const OTHER: &str = "invented_demo_quantity";
type Group = (Basis, String);

#[derive(Debug)]
struct Observed {
    rows: Vec<Row>,
    context: String,
    groups: Mutex<Vec<Group>>,
    refuse: Option<&'static str>,
}

impl Rows for Observed {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn context(&self) -> Result<String, String> {
        Ok(self.context.clone())
    }

    fn row(&self, ordinal: usize) -> Result<Row, String> {
        Ok(self.rows[ordinal].clone())
    }

    fn visit(
        &self,
        _: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String> {
        self.rows
            .iter()
            .enumerate()
            .try_for_each(|(i, row)| see(i, row))
    }

    fn group(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, String> {
        let group = (basis.unwrap().clone(), kind.to_owned());
        self.groups.lock().unwrap().push(group);
        if self.refuse == Some(kind) {
            return Err("Invented read refusal".into());
        }
        Ok(self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                (row.basis_ref.as_ref() == basis && row.kind == kind).then_some(i)
            })
            .collect())
    }

    fn counts(&self) -> Result<&Counts, String> {
        panic!("Evaluation should ask for individual groups")
    }
}

fn ordered(mut groups: Vec<Group>) -> Vec<Group> {
    groups.sort_by(|(a, k), (b, l)| (&a.ref_type, &a.ref_id, k).cmp(&(&b.ref_type, &b.ref_id, l)));
    groups
}

fn compare(
    pack: &Pack,
    model: &Model,
    fresh: &Held,
    expected: Vec<Group>,
    refuse: Option<&'static str>,
) -> Run {
    let plan = pack.result_groups(model, fresh.kinds()).unwrap();
    assert_eq!(ordered(plan.clone()), ordered(expected));
    let query: Query = serde_json::from_value(json!({"offset":0, "limit":100})).unwrap();
    let observed = Arc::new(Observed {
        rows: fresh
            .page(&query)
            .unwrap()
            .rows
            .into_iter()
            .map(|item| item.row)
            .collect(),
        context: fresh.context().unwrap().into_owned(),
        groups: Mutex::default(),
        refuse,
    });
    let resources = fresh
        .kinds()
        .declarations()
        .map(|kind| serde_json::to_string(kind).unwrap());
    let kinds = Arc::new(Kinds::from_resources(resources).unwrap());
    let stored = Held::stored(fresh.identity().clone(), observed.clone(), kinds).unwrap();
    let run = pack.evaluate(model, &stored, &[]).unwrap();
    assert_eq!(
        ordered(observed.groups.lock().unwrap().clone()),
        ordered(plan)
    );
    if refuse.is_none() {
        assert_eq!(run, pack.evaluate(model, fresh, &[]).unwrap());
    }
    run
}

fn fixed(id: &str, kind: &str) -> Value {
    result_input(
        id,
        json!({"result_kind":kind,"entity_ref":"pipe","location":"i","component":"total"}),
    )
}

fn group(id: &str, kind: &str) -> Group {
    (Basis::new("load_case", id), kind.into())
}

#[test]
fn a_pack_reads_each_group_once_across_rules_and_overlapping_case_choices() {
    let model = model(vec![
        case("case", "A", "Blue"),
        case("case", "B", "Blue sky"),
        case("case", "C", "blue"),
        case("combination", "S", "Blue"),
        record("pipe", "second", &[]),
    ]);
    let fresh = held_with(
        &model,
        &[
            stress("A", "pipe", 90.0),
            stress("A", "second", 80.0),
            on_combination("S", "pipe", 110.0),
            Found {
                kind: OTHER,
                ..stress("B", "pipe", 70.0)
            },
        ],
        json!([{"code":"W","severity":"warning","affected_refs":["row-0"]}]),
    );
    let every = stress_rule(
        "every",
        100.0,
        &[On::Category("Blue"), On::Case("A"), On::Combination("S")],
    );
    let alias = Rule {
        reads: vec!["stress", "copy"],
        ..stress_rule("alias", 100.0, &[On::Case("A")])
    };
    let other = Rule {
        reads: vec!["other"],
        formula: read("other"),
        ..stress_rule("other", 60.0, &[On::Case("B")])
    };
    let doc = pack(
        "Invented",
        vec![
            of_every_pipe(),
            fixed("copy", STRESS),
            fixed("other", OTHER),
            fixed("unused", "invented_magnitude"),
        ],
        &[every, alias, other],
    );
    let saved = decode("invented.rules", &encode(&doc).unwrap()).unwrap();
    let expected = vec![
        group("A", STRESS),
        (Basis::new("combination", "S"), STRESS.into()),
        group("B", OTHER),
    ];
    let run = compare(&saved, &model, &fresh, expected.clone(), None);
    let rows = &run.evaluation.evaluations;
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].warnings[0].code, "W");
    assert_eq!(outcome(&rows[0]).standing, Standing::Within);
    assert_eq!(outcome(&rows[3]).standing, Standing::Exceeding);
    assert_eq!(outcome(&rows[6]).value.as_ref().unwrap().value, 70.0);

    let refused = compare(&saved, &model, &fresh, expected, Some(STRESS));
    let rows = &refused.evaluation.evaluations;
    assert_eq!(reasons(&rows[0])[0], ("RULE_RESULT_UNREADABLE", STRESS));
    assert_eq!(outcome(&rows[6]).standing, Standing::Exceeding);
}

#[test]
fn unresolved_references_and_unknown_kinds_are_distinct_from_empty_groups() {
    let model = model(vec![
        case("case", "A", "Blue"),
        case("case", "B", "Blue"),
        case("case", "C", "Blue"),
    ]);
    let fresh = held(&model, &[stress("A", "pipe", 90.0)]);
    let on = [On::Case("A")];
    let check = |id, input| Rule {
        reads: vec![input],
        formula: read(input),
        ..stress_rule(id, 100.0, &on)
    };
    let mut doc = pack(
        "Mixed",
        vec![
            of_every_pipe(),
            fixed("unknown", "undeclared"),
            fixed("other", OTHER),
        ],
        &[
            stress_rule(
                "valid",
                100.0,
                &[On::Case("A"), On::Case("absent"), On::Combination("B")],
            ),
            check("unresolved", "missing"),
            check("unknown", "unknown"),
            check("empty", "other"),
            stress_rule("mapping", 100.0, &[On::Case("C")]),
            stress_rule("formula", 100.0, &[On::Case("B")]),
        ],
    );
    doc["check_definitions"][4]["category_ref"]["ref_id"] = json!("missing");
    doc["check_definitions"][5]["formula_ref"]["ref_id"] = json!("missing");
    let draft = Pack::draft(&doc).unwrap();
    let run = compare(
        &draft,
        &model,
        &fresh,
        vec![group("A", STRESS), group("A", OTHER), group("B", STRESS)],
        None,
    );
    let rows = &run.evaluation.evaluations;
    assert_eq!(outcome(&rows[0]).standing, Standing::Within);
    assert_eq!(reasons(&rows[1])[0].0, "RULE_REQUIRED_LOAD_CASE_MISSING");
    assert_eq!(reasons(&rows[2])[0].0, "RULE_REQUIRED_LOAD_CASE_MISSING");
    assert_eq!(reasons(&rows[3])[0].0, "INVALID_REFERENCE");
    assert_eq!(
        reasons(&rows[4])[0],
        ("RULE_RESULT_UNREADABLE", "undeclared")
    );
    assert_eq!(reasons(&rows[5])[0].0, "RULE_SOLVER_RESULT_ROW_MISSING");
    assert_eq!(reasons(&rows[6])[0].0, "RULE_CASES_MISSING");
    assert!(reasons(&rows[7]).contains(&("INVALID_REFERENCE", "missing")));

    let duplicate = doc["required_inputs"][0].clone();
    doc["required_inputs"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(Pack::draft(&doc).is_err());
}

#[test]
fn an_empty_selection_still_reads_warnings_and_an_absent_record_kind_still_reads_rows() {
    let model = model(vec![case("case", "A", "Blue")]);
    let fresh = held_with(
        &model,
        &[],
        json!([{"code":"GENERAL","severity":"warning"}]),
    );
    let rule = stress_rule("selected", 100.0, &[On::Category("Blu")]);
    let mut doc = pack("Empty", vec![of_every("absent", &["i"])], &[rule]);
    let draft = Pack::draft(&doc).unwrap();
    let run = compare(&draft, &model, &fresh, vec![], None);
    assert_eq!(run.evaluation.rules_without_a_case, ["selected"]);
    assert!(run.evaluation.warnings_of_no_case.contains("GENERAL"));

    doc["required_load_cases"][0]["model_category"] = json!("Blue");
    let changed = draft.edited(&doc).unwrap();
    let run = compare(&changed, &model, &fresh, vec![group("A", STRESS)], None);
    assert_eq!(
        reasons(&run.evaluation.evaluations[0])[0].0,
        "RULE_PLACE_MISSING"
    );

    doc["check_definitions"] = json!([]);
    let empty = Pack::draft(&doc).unwrap();
    assert_eq!(
        empty.result_groups(&model, fresh.kinds()).unwrap_err(),
        empty.evaluate(&model, &fresh, &[]).unwrap_err()
    );
}
