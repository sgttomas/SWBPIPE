use open_pipe_stress_result_export::reader::*;
use std::path::Path;
use std::sync::{Arc, OnceLock};

fn kinds() -> Arc<Kinds> {
    static ALL: OnceLock<Arc<Kinds>> = OnceLock::new();
    Arc::clone(ALL.get_or_init(|| {
        Arc::new(Kinds::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds")).unwrap())
    }))
}

#[test]
fn context_is_an_independent_symbol_in_the_received_allocation() {
    let bare = Builder::new(0).unwrap().finish().unwrap();
    assert!(Frame::open(bare).unwrap().context().is_err());
    for grant in [0, 23, 24, 35] {
        assert!(Builder::with_context(0, grant, "Model Δ".into()).is_err());
    }
    let empty = Builder::with_context(0, 36, "Model Δ".into())
        .unwrap()
        .finish()
        .unwrap();
    assert_eq!(empty.len(), 36);
    let mut builder = Builder::with_context(1, usize::MAX, "Model Δ".into()).unwrap();
    let original = value(2);
    builder.push(original.clone()).unwrap();
    let bytes = builder.finish().unwrap();
    let ptr = bytes.as_ptr();
    let frame = Arc::new(Frame::open(bytes).unwrap());
    let table = Held::new(
        Identity {
            solve: "S".into(),
            state: "V".into(),
            revision: 3,
        },
        frame.clone(),
        kinds(),
    )
    .unwrap();
    assert_eq!(frame.context().unwrap(), "Model Δ");
    assert_eq!(table.page(&page()).unwrap().rows[0].row, original);
    assert_eq!(frame.bytes().as_ptr(), ptr);
    assert_eq!(Arc::strong_count(&frame), 2);
}

#[test]
fn a_valid_aligned_frame_must_report_its_exact_byte_count() {
    for mut builder in [
        Builder::new(1).unwrap(),
        Builder::with_context(1, usize::MAX, "Model Δ".into()).unwrap(),
    ] {
        builder.push(value(2)).unwrap();
        let bytes = builder.finish().unwrap();
        let size = bytes.len() as u64;
        assert_eq!(&bytes[16..24], size.to_le_bytes().as_slice());
        Frame::open(bytes.clone()).unwrap();
        for reported in [size - 4, size + 4] {
            let mut wrong = bytes.clone();
            wrong[16..24].copy_from_slice(&reported.to_le_bytes());
            assert_eq!(Frame::open(wrong).unwrap_err(), "Invalid solved table");
        }
    }
}

#[path = "reading/storage.rs"]
mod storage;

fn table(rows: Vec<Row>, identity: (&str, &str, u64)) -> Held {
    let mut builder = Builder::new(rows.len()).unwrap();
    for row in rows {
        builder.push(row).unwrap();
    }
    let bytes = builder.finish().unwrap();
    let pointer = bytes.as_ptr();
    let frame = Frame::open(bytes).unwrap();
    assert_eq!(pointer, frame.bytes().as_ptr());
    Held::new(
        Identity {
            solve: identity.0.into(),
            state: identity.1.into(),
            revision: identity.2,
        },
        frame,
        kinds(),
    )
    .unwrap()
}

fn page() -> Query {
    Query {
        offset: 0,
        limit: MAX_PAGE_ROWS,
        filter: Filter::default(),
        sort: None,
        locate: None,
    }
}

fn value(i: usize) -> Row {
    let mut row = kinds()
        .get("support_reaction_component_v2")
        .unwrap()
        .example
        .clone();
    row.id = format!("row-{i}");
    row.entity_ref = format!("support-{i}");
    row.value = Some(i as f64 + 0.125);
    row.metadata = Some(Metadata {
        component: "Fy".into(),
        coordinate_system: "global".into(),
        location: "node".into(),
        basis: "load_case".into(),
        sign_convention: "support on pipe".into(),
    });
    row.source_result_refs = vec![format!("source-{i}"), "part:β".into()];
    row
}

fn ordinals(table: &Held, query: &Query) -> Vec<usize> {
    table
        .page(query)
        .unwrap()
        .rows
        .into_iter()
        .map(|item| item.ordinal)
        .collect()
}

#[test]
fn every_shipped_kind_has_a_working_example_in_pages_and_arrays() {
    let all = kinds();
    let rows: Vec<_> = all.declarations().map(|d| d.example.clone()).collect();
    let held = table(rows.clone(), ("A", "revision-one", 1));
    assert!(rows.len() >= 74);
    assert_eq!(held.len(), rows.len());
    assert!(!held.is_empty());
    assert!(held.bytes() > 0);
    assert!(std::ptr::eq(held.kinds(), all.as_ref()));
    let published = held.page(&page()).unwrap();
    for (i, original) in rows.iter().enumerate() {
        assert_eq!(&published.rows[i].row, original);
        let points = held
            .array(original.basis_ref.as_ref().unwrap(), &original.kind)
            .unwrap();
        assert_eq!(points.identity, held.identity());
        assert_eq!(points.entries.len(), 1);
        assert_eq!(points.entries[0].ordinal, i);
        assert_eq!(&points.entries[0].row, original);
    }
}

#[test]
fn binary64_rows_keep_identity_metadata_and_multiple_sources_across_pages() {
    let mut rows: Vec<_> = (0..2103).map(value).collect();
    for (i, n) in [
        0.,
        -0.,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
    ]
    .into_iter()
    .enumerate()
    {
        rows[i].value = Some(n);
    }
    rows[2000].component_body = Some(ComponentBody {
        component_ref: "bearing".into(),
        stiffness_scale: 12.5,
        section_role: "reference".into(),
    });
    rows[2001].basis_ref = None;
    rows[2002].metadata = None;
    rows[2102].value = None;
    let held = table(rows.clone(), ("first", "opening", 7));
    let second = table(vec![value(8)], ("second", "next", 8));
    let repeated = table(vec![value(9)], ("again", "opening", 7));
    for offset in [0, 1000, 2000, 2103, usize::MAX] {
        let result = held
            .page(&Query {
                offset,
                locate: Some(1933),
                ..page()
            })
            .unwrap();
        assert_eq!(result.total, rows.len());
        assert_eq!(result.offset, offset);
        assert_eq!(result.located, Some(1933));
        assert_eq!(
            result.identity,
            &Identity {
                solve: "first".into(),
                state: "opening".into(),
                revision: 7
            }
        );
        assert_eq!(
            result.rows.len(),
            (rows.len().saturating_sub(offset)).min(1000)
        );
        for (index, actual) in result.rows.iter().enumerate() {
            let want = &rows[offset + index];
            assert_eq!(actual.ordinal, offset + index);
            assert_eq!(&actual.row, want);
            assert_eq!(
                actual.row.value.map(f64::to_bits),
                want.value.map(f64::to_bits)
            );
        }
    }
    assert_eq!(second.page(&page()).unwrap().identity.solve, "second");
    assert_eq!(repeated.page(&page()).unwrap().identity.solve, "again");
    assert_eq!(repeated.identity().state, held.identity().state);
    assert_eq!(second.page(&page()).unwrap().rows[0].row, value(8));
    assert_eq!(repeated.page(&page()).unwrap().rows[0].row, value(9));
    let basis = rows[1].basis_ref.as_ref().unwrap();
    let array = held.array(basis, &rows[1].kind).unwrap();
    assert_eq!(array.entries.len(), rows.len() - 1);
    assert!(array
        .entries
        .iter()
        .all(|item| item.row == rows[item.ordinal] && item.ordinal != 2001));
    assert!(held.array(basis, "unknown").is_err());
    assert!(held
        .array(basis, "global_nodal_displacement_x")
        .unwrap()
        .entries
        .is_empty());
}

#[test]
fn unit_rank_is_set_after_filtering_and_ties_preserve_publication_in_each_direction() {
    let mut rows = Vec::new();
    for (i, (unit, value_)) in [
        ("N*m", Some(33.)),
        ("N", Some(-2.)),
        ("N", Some(2.)),
        ("N*m", Some(7.)),
        ("N", None),
        ("N", Some(0.)),
        ("N", Some(-0.)),
        ("N*m", Some(-8.)),
        ("N", None),
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = value(i);
        row.value = value_;
        row.unit = unit.into();
        row.metadata.as_mut().unwrap().component = if unit == "N" { "Fx" } else { "Mx" }.into();
        rows.push(row);
    }
    let data = table(rows, ("sort", "S", 4));
    let mut request = page();
    request.locate = Some(6);
    for (direction, expected, filtered) in [
        (
            Direction::Ascending,
            vec![3, 7, 0, 5, 6, 1, 2, 4, 8],
            vec![5, 6, 1, 2, 3, 7, 4, 8],
        ),
        (
            Direction::Descending,
            vec![0, 7, 3, 1, 2, 5, 6, 4, 8],
            vec![1, 2, 5, 6, 7, 3, 4, 8],
        ),
    ] {
        request.sort = Some(Sort {
            column: Column::Value,
            direction,
        });
        request.filter.ids.clear();
        assert_eq!(ordinals(&data, &request), expected);
        request.filter.ids = (1..9).map(|i| format!("row-{i}")).collect();
        assert_eq!(ordinals(&data, &request), filtered);
        assert_eq!(
            data.page(&request).unwrap().located,
            filtered.iter().position(|i| *i == 6)
        );
    }
    request.locate = Some(0);
    assert_eq!(data.page(&request).unwrap().located, None);
}

#[test]
fn every_filter_and_unicode_search_are_applied_before_sort_and_locate() {
    let mut rows: Vec<_> = (0..5).map(value).collect();
    rows[0].basis_ref = None;
    rows[0].metadata = None;
    rows[1].basis_ref = Some(Basis {
        ref_type: "combination".into(),
        ref_id: "hot".into(),
    });
    rows[1].metadata.as_mut().unwrap().location = "left".into();
    rows[1].metadata.as_mut().unwrap().coordinate_system = "support".into();
    rows[1].source_result_refs.push("SourCe Ω".into());
    rows[1].value = Some(-0.);
    rows[2].value = Some(1e21);
    rows[3] = kinds()
        .get("global_nodal_rotation_x")
        .unwrap()
        .example
        .clone();
    rows[4].metadata.as_mut().unwrap().coordinate_system = " \u{feff} ".into();
    let kind = rows[1].kind.clone();
    let data = table(rows, ("load", "at-change", 9));
    let filtered = |filter: Filter| ordinals(&data, &Query { filter, ..page() });
    assert_eq!(
        filtered(Filter {
            family: Some("rotation".into()),
            ..Default::default()
        }),
        [3]
    );
    assert_eq!(
        filtered(Filter {
            frame: Some("unstated".into()),
            ..Default::default()
        }),
        [0, 3, 4]
    );
    assert_eq!(
        filtered(Filter {
            case: Some("unstated".into()),
            ..Default::default()
        }),
        [0]
    );
    assert_eq!(
        filtered(Filter {
            case: Some("load_case:Example".into()),
            ..Default::default()
        }),
        [2, 3, 4]
    );
    assert_eq!(
        filtered(Filter {
            set: Some("hot".into()),
            ..Default::default()
        }),
        [1]
    );
    assert_eq!(
        filtered(Filter {
            station: Some("left".into()),
            ..Default::default()
        }),
        [1]
    );
    assert_eq!(
        filtered(Filter {
            station: Some("".into()),
            ..Default::default()
        }),
        Vec::<usize>::new()
    );
    assert_eq!(
        filtered(Filter {
            entities: vec!["support-1".into(), "support-4".into()],
            ..Default::default()
        }),
        [1, 4]
    );
    assert_eq!(
        filtered(Filter {
            kinds: vec![kind.clone()],
            ..Default::default()
        }),
        [0, 1, 2, 4]
    );
    assert_eq!(
        filtered(Filter {
            ids: vec!["row-2".into(), "invalid".into()],
            ..Default::default()
        }),
        [2]
    );
    assert_eq!(
        filtered(Filter {
            text: "   n 1e+21 LOAD_CASE".into(),
            ..Default::default()
        }),
        [2]
    );
    assert_eq!(
        filtered(Filter {
            text: "\u{feff}PART:β sOurCe ω  ".into(),
            ..Default::default()
        }),
        [1]
    );
    let mut query = Query {
        filter: Filter {
            family: Some("reaction".into()),
            text: "  N 0 coMBINATIOn Hot ".into(),
            frame: Some("support".into()),
            case: Some("combination:hot".into()),
            set: Some("hot".into()),
            station: Some("left".into()),
            ids: vec!["row-1".into()],
            kinds: vec![kind],
            entities: vec!["support-1".into()],
        },
        sort: Some(Sort {
            column: Column::Value,
            direction: Direction::Ascending,
        }),
        locate: Some(1),
        ..page()
    };
    let result = data.page(&query).unwrap();
    assert_eq!(result.total, 1);
    assert_eq!(result.located, Some(0));
    assert_eq!(result.rows[0].ordinal, 1);
    query.filter.entities[0] = "support-0".into();
    assert_eq!(data.page(&query).unwrap().located, None);
    assert_eq!(
        filtered(Filter {
            family: Some("all".into()),
            case: Some("all".into()),
            frame: Some("all".into()),
            text: " \t\u{feff} ".into(),
            ..Default::default()
        }),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn text_columns_sort_distinct_labels_in_both_directions_and_preserve_equal_groups() {
    let mut rows = Vec::new();
    for (i, tag) in ["B", "A", "C", "A", "B"].into_iter().enumerate() {
        let mut row = value(i);
        row.id = tag.into();
        row.entity_ref = tag.into();
        row.basis_ref.as_mut().unwrap().ref_id = tag.into();
        row.metadata = Some(Metadata {
            component: tag.into(),
            coordinate_system: tag.into(),
            location: tag.into(),
            basis: tag.into(),
            sign_convention: tag.into(),
        });
        rows.push(row);
    }
    let data = table(rows, ("text", "labels", 4));
    for column in [
        Column::Id,
        Column::Entity,
        Column::Case,
        Column::Set,
        Column::Component,
        Column::Frame,
        Column::Station,
        Column::Basis,
        Column::Sign,
    ] {
        for (direction, expected) in [
            (Direction::Ascending, [1, 3, 0, 4, 2]),
            (Direction::Descending, [2, 0, 4, 1, 3]),
        ] {
            let mut request = Query {
                sort: Some(Sort { column, direction }),
                locate: Some(4),
                ..page()
            };
            assert_eq!(
                ordinals(&data, &request),
                expected,
                "{column:?} {direction:?}"
            );
            request.offset = 1;
            request.limit = 2;
            let slice = data.page(&request).unwrap();
            assert_eq!(slice.total, 5);
            assert_eq!(slice.located, expected.iter().position(|i| *i == 4));
            assert_eq!(ordinals(&data, &request), &expected[1..3]);
        }
    }
    for column in [Column::Unit, Column::Family, Column::Kind] {
        for direction in [Direction::Ascending, Direction::Descending] {
            let query = Query {
                sort: Some(Sort { column, direction }),
                ..page()
            };
            assert_eq!(ordinals(&data, &query), [0, 1, 2, 3, 4]);
        }
    }
    let choices = [
        "support_reaction_component_v2",
        "element_local_shear_force_y",
        "global_nodal_rotation_x",
    ];
    let data = table(
        choices
            .map(|name| kinds().get(name).unwrap().example.clone())
            .into(),
        ("multiple", "shared", 6),
    );
    for (column, ordering) in [
        (Column::Unit, [0, 1, 2]),
        (Column::Kind, [1, 2, 0]),
        (Column::Family, [1, 0, 2]),
    ] {
        let request = Query {
            sort: Some(Sort {
                column,
                direction: Direction::Ascending,
            }),
            ..page()
        };
        assert_eq!(ordinals(&data, &request), ordering);
    }
}

#[test]
fn bounds_and_failure_paths_never_publish_partial_tables() {
    let empty = table(vec![], ("job", "model", 1));
    assert!(empty.is_empty());
    assert_eq!(empty.page(&page()).unwrap().total, 0);
    for limit in [0, 1001, usize::MAX] {
        assert!(empty.page(&Query { limit, ..page() }).is_err());
    }
    let mut request = page();
    request.filter.ids = vec![String::new(); 1000];
    assert!(empty.page(&request).is_ok());
    request.filter.ids.push(String::new());
    assert!(empty.page(&request).is_err());
    assert!(Builder::new(1).unwrap().finish().is_err());
    assert!(Builder::new(0).unwrap().push(value(1)).is_err());
    assert!(Builder::new(usize::MAX).is_err());
    for number in [f64::NEG_INFINITY, f64::INFINITY, f64::NAN] {
        let mut input = value(7);
        input.value = Some(number);
        assert!(Builder::new(1).unwrap().push(input).is_err());
    }
    for field in ["solve", "state"] {
        let mut key = empty.identity().clone();
        if field == "solve" {
            key.solve.clear();
        } else {
            key.state = "  ".into();
        }
        let frame = Frame::open(Builder::new(0).unwrap().finish().unwrap()).unwrap();
        assert!(Held::new(key, frame, kinds()).is_err());
    }
    let mut row = value(0);
    row.unit = "Pa".into();
    assert!(table(vec![row], ("id", "s", 8))
        .page(&page())
        .unwrap_err()
        .contains("Undeclared unit"));
    let mut row = value(0);
    row.kind = "unlisted".into();
    assert!(table(vec![row], ("id", "s", 8))
        .page(&page())
        .unwrap_err()
        .contains("Undeclared result"));
}

#[test]
fn the_publication_vocabulary_covers_each_unit_in_the_earlier_contracts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/results");
    let mut seen = std::collections::BTreeSet::new();
    let mut checked = std::collections::BTreeSet::new();
    let mut wrong = std::collections::BTreeSet::new();
    let installed = kinds();
    for file in std::fs::read_dir(root).unwrap() {
        let file = file.unwrap();
        if !file
            .file_name()
            .to_str()
            .unwrap()
            .starts_with("semantic_contract_v0_3_")
        {
            continue;
        }
        let definition: serde_json::Value =
            serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
        for row in definition["rows"].as_array().unwrap() {
            let name = row["kind"].as_str().unwrap();
            let spec = installed.get(name).unwrap();
            let unit = spec.unit(row["unit"].as_str().unwrap()).unwrap();
            if let Some(rule) = row["combination_algebra"].as_str() {
                let expected = match rule {
                    "signed_linear" => Combination::SignedComponent,
                    "recomputed_from_combined" => Combination::Magnitude,
                    "never_combined" if name == "nonlinear_support_active_set_state_code" => {
                        Combination::State
                    }
                    "never_combined" if row["family"] == "stress" => Combination::RecoverAtStation,
                    "never_combined" => Combination::Separate,
                    _ => panic!("Unknown combination rule {rule}"),
                };
                checked.insert(name.to_owned());
                if spec.combine != expected {
                    wrong.insert(name.to_owned());
                }
            }
            assert_eq!(
                unit.family,
                row["family"].as_str().unwrap_or("other"),
                "{name}"
            );
            let wanted = match row["source_physical_semantic_dimension"].as_str() {
                Some("angle") => "rotation",
                Some(unit) => unit,
                None if name == "nonlinear_support_free_dof_work_residual" => "work",
                None => panic!("Missing dimension for {name}"),
            };
            assert_eq!(unit.dimension, wanted, "{name}");
            seen.insert(name.to_owned());
        }
    }
    assert_eq!(seen.len(), 74);
    assert_eq!(checked, seen);
    assert!(
        wrong.is_empty(),
        "Incorrect combination rules for {wrong:?}"
    );
}

#[test]
fn a_second_independent_addition_has_its_own_rules_and_no_registration_order() {
    let mut schedule =
        serde_json::to_value(kinds().get("support_reaction_component_v2").unwrap()).unwrap();
    schedule["kind"] = "invented_schedule".into();
    schedule["example"]["kind"] = schedule["kind"].clone();
    schedule["place"] = "schedule".into();
    schedule["combine"] = "separate".into();
    let mut test = schedule.clone();
    test["kind"] = "invented_response".into();
    test["example"]["kind"] = test["kind"].clone();
    test["place"] = "node".into();
    test["combine"] = "signed_component".into();
    let original = serde_json::to_string(kinds().get(&value(0).kind).unwrap()).unwrap();
    let a = schedule.to_string();
    let b = test.to_string();
    for extra in [
        vec![],
        vec![&a],
        vec![&b],
        vec![&a, &b],
        vec![&b, &a],
        vec![&a],
        vec![],
    ] {
        let files = [&original]
            .into_iter()
            .chain(extra.iter().copied())
            .cloned();
        let all = Arc::new(Kinds::from_resources(files).unwrap());
        assert_eq!(all.declarations().len(), 1 + extra.len());
        for (name, text) in [("invented_schedule", &a), ("invented_response", &b)] {
            assert_eq!(all.get(name).is_ok(), extra.contains(&text));
        }
        let mut builder = Builder::new(1 + extra.len()).unwrap();
        builder.push(value(0)).unwrap();
        for item in &extra {
            let spec: Declaration = serde_json::from_str(item).unwrap();
            builder.push(spec.example).unwrap();
        }
        let bytes = builder.finish().unwrap();
        let data = Held::new(
            Identity {
                solve: "example".into(),
                state: "state".into(),
                revision: 1,
            },
            Frame::open(bytes).unwrap(),
            all,
        )
        .unwrap();
        let rows = data.page(&page()).unwrap().rows;
        assert_eq!(rows[0].row, value(0));
        for row in rows {
            let item = row.row;
            let array = data
                .array(item.basis_ref.as_ref().unwrap(), &item.kind)
                .unwrap();
            assert_eq!(array.entries.len(), 1);
            assert_eq!(array.entries[0].row, item);
        }
    }
    assert!(Kinds::from_resources([a.clone(), a])
        .unwrap_err()
        .contains("Duplicate result kind"));
    for (field, bad) in [
        ("sign", ""),
        ("label", " "),
        ("axes", ""),
        ("kind", "different"),
        ("place", "unknown"),
    ] {
        let mut raw = schedule.clone();
        raw[field] = bad.into();
        assert!(Kinds::from_resources([raw.to_string()]).is_err());
    }
    for bad in ["length", "invented"] {
        let mut raw = schedule.clone();
        raw["units"]["N"]["dimension"] = bad.into();
        assert!(Kinds::from_resources([raw.to_string()]).is_err());
    }
    let mut broken =
        serde_json::to_value(kinds().get("pipe_lame_hoop_stress_v2").unwrap()).unwrap();
    broken["section"] = "not_applicable".into();
    assert!(Kinds::from_resources([broken.to_string()])
        .unwrap_err()
        .contains("stress section"));
    assert!(Kinds::from_resources([String::from("{}")]).is_err());
    assert!(Kinds::from_resources([String::from("{")]).is_err());
    assert!(Kinds::from_resources(Vec::new()).is_err());
}

#[test]
fn locate_cannot_step_one_beyond_the_last_row() {
    for count in [0, 1, 2, MAX_PAGE_ROWS, MAX_PAGE_ROWS + 1] {
        let table = table((0..count).map(value).collect(), ("count", "source", 1));
        for ordinal in [0, count.saturating_sub(1), count, count + 1, usize::MAX] {
            let request = Query {
                locate: Some(ordinal),
                limit: 1,
                ..page()
            };
            assert_eq!(
                table.page(&request).unwrap().located,
                (0..count).find(|i| *i == ordinal)
            );
        }
    }
}
