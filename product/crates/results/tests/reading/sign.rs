use super::*;

fn fixture(file: &str) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/results");
    serde_json::from_slice(&std::fs::read(root.join(file)).unwrap()).unwrap()
}

fn skew() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut trial = fixture("skew_along_direction_combinations_preview.json");
        serde_json::from_value(trial["envelope"]["results"].take()).unwrap()
    })
}

fn unsigned(text: &str, method: &str) {
    assert!(text.contains(method), "{text}");
    assert!(
        text.contains("Unsigned") && text.contains("no direction"),
        "{text}"
    );
    assert!(text.contains("do not establish a simultaneous"), "{text}");
    assert!(
        !text.contains("Positive") && !text.contains("tension"),
        "{text}"
    );
}

#[test]
fn reading_sign_uses_the_supplied_row_and_the_readers_declaration() {
    let data = table(skew().to_vec(), ("beam", "original", 1));
    let page_rows = data.page(&page()).unwrap().rows;
    assert_eq!(page_rows.len(), skew().len());
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let shown = data.table(&page(), units).unwrap();
        assert_eq!(page_rows.len(), shown.rows.len());
        for (source, display) in page_rows.iter().zip(shown.rows) {
            assert_eq!(source.ordinal, display.ordinal);
            assert_eq!(data.reading_sign(&source.row).unwrap(), display.sign);
        }
    }

    // Why: Same ID, value, case and sources, but the supplied operation changes the sign.
    let mut row = page_rows[456].row.clone();
    unsigned(&data.reading_sign(&row).unwrap(), "Absolute sum");
    let difference = page_rows[786].row.metadata.as_ref().unwrap();
    row.metadata
        .as_mut()
        .unwrap()
        .basis
        .clone_from(&difference.basis);
    assert!(data.reading_sign(&row).unwrap().contains("unclear"));
    row.metadata
        .as_mut()
        .unwrap()
        .sign_convention
        .clone_from(&difference.sign_convention);
    assert!(data
        .reading_sign(&row)
        .unwrap()
        .contains("minuend minus subtrahend"));
    row.unit = "unpublished".into();
    assert!(data
        .reading_sign(&row)
        .unwrap_err()
        .contains("Undeclared unit"));
    row.kind = "unpublished".into();
    assert!(data
        .reading_sign(&row)
        .unwrap_err()
        .contains("Undeclared result kind"));
}

#[test]
fn the_table_does_not_give_an_unsigned_reaction_a_direction() {
    let rows = skew();
    let data = table(rows.to_vec(), ("beam", "original", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    let sign = |i: usize| shown.rows[i].sign.as_str();
    let reaction = &data
        .kinds()
        .get("support_reaction_component_v2")
        .unwrap()
        .sign;
    // Why: The stop's Fx is identical for the absolute sum and the difference.
    assert_eq!(rows[456].value, rows[786].value);
    assert_eq!(rows[456].source_result_refs, rows[786].source_result_refs);
    unsigned(sign(456), "Absolute sum");
    assert!(sign(786).contains("minuend minus subtrahend") && sign(786).contains("equilibrium"));
    assert!(sign(786).contains(reaction));
    assert_eq!(shown.rows[32].cells[6], shown.rows[567].cells[6]);
    assert_eq!(sign(32), reaction);
    unsigned(sign(567), "SRSS");
    assert_eq!(shown.rows[458].cells[6], "0.00000");
    unsigned(sign(458), "Absolute sum");

    // Why: The along-direction component and the magnitude share a value and raw sign.
    assert_eq!(rows[352].value, rows[353].value);
    assert_eq!(
        rows[352].metadata.as_ref().unwrap().sign_convention,
        rows[353].metadata.as_ref().unwrap().sign_convention
    );
    assert_eq!(shown.rows[352].cells[4], "support_direction");
    assert!(
        sign(352).contains("Linear combination")
            && sign(352).contains("authored restraint direction")
    );
    assert!(sign(353).contains("Unsigned magnitude") && !sign(353).contains("Positive"));
    assert!(sign(354).contains("Unsigned magnitude"));
    for i in [261, 591, 701] {
        assert!(rows[i].metadata.is_none());
        assert!(sign(i).contains("Unsigned") && sign(i).contains("unstated"));
    }
    unsigned(sign(371), "Absolute sum");
    for i in [463, 573] {
        assert!(sign(i).contains("on the pipe at its attachment"));
        assert!(sign(i).contains("separate magnitudes"));
    }

    // Why: The envelope selects its own value for each component and for the magnitude.
    assert_eq!(shown.rows[660].cells[6], "-510.745");
    assert_eq!(shown.rows[661].cells[6], "2.05484");
    assert_eq!(shown.rows[666].cells[6], "766.121");
    for i in [660, 661, 666] {
        assert!(sign(i).contains("Maximum"));
        if i == 666 {
            assert!(!sign(i).contains("keeping the source sign"));
        } else {
            assert!(sign(i).contains("source sign"));
        }
        assert!(sign(i).contains("Different sources") && sign(i).contains("simultaneous"));
        assert_eq!(shown.rows[i].sources, rows[i].source_result_refs);
    }
    assert!(sign(666).contains("Unsigned magnitude"));

    for group in data.quantities().unwrap() {
        let Some(basis) = group.basis else { continue };
        let array = data.view_array(&basis, group.kind).unwrap();
        assert_eq!(group.sign, array.sign);
        for entry in array.entries {
            let ordinal = entry.source.ordinal;
            assert_eq!(entry.source.row, rows[ordinal]);
            if let Some(value) = &entry.shown {
                let cells = &shown.rows[ordinal].cells;
                assert_eq!(*value, format!("{} {}", cells[6], cells[7]));
            }
        }
    }
}

#[test]
fn csv_carries_the_sign_for_each_reaction() {
    let rows = skew();
    let mut request = page();
    request.filter.ids = [32, 346, 456, 458, 567, 660, 661, 786]
        .map(|i| rows[i].id.clone())
        .into();
    request.sort = Some(Sort {
        column: Column::SignConvention,
        direction: Direction::Ascending,
    });
    let data = table(rows.to_vec(), ("beam", "original", 1));
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let shown = data.table(&request, units).unwrap();
        assert_eq!(shown.rows.len(), 8);
        assert!(shown.rows.windows(2).all(|w| w[0].sign <= w[1].sign));
        let mut output = Vec::new();
        data.write_csv(&request, units, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text
            .lines()
            .nth(3)
            .unwrap()
            .ends_with("\"Sign convention\""));
        assert_eq!(text.lines().count(), 12);
        for (line, display) in text.lines().skip(4).zip(shown.rows) {
            let row = &rows[display.ordinal];
            assert_eq!(display.sign, display.cells[11]);
            assert_eq!(
                display.value.unwrap().to_bits(),
                row.value.unwrap().to_bits()
            );
            assert_eq!(display.cells[7], "N");
            assert!(line.ends_with(&format!("\"{}\",\"{}\"", row.id, display.sign)));
            match display.ordinal {
                456 | 458 => unsigned(line, "Absolute sum"),
                567 => unsigned(line, "SRSS"),
                660 | 661 => assert!(line.contains("Envelope.")),
                786 => assert!(line.contains("Difference")),
                346 => assert!(line.contains("Linear combination")),
                32 => assert!(line.contains("Positive force")),
                _ => panic!("Wrong selection"),
            }
        }
    }
}

#[test]
fn section_basis_and_rounding_cannot_identify_the_operation() {
    let trial = fixture("pressure_v3_combination_reader_corpus.json");
    let published = &trial["cases"][0]["envelope"]["results"];
    let rows: Vec<Row> = [1044, 1618, 1258, 1545]
        .into_iter()
        .map(|i| serde_json::from_value(published[i].clone()).unwrap())
        .collect();
    assert_eq!(
        rows[0].metadata.as_ref().unwrap().basis,
        rows[1].metadata.as_ref().unwrap().basis
    );
    let data = table(rows.clone(), ("pressure", "original", 2));
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let shown = data.table(&page(), units).unwrap();
        let [sum, envelope, difference, extreme] = shown.rows.as_slice() else {
            panic!()
        };
        assert!(sum.sign.contains("Linear combination"));
        assert!(envelope.sign.contains("Largest absolute value"));
        assert!(
            sum.sign.contains("Tension is positive")
                && envelope.sign.contains("Tension is positive")
        );
        assert!(difference.sign.contains("Difference") && extreme.sign.contains("source sign"));
        assert_eq!(difference.cells[6], extreme.cells[6]);
        assert_eq!(
            difference.cells[6],
            if units == DisplayUnits::Si {
                "-4.18829e-5"
            } else {
                "-0.0418829"
            }
        );
        assert_eq!(
            extreme.cells[7],
            if units == DisplayUnits::Si { "m" } else { "mm" }
        );
        assert_ne!(difference.value, extreme.value);
        for (display, original) in shown.rows.iter().zip(&rows) {
            assert_eq!(display.value, original.value);
            assert_eq!(display.sources, original.source_result_refs);
        }
    }
}

#[test]
fn every_signed_kind_keeps_its_case_convention_but_can_report_an_unsigned_combination() {
    let all = kinds();
    let mut rows = Vec::new();
    for kind in all
        .declarations()
        .filter(|k| k.combine == Combination::SignedComponent)
    {
        rows.push(kind.example.clone());
        for i in [456, 567] {
            let mut row = kind.example.clone();
            row.basis_ref = Some(Basis::new("combination", "Example"));
            let mut meta = skew()[i].metadata.clone().unwrap();
            // Why: A combined stress retains its section, including on an unsigned route.
            if kind.section != Section::NotApplicable {
                meta.basis = "recovery; section_basis=nominal_section".into();
            }
            row.metadata = Some(meta);
            rows.push(row);
        }
    }
    assert!(rows.len() >= 3 * 41);
    let data = table(rows.clone(), ("kinds", "original", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    let groups = data.quantities().unwrap();
    for (i, triple) in shown.rows.chunks_exact(3).enumerate() {
        let original = &rows[3 * i];
        let kind = all.get(&original.kind).unwrap();
        assert_eq!(triple[0].sign, kind.sign);
        unsigned(&triple[1].sign, "Absolute sum");
        unsigned(&triple[2].sign, "SRSS");
    }
    for group in groups {
        let basis = group.basis.unwrap();
        let array = data.view_array(&basis, group.kind).unwrap();
        assert_eq!(array.sign, group.sign);
        assert_eq!(array.entries.len(), group.count);
        let kind = all.get(group.kind).unwrap();
        assert_eq!(group.axes, kind.axes);
        if basis.ref_type == "load_case" {
            assert_eq!(array.sign, kind.sign);
        } else {
            assert!(array.sign.contains("only to signed values"));
            assert!(array.sign.contains(&kind.sign));
        }
        for entry in array.entries {
            assert_eq!(entry.source.row, rows[entry.source.ordinal]);
        }
    }
}

#[test]
fn a_linear_outer_operation_does_not_prove_that_its_inputs_are_signed() {
    let mut rows = [31, 566, 346, 346].map(|i| skew()[i].clone());
    for (i, row) in rows.iter_mut().enumerate() {
        row.id = format!("item-{i}");
    }
    rows[2].source_result_refs = vec![rows[0].id.clone(), rows[1].id.clone()];
    rows[2].value = Some(rows[0].value.unwrap() + rows[1].value.unwrap());
    rows[3]
        .metadata
        .as_mut()
        .unwrap()
        .sign_convention
        .push_str("; a solved state plus derived differences or bounds; not an equilibrium state");
    let data = table(rows.to_vec(), ("nested", "original", 1));
    let query = Query {
        offset: 2,
        limit: 2,
        ..page()
    };
    let shown = data.table(&query, DisplayUnits::Si).unwrap();
    for row in &shown.rows {
        assert!(row.sign.contains("Linear combination") && row.sign.contains("Unsigned inputs"));
        assert!(row.sign.contains("Different sources can govern different components"));
        assert!(row.sign.contains("simultaneous"));
        assert_eq!(row.sources, rows[row.ordinal].source_result_refs);
    }
    assert!(shown.rows[1].sign.contains("bounds") && shown.rows[1].sign.contains("equilibrium"));
}

#[test]
fn the_two_operating_differences_keep_their_support_assumptions() {
    for (file, ordinal, qualifier) in [
        (
            "preview_physics_held_status_corpus.json",
            327,
            "supports held at operating status",
        ),
        (
            "preview_physics_difference_basis_corpus.json",
            241,
            "own support states",
        ),
    ] {
        let row: Row = serde_json::from_value(
            fixture(file)["documents"][0]["document"]["results"][ordinal].clone(),
        )
        .unwrap();
        let data = table(vec![row], ("comparison", "original", 1));
        let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
        let sign = &shown.rows[0].sign;
        assert!(sign.contains(qualifier) && sign.contains("does not establish equilibrium"));
        assert!(sign.contains("right-hand rule about model X"));
    }
}

#[test]
fn unsupported_or_conflicting_operations_do_not_inherit_a_case_direction() {
    let mut rows = [346, 346, 346, 456, 660].map(|i| skew()[i].clone());
    rows[0].metadata = None;
    rows[1].metadata.as_mut().unwrap().sign_convention = "unknown".into();
    rows[2].metadata.as_mut().unwrap().basis = "explicit_user_srss".into();
    rows[3].basis_ref = Some(Basis::new("envelope", "A"));
    rows[4].metadata.as_mut().unwrap().basis = "explicit_user_result_state_subtraction".into();
    let data = table(rows.to_vec(), ("old", "stored", 3));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    for item in &shown.rows {
        assert!(item.sign.contains("unclear") && !item.sign.contains("Positive force"));
    }
}

#[test]
fn an_envelope_can_select_a_negative_minimum_by_value_or_by_magnitude() {
    for (mode, label) in [("min", "Minimum"), ("min_abs", "Smallest absolute value")] {
        let mut row = skew()[660].clone();
        row.basis_ref = Some(Basis::new("envelope", "A"));
        let meta = row.metadata.as_mut().unwrap();
        meta.sign_convention = meta
            .sign_convention
            .replace("max mode-selected", &format!("{mode} mode-selected"));
        let data = table(vec![row], ("selection", "original", 1));
        let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
        assert_eq!(shown.rows[0].cells[6], "-510.745");
        assert!(shown.rows[0].sign.contains(label));
    }
}

#[test]
fn an_envelope_without_a_known_selection_does_not_assign_a_direction() {
    let mut rows = [660, 661, 666].map(|i| skew()[i].clone());
    rows[0].metadata.as_mut().unwrap().sign_convention = "unsigned value from an envelope".into();
    rows[1].basis_ref = Some(Basis::new("envelope", "A"));
    rows[1].metadata = None;
    rows[2].metadata.as_mut().unwrap().sign_convention.clear();
    let data = table(rows.into(), ("old", "stored", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    for row in &shown.rows {
        assert!(!row.sign.contains("Positive force"), "{}", row.sign);
        assert!(row.sign.contains("Envelope") && row.sign.contains("unclear"));
        assert!(row.sign.contains("simultaneous"));
    }
    assert!(shown.rows[2].sign.contains("Unsigned magnitude"));
}

#[test]
fn an_envelope_can_select_an_unsigned_source_without_recovering_direction() {
    // Why: The envelope publishes the mode and candidate links, but no winner or operand methods.
    for (source, mode) in [(456, "max_abs"), (566, "max_abs"), (566, "max")] {
        let mut rows = [31, source, 660].map(|i| skew()[i].clone());
        for (i, item) in rows.iter_mut().enumerate() {
            item.id = format!("r{i}");
            item.basis_ref.as_mut().unwrap().ref_id = i.to_string();
        }
        let [case, operand, envelope] = &mut rows;
        envelope.entity_ref = case.entity_ref.clone();
        envelope.source_result_refs = vec![case.id.clone(), operand.id.clone()];
        assert!(operand.value > case.value && case.value.unwrap() > 0.);
        envelope.value = operand.value;
        let meta = envelope.metadata.as_mut().unwrap();
        meta.sign_convention = meta
            .sign_convention
            .replace("max mode-selected", &format!("{mode} mode-selected"));
        let data = table(rows.to_vec(), ("nested", "original", 1));
        let mut request = page();
        request.filter.ids = vec![rows[2].id.clone()];
        let shown = data.table(&request, DisplayUnits::Stored).unwrap();
        let item = &shown.rows[0];
        assert_eq!(item.value, rows[1].value);
        assert_eq!(item.sources, rows[2].source_result_refs);
        assert!(
            item.sign.contains("unsigned") && item.sign.contains("no direction"),
            "{}",
            item.sign
        );
        assert!(item.sign.contains("only to signed") && item.sign.contains("simultaneous"));
        let mut output = Vec::new();
        data.write_csv(&request, DisplayUnits::Stored, &mut output)
            .unwrap();
        assert!(String::from_utf8(output)
            .unwrap()
            .ends_with(&format!("\"{}\"\r\n", item.sign)));
    }
}

#[test]
fn held_operands_keep_the_solved_sign_and_are_distinct_from_the_difference() {
    let trial = fixture("preview_physics_held_status_corpus.json");
    let rows: Vec<Row> = trial["documents"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["document"]["results"].as_array().unwrap())
        .filter(|r| r["metadata"]["basis"] == "held_status_operand")
        .map(|r| serde_json::from_value(r.clone()).unwrap())
        .collect();
    assert_eq!(rows.len(), 792);
    let data = table(rows.clone(), ("held", "original", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    assert_eq!(shown.rows.len(), rows.len());
    let mut csv = Vec::new();
    data.write_csv(&page(), DisplayUnits::Stored, &mut csv)
        .unwrap();
    let saved = String::from_utf8(csv).unwrap();
    let mut lines = saved.lines().skip(4);
    for (item, original) in shown.rows.iter().zip(&rows) {
        let declaration = data.kinds().get(&original.kind).unwrap();
        assert!(item.sign.contains(&declaration.sign), "{}", item.sign);
        assert!(item.sign.contains("subtrahend") && item.sign.contains("minuend"));
        assert!(!item.sign.contains("unclear") && !item.sign.contains("simultaneous"));
        assert_eq!(item.cells[11], item.sign);
        assert!(lines
            .next()
            .unwrap()
            .ends_with(&format!("\"{}\"", item.sign)));
        assert_eq!(item.value, original.value);
    }
}

#[test]
fn combined_magnitudes_state_what_was_combined() {
    let rows = [336, 793, 371, 463, 481, 573, 666].map(|i| skew()[i].clone());
    let data = table(rows.into(), ("magnitudes", "original", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    for row in &shown.rows[..6] {
        if row.sign.contains("Linear combination") || row.sign.contains("Difference") {
            assert!(row.sign.contains("Unsigned inputs have no direction"));
            assert!(row.sign.contains("Different sources can govern different components"));
            assert!(row.sign.contains("do not infer a simultaneous load or displaced shape"));
        }
        assert!(
            row.sign.contains("norm of the combined components"),
            "{}",
            row.sign
        );
    }
    assert!(!shown.rows[6]
        .sign
        .contains("norm of the combined components"));
    assert!(shown.rows[6].sign.contains("Envelope"));
}

#[test]
fn search_uses_the_published_sign_even_when_the_table_explains_it_differently() {
    let data = table(
        [31, 456, 566].map(|i| skew()[i].clone()).into(),
        ("search", "original", 1),
    );
    let mut query = page();
    query.filter.text = "  UnSIGNED Value  ".into();
    assert_eq!(ordinals(&data, &query), [1, 2]);
    query.filter.text = "positive global force".into();
    assert_eq!(ordinals(&data, &query), [0]);
    query.filter.text = "Positive force follows".into();
    assert!(ordinals(&data, &query).is_empty());
}

#[test]
fn borrowed_keys_follow_the_complete_displayed_text_and_keep_tie_order() {
    let data = table(skew().to_vec(), ("beam", "original", 1));
    let published = data.table(&page(), DisplayUnits::Stored).unwrap();
    for direction in [Direction::Ascending, Direction::Descending] {
        let mut expected: Vec<_> = published.rows.iter().collect();
        expected.sort_by(|a, b| match direction {
            Direction::Ascending => a.cells[11].cmp(&b.cells[11]),
            Direction::Descending => b.cells[11].cmp(&a.cells[11]),
        });
        let query = Query {
            sort: Some(Sort {
                column: Column::SignConvention,
                direction,
            }),
            ..page()
        };
        assert_eq!(
            ordinals(&data, &query),
            expected.iter().map(|r| r.ordinal).collect::<Vec<_>>()
        );
    }
}

#[test]
fn unrecognised_sources_cannot_borrow_a_direction_from_case_or_operation_text() {
    let mut rows = Vec::new();
    for i in [346, 660, 786] {
        for method in [
            "",
            "explicit_user_future_unsigned",
            "recovered_from_open_mechanics_stress_components; section_basis=nominal_section",
        ] {
            let mut row = skew()[i].clone();
            row.metadata.as_mut().unwrap().basis = method.into();
            rows.push(row);
        }
    }
    for ty in ["response_spectrum", ""] {
        let mut row = skew()[456].clone();
        row.basis_ref = Some(Basis::new(ty, "A"));
        rows.push(row);
    }
    let mut case = skew()[31].clone();
    case.metadata.as_mut().unwrap().basis.clear();
    rows.push(case);
    let data = table(rows.clone(), ("unknown", "original", 1));
    let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
    for group in data.quantities().unwrap() {
        let basis = group.basis.unwrap();
        if matches!(basis.ref_type.as_str(), "response_spectrum" | "") {
            assert!(group.sign.contains("unclear"));
            assert_eq!(
                group.sign,
                data.view_array(&basis, group.kind).unwrap().sign
            );
        }
    }
    for row in &shown.rows[..rows.len() - 1] {
        assert!(
            row.sign.contains("unclear") && !row.sign.contains("Positive force"),
            "{}",
            row.sign
        );
    }
    assert_eq!(
        shown.rows.last().unwrap().sign,
        data.kinds().get(&rows[0].kind).unwrap().sign
    );
    assert_eq!(
        data.page(&page())
            .unwrap()
            .rows
            .into_iter()
            .map(|entry| entry.row)
            .collect::<Vec<_>>(),
        rows
    );
}

#[test]
fn spreadsheet_quoting_does_not_change_the_physical_convention() {
    for raw in [
        "+X along pipe axis.",
        "-X on pipe.",
        "=sign",
        "@axis",
        "'quoted",
    ] {
        let mut def =
            serde_json::to_value(kinds().get("support_reaction_component_v2").unwrap()).unwrap();
        def["sign"] = raw.into();
        let catalogue = Kinds::from_resources([def.to_string()]).unwrap();
        let source = skew()[31].clone();
        let mut b = Builder::new(1).unwrap();
        b.push(source.clone()).unwrap();
        let data = Held::new(
            Identity {
                solve: "custom".into(),
                state: "original".into(),
                revision: 1,
            },
            Frame::open(b.finish().unwrap()).unwrap(),
            catalogue.into(),
        )
        .unwrap();
        let shown = data.table(&page(), DisplayUnits::Stored).unwrap();
        assert_eq!(shown.rows[0].sign, raw);
        assert_eq!(shown.rows[0].cells[11], format!("'{raw}"));
        assert_eq!(data.quantities().unwrap()[0].sign, raw);
        assert_eq!(
            data.view_array(source.basis_ref.as_ref().unwrap(), &source.kind)
                .unwrap()
                .sign,
            raw
        );
        let mut bytes = Vec::new();
        data.write_csv(&page(), DisplayUnits::Stored, &mut bytes)
            .unwrap();
        assert!(String::from_utf8(bytes)
            .unwrap()
            .ends_with(&format!("\"'{raw}\"\r\n")));
    }
}
