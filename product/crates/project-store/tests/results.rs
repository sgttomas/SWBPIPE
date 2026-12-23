//! What SQLite reads from the file while results are read, seen from below the store.
pub mod support;
use rusqlite::{Connection, types::ValueRef};
use std::path::Path;
use support::{
    below::{NULL, REAL, cells, watch},
    history::{Folder, changed, free, kinds, record, rows},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Need, Project};
use swbpipe_results::reader::{Basis, Filter, Query, Row};

fn page(offset: usize, limit: usize) -> Query {
    Query {
        filter: Filter::default(),
        sort: None,
        offset,
        limit,
        locate: None,
    }
}

fn file(folder: &Folder, name: &str, solves: usize) -> std::path::PathBuf {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let mut last = model.clone();
    for n in 0..solves {
        last = changed(&model, n as f64 + 0.5);
        record(&project, &last, &format!("run {n}"), &rows(n as f64 + 1.0));
    }
    let path = folder.file(name);
    project.save(&path, &last, &free()).unwrap();
    path
}

fn read_page(path: &Path, solve: &str, offset: usize, limit: usize) -> Vec<Row> {
    let opened = Project::open(path, &free()).unwrap();
    let table = opened.project.table(solve).unwrap();
    table
        .read(kinds(), 0, Need::Rows(limit), &free(), |held| {
            let page = held.page(&page(offset, limit))?;
            Ok(page.rows.into_iter().map(|p| p.row).collect())
        })
        .unwrap()
}

#[test]
fn opening_and_reading_a_page_reads_that_pages_values_and_no_others() {
    watch();
    let folder = Folder::new();
    let paths = [1, 6].map(|n| file(&folder, &format!("{n}.swbpipe"), n));
    let expected = rows(1.0);
    for (offset, limit) in [(0, 1), (3, 9), (40, 25), (expected.len() - 2, 50)] {
        let read = paths.each_ref().map(|path| {
            cells();
            let page = read_page(path, "run 0", offset, limit);
            (page, cells())
        });
        assert_eq!(read[0].1, read[1].1, "one and six solves read alike");
        let (page, cells) = &read[0];
        // Why: The last row of the trial holds the member field.
        let known = page.len().min(expected.len() - offset);
        assert_eq!(cells.len(), page.len());
        for ((row, cell), original) in page.iter().zip(cells).zip(&expected[offset..]) {
            assert_eq!(row, original);
            match original.value {
                None => assert_eq!(cell.class, NULL),
                Some(value) => assert_eq!((cell.class, cell.bits), (REAL, value.to_bits())),
            }
        }
        assert_eq!(known, limit.min(expected.len() - offset));
    }
}

#[test]
fn an_array_or_a_search_by_name_reads_no_value_outside_its_answer() {
    watch();
    let folder = Folder::new();
    let path = file(&folder, "line.swbpipe", 2);
    let opened = Project::open(&path, &free()).unwrap();
    let table = opened.project.table("run 1").unwrap();
    let read = |need, see: &dyn Fn(&swbpipe_results::reader::Held) -> usize| {
        cells();
        let shown = table
            .read(kinds(), 0, need, &free(), |held| Ok(see(held)))
            .unwrap();
        (shown, cells().len())
    };
    let basis = Basis::new("load_case", "Δ hot");
    let need = Need::Group {
        basis: basis.clone(),
        kind: "global_nodal_displacement_x".into(),
    };
    let array = read(need, &|held| {
        held.array(&basis, "global_nodal_displacement_x")
            .unwrap()
            .entries
            .len()
    });
    assert_eq!(array, (1, 1));
    let named = read(Need::Search(1000), &|held| {
        let mut query = page(0, 1000);
        query.filter.entities = vec!["node:2".into()];
        held.page(&query).unwrap().rows.len()
    });
    assert!(named.0 > 5);
    assert_eq!(named.0, named.1);
}

#[test]
fn every_result_is_stored_once_as_a_number_with_its_own_bits() {
    let folder = Folder::new();
    let path = file(&folder, "line.swbpipe", 2);
    let database = Connection::open(&path).unwrap();
    for (solve, seed) in [(1, 1.0), (2, 2.0)] {
        let mut statement = database
            .prepare("SELECT value FROM result WHERE solve = ?1 ORDER BY ordinal")
            .unwrap();
        let mut found = statement.query([solve]).unwrap();
        for original in rows(seed) {
            let row = found.next().unwrap().unwrap();
            match (row.get_ref(0).unwrap(), original.value) {
                (ValueRef::Real(kept), Some(value)) => assert_eq!(kept.to_bits(), value.to_bits()),
                (ValueRef::Null, None) => {}
                other => panic!("{other:?}"),
            }
        }
        assert!(found.next().unwrap().is_some());
        assert!(found.next().unwrap().is_none());
    }
    let distinct = rows(2.0)[60].value.unwrap().to_string();
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes
            .windows(distinct.len())
            .any(|w| w == distinct.as_bytes())
    );
}
