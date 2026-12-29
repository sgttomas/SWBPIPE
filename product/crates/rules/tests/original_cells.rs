//! The report needs the original labels, including any apostrophes the person entered.
mod common;

use common::*;
use serde_json::json;
use swbpipe_rules::pack_file::{decode, encode};
use swbpipe_rules::rule_check_runner::{PackEvaluation, Reason};

fn evaluated(value: f64) -> PackEvaluation {
    let model = model(vec![
        record(
            "case",
            "A",
            &[("name", word("-Z Wind")), ("category", word("Blue"))],
        ),
        record("pipe", "@Café", &[]),
    ]);
    let warning = json!({"id":"W","code":"W","severity":"warning",
        "message":"Invented warning","affected_refs":["A"]});
    let results = held_with(&model, &[stress("A", "@Café", value)], json!([warning]));
    let input = result_input(
        "+stress",
        json!({"result_kind":"invented_stress",
        "entity_ref":"@Café","location":"i","component":"total"}),
    );
    let rule = Rule {
        formula: read("+stress"),
        reads: vec!["+stress"],
        limit: Some(number(30., "ksi", "stress")),
        ..stress_rule("upper", 0., &[On::Case("A")])
    };
    let mut doc = pack("=Invented", vec![input], &[rule]);
    doc["check_definitions"][0]["name"] = json!("+X Seismic");
    let saved = decode("limits.json", &encode(&doc).unwrap()).unwrap();
    saved.evaluate(&model, &results, &[]).unwrap().evaluation
}

fn csv(run: &PackEvaluation) -> Vec<u8> {
    let mut bytes = Vec::new();
    let about = [("Rule pack", run.rule_pack.clone())];
    assert_eq!(run.write_csv(&about, &[0], &mut bytes).unwrap(), 1);
    bytes
}

#[test]
fn a_saved_pack_gives_the_report_original_names_and_the_table_protected_names() {
    let run = evaluated(200.);
    let labels = [
        "Within",
        "0.966918",
        "+X Seismic",
        "-Z Wind",
        "@Café at i",
        "200.000",
        "MPa",
        "less than or equal to",
        "30.0000",
        "ksi",
        "Value compared as 29.0075 ksi",
        "",
        "-Z Wind: W",
        "+stress: 200 MPa",
    ];
    assert_eq!(run.original_cells(0), labels);
    let mut protected = labels;
    protected[2] = "'+X Seismic";
    protected[3] = "'-Z Wind";
    protected[4] = "'@Café at i";
    protected[12] = "'-Z Wind: W";
    protected[13] = "'+stress: 200 MPa";
    assert_eq!(run.cells(0), protected);
    let expected = concat!(
        "\u{feff}\"Rule pack\",\"'=Invented\"\r\n",
        "\"Summary\",\"Governing ratio: 0.966918 (within), +X Seismic, -Z Wind, @Café at i\"\r\n",
        "\"Summary\",\"Solved with a warning: -Z Wind (W)\"\r\n",
        "\"Summary\",\"'=Invented: 1 within, 0 exceeding\"\r\n",
        "\"Outcome\",\"Ratio\",\"Rule\",\"Case\",\"Place\",\"Value\",\"Unit\",\"Must be\",",
        "\"Limit\",\"Limit unit\",\"Conversion\",\"Why there is no outcome\",\"Solve warnings\",",
        "\"Inputs as solved or entered\"\r\n",
        "\"Within\",\"0.966918\",\"'+X Seismic\",\"'-Z Wind\",\"'@Café at i\",\"200.000\",\"MPa\",",
        "\"less than or equal to\",\"30.0000\",\"ksi\",\"Value compared as 29.0075 ksi\",\"\",",
        "\"'-Z Wind: W\",\"'+stress: 200 MPa\"\r\n",
    );
    assert_eq!(csv(&run), expected.as_bytes());
}

#[test]
fn negative_numbers_and_missing_ratio_words_stay_the_same() {
    let run = evaluated(-200.);
    for row in [run.original_cells(0), run.cells(0)] {
        assert_eq!(row[0], "Within");
        assert_eq!(row[1], "No ratio: negative value, upper limit");
        assert_eq!(row[5], "-200.000");
        assert_eq!(row[7], "less than or equal to");
        assert_eq!(row[10], "Value compared as -29.0075 ksi");
    }
}

#[test]
fn every_text_column_preserves_literal_apostrophes_and_formula_triggers() {
    let mut run = evaluated(200.);
    for (label, prefix) in [
        ("=x", "'"),
        ("+x", "'"),
        ("-x", "'"),
        ("@x", "'"),
        ("＝x", "'"),
        ("＋x", "'"),
        ("－x", "'"),
        ("＠x", "'"),
        ("\tx", "'"),
        ("\nx", "'"),
        ("\rx", "'"),
        (" \t+name", "'"),
        ("\u{feff} ＠name", "'"),
        ("'literal", "'"),
        ("''=x", "'"),
        ("'", "'"),
        ("   ordinary", ""),
        (r"\n=x", ""),
        (r"\u0027name", ""),
        ("a\"b,c\nΔ", ""),
        ("123", ""),
    ] {
        let one = &mut run.evaluations[0];
        one.rule = label.into();
        one.case = Some(label.into());
        one.places[0].entity_ref = label.into();
        one.warnings[0].case = label.into();
        one.readings[0].input_id = label.into();
        let result = one.result.as_mut().unwrap();
        result.value.as_mut().unwrap().unit = label.into();
        result.limit.as_mut().unwrap().unit = label.into();

        let mut missing = run.clone();
        missing.evaluations[0].result = Err(vec![Reason {
            code: "MISSING".into(),
            subject: label.into(),
            message: "missing value".into(),
        }]);
        for (report, fields) in [
            (
                &run,
                &[
                    (2, ""),
                    (3, ""),
                    (4, " at i"),
                    (6, ""),
                    (9, ""),
                    (12, ": W"),
                    (13, ": 200 MPa"),
                ][..],
            ),
            (
                &missing,
                &[
                    (2, ""),
                    (3, ""),
                    (4, " at i"),
                    (11, ": missing value"),
                    (12, ": W"),
                    (13, ": 200 MPa"),
                ][..],
            ),
        ] {
            let original = report.original_cells(0);
            let mut protected = original.clone();
            for &(index, suffix) in fields {
                assert_eq!(original[index], format!("{label}{suffix}"));
                protected[index] = format!("{prefix}{label}{suffix}");
            }
            assert_eq!(report.cells(0), protected);
            let quoted = protected
                .map(|s| format!("\"{}\"", s.replace('"', "\"\"")))
                .join(",");
            assert!(csv(report).ends_with(format!("{quoted}\r\n").as_bytes()));
        }
        assert_eq!(missing.original_cells(0)[1], "No ratio: no outcome");
    }
}
