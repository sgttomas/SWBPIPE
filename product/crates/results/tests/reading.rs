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

#[path = "reading/sign.rs"]
mod sign;

#[path = "reading/storage.rs"]
mod storage;

#[path = "reading/stored.rs"]
mod stored;

#[path = "reading/member.rs"]
mod member;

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
fn model_keys_do_not_come_from_the_spreadsheet_text() {
    let mut first = value(0);
    first.entity_ref = "-N1".into();
    first.basis_ref = Some(Basis::new("load_case", "A:1"));
    let mut second = value(1);
    second.entity_ref = "'-N1".into();
    second.basis_ref = None;
    let held = table(vec![first, second], ("A", "state", 1));
    let shown = held.table(&page(), DisplayUnits::Stored).unwrap();
    assert_eq!(shown.rows[0].cells[1], "'-N1");
    assert_eq!(shown.rows[1].cells[1], "''-N1");
    assert_eq!(
        held.record_refs(0).unwrap(),
        ("-N1".into(), Some("A:1".into()))
    );
    assert_eq!(held.record_refs(1).unwrap(), ("'-N1".into(), None));
    assert!(held.record_refs(2).is_err());
    assert!(held.record_refs(usize::MAX).is_err());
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
fn the_geometry_client_reads_only_its_basis_with_the_table_labels_and_the_original_values() {
    let all = kinds();
    let examples: Vec<_> = all
        .declarations()
        .map(|kind| kind.example.clone())
        .collect();
    let held = table(examples.clone(), ("live", "known", 27));
    let stored = held.table(&page(), DisplayUnits::Stored).unwrap();
    let si = held.table(&page(), DisplayUnits::Si).unwrap();
    for (i, original) in examples.iter().enumerate() {
        let definition = all.get(&original.kind).unwrap();
        let fields = held
            .view_array(original.basis_ref.as_ref().unwrap(), &original.kind)
            .unwrap();
        assert_eq!(fields.identity, held.identity());
        assert_eq!(fields.quantity, definition.label);
        assert_eq!(fields.sign, definition.sign);
        assert_eq!(fields.place, definition.place);
        assert_eq!(fields.combine, definition.combine);
        let [seen] = fields.entries.as_slice() else {
            panic!("{}", original.kind)
        };
        assert_eq!(seen.source.ordinal, i);
        assert_eq!(&seen.source.row, original);
        let label = |table: &TablePage<'_>| {
            let cells = &table.rows[i].cells;
            original.value.map(|_| format!("{} {}", cells[6], cells[7]))
        };
        assert_eq!(seen.shown, label(&stored));
        assert_eq!(seen.si_shown, label(&si));
        assert_eq!(seen.si_unit, si.rows[i].cells[7]);
    }
    let mut row = all
        .get("global_nodal_displacement_y")
        .unwrap()
        .example
        .clone();
    let mut rows = Vec::new();
    for (i, number) in [None, Some(-0.0), Some(1.25)].into_iter().enumerate() {
        row.id = format!("v-{i}");
        row.value = number;
        rows.push(row.clone());
    }
    let mut outside = row.clone();
    outside.basis_ref = Some(Basis::new("load_case", "another"));
    rows.push(outside);
    let data = table(rows, ("solve", "state", 1));
    let result = data
        .view_array(row.basis_ref.as_ref().unwrap(), &row.kind)
        .unwrap();
    assert_eq!(result.entries.len(), 3);
    let missing = &result.entries[0];
    assert!(missing.shown.is_none() && missing.si_value.is_none() && missing.si_shown.is_none());
    assert_eq!(
        result.entries[1].si_value.unwrap().to_bits(),
        (-0.0f64).to_bits()
    );
    assert_eq!(result.entries[2].si_value, Some(0.00125));
    assert_eq!(result.entries[2].shown.as_deref(), Some("1.25000 mm"));
    assert_eq!(result.entries[2].si_shown.as_deref(), Some("0.00125000 m"));
}

#[test]
fn a_view_never_returns_a_prefix_when_a_later_unit_is_invalid() {
    let first = value(0);
    let kind = first.kind.clone();
    let basis = first.basis_ref.clone().unwrap();
    let mut next = value(1);
    next.unit = "Pa".into();
    let held = table(vec![first, next], ("load", "known", 3));
    let reason = format!("Undeclared unit Pa for {kind}");
    assert_eq!(held.array(&basis, &kind).unwrap_err(), reason);
    assert_eq!(held.view_array(&basis, &kind).unwrap_err(), reason);
    assert_eq!(
        held.view_array(&basis, "missing").unwrap_err(),
        "Undeclared result kind missing"
    );
    let other = Basis::new("load_case", "another");
    assert!(held.view_array(&other, &kind).unwrap().entries.is_empty());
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

#[test]
fn the_table_and_stream_share_units_order_identity_and_rounding_across_slices() {
    let mut rows = Vec::new();
    for (i, reading) in [
        Some(0.001234567),
        Some(-2000.0),
        Some(2000.0),
        Some(-0.0),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = kinds()
            .get("global_nodal_displacement_y")
            .unwrap()
            .example
            .clone();
        row.value = reading;
        row.entity_ref = format!("tip-{i}");
        row.id = format!("reading-{i}");
        rows.push(row);
        rows.push(value(i));
    }
    let data = table(rows, ("σ-1", "saved,revision", 7));
    let mut query = page();
    query.limit = 2;
    query.offset = 2;
    query.filter.kinds = vec!["global_nodal_displacement_y".into()];
    query.sort = Some(Sort {
        column: Column::SourceValue,
        direction: Direction::Descending,
    });
    query.locate = Some(4);
    let page = data.table(&query, DisplayUnits::Si).unwrap();
    assert_eq!(page.identity, data.identity());
    assert_eq!((page.offset, page.total, page.located), (2, 5, Some(1)));
    assert_eq!(page.rows[0].ordinal, 0);
    assert_eq!(page.rows[0].cells[6], "1.23457e-6");
    assert_eq!(page.rows[0].cells[7], "m");
    assert_eq!(page.rows[0].cells[8], "0.001234567 mm");
    assert_eq!(page.rows[1].cells[6], "-0.00000");
    assert_eq!(page.rows[1].value.unwrap().to_bits(), (-0.0f64).to_bits());
    let mut csv = Vec::new();
    assert_eq!(
        data.write_csv(&query, DisplayUnits::Si, &mut csv).unwrap(),
        5
    );
    let text = String::from_utf8(csv).unwrap();
    let rows: Vec<_> = text.trim_end_matches("\r\n").split("\r\n").collect();
    assert_eq!(
        &rows[..3],
        [
            "\u{feff}\"Solve\",\"σ-1\"",
            "\"State\",\"saved,revision\"",
            "\"Revision\",\"7\""
        ]
    );
    assert_eq!(rows[3], "\"Quantity\",\"Entity\",\"Case\",\"Location\",\"Frame\",\"Component\",\"Value\",\"Unit\",\"Entered source\",\"Kind\",\"ID\",\"Sign convention\"");
    assert_eq!(rows.len(), 9);
    for (line, (i, expected)) in rows[4..].iter().zip([
        (1, "-2.00000"),
        (2, "2.00000"),
        (0, "1.23457e-6"),
        (3, "-0.00000"),
        (4, ""),
    ]) {
        let fields: Vec<_> = line.trim_matches('"').split("\",\"").collect();
        assert_eq!(fields.len(), 12);
        assert_eq!(fields[11], "Positive along model Y.");
        assert_eq!(fields[0], "Nodal displacement Y");
        assert_eq!(fields[1], format!("tip-{i}"));
        assert_eq!(fields[2], "load_case:Example");
        assert_eq!(fields[6], expected);
        assert_eq!(fields[7], "m");
        assert_eq!(fields[9], "global_nodal_displacement_y");
        assert_eq!(fields[10], format!("reading-{i}"));
    }
    let page = data.table(&query, DisplayUnits::Stored).unwrap();
    assert_eq!(page.rows[0].cells[6], "0.00123457");
    assert_eq!(page.rows[0].cells[7], "mm");
    assert_eq!(page.rows[0].cells[8], "0.001234567 mm");
}

#[test]
fn a_missing_case_is_stated_and_a_row_outside_the_declared_units_is_refused() {
    let mut no_case = value(1);
    no_case.basis_ref = None;
    no_case.metadata = None;
    let mut incomplete = value(2);
    incomplete.basis_ref = Some(Basis::new("", "no-case-type"));
    let mut invalid = value(3);
    invalid.unit = "not-a-force".into();
    let data = table(vec![no_case, incomplete, invalid], ("solve", "state", 7));
    let mut request = page();
    request.limit = 2;
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let shown = data.table(&request, units).unwrap();
        assert_eq!(shown.rows[0].cells[2], "unstated");
        assert_eq!(shown.rows[0].cells[4], "unstated");
        assert_eq!(shown.rows[1].cells[2], ":no-case-type");
        for (index, row) in shown.rows.iter().enumerate() {
            let mut matching = page();
            matching.filter.case = Some(row.cells[2].clone());
            let filtered = data.table(&matching, units).unwrap();
            assert_eq!(filtered.rows.len(), 1);
            assert_eq!(filtered.rows[0].ordinal, index);
        }
        let error = "Undeclared unit not-a-force for support_reaction_component_v2";
        assert_eq!(data.table(&page(), units).unwrap_err(), error);
        assert_eq!(
            data.write_csv(&request, units, &mut Vec::new())
                .unwrap_err(),
            error
        );
    }
}

#[test]
fn an_overflowing_conversion_cannot_supply_an_infinite_cell_or_a_successful_export() {
    let mut stress = kinds()
        .get("element_local_bending_normal_stress_y")
        .unwrap()
        .example
        .clone();
    for number in [f64::MAX, -f64::MAX] {
        stress.value = Some(number);
        let data = table(vec![stress.clone()], ("solve", "state", 2));
        let stored = data.table(&page(), DisplayUnits::Stored).unwrap();
        assert_eq!(stored.rows[0].value, Some(number));
        assert_eq!(stored.rows[0].cells[7], "MPa");
        let reason = "The converted result is outside the display range";
        assert_eq!(data.table(&page(), DisplayUnits::Si).unwrap_err(), reason);
        let basis = stress.basis_ref.as_ref().unwrap();
        assert_eq!(data.view_array(basis, &stress.kind).unwrap_err(), reason);
        assert_eq!(
            data.array(basis, &stress.kind).unwrap().entries[0].row,
            stress
        );
        let mut csv = Vec::new();
        assert_eq!(
            data.write_csv(&page(), DisplayUnits::Si, &mut csv)
                .unwrap_err(),
            reason
        );
        assert_eq!(String::from_utf8(csv).unwrap().lines().count(), 4);
    }
}

#[test]
fn every_kind_can_be_presented_and_streamed_in_either_unit_system() {
    let source = kinds()
        .declarations()
        .map(|item| item.example.clone())
        .collect::<Vec<_>>();
    let count = source.len();
    let data = table(source, ("solve", "state", 4));
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let mut request = page();
        let view = data.table(&request, units).unwrap();
        assert_eq!(view.total, count);
        assert!(view
            .rows
            .iter()
            .all(|row| !row.cells[0].is_empty() && !row.sign.is_empty()));
        for (column, label) in view.columns {
            let column_index = view
                .columns
                .iter()
                .position(|header| header.1 == label)
                .unwrap();
            if [Column::Value, Column::SourceValue].contains(&column) {
                continue;
            }
            for direction in [Direction::Ascending, Direction::Descending] {
                request.sort = Some(Sort { column, direction });
                let sorted = data.table(&request, units).unwrap();
                let cells = sorted
                    .rows
                    .iter()
                    .map(|r| &r.cells[column_index])
                    .collect::<Vec<_>>();
                assert!(
                    cells.windows(2).all(|w| match direction {
                        Direction::Ascending => w[0] <= w[1],
                        Direction::Descending => w[0] >= w[1],
                    }),
                    "{units:?} {label}"
                );
            }
        }
        let mut file = Vec::new();
        assert_eq!(data.write_csv(&request, units, &mut file).unwrap(), count);
    }
}

#[test]
fn a_csv_write_never_contains_multiple_data_rows_and_stops_at_the_first_io_failure() {
    use std::io::{self, Write};
    struct Writes {
        n: usize,
        stop: usize,
    }
    impl Write for Writes {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            assert!(self.n <= self.stop);
            if self.n == self.stop {
                return Err(io::Error::other("stream stopped"));
            }
            if self.n >= 5 {
                let row = std::str::from_utf8(b).unwrap();
                assert_eq!(row.matches("\r\n").count(), CSV_ROWS_PER_CHUNK);
                let declared = kinds();
                let sign = &declared.get("support_reaction_component_v2").unwrap().sign;
                assert!(row.ends_with(&format!("\"row-{}\",\"{sign}\"\r\n", self.n - 5)));
            }
            self.n += 1;
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let data = table((0..2201).map(value).collect(), ("run", "version", 2));
    for stop in [0, 1, 2, 3, 4, 5, 6, 1789, 2205, 2206] {
        let mut sink = Writes { n: 0, stop };
        let result = data.write_csv(&page(), DisplayUnits::Stored, &mut sink);
        assert_eq!(sink.n, stop);
        if stop == 2206 {
            assert_eq!(result.unwrap(), 2201)
        } else {
            assert_eq!(result.unwrap_err(), "stream stopped")
        }
    }
}

#[test]
fn csv_quotes_identifiers_without_turning_a_negative_quantity_into_text() {
    for leading in [
        "-",
        "+",
        "=",
        "@",
        "\t",
        "\n",
        "\r",
        "＝",
        "＋",
        "－",
        "＠",
        "'",
        "  =",
        "\u{feff}+",
    ] {
        let mut row = value(2);
        row.entity_ref = format!("{leading}one,\"Δ\"\nnext");
        row.value = Some(-12.875);
        let data = table(vec![row.clone()], ("run", "state", 4));
        let view = data.table(&page(), DisplayUnits::Stored).unwrap();
        assert_eq!(view.rows[0].cells[1], format!("'{}", row.entity_ref));
        assert_eq!(view.rows[0].cells[6], "-12.8750");
        assert_eq!(data.page(&page()).unwrap().rows[0].row, row);
        let mut bytes = Vec::new();
        data.write_csv(&page(), DisplayUnits::Stored, &mut bytes)
            .unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains(&format!("\"'{leading}one,\"\"Δ\"\"\nnext\"")));
        assert!(text.contains("\"-12.8750\""));
    }
}

#[test]
fn displayed_and_exported_names_remain_distinct_and_filter_by_the_original_key() {
    let names = ["-N1", "'-N1", "+10", "N1", "  N"];
    let rows = names
        .iter()
        .enumerate()
        .map(|(i, name)| Row {
            entity_ref: name.to_string(),
            ..value(i)
        })
        .collect();
    let data = table(rows, ("@run", "=state", 2));
    let mut bytes = Vec::new();
    data.write_csv(&page(), DisplayUnits::Stored, &mut bytes)
        .unwrap();
    let saved = String::from_utf8(bytes).unwrap();
    assert!(saved.starts_with("\u{feff}\"Solve\",\"'@run\"\r\n\"State\",\"'=state\"\r\n"));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    for (index, expected) in ["'-N1", "''-N1", "'+10", "N1", "  N"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(shown.rows[index].cells[1], expected);
        let line = saved.lines().nth(index + 4).unwrap();
        assert_eq!(line.split("\",\"").nth(1), Some(expected));
        let mut matched = page();
        matched.filter.entities.push(names[index].into());
        let result = data.table(&matched, DisplayUnits::Stored).unwrap();
        assert_eq!(result.total, 1);
        assert_eq!(result.rows[0].ordinal, index);
    }
}
