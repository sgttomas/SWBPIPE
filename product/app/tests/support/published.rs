//! Exercise the actual application frame in both the worker comparison and the session trials.
use super::SolveBytes;
use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use swbpipe_results::reader::{Basis, Filter, Kinds, Query, Row};

pub fn kinds() -> Arc<Kinds> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/results/kinds");
    Arc::new(Kinds::discover(&path).unwrap())
}

pub fn read(saved: &SolveBytes, kinds: Arc<Kinds>) -> (Value, Vec<Row>) {
    let context: Value = serde_json::from_str(saved.context()).unwrap();
    let rows = saved
        .with_reader(kinds, |held| {
            assert_eq!(held.bytes(), saved.bytes());
            let mut rows = Vec::new();
            let mut groups = BTreeMap::new();
            let limit = 127;
            for offset in (0..held.len()).step_by(limit) {
                let page = held.page(&Query {
                    filter: Filter::default(),
                    sort: None,
                    offset,
                    limit,
                    locate: None,
                })?;
                assert_eq!(page.identity.revision, saved.revision);
                assert_eq!(page.identity.state, saved.state);
                assert_eq!((page.offset, page.total), (offset, held.len()));
                for entry in page.rows {
                    assert_eq!(entry.ordinal, rows.len());
                    let row = entry.row;
                    if let Some(basis) = &row.basis_ref {
                        let key = (
                            basis.ref_type.clone(),
                            basis.ref_id.clone(),
                            row.kind.clone(),
                        );
                        groups
                            .entry(key)
                            .or_insert_with(Vec::new)
                            .push(entry.ordinal);
                    }
                    rows.push(row);
                }
            }
            assert_eq!(rows.len(), held.len());
            for ((ty, id, kind), ordinals) in groups {
                let array = held.array(&Basis::new(ty, id), &kind)?;
                assert_eq!(array.identity, held.identity());
                assert_eq!(array.entries.len(), ordinals.len());
                for (entry, ordinal) in array.entries.into_iter().zip(ordinals) {
                    assert_eq!(entry.ordinal, ordinal);
                    assert_eq!(rows[ordinal], entry.row);
                    assert_eq!(
                        rows[ordinal].value.map(f64::to_bits),
                        entry.row.value.map(f64::to_bits)
                    );
                    rows[ordinal] = entry.row;
                }
            }
            Ok(rows)
        })
        .unwrap();
    (context, rows)
}

#[derive(Deserialize)]
struct Original<'a> {
    #[serde(borrow)]
    results: &'a RawValue,
    model_ref: String,
    status: Value,
    diagnostics: Value,
}

pub fn compare(saved: &SolveBytes, prior: &str, kinds: Arc<Kinds>) -> String {
    let original: Original = serde_json::from_str(prior).unwrap();
    let (context, rows) = read(saved, kinds);
    assert_eq!(context["model_ref"], original.model_ref);
    assert_eq!(context["status"], original.status);
    assert_eq!(context["diagnostics"], original.diagnostics);
    replace_rows(
        prior,
        original.results.get(),
        &serde_json::to_string(&rows).unwrap(),
    )
    .unwrap()
}

// Why: IF-04 supplies the rows. The separate publication still supplies route and station evidence.
pub fn with_rows(prior: &str, published: &str) -> Result<String, String> {
    let original: Original = serde_json::from_str(prior).unwrap();
    replace_rows(prior, original.results.get(), published)
}

pub const DIFFERENT_ROWS: &str = "The worker's result bytes differ from the earlier publication";

fn replace_rows(prior: &str, raw: &str, published: &str) -> Result<String, String> {
    if published != raw {
        return Err(DIFFERENT_ROWS.into());
    }
    let start = raw.as_ptr().addr() - prior.as_ptr().addr();
    let mut compared = prior.to_string();
    compared.replace_range(start..start + raw.len(), published);
    assert_eq!(compared, prior);
    Ok(compared)
}
