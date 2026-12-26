//! Generate the tool schema first. The window receives the types of those same records.
use super::definition::{Domain, Form, Offer, MODEL};
use super::{map, value, Attribution, KeptAttribute};
use crate::document_validator::BLANK;
use open_pipe_stress_units::catalog_definitions;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

fn reference(name: &str) -> Value {
    map([("$ref", value(format!("#/$defs/{name}")))])
}
fn constant(token: impl Serialize) -> Value {
    map([("const", value(token))])
}
fn variants(items: impl IntoIterator<Item = Value>) -> Value {
    map([("oneOf", Value::Array(items.into_iter().collect()))])
}
fn string() -> Value {
    map([("type", value("string")), ("pattern", value(r"\S"))])
}
fn file() -> Value {
    let escaped = |one: char| format!(r"\u{:04x}", one as u32);
    let blank: String = BLANK
        .iter()
        .map(|(from, to)| match from == to {
            true => escaped(*from),
            false => format!("{}-{}", escaped(*from), escaped(*to)),
        })
        .collect();
    map([
        ("type", value("string")),
        (
            "pattern",
            value(format!(
                r"^(?![{blank}]*\.{{0,2}}[{blank}]*(?![\s\S]))[^/\\]+(?![\s\S])"
            )),
        ),
    ])
}
fn identity() -> Value {
    // Why: The final lookahead excludes even a trailing line break in a JSON identity.
    map([
        ("type", value("string")),
        ("pattern", value(r"^\S(?:[\s\S]*\S)?(?![\s\S])")),
    ])
}
fn target(domain: &Domain) -> Value {
    let mut shape = identity();
    shape["x-record-kinds"] = value(&domain.of);
    shape
}
pub(super) fn source_id(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    identity().try_into().unwrap()
}
fn digest() -> Value {
    map([
        ("type", value("string")),
        ("pattern", value("^[0-9a-f]{64}$")),
        ("minLength", value(64)),
        ("maxLength", value(64)),
    ])
}
pub(super) fn source_text(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    string().try_into().unwrap()
}
pub(super) fn source_file(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    file().try_into().unwrap()
}
pub(super) fn source_digest(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    digest().try_into().unwrap()
}
fn array(item: Value) -> Value {
    map([("type", value("array")), ("items", item)])
}
fn object(properties: Value, required: &[&str]) -> Value {
    map([
        ("type", value("object")),
        ("additionalProperties", value(false)),
        ("properties", properties),
        ("required", value(required)),
    ])
}
fn choices(options: impl Serialize) -> Value {
    map([("enum", value(options))])
}

fn value_schema(domain: &Domain) -> Value {
    match domain.form {
        Form::Text => string(),
        Form::FileName => file(),
        Form::Flag => map([("type", value("boolean"))]),
        Form::Reference => target(domain),
        Form::RuleStatus => choices(crate::document_validator::RULE_PACK_REDISTRIBUTION_STATUSES),
        Form::Digest => digest(),
        Form::Quantity | Form::Unit => {
            let symbols: BTreeSet<&str> = catalog_definitions()
                .map(|u| u.symbol)
                .chain(["C"])
                .filter(|symbol| domain.accepts_unit(symbol))
                .collect();
            if domain.form == Form::Unit {
                return choices(symbols);
            }
            let mut data = object(
                map([
                    ("value", map([("type", value("number"))])),
                    ("unit", choices(symbols)),
                ]),
                &["value", "unit"],
            );
            data["x-dimensions"] = value(&domain.of);
            if let Some(basis) = domain.basis {
                data["x-pressure-basis"] = value(basis);
            }
            data
        }
        Form::Choice => choices(&domain.of),
        Form::Texts | Form::Set | Form::References => {
            let items = if domain.form == Form::Set {
                choices(&domain.of)
            } else if domain.form == Form::References {
                target(domain)
            } else {
                string()
            };
            let mut data = array(items);
            data["uniqueItems"] = value(true);
            data
        }
    }
}

fn field_schema(domain: &Domain) -> Value {
    let item = value_schema(domain);
    let entry = object(
        map([
            ("source", reference("Attribution")),
            ("value", item.clone()),
        ]),
        &["value", "source"],
    );
    let mut given = object(map([("entered", entry)]), &["entered"]);
    let Some(offer) = domain.offer else {
        return given;
    };
    let offered = match offer {
        Offer::NextNumber | Offer::AuditLength | Offer::OccasionalLoads => item,
        Offer::AsDesigned => constant("as_designed"),
        Offer::ProposedCategory => {
            choices(["sustained", "operating", "expansion", "occasional", "test"])
        }
        Offer::ProposedFactor => {
            let mut factor = item;
            factor["properties"]["value"] = choices([-1, 1]);
            factor
        }
    };
    given["properties"]["offered"] = offered.clone();
    variants([given, object(map([("offered", offered)]), &["offered"])])
}

fn origins(defs: &Map<String, Value>, assistant: bool) -> Value {
    let choices = defs["Origin"]["oneOf"].as_array().unwrap();
    variants(
        choices
            .iter()
            .filter(|item| {
                let name = &item["properties"]["kind"]["const"];
                if assistant {
                    name != "imported" && name != "entered"
                } else {
                    name != "entered_by_assistant"
                }
            })
            .cloned(),
    )
}

fn sources(defs: &mut Map<String, Value>) {
    let base = &defs["Attribution"];
    let direct = origins(defs, false);
    let applied = origins(defs, true);
    let mut pending = base.clone();
    pending["properties"]
        .as_object_mut()
        .unwrap()
        .remove("confirmation");
    pending["properties"]["author"] = constant("assistant");
    pending["properties"]["pending"] = constant(true);
    let mut person = pending.clone();
    person["properties"]["author"] = constant("person");
    person["properties"]["pending"] = constant(false);
    let mut confirmed = base.clone();
    person["properties"]["origin"] = direct;
    pending["properties"]["origin"] = applied.clone();
    confirmed["properties"]["origin"] = applied;
    confirmed["properties"]["author"] = constant("assistant");
    confirmed["properties"]["pending"] = constant(false);
    confirmed["required"]
        .as_array_mut()
        .unwrap()
        .push(value("confirmation"));
    defs.insert(
        "Attribution".to_owned(),
        variants([person, pending, confirmed]),
    );
    defs.get_mut("Confirmation").unwrap()["properties"]["by"] = constant("person");
    let kept = defs.get_mut("KeptAttribute").unwrap();
    kept["readOnly"] = value(true);
    kept["properties"]["bytes"]["minItems"] = value(1);
}

/// Closed structural schema. Reference resolution and cross-record rules run in the validator.
pub fn tool_schema() -> Value {
    let mut generator = schemars::SchemaGenerator::default();
    generator.subschema_for::<Attribution>();
    generator.subschema_for::<KeptAttribute>();
    let mut defs = std::mem::take(generator.definitions_mut());
    sources(&mut defs);
    for (name, domain) in &MODEL.types {
        defs.insert(format!("Field_{name}"), field_schema(domain));
    }
    let mut records = Vec::new();
    for (name, kind) in &MODEL.records {
        let properties = kind
            .fields
            .iter()
            .map(|(key, ty)| (key.clone(), reference(&format!("Field_{ty}"))))
            .collect();
        let mut shape = object(
            map([
                ("id", identity()),
                ("kind", constant(name)),
                ("source", reference("Attribution")),
                ("fields", object(Value::Object(properties), &[])),
            ]),
            &["id", "kind", "source", "fields"],
        );
        if kind.kept {
            let mut kept = array(reference("KeptAttribute"));
            kept["readOnly"] = value(true);
            shape["properties"]["kept"] = kept;
        }
        let label = format!("Record_{name}");
        if name != "project" {
            records.push(reference(&label));
        }
        defs.insert(label, shape);
    }
    defs.insert("ModelRecord".to_owned(), variants(records));
    let mut schema = object(
        map([
            ("schema_version", constant(&MODEL.version)),
            ("project", reference("Record_project")),
            ("records", array(reference("ModelRecord"))),
        ]),
        &["schema_version", "project", "records"],
    );
    schema["$schema"] = value("https://json-schema.org/draft/2020-12/schema");
    schema["$defs"] = Value::Object(defs);
    schema
}

fn union(items: &Value, render: fn(&Value) -> String) -> String {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(render)
        .collect::<Vec<_>>()
        .join(" | ")
}
fn type_name(node: &Value) -> String {
    let shape = structural_type(node);
    if node["readOnly"] == true {
        format!("Kept<{shape}>")
    } else {
        shape
    }
}

fn structural_type(node: &Value) -> String {
    if let Some(link) = node["$ref"].as_str() {
        return link.strip_prefix("#/$defs/").unwrap().to_owned();
    }
    if let Some(literal) = node.get("const") {
        return literal.to_string();
    }
    if let Some(options) = node.get("enum") {
        return union(options, Value::to_string);
    }
    if let Some(alternatives) = node.get("oneOf") {
        return union(alternatives, type_name);
    }
    match node["type"].as_str().unwrap() {
        "array" => format!("ReadonlyArray<{}>", type_name(&node["items"])),
        "integer" | "number" => "number".to_owned(),
        "object" => {
            let required = node["required"].as_array().unwrap();
            let fields = node["properties"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(name, field)| {
                    let optional = if required.iter().any(|key| key == name) {
                        ""
                    } else {
                        "?"
                    };
                    format!("readonly {name}{optional}: {}", type_name(field))
                })
                .collect::<Vec<_>>();
            format!("{{ {} }}", fields.join("; "))
        }
        scalar => scalar.to_owned(),
    }
}

/// Type declarations contain no executable code or imports from other product parts.
pub fn window_types(schema: &Value) -> String {
    // Why: Readonly snapshots are universal. The kept mark additionally rules out an edit by operation.
    let mut output =
        String::from("export type Kept<T> = T & { readonly __kept?: unique symbol };\n");
    for (name, definition) in schema["$defs"].as_object().unwrap() {
        output.push_str(&format!(
            "export type {name} = {};\n",
            type_name(definition)
        ));
    }
    output.push_str(&format!("export type Model = {};\n", type_name(schema)));
    output
}
