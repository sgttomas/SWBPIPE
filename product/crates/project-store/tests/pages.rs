//! A recorded solve answers every query exactly as the solved table did.
pub mod support;
use serde_json::{Value, json};
use support::history::{
    Folder, Pool, changed, free, groups, kinds, member_length, record, rows, table,
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Need, Project, ProjectError, SolveTable};
use swbpipe_results::reader::{Basis, DisplayUnits, Held, Query, Row, StationSide};

fn queries() -> Vec<Value> {
    let filters = [
        json!({}),
        json!({"text":"Δ HOT"}),
        json!({"text":"0.30000000000000004"}),
        json!({"text":"a:b:c"}),
        json!({"case":"combination:SUS:1"}),
        json!({"case":"unstated"}),
        json!({"family":"force","set":"SUS:1"}),
        json!({"frame":"unstated"}),
        json!({"station":"end_j"}),
        json!({"entities":["node:3","pipe"],"kinds":["global_nodal_displacement_y"]}),
        json!({"ids":["no colon","member field"]}),
    ];
    let columns = [
        "id",
        "kind",
        "unit",
        "value",
        "source_value",
        "quantity",
        "si_unit",
        "entity",
        "family",
        "case",
        "set",
        "component",
        "frame",
        "station",
        "basis",
        "sign",
        "sign_convention",
    ];
    let mut sorts = vec![Value::Null];
    for column in columns {
        for direction in ["ascending", "descending"] {
            sorts.push(json!({"column":column,"direction":direction}));
        }
    }
    let mut queries = Vec::new();
    for (i, sort) in sorts.iter().enumerate() {
        for (j, filter) in filters.iter().enumerate() {
            // Why: The whole answer is compared once for each pair. The slices take turns.
            for (offset, limit) in [(0, 1000), [(5, 3), (100_000, 1)][(i + j) % 2]] {
                queries.push(json!({
                    "filter":filter,"sort":sort,"offset":offset,"limit":limit,"locate":9}));
            }
        }
    }
    queries
}

// Why: Text alone would hide a lost sign of zero.
fn bits(rows: &[Row]) -> Vec<Option<u64>> {
    rows.iter().map(|row| row.value.map(f64::to_bits)).collect()
}

fn page(held: &Held, query: &Value) -> Result<(String, Vec<Option<u64>>), String> {
    let query: Query = serde_json::from_value(query.clone()).unwrap();
    let page = held.page(&query)?;
    let text = json!(page).to_string();
    let rows: Vec<Row> = page.rows.into_iter().map(|p| p.row).collect();
    Ok((text, bits(&rows)))
}

const CASES: [(&str, &str); 4] = [
    ("load_case", "SUS:1"),
    ("load_case", "Δ hot"),
    ("combination", "SUS:1"),
    ("combination", "absent"),
];

fn read<T>(stored: &SolveTable, see: impl FnOnce(&mut Held) -> Result<T, String>) -> T {
    stored
        .read(kinds(), 3, groups(&CASES), &free(), see)
        .unwrap()
}

fn agree(solved: &Held, stored: &SolveTable) {
    read(stored, |held| {
        assert_eq!(held.identity(), solved.identity());
        assert_eq!(held.len(), solved.len());
        assert_eq!(held.bytes(), 0);
        for query in queries() {
            assert_eq!(page(held, &query), page(solved, &query), "{query}");
        }
        for query in [
            json!({"offset":0,"limit":0}),
            json!({"offset":0,"limit":1001}),
        ] {
            assert_eq!(page(held, &query), page(solved, &query), "{query}");
        }
        let kinds = kinds();
        for (ty, set) in CASES {
            for kind in kinds.declarations() {
                let basis = Basis::new(ty, set);
                let view = |held: &Held| held.view_array(&basis, &kind.kind).map(|a| json!(a));
                assert_eq!(view(held), view(solved), "{ty} {set} {}", kind.kind);
            }
        }
        assert!(
            held.array(&Basis::new("load_case", "SUS:1"), "unknown")
                .is_err()
        );
        for ordinal in 0..solved.len() {
            assert_eq!(held.record_refs(ordinal), solved.record_refs(ordinal));
        }
        assert!(held.record_refs(solved.len()).is_err());
        for units in [DisplayUnits::Stored, DisplayUnits::Si] {
            let sheet = |held: &Held| {
                let query = json!({"filter":{"case":"load_case:SUS:1"},"offset":0,"limit":1});
                let mut out = Vec::new();
                held.write_csv(&serde_json::from_value(query).unwrap(), units, &mut out)
                    .map(|count| (count, String::from_utf8(out).unwrap()))
            };
            assert_eq!(sheet(held), sheet(solved));
        }
        Ok(())
    });
}

#[test]
fn every_page_array_and_table_is_the_same_before_and_after_saving_and_moving() {
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "first", &rows(1.25));
    let later = changed(&model, 12.5);
    // Why: One name changes, so the second solve cannot share the first one's row names.
    let mut renamed = rows(-3.5);
    renamed[20].entity_ref = "node:renamed".into();
    record(&project, &later, "second", &renamed);
    record(&project, &later, "third", &rows(7.0));
    let solved = [
        table("first", &model.state_id(), &rows(1.25), true),
        table("second", &later.state_id(), &renamed, true),
        table("third", &later.state_id(), &rows(7.0), true),
    ];
    let before: Vec<_> = solved
        .iter()
        .map(|held| project.table(&held.identity().solve).unwrap())
        .collect();
    for (held, stored) in solved.iter().zip(&before) {
        agree(held, stored);
    }
    let path = folder.file("line.swbpipe");
    project.save(&path, &later, &free()).unwrap();
    // Why: A table found before the save must read the same solve from the file.
    for (held, stored) in solved.iter().zip(&before) {
        agree(held, stored);
    }
    let moved = folder.file("sent.swbpipe");
    std::fs::rename(&path, &moved).unwrap();
    let opened = Project::open(&moved, &free()).unwrap();
    for held in &solved {
        let name = &held.identity().solve;
        opened.project.verify(name, &free()).unwrap();
        agree(held, &opened.project.table(name).unwrap());
    }
}

#[test]
fn a_member_field_reads_the_same_on_both_sides_of_its_jump() {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let rows = rows(1.0);
    record(&project, &model, "first", &rows);
    let solved = table("first", &model.state_id(), &rows, true);
    let stored = project.table("first").unwrap();
    assert!(stored.spans(0, &free()).unwrap().is_empty());
    read(&stored, |held| {
        let ordinal = rows.len();
        held.retain_member_basis(
            ordinal,
            member_length(),
            stored.spans(ordinal, &free()).unwrap(),
        )?;
        let (held, solved) = (held.member_basis(ordinal)?, solved.member_basis(ordinal)?);
        let mut distinct = std::collections::BTreeSet::new();
        for metres in [0.0, 0.4, 1.1, 2.0, 3.0] {
            for side in [StationSide::Left, StationSide::Right] {
                let value = held.at(metres, side).map(f64::to_bits);
                assert_eq!(value, solved.at(metres, side).map(f64::to_bits));
                distinct.insert(value);
            }
        }
        assert!(distinct.len() > 5);
        Ok(())
    });
}

#[test]
fn sign_order_keeps_the_original_page_table_and_csv_with_the_same_grant_after_reopening() {
    let folder = Folder::new();
    let file = folder.file("original.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/results/skew_along_direction_combinations_preview.json");
    let mut fixture: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut rows: Vec<Row> = serde_json::from_value(fixture["envelope"]["results"].take()).unwrap();
    let zero = rows.len();
    rows.push(Row {
        id: "signed zero".into(),
        value: Some(-0.),
        ..rows[31].clone()
    });
    let project = Project::new().unwrap();
    record(&project, &model, "original", &rows);
    let live = table("original", &model.state_id(), &rows, true);
    let need = Need::Search(7);
    let price = project.table("original").unwrap().price(&need).unwrap();

    let compare = |project: &Project| {
        project.verify("original", &free()).unwrap();
        let stored = project.table("original").unwrap();
        assert_eq!(stored.price(&need).unwrap(), price);
        let exact = Pool::of(price);
        stored
            .read(kinds(), 3, need.clone(), &exact, |held| {
                assert_eq!(held.identity(), live.identity());
                for direction in ["ascending", "descending"] {
                    let mut query: Query = serde_json::from_value(json!({
                        "offset":0,"limit":7,"locate":zero,
                        "sort":{"column":"sign_convention","direction":direction}
                    }))
                    .unwrap();
                    query.offset = live.page(&query)?.located.unwrap();
                    let page = held.page(&query)?;
                    assert_eq!(json!(page), json!(live.page(&query)?));
                    assert_eq!(page.rows[0].ordinal, zero);
                    assert_eq!(
                        page.rows[0].row.value.unwrap().to_bits(),
                        (-0.0f64).to_bits()
                    );
                    for units in [DisplayUnits::Si, DisplayUnits::Stored] {
                        let shown = held.table(&query, units)?;
                        assert_eq!(json!(shown), json!(live.table(&query, units)?));
                        assert_eq!(shown.rows[0].cells[6], "-0.00000");
                        let csv = |data: &Held| {
                            let mut out = Vec::new();
                            assert_eq!(
                                data.write_csv(&query, units, &mut out).unwrap(),
                                rows.len() + 1
                            );
                            out
                        };
                        assert_eq!(csv(held), csv(&live));
                    }
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(exact.most(), price);
        assert_eq!(exact.now(), 0);
        let short = Pool::of(price - 1);
        let refused = stored.read(
            kinds(),
            3,
            need.clone(),
            &short,
            |_| -> Result<(), String> { panic!("sign order read with an insufficient grant") },
        );
        assert!(matches!(refused, Err(ProjectError::Memory { .. })));
        assert_eq!(short.now(), 0);
    };

    compare(&project);
    project
        .save(&file, &changed(&model, 12.5), &free())
        .unwrap();
    drop(project);
    let reopened = Project::open(&file, &free()).unwrap().project;
    compare(&reopened);
}
