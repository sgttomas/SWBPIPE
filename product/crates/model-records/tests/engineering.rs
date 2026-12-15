//! The stored text, its content identifier and declared integer admission use the same input.
use open_pipe_stress_canonical_json::binary64::{
    canonical_json_binary64_v1_text, engineering::Canonical,
};

fn canonical(text: &str) -> Canonical {
    let result = Canonical::parse(text).unwrap();
    assert_eq!(Canonical::parse(result.text()).unwrap(), result);
    result
}

#[test]
fn model_text_preserves_unicode_scalars_outside_the_earlier_receipt_domain() {
    for ch in ['\u{fdd0}', '\u{fdef}', '\u{fffe}', '\u{ffff}', '\u{10ffff}'] {
        let raw = format!(r#"{{"{ch}":"prefix{ch}"}}"#);
        assert_eq!(canonical(&raw).text(), raw);
        assert_eq!(
            canonical_json_binary64_v1_text(&raw).unwrap_err(),
            "BINARY64-JSON-NONCHARACTER"
        );
    }
    assert_eq!(canonical(r#""\ufdd0""#), canonical("\"\u{fdd0}\""));
}

#[test]
fn signed_zero_and_large_factors_have_stable_bytes_and_hashes() {
    let raw = r#" { "z" : 2.0, "a" : [ 0e999 , -0 , 1e20 , 1.0e80 ] } "#;
    let parsed = canonical(raw);
    assert_eq!(
        parsed.text(),
        r#"{"a":[0,-0.0,100000000000000000000,1e+80],"z":2}"#
    );
    assert_eq!(
        parsed.sha256(),
        "e866e9da46904692a4e5e21f66f94126d6224ee2749418d96d25989dda7fc11f"
    );
    assert_ne!(canonical("-0.0").sha256(), canonical("0").sha256());
    assert_eq!(
        canonical_json_binary64_v1_text(raw).unwrap_err(),
        "BINARY64-JSON-NEGATIVE-ZERO"
    );
    for input in ["-0", "-0.0e-800", "-0.000E+210"] {
        assert_eq!(canonical(input).text(), "-0.0");
    }
    for input in [
        "9007199254740991",
        "9007199254740992",
        "9007199254740993",
        "9007199254740994",
        "-9007199254740994",
        "1.007e80",
        "-1.245e-105",
        "1.7976931348623157e308",
        "5e-324",
    ] {
        let text = canonical(input);
        assert_eq!(
            input.parse::<f64>().unwrap().to_bits(),
            text.text().parse::<f64>().unwrap().to_bits()
        );
        assert_eq!(canonical_json_binary64_v1_text(input).unwrap(), text.text());
    }
    assert_eq!(canonical("9007199254740993").text(), "9007199254740992");
}

#[test]
fn ordered_names_and_array_order_survive_nesting_and_escapes() {
    let input = r#" {"\ue000" : [false, true, null, "line\n\"\\\t"],"𝄞":{"c":{},"b":[],"a":42}, "a":[[{}]]} "#;
    let text = canonical(input);
    assert_eq!(
        text.text(),
        r#"{"a":[[{}]],"𝄞":{"a":42,"b":[],"c":{}},"":[false,true,null,"line\n\"\\\t"]}"#
    );
    assert_eq!(text.text(), canonical_json_binary64_v1_text(input).unwrap());
    for example in ["false", "true", "null", "0", "-1", "{}", "[]", r#""a:b""#] {
        assert_eq!(canonical(example).text(), example);
    }
}

#[test]
fn exact_fields_are_checked_on_the_received_digits_at_each_path() {
    fn declared(text: &str) -> Result<Canonical, String> {
        Canonical::declared(text, |path| {
            if path == ["a/b", "~", "1", "n"] || path == ["limit"] {
                Some(-9007199254740993..=9007199254740993)
            } else {
                None
            }
        })
    }
    let raw = r#"{"limit":-9007199254740993, "a/b":{"~":[{"n":9007199254740993},{"\u006e":9007199254740993}]}}"#;
    let text = declared(raw).unwrap();
    assert_eq!(
        text.text(),
        r#"{"a/b":{"~":[{"n":9007199254740992},{"n":9007199254740993}]},"limit":-9007199254740993}"#
    );
    assert_eq!(text, declared(text.text()).unwrap());
    for token in [
        "9007199254740994",
        "-9007199254740994",
        "9007199254740993.01",
        "-9007199254740993.0001",
        "9007199254740992.1",
        "0.000000001",
        "1.0000000000000000000000001",
        "1e-999",
        "0.01e1",
        "true",
        r#""1""#,
        "1e",
        "-1.",
        "+1",
        "001",
        "[]",
        "{}",
        "null",
    ] {
        for bad in [
            raw.replace("-9007199254740993", token),
            raw.replace(r#""\u006e":9007199254740993"#, &format!(r#""n":{token}"#)),
        ] {
            assert!(declared(&bad).is_err(), "{bad}");
        }
    }
    for (token, expected) in [
        ("0001", None),
        ("0e-2000", Some("0")),
        ("-0.0", Some("0")),
        ("9.007199254740993E+15", Some("9007199254740993")),
        ("-1.20E+3", Some("-1200")),
        ("1.20e1", Some("12")),
        ("1000e-3", Some("1")),
        ("0.00001E5", Some("1")),
    ] {
        let value = Canonical::declared(token, |_| Some(i128::MIN..=i128::MAX)).ok();
        assert_eq!(value.as_ref().map(Canonical::text), expected, "{token}");
    }
}

#[test]
fn signed_integer_extremes_and_exponents_fail_without_wrap_or_truncation() {
    let exact = |value: &str| Canonical::declared(value, |_| Some(i128::MIN..=i128::MAX));
    for token in [
        i128::MIN.to_string(),
        i128::MAX.to_string(),
        u64::MAX.to_string(),
    ] {
        assert_eq!(exact(&token).unwrap().text(), token);
    }
    for token in [
        "170141183460469231731687303715884105728",
        "-170141183460469231731687303715884105729",
        "1e39",
        "2e38",
        "200000000000000000000000000000000000000",
        "1e4294967296",
        "1e99999999999999999999999999999999999999999999999999999999999",
    ] {
        assert_eq!(
            exact(token).unwrap_err(),
            "BINARY64-JSON-EXACT-INTEGER-RANGE"
        );
    }
    assert_eq!(
        exact("1e-1").unwrap_err(),
        "BINARY64-JSON-EXACT-INTEGER-TOKEN"
    );
    assert_eq!(
        exact(&format!("0.{}1e8001", "0".repeat(8000)))
            .unwrap()
            .text(),
        "1"
    );
}

#[test]
fn no_incidental_volume_depth_or_numeric_token_gate() {
    for token in [
        format!("0.{}1e8001", "0".repeat(8000)),
        format!("1{}e-8192", "0".repeat(8192)),
    ] {
        assert_eq!(canonical(&token).text(), "1");
    }
    let depth = 5000;
    let input = format!(
        r#"{}{{"note":"invented"}}{}"#,
        r#"{"provenance":["#.repeat(depth),
        "]}".repeat(depth)
    );
    assert_eq!(canonical(&input).text(), input);
    let many = format!("[{}null]", "0,".repeat(270_000));
    assert_eq!(canonical(&many).text(), many);
    let wide = format!(r#"{{"{}":"{}"}}"#, "k".repeat(128), "λ".repeat(4_200_000));
    assert_eq!(canonical(&wide).text(), wide);
}

#[test]
fn rejects_bad_syntax_ambiguous_names_and_unrepresentable_numbers() {
    for (value, reason) in [
        ("", "SYNTAX"),
        ("false true", "TRAILING-TEXT"),
        ("[1,]", "SYNTAX"),
        ("[1 2]", "SYNTAX"),
        ("[", "SYNTAX"),
        ("{", "STRING-REQUIRED"),
        (r#"{"a":1,}"#, "STRING-REQUIRED"),
        (r#"{"a":1 "b":2}"#, "SYNTAX"),
        (r#"{"a"false}"#, "SYNTAX"),
        (r#"{"a":null,"\u0061":{}}"#, "DUPLICATE-KEY"),
        (r#"[{"v":1,"v":2}]"#, "DUPLICATE-KEY"),
        ("-", "NUMBER-SYNTAX"),
        ("-e0", "NUMBER-SYNTAX"),
        ("01", "TRAILING-TEXT"),
        ("1.e1", "NUMBER-SYNTAX"),
        ("1e-", "NUMBER-SYNTAX"),
        ("1e309", "OVERFLOW"),
        ("-1E-500", "NONZERO-UNDERFLOW"),
        ("1.3e-324", "NONZERO-UNDERFLOW"),
        ("tru", "SYNTAX"),
        ("no", "SYNTAX"),
        ("falss", "SYNTAX"),
        (r#""\uDC00""#, "INVALID-STRING"),
        (r#""unfinished"#, "UNTERMINATED-STRING"),
        (r#"{"bad\z":true}"#, "INVALID-STRING"),
        ("[true, false}", "SYNTAX"),
    ] {
        assert_eq!(
            Canonical::parse(value).unwrap_err(),
            format!("BINARY64-JSON-{reason}"),
            "{value}"
        );
    }
}

#[test]
fn historical_limits_are_evidence_only() {
    use open_pipe_stress_canonical_json::binary64::{parse_binary64_v1_text, MAX_NUMBER_BYTES};
    for token in ["-0", "-0.0", "-0e20"] {
        assert_eq!(
            parse_binary64_v1_text(token).unwrap_err(),
            "BINARY64-JSON-NEGATIVE-ZERO"
        );
        assert_eq!(canonical(token).text(), "-0.0");
    }
    let token = format!("1.{}", "0".repeat(MAX_NUMBER_BYTES - 2));
    let exact = format!(r#"{{"key with a prefix":[-12.5,{token}]}}"#);
    assert_eq!(
        canonical_json_binary64_v1_text(&exact).unwrap(),
        canonical(&exact).text()
    );
    let longer = format!("{token}0");
    assert_eq!(
        canonical_json_binary64_v1_text(&longer).unwrap_err(),
        "BINARY64-JSON-NUMBER-LIMIT"
    );
    assert_eq!(canonical(&longer).text(), "1");
    for text in ["0", "-1", "-1e-2", "-1e20"] {
        assert_eq!(
            canonical_json_binary64_v1_text(text).unwrap(),
            canonical(text).text()
        );
    }
    for (token, code) in [
        ("-0e5", "NEGATIVE-ZERO"),
        ("1e400", "OVERFLOW"),
        ("-2e-500", "NONZERO-UNDERFLOW"),
    ] {
        assert_eq!(
            canonical_json_binary64_v1_text(token).unwrap_err(),
            format!("BINARY64-JSON-{code}")
        );
    }
}

#[test]
fn a_declared_bound_is_distinct_from_a_wrong_kind_or_non_integer() {
    let checked = |text: &str| Canonical::declared(text, |_| Some(-1..=3));
    for value in ["-2", "4", "1.5e1"] {
        assert_eq!(
            checked(value).unwrap_err(),
            "BINARY64-JSON-EXACT-INTEGER-RANGE"
        );
    }
    assert_eq!(
        checked("3.00000000000000001").unwrap_err(),
        "BINARY64-JSON-EXACT-INTEGER-TOKEN"
    );
    assert_eq!(
        checked("2.99").unwrap_err(),
        "BINARY64-JSON-EXACT-INTEGER-TOKEN"
    );
    for value in ["-1", "3"] {
        assert_eq!(checked(value).unwrap().text(), value);
    }
}

#[test]
fn an_integral_factor_reenters_as_a_real_without_retyping_diagnostic_data() {
    use open_pipe_stress_canonical_json::records::replay_request;
    let original = r#"{"model":{"combinations":[{"terms":[{"factor":9007199254740992.0},{"factor":-9007199254740992},{"factor":1e80},{"factor":-0.0},{"factor":"invalid"},{}]},{"terms":null},{}],"metadata":{"factor":7}}}"#;
    let stored = canonical(original);
    let raw: serde_json::Value = serde_json::from_str(stored.text()).unwrap();
    assert!(raw["model"]["combinations"][0]["terms"][0]["factor"].is_u64());
    let restored = replay_request(&stored).unwrap();
    let terms = &restored["model"]["combinations"][0]["terms"];
    for (i, factor) in [9007199254740992., -9007199254740992., 1e80, -0.0_f64]
        .into_iter()
        .enumerate()
    {
        assert!(terms[i]["factor"].is_f64());
        assert_eq!(
            terms[i]["factor"].as_f64().unwrap().to_bits(),
            factor.to_bits()
        );
    }
    assert_eq!(terms[4]["factor"], "invalid");
    assert!(terms[5].get("factor").is_none());
    assert_eq!(restored["model"]["metadata"]["factor"].as_u64(), Some(7));
    assert_eq!(canonical(&restored.to_string()), stored);
    for unchanged in ["null", "[]", r#"{"model":{"combinations":null}}"#] {
        assert_eq!(
            replay_request(&canonical(unchanged)).unwrap().to_string(),
            unchanged
        );
    }
    let nested = format!("{}0{}", "[".repeat(250), "]".repeat(250));
    assert!(replay_request(&canonical(&nested)).is_err());
}
