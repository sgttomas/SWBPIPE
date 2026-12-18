//! Compare the answers as a window caller receives them, with the normal ingress and grants.
#![cfg(test)]
use crate::{Bindings, Capabilities, Session, SolveJobRegistry, blank};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn session(list: &Capabilities) -> Session<'_, ()> {
    Session::open(
        list,
        blank(),
        (),
        Default::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap()
}

fn packet(args: Value) -> String {
    json!({"id":"read","request":"trial","expected":{"model":1},"arguments":args}).to_string()
}

#[test]
fn reading_fields_and_checking_the_entire_document_have_distinct_meanings() {
    let list = Capabilities::installed().unwrap();
    let held = session(&list);
    let host = held.begin("comparison", "trial").unwrap();
    let mut data = json!(blank().records());
    let entry = json!({"kind":"pipe","id":"pipe","source":data["project"]["source"],"fields":{},
      "kept":[{"id":"attr","kind":"free_text","file":"sample.pcf","source_record":"5","key":"fixture","bytes":[255]}]});
    data["records"] = json!([entry]);
    let correct = data.to_string();
    swbpipe_model_records::model::Model::open(&correct).unwrap();
    let events = held.subscribe();
    for actor in [None, Some(&host)] {
        let run = |name: &str, arguments: Value| {
            let wire = packet(arguments);
            match actor {
                None => held.window(name, &wire),
                Some(tool) => tool.call(name, &wire),
            }
        };
        let check = |text: &str, scope: &str| {
            run("check_document", json!({"text":text,"scope":scope})).unwrap()
        };
        assert_eq!(check(&correct, "model")["report"]["blocking"], false);
        let duplicate = correct.replacen('{', r#"{"schema_version":"9.9.9","#, 1);
        assert_eq!(check(&duplicate, "model")["report"]["blocking"], true);
        let earlier = json!({"schema_version":"0.9.0","nodes":[{"id":" node:untrimmed "}]});
        let findings =
            swbpipe_model_records::document_validator::validate_historical_slots(&earlier);
        assert!(
            findings
                .iter()
                .any(|d| d.code == "MODEL-ID-SURROUNDING-WHITESPACE")
        );
        let report = check(&earlier.to_string(), "earlier_fields");
        assert_eq!(report["report"]["blocking"], true);
        assert_eq!(report["report"]["diagnostics"], json!(findings));
        for bad in [
            "{",
            r#"{"schema_version":"0.9.0","value":1e999}"#,
            r#"{"schema_version":5,"#,
            r#"{"schema_version":"1.0.0","schema_version":"0.9.0","#,
            r#"{"schema_version":{},"more":?}"#,
        ] {
            for scope in ["model", "earlier_fields"] {
                assert!(run("check_document", json!({"text":bad,"scope":scope})).is_err());
            }
        }
        for token in ["255.00000000000000001", "256", "-0.1", "1e80"] {
            let wrong = correct.replace("[255]", &format!("[{token}]"));
            let answer = check(&wrong, "model");
            assert_eq!(answer["scope"], "model");
            assert_eq!(answer["report"]["blocking"], true, "{token}");
            assert!(
                !answer["report"]["diagnostics"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
        assert_eq!(check("{}", "model")["report"]["blocking"], true);
        let slots = check("{}", "earlier_fields");
        assert_eq!(slots["scope"], "earlier_fields");
        assert_eq!(slots["report"]["blocking"], false);
        let order = run(
            "canonical_value",
            json!({"text":"[1e80,-0,9007199254740993]"}),
        )
        .unwrap();
        assert_eq!(order["canonical"], "[1e+80,-0.0,9007199254740992]");
        for (name, arguments) in [
            ("canonical_value", json!({"text":"{"})),
            ("canonical_value", json!({"text":"{\"a\":1,\"a\":2}"})),
            ("check_document", json!({"text":"[","scope":"model"})),
            ("check_document", json!({"text":"{}","scope":"unknown"})),
            ("convert_quantities", json!({})),
            ("convert_quantities", json!({"items":null})),
            ("display_numbers", json!({"numbers":[]})),
            ("display_numbers", json!({"numbers":[1,2,"not a number"]})),
            (
                "derive_shear_modulus",
                json!({"unit":"GPa","elastic_modulus":200,"poisson_ratio":0.5}),
            ),
            (
                "derive_shear_modulus",
                json!({"unit":"m","elastic_modulus":200,"poisson_ratio":0.25}),
            ),
            ("preview_condition_source", json!({"text":"{1"})),
            ("preview_conditions", json!({})),
        ] {
            assert!(run(name, arguments).is_err(), "{name}");
        }
        let stale = json!({"id":"read","request":"trial","expected":{"model":7},"arguments":{}})
            .to_string();
        assert!(
            held.window("preview_conditions", &stale)
                .unwrap_err()
                .contains("revision")
        );
        let earlier = run("preview_condition_source", json!({"text":"{}"})).unwrap();
        assert_eq!(earlier["resolved"], false);
        assert!(earlier["refusal"].is_string());
        assert_eq!(held.current().0, 1);
        assert_eq!(held.current().1.stored(), blank().stored());
        assert!(held.unsaved().is_empty());
        assert!(events.try_recv().is_err());
    }
}

#[test]
fn compare_window_answers() {
    let list = Capabilities::installed().unwrap();
    let held = session(&list);
    assert!(
        !held
            .window_commands()
            .contains_key("compare_window_answers")
    );
    if std::env::var_os("SWBPIPE_COMPARE_READINGS").is_none() {
        return;
    }
    let mut count = 0;
    let stream = std::io::stdout();
    let mut output = stream.lock();
    writeln!(output, "\nSWBPIPE-READINGS").unwrap();
    output.flush().unwrap();
    for frame in std::io::stdin().lock().lines() {
        let (name, input): (String, String) = serde_json::from_str(&frame.unwrap()).unwrap();
        let mut result = held.window(&name, &input);
        if name == "canonical_value" {
            // Why: Compare both historical readers in the test process without offering them as product formats.
            use open_pipe_stress_operation_applier::{canonical_json, sha256_hex};
            use swbpipe_model_records::canonical_json_checked_v1_text;
            let message: Value = serde_json::from_str(&input).unwrap();
            let text = message["arguments"]["text"].as_str().unwrap();
            let historical = |form: String| json!({"sha256":sha256_hex(&form),"canonical":form});
            let old = canonical_json(&serde_json::from_str(text).unwrap());
            let checked = canonical_json_checked_v1_text(text);
            let response = result.as_mut().unwrap();
            response["old"] = historical(old);
            response["checked"] = match checked {
                Ok(canonical) => historical(canonical),
                Err(reason) => json!({"refusal":reason}),
            };
        }
        serde_json::to_writer(&mut output, &result).unwrap();
        writeln!(output).unwrap();
        output.flush().unwrap();
        count += 1;
    }
    assert!(count > 0);
    assert_eq!(held.current().0, 1);
    assert_eq!(held.current().1.stored(), blank().stored());
    assert!(held.unsaved().is_empty());
}
