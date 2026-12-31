use super::*;

fn displayed_order(pdf: &[u8]) -> Vec<usize> {
    pages(pdf)
        .iter()
        .flat_map(|page| page.lines())
        .filter_map(|line| {
            let mut cells = line.split_whitespace();
            let ordinal = cells.next()?.parse().ok()?;
            (cells.next()? == "Node").then_some(ordinal)
        })
        .collect()
}

#[test]
fn grouped_readings_recover_reader_order_at_every_batch_boundary() {
    let (original, id) = identity("batch", "nearby");
    let table = held(&id, displacement_rows(263, -1.));
    let pdf = results_pdf(&original, &id, &table, Units::Stored).unwrap();
    assert!(results_match(&pdf, &table));
    let order = displayed_order(&pdf);
    assert_eq!(order.len(), 263);
    for (batch, block) in order.chunks(128).enumerate() {
        let start = batch * 128;
        let end = start + block.len();
        let expected: Vec<_> = (start..end)
            .step_by(2)
            .chain((start + 1..end).step_by(2))
            .collect();
        assert_eq!(block, expected);
    }
    let mut all = displacement_rows(60, -1.);
    for r in &mut all {
        r.basis_ref = Some(Basis::new("load_case", "COLD"));
    }
    let reader = held(&id, all);
    let packed = results_pdf(&original, &id, &reader, Units::Stored).unwrap();
    assert!(results_match(&packed, &reader));
    assert_eq!(displayed_order(&packed), (0..60).collect::<Vec<_>>());
    assert!(pages(&packed).len() <= 5);
    for (from, to) in [
        ("Td (0) Tj", "Td (1) Tj"),
        ("COLD", "WARM"),
        ("Positive", "Negative"),
        ("Axes model", "Axes other"),
    ] {
        assert!(
            !results_match(&changed(&packed, from, to), &reader),
            "{from}"
        );
    }
}

#[test]
fn never_establishes_a_section_from_malformed_or_duplicated_clauses() {
    let (original, id) = identity("basis", "section");
    let mut row = kinds()
        .get("element_local_axial_normal_stress")
        .unwrap()
        .example
        .clone();
    let bad = [
        "; section_basis=nominal_section",
        "   ; section_basis=reduced_section",
        "recovery; section_basis=nominal_section; section_basis=reduced_section",
        "explicit_user_srss; section_basis=nominal_section",
        "section_basis=nominal_section",
    ];
    let mut rows = Vec::new();
    for (i, basis) in bad.iter().enumerate() {
        row.id = format!("r{i}");
        row.metadata = Some(Metadata {
            component: "AX".into(),
            coordinate_system: "local".into(),
            location: "end_i".into(),
            basis: basis.to_string(),
            sign_convention: "positive in tension".into(),
        });
        rows.push(row.clone());
    }
    let reader = held(&id, rows);
    let text = extracted(
        &results_pdf(&original, &id, &reader, Units::Stored).unwrap(),
        &id,
    )
    .join(" ");
    assert_eq!(
        text.matches("Section basis unstated").count(),
        bad.len(),
        "{text}"
    );
    for basis in bad {
        assert!(text.contains(&words(basis)), "{basis}");
    }
}

#[test]
fn keeps_whole_sources_and_the_owning_id_even_when_a_group_continues() {
    let (original, id) = identity("owner", "long");
    let mut row = displacement_rows(1, 1.).pop().unwrap();
    row.id = "pipe(1)\\A~Δ".into();
    row.source_result_refs = (0..49)
        .map(|i| format!("ref-{i:02} {} END-{i:02}", "A".repeat(108)))
        .collect();
    let pdf = results_pdf(&original, &id, &held(&id, vec![row.clone()]), Units::Stored).unwrap();
    let docs = extracted(&pdf, &id);
    assert!(docs.len() >= 3);
    let mut n = 0;
    for (page, text) in docs.iter().enumerate() {
        assert!(text.contains("load_case COLD Nodal displacement X"));
        assert!(text.contains("Sign Positive along model X."));
        assert!(
            text.contains(&format!("ID {}", printed_key(&row.id))),
            "{text}"
        );
        assert_eq!(text.contains("(cont.)"), page > 0);
        for src in text.split("Source ").skip(1) {
            assert!(
                src.starts_with(&format!("{n} {} ", row.source_result_refs[n])),
                "{src}"
            );
            n += 1;
        }
    }
    assert_eq!(n, row.source_result_refs.len());
}

#[test]
fn oversized_group_and_id_use_the_original_ordinal_as_a_continuation_key() {
    let (original, id) = identity("overflow", "large");
    let mut row = displacement_rows(1, 1.).pop().unwrap();
    row.id = "ITEM".repeat(500);
    let method = "LONG".repeat(1250);
    row.metadata = Some(Metadata {
        component: "X".into(),
        coordinate_system: "model".into(),
        location: "node".into(),
        basis: method.clone(),
        sign_convention: String::new(),
    });
    let pdf = results_pdf(&original, &id, &held(&id, vec![row.clone()]), Units::Stored).unwrap();
    let docs = extracted(&pdf, &id);
    assert!(docs.len() >= 3);
    let mut restored = String::new();
    for (page, text) in docs.iter().enumerate() {
        let (_, body) = text
            .split_once("Full group details follow each result ID 0 ")
            .unwrap();
        let (data, _) = body.split_once(" Recorded units").unwrap();
        if page > 0 {
            assert!(
                data.contains("(cont.)") && data.contains("Result ordinal 0"),
                "{data}"
            );
        }
        restored.push_str(&data.replace("(cont.)", "").replace("Result ordinal 0", ""));
        restored.push(' ');
    }
    let merged = restored
        .replace("~+", "")
        .split_whitespace()
        .collect::<String>();
    assert!(merged.contains(&row.id));
    assert!(merged.contains(&method));
    assert!(merged.contains("SignPositivealongmodelX."));
}

#[test]
fn adjacent_rows_with_distinct_frames_or_checked_signs_never_share_a_heading() {
    let (original, id) = identity("contexts", "signed");
    let mut rows = displacement_rows(4, 1.);
    for (i, row) in rows.iter_mut().enumerate() {
        row.basis_ref = Some(Basis::new("combination", "C"));
        row.metadata = Some(Metadata {
            component: "X".into(),
            coordinate_system: if i == 2 {
                "local".into()
            } else {
                "global".into()
            },
            location: "node".into(),
            basis: "explicit_user_srss".into(),
            sign_convention: if i == 1 {
                "positive value follows explicit user linear combination".into()
            } else {
                "unsigned value: the square root of the sum of squares".into()
            },
        });
    }
    let reader = held(&id, rows);
    let signs = reader
        .table(
            &Query {
                offset: 0,
                limit: 4,
                filter: Default::default(),
                sort: None,
                locate: None,
            },
            swbpipe_results::reader::DisplayUnits::Stored,
        )
        .unwrap()
        .rows;
    assert_ne!(signs[0].sign, signs[1].sign);
    let pdf = results_pdf(&original, &id, &reader, Units::Stored).unwrap();
    let text = extracted(&pdf, &id).join(" ");
    let groups: Vec<_> = text
        .split("combination C Nodal displacement X")
        .skip(1)
        .collect();
    assert_eq!(groups.len(), 3, "{text}");
    for (part, ordinal, frame) in [
        (0, 0, "global"),
        (0, 3, "global"),
        (1, 1, "global"),
        (2, 2, "local"),
    ] {
        let group = groups[part];
        assert!(group.contains(&format!("Frame {frame}")));
        assert!(group.contains(&format!("Sign {}", signs[ordinal].sign)));
        assert!(group.contains(&format!("{ordinal} Node N{} X node", ordinal + 1)));
    }
}

#[test]
fn an_id_containing_the_name_separator_is_distinct_and_spaces_round_trip() {
    let (original, id) = identity("labels", "quoted");
    let mut row = displacement_rows(1, 1.).pop().unwrap();
    row.basis_ref = Some(Basis::new("load_case", "HOT / Run"));
    row.entity_ref = "N  1".into();
    row.id = "id\tΔ (x)\\~".into();
    let pdf = results_pdf(&original, &id, &held(&id, vec![row]), Units::Stored).unwrap();
    let text = extracted(&pdf, &id).join(" ");
    assert!(text.contains("load_case \"HOT / Run\""));
    assert!(text.contains("Node N ~{0020}1"));
    assert!(text.contains("ID id~{0009}~{0394} (x)\\~~"));
}

fn check_tall_reading(entity_len: usize, key: &str) {
    let (original, id) = identity("tall", "cells");
    let mut row = displacement_rows(1, 1.).remove(0);
    row.id = key.to_owned();
    row.entity_ref = (0..entity_len)
        .map(|i| char::from(b'A' + (i % 26) as u8))
        .collect();
    let pdf = results_pdf(&original, &id, &held(&id, vec![row.clone()]), Units::Stored).unwrap();
    let docs = extracted(&pdf, &id);
    assert!(docs.len() >= 2);
    let mut entity = String::new();
    for (i, page) in docs.iter().enumerate() {
        let (_, reading) = page.split_once("Sign Positive along model X. 0 ").unwrap();
        let (reading, _) = reading.split_once(" Recorded units").unwrap();
        assert_eq!(reading.matches("ID ").count(), 1, "{reading}");
        assert_eq!(reading.contains("(cont.)"), i > 0);
        let flat = reading
            .replace("(cont.)", "")
            .split_whitespace()
            .collect::<String>()
            .replace("~+", "");
        let part = flat
            .strip_prefix(&format!("ID{key}"))
            .unwrap_or_else(|| panic!("{flat}"));
        let part = if i == 0 {
            part.strip_prefix("Node")
                .unwrap()
                .strip_prefix("--1.00000mm")
                .unwrap()
        } else {
            part
        };
        entity.push_str(part);
    }
    assert_eq!(entity, row.entity_ref);
}

#[test]
fn tall_columns_keep_one_owner_before_each_fragment() {
    check_tall_reading(915, "R-SHORT");
    check_tall_reading(2000, "R-THREE");
}

#[test]
fn a_wrapped_id_is_never_torn_then_repeated_over_its_tail() {
    check_tall_reading(800, &"KEY".repeat(82));
    check_tall_reading(830, &"KEY".repeat(82));
}

#[test]
fn six_digit_escapes_move_the_id_only_when_the_last_line_will_not_fit() {
    let (original, id) = identity("boundary", "unicode");
    // Why: The location column fits two nine-character escapes. A hard join consumes the second slot.
    for (glyphs, sheets) in [(33, 1), (34, 2)] {
        let mut row = displacement_rows(1, -1.).pop().unwrap();
        row.id = "BOUNDARY".into();
        row.metadata = Some(Metadata {
            component: "UX".into(),
            coordinate_system: "global".into(),
            location: char::MAX.to_string().repeat(glyphs),
            basis: String::new(),
            sign_convention: "positive in X".into(),
        });
        let pdf = results_pdf(&original, &id, &held(&id, vec![row]), Units::Stored).unwrap();
        let pages = extracted(&pdf, &id);
        assert_eq!(pages.len(), sheets);
        let first = &pages[0];
        assert_eq!(
            first.find("ID BOUNDARY").unwrap() < first.find("Node N1").unwrap(),
            sheets > 1
        );
        for (i, page) in pages.iter().enumerate() {
            assert_eq!(page.matches("ID BOUNDARY").count(), 1);
            assert_eq!(page.contains("(cont.)"), i > 0);
        }
        let text = pages.join(" ");
        assert_eq!(text.matches("~{10FFFF}").count(), glyphs);
        assert_eq!(text.matches("-1.00000 mm").count(), 1);
    }
}

#[test]
fn eight_line_id_repeats_but_nine_lines_use_the_original_ordinal() {
    let (original, id) = identity("eight-nine", "boundary");
    // Why: After the ID prefix, six hard joins take 120 characters each and the last line fits 122.
    for size in [842, 843] {
        let mut row = displacement_rows(1, -1.).pop().unwrap();
        row.id = "Q".repeat(size);
        let source = format!("{}{}{}", "J".repeat(9200), char::MAX, "~END");
        row.source_result_refs = vec![source.clone(), "LAST".into()];
        row.metadata = Some(Metadata {
            component: "UX".into(),
            coordinate_system: "global".into(),
            location: "mid".into(),
            basis: "Z".repeat(2048),
            sign_convention: "positive in X".into(),
        });
        let pdf =
            results_pdf(&original, &id, &held(&id, vec![row.clone()]), Units::Stored).unwrap();
        let pages = extracted(&pdf, &id);
        assert!(pages.len() >= 4);
        let key = format!("ID{}", row.id);
        let mut joined = String::new();
        for (i, page) in pages.iter().enumerate() {
            let (_, body) = page
                .split_once("Full group details follow each result ID 0 ")
                .unwrap();
            let (data, _) = body.split_once(" Recorded units").unwrap();
            let flat = data
                .replace("~+", "")
                .split_whitespace()
                .collect::<String>();
            // Why: A reader can order the ordinal-column marker between the ID prefix and its text.
            assert_eq!(flat.matches("(cont.)").count(), usize::from(i > 0));
            let flat = flat.replace("(cont.)", "");
            let ids = usize::from(i == 0 || size == 842);
            assert_eq!(flat.matches(&key).count(), ids);
            assert_eq!(flat.matches('Q').count(), ids * size);
            assert_eq!(
                flat.matches("Resultordinal0").count(),
                usize::from(i > 0 && size == 843)
            );
            joined.push_str(&flat.replace("Resultordinal0", "").replace(&key, ""));
        }
        assert_eq!(joined.matches("NodeN1UXmid-1.00000mm").count(), 1);
        assert_eq!(joined.matches('Z').count(), 2048);
        assert!(joined.ends_with(&format!("Source0{}Source1LAST", printed_key(&source))));
    }
}

#[test]
fn component_body_keeps_quoted_fields_and_exact_scale_before_sources() {
    let (original, id) = identity("component", "body");
    let mut row = displacement_rows(1, -1.).pop().unwrap();
    let component = format!("{}\"{}|{}", "C".repeat(118), "D".repeat(5000), char::MAX);
    let role = format!("{} / pipe~", "S".repeat(5200));
    row.component_body = Some(swbpipe_results::reader::ComponentBody {
        component_ref: component,
        section_role: role,
        stiffness_scale: 0.12500000000000003,
    });
    row.source_result_refs = vec!["first".into(), "last".into()];
    let pdf = results_pdf(&original, &id, &held(&id, vec![row]), Units::Stored).unwrap();
    let pages = extracted(&pdf, &id);
    assert!(pages.len() >= 4);
    let mut pieces = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let (_, reading) = page.split_once("Sign Positive along model X. 0 ").unwrap();
        let (reading, _) = reading.split_once(" Recorded units").unwrap();
        assert_eq!(reading.matches("(cont.)").count(), usize::from(i > 0));
        if i == 0 {
            assert_eq!(reading, "Node N1 - - -1.00000 mm ID d1");
        } else {
            let text = words(&reading.replace("(cont.)", ""));
            pieces.push(text.strip_prefix("ID d1 ").unwrap().to_owned());
        }
    }
    let expected = format!(
        r#"Body "{}""{}|~{{10FFFF}}" | Section "{} / pipe~~" | Stiffness scale 0.12500000000000003 Source 0 first Source 1 last"#,
        "C".repeat(118),
        "D".repeat(5000),
        "S".repeat(5200)
    );
    assert_eq!(pieces.join(" ").replace("~+ ", ""), expected);
}

#[test]
fn nested_result_ids_and_sources_stay_with_their_station_in_reading_order() {
    let (model, id) = identity("nested", "early");
    let kinds = Arc::new(
        Kinds::from_resources([include_str!(
            "../../../results/kinds/element_local_torsional_moment.json"
        )
        .to_owned()])
        .unwrap(),
    );
    let template = &kinds.get("element_local_torsional_moment").unwrap().example;
    let mut rows = Vec::new();
    for (station, local) in [
        ("end_j", "torsion:end-j"),
        ("quarter_1", "quarter-1:torsion"),
        ("midspan", "midspan:torsion"),
        ("quarter_3", "quarter-3:torsion"),
    ] {
        let key = |name: &str| {
            format!(
                "result:combination:{}:{name}30:element_local_torsional_moment3:N*m7:pipe:AB{}:{station}16:torsional_moment13:element_local0:",
                name.len(),
                station.len()
            )
        };
        let mut row = template.clone();
        row.id = key("add-C_ENV");
        row.basis_ref = Some(Basis::new("combination", "add-C_ENV"));
        row.value = Some(0.);
        row.entity_ref = "pipe:AB".into();
        row.metadata = Some(Metadata {
            component: "torsional_moment".into(),
            coordinate_system: "element_local".into(),
            location: station.into(),
            basis: "explicit_user_linear_combination".into(),
            sign_convention: "positive value follows explicit user linear combination of matching source result sign conventions".into(),
        });
        row.source_result_refs = vec![format!("result:moment:pipe-AB:{local}"), key("C_ENV")];
        rows.push(row);
    }
    let mut frame =
        Builder::with_context(rows.len(), usize::MAX, r#"{"diagnostics":[]}"#.into()).unwrap();
    for row in &rows {
        frame.push(row.clone()).unwrap();
    }
    let reader = Held::new(
        id.clone(),
        Frame::open(frame.finish().unwrap()).unwrap(),
        kinds.clone(),
    )
    .unwrap();
    for (units, unit) in [(Units::Si, "N*m"), (Units::UsCustomary, "lbf*in")] {
        let pdf = with_declarations(&model, &id, &reader, units, kinds.clone()).unwrap();
        let check = |bytes: &[u8]| {
            let text = extracted(bytes, &id).join(" ").replace("~+ ", "");
            text.matches(" ID ").count() == rows.len()
                && text.matches(" Source ").count() == 2 * rows.len()
                && rows.iter().enumerate().all(|(at, row)| {
                    let station = &row.metadata.as_ref().unwrap().location;
                    let line = format!(
                        "{at} Member pipe:AB torsional_moment {station} 0.00000 {unit} ID {} Source 0 {} Source 1 {} ",
                        row.id, row.source_result_refs[0], row.source_result_refs[1]
                    );
                    text.matches(&line).count() == 1
                })
        };
        assert!(check(&pdf), "{:?}", extracted(&pdf, &id));
        for (from, to) in [
            ("quarter-1:torsion", "quarter-3:torsion"),
            ("Source 1", "Source 0"),
            ("9:add-C_ENV", "9:add-C_ABS"),
        ] {
            assert!(!check(&changed(&pdf, from, to)));
        }
    }
}
