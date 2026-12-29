//! Which case each warning of a solve is about.
use open_pipe_stress_result_export::reader::*;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

fn held(rows: &[(&str, &Basis)], diagnostics: serde_json::Value) -> Held {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds");
    let kinds = Arc::new(Kinds::discover(&folder).unwrap());
    let context = json!({"model_ref": "M", "status": {}, "diagnostics": diagnostics}).to_string();
    let mut builder = Builder::with_context(rows.len(), usize::MAX, context).unwrap();
    for (id, basis) in rows {
        let mut row = kinds.get("displacement_magnitude").unwrap().example.clone();
        row.id = id.to_string();
        row.basis_ref = Some((*basis).clone());
        builder.push(row).unwrap();
    }
    let identity = Identity { solve: "S".into(), state: "V".into(), revision: 1 };
    Held::new(identity, Frame::open(builder.finish().unwrap()).unwrap(), kinds).unwrap()
}

fn give(code: &str, severity: &str, refs: serde_json::Value) -> serde_json::Value {
    json!({"id": code, "code": code, "severity": severity, "message": "Invented.", "affected_refs": refs})
}

fn codes(warnings: &Warnings, case: &Basis) -> Vec<String> {
    warnings.of(case).map(str::to_string).collect()
}

#[test]
fn a_warning_goes_to_the_case_it_names_or_whose_result_it_names() {
    let [a, b] = ["A", "B"].map(|id| Basis::new("load_case", id));
    let same = Basis::new("combination", "A");
    let mut silent = give("SILENT", "warning", json!([]));
    silent.as_object_mut().unwrap().remove("affected_refs");
    let results = held(
        &[("result:a", &a), ("result:b", &b), ("result:a-sum", &same)],
        json!([
            give("NAMES_B", "warning", json!(["B"])),
            give("NAMES_B", "warning", json!(["B", "node"])),
            give("NAMES_A_RESULT", "warning", json!(["node", "result:a"])),
            give("NAMES_A_SUM", "warning", json!(["result:a-sum", "result:b"])),
            give("NAMES_A", "warning", json!(["A"])),
            give("NAMES_A_NODE", "warning", json!(["node"])),
            give("NOTED", "info", json!(["A"])),
            silent,
        ]),
    );
    let warnings = results.warnings(&[a.clone(), b.clone(), same.clone()]).unwrap();
    // Why: A case and a combination may share an id. A bare id is about both, a result about one.
    assert_eq!(codes(&warnings, &a), ["NAMES_A", "NAMES_A_RESULT"]);
    assert_eq!(codes(&warnings, &same), ["NAMES_A", "NAMES_A_SUM"]);
    assert_eq!(codes(&warnings, &b), ["NAMES_A_SUM", "NAMES_B"]);
    assert_eq!(warnings.of_no_case.iter().collect::<Vec<_>>(), ["NAMES_A_NODE", "SILENT"]);
}

#[test]
fn a_warning_that_names_a_case_and_the_result_of_another_is_about_both() {
    let [a, b] = [Basis::new("load_case", "result:a"), Basis::new("load_case", "B")];
    let results = held(&[("result:a", &b)], json!([give("SHARED", "warning", json!(["result:a"]))]));
    let warnings = results.warnings(&[a.clone(), b.clone()]).unwrap();
    assert_eq!((codes(&warnings, &a), codes(&warnings, &b)), (vec!["SHARED".to_string()], vec!["SHARED".to_string()]));

    // Why: Nobody asks about B here, so its warning must not vanish.
    let other = Basis::new("load_case", "A");
    assert_eq!(results.warnings(&[other]).unwrap().of_no_case.iter().collect::<Vec<_>>(), ["SHARED"]);
}

#[test]
fn results_named_past_one_page_still_find_their_case() {
    let a = Basis::new("load_case", "A");
    let ids: Vec<String> = (0..2 * MAX_PAGE_ROWS + 1).map(|index| format!("result:{index:05}")).collect();
    let rows: Vec<(&str, &Basis)> = ids.iter().map(|id| (id.as_str(), &a)).collect();
    let last = ids.last().unwrap();
    let mut named = vec![give("LAST", "warning", json!([last]))];
    named.extend(ids.iter().map(|id| give("ANY", "warning", json!([id]))));
    let warnings = held(&rows, json!(named)).warnings(std::slice::from_ref(&a)).unwrap();
    assert_eq!(codes(&warnings, &a), ["ANY", "LAST"]);
    assert!(warnings.of_no_case.is_empty());
}

#[test]
fn a_solve_that_says_nothing_of_how_it_went_is_refused() {
    let results = |context: Option<&str>| {
        let builder = match context {
            Some(context) => Builder::with_context(0, usize::MAX, context.into()),
            None => Builder::new(0),
        };
        let kinds = Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds")).unwrap();
        let identity = Identity { solve: "S".into(), state: "V".into(), revision: 1 };
        let frame = Frame::open(builder.unwrap().finish().unwrap()).unwrap();
        Held::new(identity, frame, Arc::new(kinds)).unwrap().warnings(&[])
    };
    for (context, reason) in [
        (None, "Missing solve context"),
        (Some("{}"), "missing field `diagnostics`"),
        (Some("not a record"), "expected ident"),
        (Some(r#"{"diagnostics": [{"code": "X"}]}"#), "missing field `severity`"),
    ] {
        let refused = results(context).unwrap_err();
        assert!(refused.starts_with(reason), "{context:?}: {refused}");
    }
    assert_eq!(results(Some(r#"{"diagnostics": []}"#)).unwrap(), Warnings::default());
}

#[test]
fn unassigned_warnings_are_classified_per_occurrence_before_codes_are_combined() {
    let load = Basis::new("load_case", "A");
    let sum = Basis::new("combination", "A");
    let results = held(
        &[("shared", &load), ("shared", &sum)],
        json!([
            give("BOTH", "warning", json!(["shared"])),
            give("BOTH", "warning", json!(["member"])),
            give("BOTH", "warning", json!(["node"])),
            give("CASE_ONLY", "warning", json!(["A", "member"])),
            give("ROW_ONLY", "warning", json!(["shared"])),
            give("INFO", "info", json!([])),
            give("BLOCK", "blocking", json!([]))
        ]),
    );
    let all = [load, sum];
    let warnings = results.warnings(&all).unwrap();
    for case in &all {
        assert_eq!(codes(&warnings, case), ["BOTH", "CASE_ONLY", "ROW_ONLY"]);
    }
    let unassigned = results.warnings_of_no_case(&all).unwrap();
    assert_eq!(unassigned, warnings.of_no_case);
    assert_eq!(unassigned.into_iter().collect::<Vec<_>>(), ["BOTH"]);
}

#[test]
fn shared_names_preserve_typed_membership_and_classify_each_occurrence() {
    let load = Basis::new("load_case", "A");
    let sum = Basis::new("combination", "A");
    let other = Basis::new("load_case", "B");
    let extra = Basis::new("other", "A");
    let ignored = Basis::new("unknown", "A");
    let rows = [
        ("shared", &load),
        ("shared", &sum),
        ("shared", &load),
        ("A", &other),
        ("only-load", &load),
        ("unasked", &ignored),
    ];
    let results = held(
        &rows,
        json!([
            give("Z", "warning", json!(["A", "A", "absent"])),
            give("Z", "warning", json!(["absent"])),
            give("A", "warning", json!(["shared", "shared"])),
            give("A", "warning", json!(["only-load"])),
            give("LOAD", "warning", json!(["only-load"])),
            give("UNASKED", "warning", json!(["unasked"])),
            give("NOTE", "info", json!(["A"])),
            give("STOP", "blocking", json!([])),
        ]),
    );
    let all = [
        load.clone(),
        sum.clone(),
        other.clone(),
        extra.clone(),
        load.clone(),
    ];
    let warnings = results.warnings(&all).unwrap();
    assert_eq!(codes(&warnings, &load), ["A", "LOAD", "Z"]);
    assert_eq!(codes(&warnings, &sum), ["A", "Z"]);
    assert_eq!(codes(&warnings, &other), ["Z"]);
    assert_eq!(codes(&warnings, &extra), ["Z"]);
    assert!(codes(&warnings, &ignored).is_empty());
    assert_eq!(warnings.of_no_case.iter().collect::<Vec<_>>(), ["UNASKED", "Z"]);
    let equivalent = held(
        &rows,
        json!([
            give("Z", "warning", json!([])),
            give("LOAD", "warning", json!(["only-load"])),
            give("A", "warning", json!(["shared"])),
            give("Z", "warning", json!(["A"])),
            give("UNASKED", "warning", json!([])),
        ]),
    );
    assert_eq!(warnings, equivalent.warnings(&[other, sum, load, extra]).unwrap());
    assert_ne!(warnings, results.warnings(&all[..3]).unwrap());
}

#[test]
fn a_named_result_still_has_to_belong_to_a_declared_kind_and_unit() {
    let kinds = Arc::new(Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds")).unwrap());
    let context = json!({"diagnostics": [give("W", "warning", json!(["named"]))]}).to_string();
    for field in ["kind", "unit"] {
        let mut row = kinds.get("displacement_magnitude").unwrap().example.clone();
        row.id = "named".into();
        if field == "kind" {
            row.kind = "unknown".into();
        } else {
            row.unit = "unknown".into();
        }
        let mut builder = Builder::with_context(1, usize::MAX, context.clone()).unwrap();
        builder.push(row).unwrap();
        let identity = Identity {
            solve: "S".into(),
            state: "V".into(),
            revision: 1,
        };
        let held = Held::new(
            identity,
            Frame::open(builder.finish().unwrap()).unwrap(),
            kinds.clone(),
        )
        .unwrap();
        assert!(held.warnings(&[]).is_err(), "{field}");
    }
}
