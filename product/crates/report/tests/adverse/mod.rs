mod converted;

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use swbpipe_results::reader::{Counts, DisplayUnits, Rows, Wanted};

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
    let id = identity("support", "mixed");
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
    let bytes = results_pdf(&id, &reader, Units::Stored).unwrap();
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
    let id = identity("continuation", "two");
    let mut rows = displacement_rows(2, 1.);
    rows[1].basis_ref = rows[0].basis_ref.clone();
    rows[0].source_result_refs = (1..=32).map(|i| format!("S{i}")).collect();
    let bytes = results_pdf(&id, &held(&id, rows), Units::Stored).unwrap();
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
    let id = identity("section", "missing");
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
    let bytes = results_pdf(&id, &held(&id, vec![stress, blank]), Units::Stored).unwrap();
    let text = extracted(&bytes, &id).join(" ");
    assert_eq!(text.matches("Section basis unstated").count(), 2, "{text}");
    assert!(text.contains("Basis explicit_user_absolute_sum"));
    assert!(!text.contains("Section basis explicit_user"));
    assert_eq!(text.matches("Frame unstated").count(), 2);
    assert_eq!(text.matches("Member member-1 unstated unstated").count(), 2);
}

fn named_pdf(name: &str) -> Vec<u8> {
    let id = identity("wrapping", "labels");
    let mut rows = displacement_rows(1, 1.);
    rows[0].entity_ref = name.into();
    results_pdf(&id, &held(&id, rows), Units::Stored).unwrap()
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

#[derive(Debug)]
struct Store {
    first: Row,
    next: Row,
    reads: AtomicUsize,
    shrink: bool,
}

impl Rows for Store {
    fn count(&self) -> usize {
        if self.shrink && self.reads.load(Ordering::Relaxed) > 0 {
            0
        } else {
            1
        }
    }
    fn row(&self, ordinal: usize) -> Result<Row, String> {
        assert_eq!(ordinal, 0);
        Ok(if self.reads.fetch_add(1, Ordering::Relaxed) == 0 {
            self.first.clone()
        } else {
            self.next.clone()
        })
    }
    fn context(&self) -> Result<String, String> {
        unreachable!()
    }
    fn visit(
        &self,
        _: Wanted,
        _: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String> {
        unreachable!()
    }
    fn group(&self, _: Option<&Basis>, _: &str) -> Result<Vec<usize>, String> {
        unreachable!()
    }
    fn counts(&self) -> Result<&Counts, String> {
        unreachable!()
    }
}

fn stored(first: Row, next: Row, shrink: bool) -> Result<Vec<u8>, String> {
    let id = identity("stored", "one");
    let store = Store {
        first,
        next,
        reads: AtomicUsize::new(0),
        shrink,
    };
    let reader = Held::stored(id.clone(), Arc::new(store), kinds()).unwrap();
    results_pdf(&id, &reader, Units::Stored)
}

#[test]
fn equal_values_and_sources_cannot_borrow_another_rows_sign() {
    let a = combination(
        "C_ABS",
        "explicit_user_absolute_sum",
        "unsigned value: the absolute sum",
    );
    let b = combination(
        "C_DIFF",
        "explicit_user_result_state_subtraction",
        "positive value follows explicit user result-state subtraction",
    );
    assert_eq!(a.value, b.value);
    assert_eq!(a.source_result_refs, b.source_result_refs);
    assert!(stored(a.clone(), b, false).is_err());
    assert!(stored(a.clone(), a.clone(), true).is_err());
    let stable = stored(a.clone(), a.clone(), false).unwrap();
    assert!(words(&pages(&stable)[0]).contains("Sign Absolute sum."));
    for field in [
        "id",
        "kind",
        "unit",
        "entity",
        "case",
        "location",
        "component",
        "frame",
    ] {
        let mut other = a.clone();
        let meta = other.metadata.as_mut().unwrap();
        match field {
            "id" => other.id.push('2'),
            "kind" => other.kind = "support_reaction_force_magnitude_v2".into(),
            "unit" => other.unit = "N*m".into(),
            "entity" => other.entity_ref.push('2'),
            "case" => other.basis_ref.as_mut().unwrap().ref_id.push('2'),
            "location" => meta.location.push('2'),
            "component" => meta.component.push('2'),
            "frame" => meta.coordinate_system.push('2'),
            _ => unreachable!(),
        }
        assert!(stored(a.clone(), other, false).is_err(), "{field}");
    }
}
