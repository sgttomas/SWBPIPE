//! What SQLite reads from the file while results are read, seen from below the store.
pub mod support;
use rusqlite::{Connection, types::ValueRef};
use support::{
    below::{Cell, NULL, REAL, cells, watch},
    history::{Folder, changed, free, kinds, record, rows},
};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Need, Project, SolveTable};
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

fn read_page(table: &SolveTable, offset: usize, limit: usize) -> Vec<Row> {
    table
        .read(kinds(), 0, Need::Rows(limit), &free(), |held| {
            let page = held.page(&page(offset, limit))?;
            Ok(page.rows.into_iter().map(|p| p.row).collect())
        })
        .unwrap()
}

fn same_values(rows: &[Row], cells: &[Cell]) {
    assert_eq!(rows.len(), cells.len());
    for (row, cell) in rows.iter().zip(cells) {
        match row.value {
            None => assert_eq!(cell.class, NULL),
            Some(value) => assert_eq!((cell.class, cell.bits), (REAL, value.to_bits())),
        }
    }
}

// Why: The one check reads the solve's own values once. A page must never read a whole solve again.
#[test]
fn a_solve_is_checked_once_and_each_page_reads_its_own_values_and_no_others() {
    watch();
    let folder = Folder::new();
    let expected = rows(1.0);
    let read = [1, 6].map(|n| {
        let path = file(&folder, &format!("{n}.swbpipe"), n);
        cells();
        let opened = Project::open(&path, &free()).unwrap();
        opened.project.history(&free()).unwrap();
        let table = opened.project.table("run 0").unwrap();
        assert!(cells().is_empty(), "opening read a result value");
        let first = read_page(&table, 0, 1);
        let mut read = vec![(first, cells())];
        // Why: The last row of the trial holds the member field.
        let whole = expected.len() + 1;
        assert_eq!(read[0].1.len(), whole + 1);
        same_values(&expected, &read[0].1[..expected.len()]);
        same_values(&read[0].0, &read[0].1[whole..]);
        for (offset, limit) in [(0, 1), (3, 9), (40, 25), (expected.len() - 2, 50)] {
            // Why: Finding the solve again must not check it again.
            let table = opened.project.table("run 0").unwrap();
            let page = read_page(&table, offset, limit);
            let known = page.len().min(expected.len() - offset);
            assert_eq!(page[..known], expected[offset..offset + known]);
            read.push((page, cells()));
            let (page, cells) = read.last().unwrap();
            same_values(page, cells);
        }
        read
    });
    assert_eq!(read[0], read[1], "one and six solves read alike");
}

#[test]
fn an_array_or_a_search_by_name_reads_no_value_outside_its_answer() {
    watch();
    let folder = Folder::new();
    let path = file(&folder, "line.swbpipe", 2);
    let opened = Project::open(&path, &free()).unwrap();
    let table = opened.project.table("run 1").unwrap();
    read_page(&table, 0, 1);
    let read = |need, see: &dyn Fn(&swbpipe_results::reader::Held) -> usize| {
        cells();
        let shown = table
            .read(kinds(), 0, need, &free(), |held| Ok(see(held)))
            .unwrap();
        (shown, cells().len())
    };
    let basis = Basis::new("load_case", "Δ hot");
    let need = |basis| Need::Group {
        basis,
        kind: "global_nodal_displacement_x".into(),
    };
    let array = read(need(Some(basis.clone())), &|held| {
        held.array(&basis, "global_nodal_displacement_x")
            .unwrap()
            .entries
            .len()
    });
    assert_eq!(array, (1, 1));
    // Why: One row of the trial names no case. Its kind is the one its place in the list gives.
    let kind = rows(2.0)[9].kind.clone();
    let model = Need::Group {
        basis: None,
        kind: kind.clone(),
    };
    let model = read(model, &|held| {
        held.model_view_array(&kind).unwrap().entries.len()
    });
    assert_eq!(model, (1, 1));
    let quantities = read(Need::Quantities, &|held| held.quantities().unwrap().len());
    assert!(quantities.0 > 50 && quantities.1 == 0, "{quantities:?}");
    let cases = read(Need::Quantities, &|held| {
        let groups = held.case_quantities().unwrap();
        assert!(groups.iter().all(|group| group.basis.is_some()));
        groups.len()
    });
    assert_eq!(cases, (quantities.0 - 1, 0));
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

#[test]
fn warnings_check_only_the_selected_solve_then_read_no_values_even_for_shared_result_ids() {
    use support::history::{cases, telling};
    use swbpipe_project_store::{NewSolve, Solver};

    watch();
    let folder = Folder::new();
    let path = folder.file("warnings.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "other", &rows(2.0));
    let state = project.record_state(&model, &free()).unwrap();
    let mut all = rows(1.0);
    let last = all.len() - 1;
    all[last].id = "shared".into();
    all[last].basis_ref = Some(Basis::new("combination", "SUS:1"));
    all[0].id = "shared".into();
    all[0].basis_ref = Some(Basis::new("load_case", "SUS:1"));
    let context = serde_json::json!({"diagnostics":[
        {"code":"LINK","severity":"warning","affected_refs":["shared"]},
        {"code":"PLACED","severity":"warning","affected_refs":["Δ hot"]},
        {"code":"UNASSIGNED","severity":"warning","affected_refs":["node:1"]},
        {"code":"NOTE","severity":"info","affected_refs":[]}
    ]});
    let held = telling(&context.to_string(), "chosen", &state, &all, false);
    project
        .record_solve(
            NewSolve {
                state: &state,
                model: &model,
                table: &held,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "trial",
                cases: cases(),
            },
            &free(),
        )
        .unwrap();
    project.save(&path, &model, &free()).unwrap();
    drop(project);

    cells();
    let opened = Project::open(&path, &free()).unwrap();
    let table = opened.project.table("chosen").unwrap();
    let bases = [
        Basis::new("combination", "SUS:1"),
        Basis::new("load_case", "Δ hot"),
    ];
    assert!(cells().is_empty());
    let read = || {
        table
            .read(kinds(), 3, Need::Warnings, &free(), |reader| {
                reader.warnings_of_no_case(&bases)
            })
            .unwrap()
    };
    assert_eq!(read().into_iter().collect::<Vec<_>>(), ["UNASSIGNED"]);
    same_values(&all, &cells());
    assert_eq!(read(), held.warnings(&bases).unwrap().of_no_case);
    assert!(cells().is_empty(), "warning lookup read result values");
    let both = [bases[0].clone(), Basis::new("load_case", "SUS:1")];
    let warnings = table
        .read(kinds(), 3, Need::Messages, &free(), |r| r.warnings(&both))
        .unwrap();
    for case in both {
        assert_eq!(warnings.of(&case).collect::<Vec<_>>(), ["LINK"]);
    }
    assert!(cells().is_empty());
    let page = read_page(&table, 0, 1);
    same_values(&page, &cells());
}

#[test]
fn drawing_pages_cross_saved_and_new_blocks_without_reading_an_anchor_value() {
    use support::history::Pool;
    watch();
    let folder = Folder::new();
    let path = folder.file("drawing.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    let kind = "element_local_normal_stress_extreme";
    let basis = Basis::new("load_case", "same");
    let mut sample = kinds().get(kind).unwrap().example.clone();
    sample.basis_ref = Some(basis.clone());
    sample.entity_ref = "pipe".into();
    let mut data: Vec<_> = (0..4112)
        .map(|i| {
            let mut row = sample.clone();
            row.id = format!("stress:pipe:{i}:hour");
            row.value = Some(i as f64 + 0.25);
            if i % 3 == 2 {
                row.kind = "element_local_bending_normal_stress_z".into();
            }
            row
        })
        .collect();
    data[4108].basis_ref = Some(Basis::new("combination", "same"));
    data[4107].basis_ref = None;
    record(&project, &model, "saved", &data);
    project.save(&path, &model, &free()).unwrap();
    drop(project);
    cells();
    let project = Project::open(&path, &free()).unwrap().project;
    let saved = project.table("saved").unwrap();
    assert!(cells().is_empty());
    saved.check_row_id(2, &data[2].id, &free()).unwrap();
    let check = cells();
    assert_eq!(check.len(), data.len() + 1);
    same_values(&data, &check[..data.len()]);
    // Why: Keep the first block, then mix newly recorded shapes with the old ones.
    for i in [4096, 4105] {
        data[i].metadata = Some(swbpipe_results::reader::Metadata {
            component: "normal".into(),
            coordinate_system: "member".into(),
            location: format!("station-{i}"),
            basis: "published".into(),
            sign_convention: "positive tension".into(),
        });
    }
    record(&project, &model, "later", &data);
    let table = project.table("later").unwrap();
    table.check_row_id(2, &data[2].id, &free()).unwrap();
    cells();
    for t in [&saved, &table] {
        t.check_row_id(2, &data[2].id, &free()).unwrap();
        assert!(t.check_row_id(2, &data[1].id, &free()).is_err());
        assert!(t.check_row_id(usize::MAX, "unknown", &free()).is_err());
        assert!(cells().is_empty());
        for set in [
            Some(basis.clone()),
            None,
            Some(Basis::new("combination", "same")),
        ] {
            let expected: Vec<_> = data
                .iter()
                .enumerate()
                .filter(|(_, r)| r.basis_ref == set && r.kind == kind)
                .map(|(i, _)| i)
                .collect();
            assert!(!expected.is_empty());
            for offset in (0..expected.len()).step_by(997) {
                let wanted = &expected[offset..(offset + 997).min(expected.len())];
                let pool = free();
                let page = t
                    .read_group_page(
                        kinds(),
                        3,
                        set.as_ref(),
                        kind,
                        (offset, 997),
                        &pool,
                        |total, array, recorded| {
                            assert_eq!(recorded.state_id(), model.state_id());
                            assert_eq!(total, expected.len());
                            assert_eq!(array.entries.len(), wanted.len());
                            Ok(array
                                .entries
                                .into_iter()
                                .map(|entry| entry.source)
                                .collect::<Vec<_>>())
                        },
                    )
                    .unwrap();
                assert_eq!(pool.now(), 0);
                for (item, &at) in page.iter().zip(wanted) {
                    assert_eq!(item.ordinal, at);
                    assert_eq!(item.row.id, data[at].id);
                }
                same_values(
                    &wanted.iter().map(|&i| data[i].clone()).collect::<Vec<_>>(),
                    &cells(),
                );
            }
            for range in [(0, 0), (0, 1001), (expected.len(), 1), (usize::MAX, 1)] {
                assert!(
                    t.read_group_page(
                        kinds(),
                        3,
                        set.as_ref(),
                        kind,
                        range,
                        &free(),
                        |_, _, _| Ok(())
                    )
                    .is_err()
                );
                assert!(cells().is_empty());
            }
        }
    }
    let pool = Pool::of(table.price(&Need::Rows(1)).unwrap());
    assert!(
        table
            .read_group_page::<()>(
                kinds(),
                3,
                Some(&basis),
                kind,
                (0, 1),
                &pool,
                |_, _, _| unreachable!(),
            )
            .is_err()
    );
    assert_eq!(pool.now(), 0);
    assert!(cells().is_empty());
}
