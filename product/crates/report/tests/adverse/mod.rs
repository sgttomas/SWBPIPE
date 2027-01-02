mod converted;

use super::*;
use swbpipe_results::reader::DisplayUnits;

fn example(kind: &str) -> Row {
    kinds().get(kind).unwrap().example.clone()
}

fn combination(name: &str, method: &str, convention: &str) -> Row {
    let mut row = example("support_reaction_component_v2");
    row.id = format!("result:{name}");
    row.basis_ref = Some(Basis::new("combination", name));
    row.entity_ref = "stop_B".into();
    row.value = Some(767.3726310084728);
    row.source_result_refs = vec!["skew:Fx".into(), "case_b:Fx".into()];
    row.metadata = Some(Metadata {
        component: "Fx".into(),
        coordinate_system: "global".into(),
        location: "node".into(),
        basis: method.into(),
        sign_convention: convention.into(),
    });
    row
}

fn table_signs(reader: &Held) -> Vec<String> {
    reader
        .table(
            &Query {
                offset: 0,
                limit: 128,
                filter: Default::default(),
                sort: None,
                locate: None,
            },
            DisplayUnits::Stored,
        )
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.sign)
        .collect()
}

const LINEAR: &str = "positive value follows explicit user linear combination of matching source result sign conventions";
const ENVELOPE: &str = "value is the max mode-selected source result across explicit user range-envelope operands and keeps that source result sign convention";

#[test]
fn combined_magnitudes_and_conflicting_metadata_only_print_the_reader_sign() {
    let (original, id) = identity("support", "mixed");
    let mut rows = vec![
        combination("C_SIGNED", "explicit_user_linear_combination", LINEAR),
        combination("C_ENV", "explicit_user_range_envelope", ENVELOPE),
        combination("C_CONFLICT", "explicit_user_srss", LINEAR),
    ];
    for row in &mut rows[..2] {
        row.kind = "support_reaction_force_magnitude_v2".into();
        row.metadata.as_mut().unwrap().component = "force_magnitude".into();
    }
    let reader = held(&id, rows);
    let signs = table_signs(&reader);
    assert!(
        signs[0].contains("Unsigned magnitude")
            && signs[1].contains("Envelope. Maximum")
            && signs[2].contains("unclear")
    );
    let bytes = results_pdf(&original, &id, &reader, Units::Stored).unwrap();
    let text = extracted(&bytes, &id).join(" ");
    for sign in signs {
        assert!(text.contains(&format!("Sign {sign}")), "{text}");
    }
    assert!(text.contains("Governing source unavailable"));
    for forbidden in [
        "Recorded convention",
        "positive value follows",
        "keeps that source result sign convention",
    ] {
        assert!(!text.contains(forbidden), "{forbidden}");
    }
}

#[test]
fn a_one_line_continuation_clears_the_following_row_fill() {
    let (original, id) = identity("continuation", "two");
    let mut rows = displacement_rows(2, 1.);
    rows[1].basis_ref = rows[0].basis_ref.clone();
    rows[0].source_result_refs = (1..=32).map(|i| format!("S{i}")).collect();
    let bytes = results_pdf(&original, &id, &held(&id, rows), Units::Stored).unwrap();
    let pages = extracted(&bytes, &id);
    assert_eq!(pages.len(), 2);
    assert!(pages[0].contains("Source 30 S31") && !pages[0].contains("S32"));
    for phrase in ["(cont.)", "Source 31 S32", "1 Node N2", "ID d1"] {
        assert!(pages[1].contains(phrase));
    }
    // Why: An opaque fill can hide the label even though a PDF reader still extracts its text.
    let stream = std::str::from_utf8(&bytes).unwrap();
    let (before, after) = stream.split_once(r" Td (\(cont.\)) Tj").unwrap();
    let baseline: i32 = before
        .split_whitespace()
        .next_back()
        .unwrap()
        .parse()
        .unwrap();
    let fill = after.lines().find(|line| line.ends_with(" re f")).unwrap();
    let args: Vec<_> = fill.split_whitespace().collect();
    let edge = args[5].parse::<i32>().unwrap() + args[7].parse::<i32>().unwrap();
    assert!(
        baseline - 3 >= edge,
        "Continuation at {baseline} covered up to {edge}"
    );
}

#[test]
fn an_operation_or_blank_metadata_is_not_a_section() {
    let (original, id) = identity("section", "missing");
    let mut stress = example("element_local_axial_normal_stress");
    stress.basis_ref = Some(Basis::new("combination", "A"));
    stress.metadata = Some(Metadata {
        component: " ".into(),
        coordinate_system: "   ".into(),
        location: "".into(),
        basis: "explicit_user_absolute_sum".into(),
        sign_convention: "unsigned value: the absolute sum".into(),
    });
    let mut blank = stress.clone();
    blank.id = "blank".into();
    blank.metadata.as_mut().unwrap().basis = "   ".into();
    let bytes = results_pdf(
        &original,
        &id,
        &held(&id, vec![stress, blank]),
        Units::Stored,
    )
    .unwrap();
    let text = extracted(&bytes, &id).join(" ");
    assert_eq!(text.matches("Section basis unstated").count(), 2, "{text}");
    assert!(text.contains("Basis explicit_user_absolute_sum"));
    assert!(!text.contains("Section basis explicit_user"));
    assert_eq!(text.matches("Frame unstated").count(), 2);
    assert_eq!(text.matches("Member member-1 unstated unstated").count(), 2);
}

fn named_pdf(name: &str) -> Vec<u8> {
    let (original, id) = identity("wrapping", "labels");
    let mut rows = displacement_rows(1, 1.);
    rows[0].entity_ref = name.into();
    results_pdf(&original, &id, &held(&id, rows), Units::Stored).unwrap()
}

#[test]
fn unicode_and_literal_tilde_survive_column_boundaries() {
    for (entity, token) in [
        ("123456789012345Δ", "~{0394}"),
        ("12345678901234567890~A", "~~A"),
    ] {
        let text = pages(&named_pdf(entity)).join(" ");
        assert!(text.contains(token), "{text}");
    }
}

#[test]
fn a_space_at_the_column_boundary_still_distinguishes_the_item() {
    let joined = named_pdf("12345678901234567890123456");
    let separated = named_pdf("123456789012345678901 23456");
    assert!(joined != separated);
    assert_ne!(words(&pages(&joined)[0]), words(&pages(&separated)[0]));
}

#[test]
fn frame_matches_the_reader_for_bom_and_next_line() {
    let (original, id) = identity("frames", "one");
    let mut rows = vec![combination("C1", "explicit_user_linear_combination", LINEAR); 2];
    rows[1].id.push('2');
    for (row, frame) in rows.iter_mut().zip(["\u{feff}", "\u{85}"]) {
        row.metadata.as_mut().unwrap().coordinate_system = frame.into();
    }
    let reader = held(&id, rows);
    let table = reader
        .table(
            &Query {
                offset: 0,
                limit: 2,
                filter: Default::default(),
                sort: None,
                locate: None,
            },
            DisplayUnits::Stored,
        )
        .unwrap();
    let pdf = results_pdf(&original, &id, &reader, Units::Stored).unwrap();
    let text = extracted(&pdf, &id).join(" ");
    let frames: Vec<_> = text
        .split("Frame ")
        .skip(1)
        .map(|s| s.split_whitespace().next().unwrap().to_owned())
        .collect();
    assert_eq!(
        frames,
        table
            .rows
            .iter()
            .map(|r| printed_key(&r.cells[4]))
            .collect::<Vec<_>>()
    );
}

#[test]
fn body_and_section_cannot_impersonate_each_other() {
    let (original, id) = identity("components", "body");
    let mut rows = displacement_rows(2, 1.);
    for (row, (component, section)) in rows
        .iter_mut()
        .zip([("A | Section B", "C"), ("A", "B | Section C")])
    {
        row.component_body = Some(swbpipe_results::reader::ComponentBody {
            component_ref: component.into(),
            section_role: section.into(),
            stiffness_scale: 0.5,
        });
    }
    let pdf = results_pdf(&original, &id, &held(&id, rows), Units::Stored).unwrap();
    let text = extracted(&pdf, &id).join(" ");
    assert!(
        text.contains(r#"ID d1 Body "A | Section B" | Section C | Stiffness scale 0.5"#),
        "{text}"
    );
    assert!(
        text.contains(r#"ID d2 Body A | Section "B | Section C" | Stiffness scale 0.5"#),
        "{text}"
    );
}
