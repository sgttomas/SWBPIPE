//! No recorded value of a kind declared never negative is below zero.
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use open_pipe_stress_result_export::reader::{Kinds, Negative};

fn values(value: &Value, found: &mut impl FnMut(&str, f64)) {
    match value {
        Value::Object(members) => {
            for row in members.get("results").and_then(Value::as_array).into_iter().flatten() {
                if let (Some(kind), Some(value)) = (row["kind"].as_str(), row["value"].as_f64()) {
                    found(kind, value);
                }
            }
            members.values().for_each(|member| values(member, found));
        }
        Value::Array(items) => items.iter().for_each(|item| values(item, found)),
        _ => {}
    }
}

fn read(folder: &Path, each: &mut impl FnMut(&Path, &Value)) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read(&path, each);
        } else if path.extension().is_some_and(|extension| extension == "json") {
            if let Ok(document) = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()) {
                each(&path, &document);
            }
        }
    }
}

#[test]
fn no_recorded_value_contradicts_a_kind_declared_never_negative() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"));
    let kinds = Kinds::discover(&crates.join("kinds")).unwrap();
    let never = kinds.declarations().filter(|kind| kind.negative == Negative::Never);
    let mut seen: BTreeMap<String, usize> = never.map(|kind| (kind.kind.clone(), 0)).collect();
    assert!(!seen.is_empty());
    for folder in ["fixtures/results", "fixtures/reports", "validation/witness"] {
        read(&crates.join("../../..").join(folder), &mut |path, document| {
            values(document, &mut |kind, value| {
                if let Some(count) = seen.get_mut(kind) {
                    assert!(value >= 0.0, "{}: {kind} is {value}", path.display());
                    *count += 1;
                }
            });
        });
    }
    // Why: A kind no recorded solve holds would be declared never negative on no evidence here.
    assert!(seen.values().all(|count| *count > 0), "{seen:?}");
}
