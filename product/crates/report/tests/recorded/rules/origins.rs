//! Prepared library selections, an actual IF-13 evaluation and a moved IF-15 project.
use super::*;
use crate::recorded::input::extract::{body_words, decoded};
use std::collections::BTreeMap;
use swbpipe_rules::pack_file::Pack;

fn input(
    id: &str,
    record: &str,
    field: &str,
    amount: f64,
    note: &str,
    axis: Option<&str>,
) -> s::LibraryInput {
    s::LibraryInput {
        input_id: id.into(),
        value: Quantity {
            value: amount,
            unit: if axis.is_some() { "N/m" } else { "N" }.into(),
        },
        source: s::Source::Saved {
            name: record.into(),
            file: "'devices.lib".into(),
            version: "  v1  ".into(),
            content_sha256: "f".repeat(64),
        },
        origin: Some(s::LibraryOrigin {
            record: record.into(),
            field: field.into(),
            note: note.into(),
            dof: axis.map(str::to_owned),
        }),
    }
}

// Why: Each rule reads one named input. Equal quantities must stay distinct even in one run.
fn checks(inputs: &[s::LibraryInput]) -> Pack {
    let example = pack(9500.);
    let template = example.document();
    let mut doc = template.clone();
    for list in [
        "required_inputs",
        "formula_declarations",
        "value_slots",
        "check_definitions",
    ] {
        doc[list].as_array_mut().unwrap().clear();
    }
    for (index, item) in inputs.iter().enumerate() {
        let key = &item.input_id;
        let id = format!("reading-{index}");
        let unit = &item.value.unit;
        let dim = if unit == "N/m" {
            "linear_stiffness"
        } else {
            "force"
        };
        let mut decl = template["required_inputs"][2].clone();
        decl["input_id"] = key.as_str().into();
        decl["quantity_intent"]["dimension"] = dim.into();
        decl["quantity_intent"]["unit_ref"] = unit.as_str().into();
        let mut limit = template["value_slots"][0].clone();
        limit["slot_id"] = id.as_str().into();
        limit["quantity_intent"] = decl["quantity_intent"].clone();
        limit["supplied_value"]["unit_ref"] = unit.as_str().into();
        let mut formula = template["formula_declarations"][0].clone();
        formula["formula_id"] = id.as_str().into();
        formula["input_refs"][0]["ref_id"] = key.as_str().into();
        formula["declaration_payload"]["expression_ast"]["variable_id"] = key.as_str().into();
        let mut check = template["check_definitions"][0].clone();
        check["check_id"] = id.as_str().into();
        check["formula_ref"]["ref_id"] = id.as_str().into();
        check["value_slot_refs"][0]["ref_id"] = id.as_str().into();
        check["required_input_refs"] = formula["input_refs"].clone();
        for (list, row) in [
            ("required_inputs", decl),
            ("formula_declarations", formula),
            ("value_slots", limit),
            ("check_definitions", check),
        ] {
            doc[list].as_array_mut().unwrap().push(row);
        }
    }
    Pack::draft(&doc).unwrap()
}

#[derive(Default)]
struct Fragment {
    index: usize,
    continued: bool,
    heading: Vec<String>,
    detail: Vec<String>,
}

fn fragments(pdf: &[u8]) -> Vec<Fragment> {
    let mut lines = BTreeMap::<_, Vec<_>>::new();
    body_words(pdf, |page, x, y, h, word| {
        // Why: The index and bold title share a baseline but their measured tops differ by up to two points.
        lines
            .entry((page, (y + 3) / 6))
            .or_default()
            .push((x, h, word.to_owned()));
    });
    let mut out = Vec::new();
    let mut page = 0;
    let mut bold = 0;
    for ((p, _), mut words) in lines {
        words.sort();
        if words[0].0 < 90 {
            let (_, _, label) = words.remove(0);
            if label == "(cont.)" {
                let last: &mut Fragment = out.last_mut().unwrap();
                assert!(!last.continued && p == page);
                last.continued = true;
            } else {
                out.push(Fragment {
                    index: label.parse().unwrap(),
                    ..Default::default()
                });
            }
        } else {
            assert_eq!(page, p, "Missing index on a new page")
        }
        page = p;
        assert_eq!(words[0].0, 92);
        if bold == 0 {
            bold = words[0].1
        }
        let row = out.last_mut().unwrap();
        let target = if words[0].1 == bold {
            &mut row.heading
        } else {
            &mut row.detail
        };
        target.push(
            words
                .into_iter()
                .map(|(_, _, w)| w)
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    out
}

fn rows(fragments: &[Fragment]) -> Option<Vec<String>> {
    let mut sources: Vec<(Vec<String>, Vec<String>)> = vec![];
    for part in fragments {
        if !part.continued {
            if part.index == 0 && !sources.is_empty() {
                break;
            }
            if part.index != sources.len() {
                return None;
            }
            sources.push((part.heading.clone(), part.detail.clone()));
            continue;
        }
        if part.index + 1 != sources.len() {
            return None;
        }
        let (title, details) = sources.last_mut()?;
        if part.detail.first() == Some(&format!("Source index {}", part.index)) {
            title.extend_from_slice(&part.heading);
            details.extend_from_slice(&part.detail[1..]);
        } else {
            if part.heading != *title {
                return None;
            }
            details.extend_from_slice(&part.detail);
        }
    }
    Some(
        sources
            .into_iter()
            .map(|(title, details)| decoded(&[title, details].concat().join(" ")))
            .collect(),
    )
}

fn matches(row: &str, item: &s::LibraryInput) -> bool {
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let prefix = format!("Library input {} | ", quote(&item.input_id));
    let Some((number, rest)) = row.strip_prefix(&prefix).and_then(|s| s.split_once(' ')) else {
        return false;
    };
    if number.parse::<f64>().map(f64::to_bits) != Ok(item.value.value.to_bits()) {
        return false;
    }
    let s::Source::Saved {
        name,
        file,
        version,
        content_sha256,
        ..
    } = &item.source
    else {
        unreachable!()
    };
    let unit = &item.value.unit;
    let file = quote(file);
    let version = quote(version);
    let Some(selected) = &item.origin else {
        return rest
            == format!(
                "{unit} Library {} | Version {version} Saved file {file} Library SHA-256 {content_sha256} Exact library field unknown (not recorded).",
                quote(name)
            );
    };
    let axis = selected
        .dof
        .as_ref()
        .map(|a| format!(" | Supplied axis {a}"))
        .unwrap_or_default();
    rest == format!(
        "{unit} Record {} | Field {}{axis} Saved file {file} | Version {version} Library SHA-256 {content_sha256} Source note {}",
        quote(&selected.record),
        quote(&selected.field),
        quote(&selected.note)
    )
}

#[test]
fn moved_run_prints_each_recorded_selection_on_its_own_source_index() {
    let trial = Trial::new();
    let project = Project::new().unwrap();
    let id = solve(&project, &model(1.), "selected", 90.);
    let prefix = format!("'ID {}", "abc".repeat(194));
    let note = format!(
        "  'start Δ\0real\\u0000 ~{{0000}}\n\r\t\u{b} \"quoted\" ~+ {} end  ",
        "Z~⇐".repeat(580)
    );
    let amount = 875.0000000000001;
    let mut inputs = vec![
        input(
            &format!("{prefix} X"),
            "'Plover",
            "cold_load",
            amount,
            &note,
            None,
        ),
        input(
            &format!("{prefix} Y"),
            "'Plover",
            "hot_load",
            amount,
            &note,
            None,
        ),
        input(
            "low",
            "Low",
            "installed_load",
            f64::MIN_POSITIVE,
            "low value",
            None,
        ),
        input(
            "high",
            "High",
            "installed_load",
            f64::MAX,
            "high value",
            None,
        ),
    ];
    for axis in ["UX", "UY", "UZ"] {
        inputs.push(input(
            &format!("@rate-{axis}"),
            &format!("'device-{axis}"),
            "spring_stiffness",
            7100.000000000001,
            "'spring",
            Some(axis),
        ));
    }
    inputs.push(input(
        &format!("'load {} end", "X~P(".repeat(1320)),
        &format!("'record {} end", "R(é)Δ~".repeat(956)),
        "cold_load",
        amount,
        &note,
        None,
    ));
    let (run, all, _) = with_library(&project, &id, &checks(&inputs), inputs.clone());
    for (row, item) in all.iter().zip(&inputs) {
        assert_eq!(row.entered[0].input_id, item.input_id);
        assert_eq!(
            row.entered[0].read.value.to_bits(),
            item.value.value.to_bits()
        );
    }
    let key = keep(&project, &id, &run, &all);
    project.save(&trial.file(), &model(2.), &Available).unwrap();
    drop(project);
    let moved = trial.0.join("moved.swbpipe");
    fs::rename(trial.file(), &moved).unwrap();
    let project = Project::open(&moved, &Available).unwrap().project;
    let stored = project.run(&key, &Available).unwrap();
    assert_eq!(stored.run.library, inputs);
    let parts = fragments(&report(&project, &id, only(&key)));
    assert!(parts.iter().any(|p| p.continued && p.heading.len() > 1));
    assert!(
        parts
            .iter()
            .any(|p| p.detail.first().is_some_and(|s| s == "Source index 8"))
    );
    let got = rows(&parts).unwrap();
    assert!(got[0].starts_with(&format!("Run {key} ")));
    assert_eq!(got.len(), inputs.len() + 1);
    for (i, (row, want)) in got[1..].iter().zip(&inputs).enumerate() {
        assert!(matches(row, want), "wrong source index {}", i + 1);
    }
    for (i, from, to) in [
        (0, "cold_load", "hot_load"),
        (0, "\0", "\\u0000"),
        (1, "~{0000}", "~{0001}"),
        (0, "'start", "''start"),
        (0, "'Plover", "'Other"),
        (1, "  v1  ", "v1"),
        (1, "'devices.lib", "devices.lib"),
        (2, " N Record", " kN Record"),
        (4, "UX", "UY"),
        (4, "7100.000000000001", "7100"),
    ] {
        let changed = got[i + 1].replacen(from, to, 1);
        assert!(
            !matches(&changed, &inputs[i]),
            "Missed {from:?} changed to {to:?}"
        );
    }
    let mut wrong = parts;
    wrong.iter_mut().find(|part| part.continued).unwrap().index += 1;
    assert!(rows(&wrong).is_none());
}

#[test]
fn equal_values_from_different_fields_and_legacy_inputs_are_never_interchanged() {
    let trial = Trial::new();
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "history", 90.);
    let mut cases = vec![];
    for field in [
        None,
        Some("cold_load"),
        Some("hot_load"),
        Some("installed_load"),
    ] {
        let mut item = input(
            "'same",
            "'Plover",
            field.unwrap_or("cold_load"),
            875.0000000000001,
            "'original",
            None,
        );
        if field.is_none() {
            item.origin = None
        }
        let pack = checks(std::slice::from_ref(&item));
        let (run, all, _) = with_library(&p, &id, &pack, vec![item.clone()]);
        let key = keep(&p, &id, &run, &all);
        cases.push((key, item));
    }
    p.save(&trial.file(), &model(2.), &Available).unwrap();
    drop(p);
    let moved = trial.0.join("moved.swbpipe");
    fs::rename(trial.file(), &moved).unwrap();
    let before = fs::read(&moved).unwrap();
    let project = Project::open(&moved, &Available).unwrap().project;
    assert_eq!(
        project
            .run_names(&id.solve, 0, 10, &Available)
            .unwrap()
            .0
            .len(),
        4
    );
    for (key, item) in &cases {
        let head = project.run(key, &Available).unwrap();
        assert_eq!(head.run.library, std::slice::from_ref(item));
        let printed = rows(&fragments(&report(&project, &id, only(key)))).unwrap();
        assert!(printed[0].starts_with(&format!("Run {key} ")));
        assert_eq!(printed.len(), 2);
        for (other, source) in &cases {
            assert_eq!(matches(&printed[1], source), key == other, "{}", printed[1]);
        }
    }
    assert_eq!(fs::read(moved).unwrap(), before);
}
