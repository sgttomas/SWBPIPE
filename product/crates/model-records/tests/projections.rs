//! The projections must say the same thing as the model a caller can construct.
use open_pipe_stress_canonical_json::model::definition::{Form, MODEL};
use open_pipe_stress_canonical_json::model::projection::{tool_schema, window_types};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::process::Command;

fn keys<'a>(node: &'a Value, which: &str) -> BTreeSet<&'a str> {
    node.get(which)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn closed(shape: &Value, required: &[&str]) {
    assert_eq!(shape["type"], "object");
    assert_eq!(shape["additionalProperties"], false);
    assert_eq!(shape["required"], json!(required));
}

#[test]
fn both_projections_include_exactly_the_declared_records_fields_and_choices() {
    let schema = tool_schema();
    let types = window_types(&schema);
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    closed(&schema, &["schema_version", "project", "records"]);
    assert_eq!(
        schema["properties"]["schema_version"]["const"],
        MODEL.version
    );
    assert_eq!(
        schema["properties"]["project"]["$ref"],
        "#/$defs/Record_project"
    );
    assert_eq!(
        schema["properties"]["records"],
        json!({"type":"array","items":{"$ref":"#/$defs/ModelRecord"}})
    );
    assert!(types.contains(r#"export type Model = { readonly project: Record_project; readonly records: ReadonlyArray<ModelRecord>; readonly schema_version: "1.0.0" };"#));
    let defs = &schema["$defs"];
    let mut union: BTreeSet<_> = defs["ModelRecord"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["$ref"].as_str().unwrap())
        .collect();
    let mut names = keys(&schema, "$defs");
    for (kind, layout) in &MODEL.records {
        let key = format!("Record_{kind}");
        assert!(names.remove(key.as_str()));
        let target = format!("#/$defs/{key}");
        assert_eq!(union.remove(target.as_str()), kind != "project");
        let spec = &defs[&key];
        closed(spec, &["id", "kind", "source", "fields"]);
        let row = &spec["properties"];
        assert_eq!(
            row["id"],
            json!({"type":"string","pattern":r"^\S(?:[\s\S]*\S)?(?![\s\S])"})
        );
        assert_eq!(row["kind"], json!({"const":kind}));
        assert_eq!(row["source"], json!({"$ref":"#/$defs/Attribution"}));
        let decl = types
            .lines()
            .find(|s| s.starts_with(&format!("export type {key} = ")))
            .unwrap();
        assert!(decl.contains(&format!("readonly kind: \"{kind}\"")));
        assert!(decl.contains("readonly id: string"));
        assert!(decl.contains("readonly source: Attribution"));
        let record = &row["fields"];
        closed(record, &[]);
        assert_eq!(
            keys(record, "properties"),
            layout.fields.keys().map(String::as_str).collect()
        );
        for (field, domain) in &layout.fields {
            assert_eq!(
                record["properties"][field]["$ref"],
                format!("#/$defs/Field_{domain}")
            );
            assert!(decl.contains(&format!("readonly {field}?: Field_{domain}")));
        }
        assert_eq!(
            decl.contains("readonly kept?: Kept<ReadonlyArray<KeptAttribute>>"),
            layout.kept
        );
        if layout.kept {
            assert_eq!(
                row["kept"],
                json!({"readOnly":true,"type":"array","items":{"$ref":"#/$defs/KeptAttribute"}})
            );
        } else {
            assert!(row.get("kept").is_none());
        }
    }
    assert!(union.is_empty());
    for (label, domain) in &MODEL.types {
        let key = format!("Field_{label}");
        assert!(names.remove(key.as_str()));
        let node = &defs[&key];
        let given = if domain.offer.is_some() {
            let variants = node["oneOf"].as_array().unwrap();
            assert_eq!(variants.len(), 2);
            closed(&variants[1], &["offered"]);
            assert_eq!(
                variants[0]["properties"]["offered"],
                variants[1]["properties"]["offered"]
            );
            assert!(variants[1]["properties"].get("entered").is_none());
            &variants[0]
        } else {
            assert!(node["properties"].get("offered").is_none());
            node
        };
        closed(given, &["entered"]);
        let entry = &given["properties"]["entered"];
        closed(entry, &["value", "source"]);
        assert_eq!(entry["properties"]["source"]["$ref"], "#/$defs/Attribution");
        let item = &entry["properties"]["value"];
        let line = types
            .lines()
            .find(|s| s.starts_with(&format!("export type {key} = ")))
            .unwrap();
        assert!(line.contains("readonly entered:"));
        assert_eq!(line.contains("readonly offered?:"), domain.offer.is_some());
        match domain.form {
            Form::Quantity => {
                closed(item, &["value", "unit"]);
                let amount = &item["properties"];
                assert_eq!(amount["value"], json!({"type":"number"}));
                let units = amount["unit"]["enum"].as_array().unwrap();
                assert!(!units.is_empty());
                assert!(units
                    .iter()
                    .all(|v| domain.accepts_unit(v.as_str().unwrap())));
                assert_eq!(item["x-dimensions"], json!(domain.of));
                assert_eq!(item.get("x-pressure-basis"), domain.basis.map(|b| json!(b)).as_ref());
                assert!(line.contains("readonly value: number"));
            }
            Form::Choice => assert_eq!(item["enum"], json!(domain.of)),
            Form::Digest => assert_eq!(
                item,
                &json!({"type":"string","pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64})
            ),
            Form::Unit => {
                let names=item["enum"].as_array().unwrap();
                assert!(!names.is_empty());
                assert!(names.iter().all(|unit|domain.accepts_unit(unit.as_str().unwrap())));
            }
            Form::RuleStatus => assert_eq!(item["enum"],json!(open_pipe_stress_canonical_json::document_validator::RULE_PACK_REDISTRIBUTION_STATUSES)),
            Form::Reference => {
                assert_eq!(item["type"], "string");
                assert_eq!(item["pattern"], defs["Record_project"]["properties"]["id"]["pattern"]);
                assert_eq!(item["x-record-kinds"], json!(domain.of));
            }
            Form::Text => assert_eq!(*item, json!({"type":"string","pattern":r"\S"})),
            Form::FileName => assert_eq!(item, &defs["Origin"]["oneOf"].as_array().unwrap().iter()
                .find(|origin| origin["properties"]["kind"]["const"] == "library").unwrap()["properties"]["file"]),
            Form::Flag => assert_eq!(*item, json!({"type":"boolean"})),
            form => {
                assert_eq!(item["type"], "array");
                assert_eq!(item["uniqueItems"], true);
                match form {
                    Form::Set => assert_eq!(item["items"]["enum"], json!(domain.of)),
                    Form::References => {
                        assert_eq!(item["items"]["pattern"], defs["Record_project"]["properties"]["id"]["pattern"]);
                        assert_eq!(item["items"]["x-record-kinds"], json!(domain.of))
                    }
                    _ => assert_eq!(item["items"], json!({"type":"string","pattern":r"\S"})),
                }
            }
        }
    }
    assert_eq!(
        names,
        BTreeSet::from([
            "Attribution",
            "AttributeKind",
            "Author",
            "Confirmation",
            "KeptAttribute",
            "ModelRecord",
            "Origin"
        ])
    );
    assert!(!types.contains("default"));
    assert!(!schema.to_string().contains("\"default\":"));
}

#[test]
fn the_window_marks_only_kept_values_and_follows_each_read_only_declaration() {
    let source = tool_schema();
    let types = window_types(&source);
    assert!(types.contains("export type Kept<T> = T & { readonly __kept?: unique symbol };"));
    assert!(types.contains("export type KeptAttribute = Kept<{"));
    let count = MODEL.records.values().filter(|r| r.kept).count();
    assert_eq!(types.matches("Kept<").count(), count + 2);
    let mut altered = source.clone();
    altered["$defs"]["KeptAttribute"]
        .as_object_mut()
        .unwrap()
        .remove("readOnly")
        .unwrap();
    let unmarked = window_types(&altered);
    assert_ne!(types, unmarked);
    assert!(unmarked.contains("export type KeptAttribute = {"));
    for (kind, layout) in &MODEL.records {
        if layout.kept {
            let mut altered = source.clone();
            altered["$defs"][format!("Record_{kind}")]["properties"]["kept"]["readOnly"] =
                json!(false);
            let unmarked = window_types(&altered);
            assert_ne!(types, unmarked);
            assert_eq!(unmarked.matches("Kept<").count(), count + 1);
        }
    }
}

#[test]
fn offers_attribution_and_import_custody_are_explicit() {
    let schema = tool_schema();
    let defs = &schema["$defs"];
    let variants = defs["Attribution"]["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 3);
    for (one, author, pending, confirmed) in [
        (&variants[0], "person", false, false),
        (&variants[1], "assistant", true, false),
        (&variants[2], "assistant", false, true),
    ] {
        let fields = &one["properties"];
        assert_eq!(fields["author"]["const"], author);
        assert_eq!(fields["pending"]["const"], pending);
        let origins = fields["origin"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["properties"]["kind"]["const"].as_str().unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(origins.contains("entered"), author == "person");
        assert_eq!(origins.contains("imported"), author == "person");
        assert_eq!(
            origins.contains("entered_by_assistant"),
            author == "assistant"
        );
        for shared in ["library", "proposed", "carried"] {
            assert!(origins.contains(shared));
        }
        assert_eq!(fields["note"], json!({"type":"string","pattern":r"\S"}));
        let library = fields["origin"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .find(|variant| variant["properties"]["kind"]["const"] == "library")
            .unwrap();
        let digest = &defs["Field_digest"]["properties"]["entered"]["properties"]["value"];
        assert_eq!(&library["properties"]["content_sha256"], digest);
        for key in ["version", "record"] {
            assert_eq!(library["properties"][key], fields["note"]);
        }
        let file = &defs["Field_file_name"]["properties"]["entered"]["properties"]["value"];
        assert_ne!(*file, fields["note"]);
        let origins = defs["Origin"]["oneOf"].as_array().unwrap();
        let named = |one: &&Value| one["properties"].get("file").is_some();
        let files: Vec<_> = origins.iter().filter(named).collect();
        assert_eq!(files.len(), 2);
        for origin in files {
            assert_eq!(origin["properties"]["file"], *file);
        }
        assert_eq!(defs["KeptAttribute"]["properties"]["file"], *file);
        assert_eq!(fields.get("confirmation").is_some(), confirmed);
        assert_eq!(
            one["required"]
                .as_array()
                .unwrap()
                .contains(&json!("confirmation")),
            confirmed
        );
    }
    assert_eq!(
        defs["Confirmation"]["properties"]["by"],
        json!({"const":"person"})
    );
    assert_eq!(defs["KeptAttribute"]["readOnly"], true);
    let bytes = &defs["KeptAttribute"]["properties"]["bytes"];
    assert_eq!(bytes["items"]["minimum"], 0);
    assert_eq!(bytes["items"]["maximum"], 255);
    assert_eq!(bytes["minItems"], 1);
    let offered = |kind: &str| &defs[format!("Field_{kind}")]["oneOf"][1]["properties"]["offered"];
    assert_eq!(*offered("response"), json!({"const":"as_designed"}));
    assert_eq!(
        offered("audit_length"),
        &defs["Field_length"]["properties"]["entered"]["properties"]["value"]
    );
    assert_eq!(
        offered("factor")["properties"]["value"]["enum"],
        json!([-1, 1])
    );
    assert_eq!(
        offered("category")["enum"],
        json!(["sustained", "operating", "expansion", "occasional", "test"])
    );
    assert_eq!(offered("node_number")["type"], "string");
    let types = window_types(&schema);
    assert!(types.contains("readonly bytes: ReadonlyArray<number>"));
    assert!(types.contains(r#"readonly by: "person""#));
    assert!(types.contains(r#"readonly author: "assistant""#));
    assert!(types.contains(r#"readonly pending: true"#));
    assert!(types.contains(r#"readonly offered: "as_designed""#));
    assert!(types.contains(r#"readonly offered?: { readonly unit: "1"; readonly value: -1 | 1 }"#));
    assert!(types.contains("readonly confirmation: Confirmation"));
}

fn reference_shape(value: &Value) -> Option<&'static str> {
    if value.get("x-record-kinds").is_some() {
        Some("scalar")
    } else if value["items"].get("x-record-kinds").is_some() {
        Some("list")
    } else {
        None
    }
}

// Why: Repeating the catalogue traversal could miss the same error on the offered side.
fn check_references(source: &str) {
    let (_, data) = source
        .trim_end()
        .strip_suffix(';')
        .unwrap()
        .split_once(" = ")
        .unwrap();
    let actual: Value = serde_json::from_str(data).unwrap();
    let schema = tool_schema();
    let defs = &schema["$defs"];
    let mut expected = Vec::new();
    for (record, node) in defs.as_object().unwrap() {
        let Some(kind) = record.strip_prefix("Record_") else {
            continue;
        };
        let fields = &node["properties"]["fields"]["properties"];
        for (field, link) in fields.as_object().unwrap() {
            let path = link["$ref"].as_str().unwrap().strip_prefix('#').unwrap();
            let domain = schema.pointer(path).unwrap();
            let entry = domain.pointer("/oneOf/0").unwrap_or(domain);
            let properties = &entry["properties"];
            let value = &properties["entered"]["properties"]["value"];
            let shape = reference_shape(value);
            if let Some(offer) = properties.get("offered") {
                assert_eq!(reference_shape(offer), shape, "{kind}.{field}");
            }
            if let Some(shape) = shape {
                expected.push(json!([kind, field, shape, properties.get("offered").is_some()]));
            }
        }
    }
    assert_eq!(actual, Value::Array(expected));
}

#[test]
fn command_reproduces_each_view_from_its_own_empty_directory() {
    let output = std::env::temp_dir().join(format!("model-projection-test-{}", std::process::id()));
    std::fs::create_dir(&output).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_project-model"))
            .args(args)
            .output()
            .unwrap()
    };
    let path = output.to_str().unwrap();
    for (args, reason) in [
        (vec![], "expected a projection"),
        (vec!["unknown", path], "unknown model projection"),
    ] {
        let result = run(&args);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(reason));
    }
    for (kind, file) in [
        ("model-types", "model.d.ts"),
        ("tool-schemas", "model.schema.json"),
    ] {
        assert_eq!(std::fs::read_dir(&output).unwrap().count(), 0);
        let result = run(&[kind, path]);
        assert!(result.status.success(), "{:?}", result.stderr);
        let contents = std::fs::read_to_string(output.join(file)).unwrap();
        if kind == "model-types" {
            assert_eq!(contents, window_types(&tool_schema()));
            let references = output.join("references.ts");
            check_references(&std::fs::read_to_string(&references).unwrap());
            std::fs::remove_file(references).unwrap();
        } else {
            assert_eq!(
                contents,
                serde_json::to_string_pretty(&tool_schema()).unwrap() + "\n"
            );
        }
        std::fs::remove_file(output.join(file)).unwrap();
    }
    std::fs::remove_dir(&output).unwrap();
}
