//! The native reader consumes the actual solved rows. This does not grant
//! permission to create a derivative under an earlier evidence contract.
use open_pipe_stress_result_export::reader::{
    Basis, Builder, Filter, Frame, Held, Identity, Kinds, Query, Row, MAX_PAGE_ROWS,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub(crate) fn check(model: &Value, raw: &Value) {
    assert_eq!(raw["status"]["mechanics"], "MECHANICS_SOLVED");
    assert_eq!(raw["model_ref"], model["project"]["id"]);
    assert_eq!(raw["formulation_basis"]["profile_id"], "exact_pressure_v3");
    let cases = model["load_cases"].as_array().unwrap();
    let solved = raw["contract_evidence"]["exact_cases"].as_array().unwrap();
    assert_eq!(solved.len(), cases.len());
    for case in cases {
        let record = solved
            .iter()
            .find(|r| r["load_case_id"] == case["id"])
            .unwrap();
        let sections = record["pipe_sections"].as_array().unwrap();
        let pipes = model["pipe_segments"].as_array().unwrap();
        assert_eq!(sections.len(), pipes.len());
        for pipe in pipes {
            let section = sections
                .iter()
                .find(|s| s["pipe_id"] == pipe["id"])
                .unwrap();
            if pipe["section"].get("corrosion_allowance").is_none() {
                assert!(section
                    .get("corrosion_allowance_m")
                    .is_some_and(Value::is_null));
                assert!(section.get("reduced_section").is_some_and(Value::is_null));
                assert!(section.get("pressure_bore").is_some_and(Value::is_null));
                assert!(section["nominal_section"]["wall_m"].as_f64().unwrap() > 0.0);
                assert!(raw["diagnostics"].as_array().unwrap().iter().any(|d| {
                    d["code"] == "REDUCED_SECTION_ALLOWANCE_MISSING"
                        && d["affected_refs"].as_array().unwrap().contains(&pipe["id"])
                }));
            }
        }
    }
    let rows = raw["results"].as_array().unwrap();
    assert!(!rows.is_empty());
    let mut builder = Builder::new(rows.len()).unwrap();
    let mut groups = BTreeMap::new();
    for (ordinal, value) in rows.iter().enumerate() {
        let row: Row = serde_json::from_value(value.clone()).unwrap();
        if let Some(basis) = &row.basis_ref {
            let key = (
                basis.ref_type.clone(),
                basis.ref_id.clone(),
                row.kind.clone(),
            );
            groups.entry(key).or_insert_with(Vec::new).push(ordinal);
        }
        builder.push(row).unwrap();
    }
    static KINDS: OnceLock<Arc<Kinds>> = OnceLock::new();
    let kinds = KINDS.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/results/kinds");
        Arc::new(Kinds::discover(&root).unwrap())
    });
    let identity = Identity {
        solve: raw["run_id"].as_str().unwrap().into(),
        state: raw["model_ref"].as_str().unwrap().into(),
        revision: 1,
    };
    let frame = Frame::open(builder.finish().unwrap()).unwrap();
    let held = Held::new(identity.clone(), frame, kinds.clone()).unwrap();
    let check = |ordinal: usize, row: &Row| {
        assert_eq!(
            row.value.unwrap().to_bits(),
            rows[ordinal]["value"].as_f64().unwrap().to_bits()
        );
        assert_eq!(serde_json::to_value(row).unwrap(), rows[ordinal]);
    };
    for offset in (0..rows.len()).step_by(MAX_PAGE_ROWS) {
        let page = held
            .page(&Query {
                filter: Filter::default(),
                sort: None,
                offset,
                limit: MAX_PAGE_ROWS,
                locate: None,
            })
            .unwrap();
        assert_eq!(page.identity, &identity);
        assert_eq!(page.total, rows.len());
        assert_eq!(page.rows.len(), MAX_PAGE_ROWS.min(rows.len() - offset));
        for (i, entry) in page.rows.iter().enumerate() {
            assert_eq!(entry.ordinal, offset + i);
            check(entry.ordinal, &entry.row);
        }
    }
    assert!(!groups.is_empty());
    for ((ty, id, kind), ordinals) in groups {
        let array = held.array(&Basis::new(ty, id), &kind).unwrap();
        assert_eq!(array.identity, &identity);
        assert_eq!(array.entries.len(), ordinals.len());
        for (entry, ordinal) in array.entries.into_iter().zip(ordinals) {
            assert_eq!(entry.ordinal, ordinal);
            check(ordinal, &entry.row);
        }
    }
}
