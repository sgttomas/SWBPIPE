use super::*;

#[derive(Debug)]
struct Provider {
    rows: Vec<Row>,
    counts: Counts,
}

impl Rows for Provider {
    fn count(&self) -> usize {
        self.rows.len()
    }

    fn context(&self) -> Result<String, String> {
        Ok(String::new())
    }

    fn row(&self, ordinal: usize) -> Result<Row, String> {
        self.rows
            .get(ordinal)
            .cloned()
            .ok_or_else(|| format!("Unknown result ordinal {ordinal}"))
    }

    fn visit(
        &self,
        wanted: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String> {
        for (i, source) in self.rows.iter().enumerate() {
            let row = Row {
                id: if wanted.id {
                    source.id.clone()
                } else {
                    String::new()
                },
                value: if wanted.value { source.value } else { None },
                kind: source.kind.clone(),
                unit: source.unit.clone(),
                entity_ref: source.entity_ref.clone(),
                basis_ref: source.basis_ref.clone(),
                metadata: source.metadata.clone(),
                source_result_refs: if wanted.sources {
                    source.source_result_refs.clone()
                } else {
                    vec![]
                },
                component_body: if wanted.sources {
                    source.component_body.clone()
                } else {
                    None
                },
            };
            see(i, &row)?;
        }
        Ok(())
    }

    fn group(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, String> {
        Ok(self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.basis_ref.as_ref() == basis && row.kind == kind)
            .map(|(i, _)| i)
            .collect())
    }

    fn counts(&self) -> Result<&Counts, String> {
        Ok(&self.counts)
    }
}

fn stored(rows: Vec<Row>) -> Held {
    let mut counts = Counts::new();
    for row in &rows {
        let basis = row
            .basis_ref
            .as_ref()
            .map(|b| (b.ref_type.clone(), b.ref_id.clone()));
        *counts.entry((basis, row.kind.clone())).or_default() += 1;
    }
    Held::stored(
        Identity {
            solve: "run".into(),
            state: "model".into(),
            revision: 1,
        },
        Arc::new(Provider { rows, counts }),
        kinds(),
    )
    .unwrap()
}

fn scaled(scale: f64) -> Row {
    let mut row = value(0);
    row.component_body = Some(ComponentBody {
        component_ref: "C".into(),
        section_role: "reference_pipe_section".into(),
        stiffness_scale: scale,
    });
    row
}

const BAD: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

#[test]
fn stored_rows_refuse_the_same_numbers_as_the_frame_before_publication() {
    for number in BAD {
        for row in [
            Row {
                value: Some(number),
                ..value(0)
            },
            scaled(number),
        ] {
            let reason = Builder::new(1).unwrap().push(row.clone()).unwrap_err();
            assert_eq!(reason, "Result values must be finite");
            let basis = row.basis_ref.as_ref().unwrap();
            let held = stored(vec![row.clone()]);
            assert_eq!(held.page(&page()).unwrap_err(), reason);
            assert_eq!(held.array(basis, &row.kind).unwrap_err(), reason);
            assert_eq!(held.view_array(basis, &row.kind).unwrap_err(), reason);
            for units in [DisplayUnits::Stored, DisplayUnits::Si] {
                assert_eq!(held.table(&page(), units).unwrap_err(), reason);
                let mut csv = Vec::new();
                assert_eq!(
                    held.write_csv(&page(), units, &mut csv).unwrap_err(),
                    reason
                );
                let mut headers = Vec::new();
                stored(vec![])
                    .write_csv(&page(), units, &mut headers)
                    .unwrap();
                assert!(headers.starts_with(&csv));
            }
        }
    }
}

#[test]
fn search_and_both_magnitude_keys_refuse_nonfinite_values_outside_the_page() {
    let mut search = page();
    search.filter.text = "no match".into();
    let order = |column| Query {
        offset: 1,
        sort: Some(Sort {
            column,
            direction: Direction::Descending,
        }),
        ..page()
    };
    for query in [search, order(Column::Value), order(Column::SourceValue)] {
        for number in BAD {
            let held = stored(vec![Row {
                value: Some(number),
                ..value(0)
            }]);
            assert_eq!(
                held.page(&query).unwrap_err(),
                "Result values must be finite"
            );
            let mut csv = Vec::new();
            assert_eq!(
                held.write_csv(&query, DisplayUnits::Stored, &mut csv)
                    .unwrap_err(),
                "Result values must be finite"
            );
            assert!(csv.is_empty());
        }
    }
}

#[test]
fn sizing_checks_the_component_body_but_does_not_need_the_value() {
    for number in BAD {
        assert_eq!(
            stored(vec![scaled(number)]).text_size().unwrap_err(),
            "Result values must be finite"
        );
    }
    let good = scaled(1.5);
    let held = stored(vec![good.clone()]);
    let array = held
        .array(good.basis_ref.as_ref().unwrap(), &good.kind)
        .unwrap();
    assert_eq!(array.entries[0].row, good);
    let mut bad_value = good.clone();
    bad_value.value = Some(f64::NAN);
    assert_eq!(
        stored(vec![bad_value]).text_size().unwrap(),
        held.text_size().unwrap()
    );
}

#[test]
fn selection_checks_only_the_numbers_it_uses() {
    let mut bad = scaled(f64::INFINITY);
    bad.value = Some(f64::NAN);
    let held = stored(vec![bad, value(1)]);
    let mut query = page();
    query.offset = 1;
    assert_eq!(ordinals(&held, &query), vec![1]);
    assert_eq!(held.quantities().unwrap()[0].count, 2);
    query.offset = 0;
    query.filter.ids = vec!["row-1".into()];
    query.sort = Some(Sort {
        column: Column::Value,
        direction: Direction::Ascending,
    });
    assert_eq!(ordinals(&held, &query), vec![1]);
}

#[test]
fn stored_magnitudes_keep_identity_missing_values_and_signed_zero() {
    let rows = vec![
        scaled(-0.),
        Row {
            value: None,
            ..value(1)
        },
        Row {
            value: Some(-0.),
            ..value(2)
        },
        value(3),
    ];
    let frame = table(rows.clone(), ("run", "model", 1));
    let held = stored(rows.clone());
    assert_eq!(frame.text_size().unwrap(), held.text_size().unwrap());
    let mut query = page();
    query.sort = Some(Sort {
        column: Column::Value,
        direction: Direction::Descending,
    });
    query.locate = Some(2);
    let result = held.page(&query).unwrap();
    assert_eq!(result.rows.len(), rows.len());
    assert_eq!(result.located, Some(2));
    assert_eq!(result.identity, frame.identity());
    for (item, i) in result.rows.iter().zip([3, 0, 2, 1]) {
        assert_eq!(item.ordinal, i);
        assert_eq!(item.row, rows[i]);
        assert_eq!(
            item.row.value.map(f64::to_bits),
            rows[i].value.map(f64::to_bits)
        );
    }
    assert_eq!(
        result.rows[1]
            .row
            .component_body
            .as_ref()
            .unwrap()
            .stiffness_scale
            .to_bits(),
        (-0.0_f64).to_bits()
    );
    query.filter.text = "0.125".into();
    assert_eq!(ordinals(&held, &query), vec![0]);
    let mut expected = Vec::new();
    frame
        .write_csv(&query, DisplayUnits::Stored, &mut expected)
        .unwrap();
    let mut actual = Vec::new();
    held.write_csv(&query, DisplayUnits::Stored, &mut actual)
        .unwrap();
    assert_eq!(actual, expected);
}
