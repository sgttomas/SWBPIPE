//! Project the current session's assistant declarations and IF-02 field schemas onto the Engine.
use chirality_engine_core::api::{AppTool, ToolApproval, ToolNamespace};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const NAMESPACE: &str = "swbpipe";
// Why: The Engine takes 128 KiB of tools. What holds for every tool is said once, here.
pub const NAMESPACE_DESCRIPTION: &str = "SWBPIPE tools. A long answer comes in pages, as swbpipe_page \
    with text and next. While next is not null, call the same tool with only {\"next\": that cursor}. \
    Join the texts in order, then parse them.";
const MODEL: &str = include_str!("../generated/model/model.schema.json");

pub struct Catalog(pub(crate) ToolNamespace);

impl Catalog {
    pub fn from_descriptions(descriptions: BTreeMap<String, Value>) -> Result<Self, String> {
        Self::project(descriptions, MODEL)
    }

    fn project(descriptions: BTreeMap<String, Value>, schema: &str) -> Result<Self, String> {
        let model: Value = serde_json::from_str(schema).map_err(|e| e.to_string())?;
        let definitions = &model["$defs"];
        let mut tools = Vec::new();
        for (name, item) in descriptions {
            if item["name"] != name
                || !item["layers"]
                    .as_array()
                    .is_some_and(|layers| layers.iter().any(|l| l == "assistant"))
            {
                return Err("Expected an assistant capability".into());
            }
            let description = item["description"]
                .as_str()
                .ok_or("Missing capability description")?
                .to_owned();
            let mut input_schema = input(&item, definitions)?;
            compact_fields(&mut input_schema);
            tools.push(AppTool {
                name,
                description,
                input_schema,
                approval: ToolApproval::PreApproved,
            });
        }
        let namespace = ToolNamespace {
            name: NAMESPACE.into(),
            description: NAMESPACE_DESCRIPTION.into(),
            tools,
        };
        namespace.check().map_err(|e| e.to_string())?;
        Ok(Self(namespace))
    }

    pub fn declarations(&self) -> Value {
        let tools = self
            .0
            .tools
            .iter()
            .map(|tool| Offered {
                name: &tool.name,
                description: &tool.description,
                input_schema: &tool.input_schema,
            })
            .collect();
        serde_json::to_value(Offer { tools }).unwrap()
    }
}

#[derive(Serialize)]
struct Offer<'a> {
    tools: Vec<Offered<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offered<'a> {
    name: &'a str,
    description: &'a str,
    input_schema: &'a Value,
}

fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::Object(
        members
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn typed(kind: &str) -> Value {
    object([("type", kind.into())])
}

fn envelope(arguments: Value) -> Value {
    let version = object([
        ("type", "object".into()),
        (
            "properties",
            object([("model", typed("integer")), ("pack", typed("integer"))]),
        ),
        ("additionalProperties", false.into()),
    ]);
    let properties = object([
        ("id", typed("string")),
        ("request", typed("string")),
        ("expected", version),
        ("arguments", arguments),
        ("next", typed("string")),
    ]);
    let standard = object([("required", Value::from(["id", "request", "arguments"]))]);
    let page = object([
        ("required", Value::from(["next"])),
        ("maxProperties", 1.into()),
    ]);
    object([
        ("type", "object".into()),
        ("properties", properties),
        ("oneOf", Value::from([standard, page])),
        ("additionalProperties", false.into()),
    ])
}

fn input(item: &Value, model: &Value) -> Result<Value, String> {
    let mut defs = Map::new();
    let arguments = if let Some(fields) = item["arguments"].as_object() {
        let mut properties = Map::new();
        for (name, kind) in fields {
            let ty = match kind.as_str() {
                Some("text") => "string",
                Some("flag") => "boolean",
                Some(ty @ ("number" | "integer" | "array" | "object")) => ty,
                _ => return Err(format!("Unsupported tool parameter {name}")),
            };
            properties.insert(name.clone(), typed(ty));
        }
        object([
            ("type", "object".into()),
            ("properties", Value::Object(properties)),
            (
                "required",
                fields.keys().cloned().collect::<Vec<_>>().into(),
            ),
            ("additionalProperties", false.into()),
        ])
    } else {
        operation(item, model, &mut defs)?
    };
    let mut schema = envelope(arguments);
    if !defs.is_empty() {
        schema["$defs"] = Value::Object(defs);
    }
    Ok(schema)
}

const FIELDS: &str = "/properties/arguments/properties/values/properties";

type FieldUses = BTreeMap<String, Vec<String>>;

fn compact_fields(schema: &mut Value) {
    let uses = field_uses(schema);
    if uses.is_empty() {
        return;
    }
    // Why: Distinct domains may publish identical values. Compare every encoded keyword after domain checks.
    let mut first_domain = BTreeMap::new();
    let mut grouped = FieldUses::new();
    for (domain, names) in &uses {
        let shape = schema["$defs"][domain].to_string();
        let key = first_domain.entry(shape).or_insert_with(|| domain.clone());
        grouped
            .entry(key.clone())
            .or_default()
            .extend_from_slice(names);
    }
    let alternative = (grouped.len() < uses.len()).then(|| schema.clone());
    compact_domains(schema, uses);
    if let Some(mut combined) = alternative {
        compact_domains(&mut combined, grouped);
        // Why: A new definition may cost more than it saves or make later keys longer.
        if combined.to_string().len() < schema.to_string().len() {
            *schema = combined;
        }
    }
}

fn compact_domains(schema: &mut Value, mut shared: FieldUses) {
    inline_single_use_fields(schema, &mut shared);
    if shared.is_empty()
        || shared
            .keys()
            .enumerate()
            .any(|(i, domain)| format!("{i:x}").len() > domain.len())
    {
        return;
    }
    // Why: A fresh map lets a tool reuse a short key even when another domain had that name.
    let mut defs = Map::new();
    let mut remaining = std::mem::take(schema["$defs"].as_object_mut().unwrap());
    let fields = schema.pointer_mut(FIELDS).unwrap();
    for (domain, names) in shared {
        let shape = remaining.remove(&domain).unwrap();
        let key = format!("{:x}", defs.len());
        let reference = object([("$ref", format!("#/$defs/{key}").into())]);
        // Why: Both forms need one shape. Sharing also costs each reference, key, two quotes, colon and comma.
        let copies = names.len();
        let linked = copies * reference.to_string().len() + key.len() + 4;
        let rule = if shape.to_string().len() <= linked / (copies - 1) {
            shape
        } else {
            defs.insert(key, shape);
            reference
        };
        for name in names {
            fields[name] = rule.clone();
        }
    }
    if defs.is_empty() {
        schema.as_object_mut().unwrap().remove("$defs");
    } else {
        schema["$defs"] = Value::Object(defs);
    }
}

fn field_uses(schema: &Value) -> FieldUses {
    fn dollar_keys(value: &Value) -> usize {
        match value {
            Value::Object(map) => map
                .iter()
                .map(|(key, v)| usize::from(key.starts_with('$')) + dollar_keys(v))
                .sum(),
            Value::Array(items) => items.iter().map(dollar_keys).sum(),
            _ => 0,
        }
    }

    let Some(defs) = schema.get("$defs").and_then(Value::as_object) else {
        return FieldUses::new();
    };
    if !defs.iter().all(|(domain, shape)| {
        !domain.is_empty()
            && domain
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && shape.is_object()
    }) {
        return FieldUses::new();
    }
    let Some(fields) = schema.pointer(FIELDS).and_then(Value::as_object) else {
        return FieldUses::new();
    };
    let mut uses = FieldUses::new();
    for (name, rule) in fields {
        let Some(domain) = rule["$ref"]
            .as_str()
            .and_then(|r| r.strip_prefix("#/$defs/"))
        else {
            return FieldUses::new();
        };
        if rule.as_object().is_none_or(|r| r.len() != 1) || !defs.contains_key(domain) {
            return FieldUses::new();
        }
        uses.entry(domain.to_owned())
            .or_default()
            .push(name.clone());
    }
    // Why: Beyond the root $defs and checked $refs, another keyword could introduce a reference, anchor or scope.
    if uses.len() != defs.len() || dollar_keys(schema) != 1 + fields.len() {
        return FieldUses::new();
    }
    uses
}

fn inline_single_use_fields(schema: &mut Value, uses: &mut FieldUses) {
    if uses.is_empty() {
        return;
    }
    let mut remaining = std::mem::take(schema["$defs"].as_object_mut().unwrap());
    let fields = schema.pointer_mut(FIELDS).unwrap();
    uses.retain(|domain, names| {
        if let [name] = names.as_slice() {
            fields[name] = remaining.remove(domain).unwrap();
            return false;
        }
        true
    });
    if remaining.is_empty() {
        schema.as_object_mut().unwrap().remove("$defs");
    } else {
        schema["$defs"] = Value::Object(remaining);
    }
}

fn operation(item: &Value, model: &Value, defs: &mut Map<String, Value>) -> Result<Value, String> {
    let effect = item["operation"]
        .as_object()
        .ok_or("Missing operation declaration")?;
    let example = item["example"]
        .as_object()
        .ok_or("Missing operation example")?;
    let mut props = Map::new();
    for (key, value) in example {
        let ty = match value {
            Value::String(_) => "string",
            Value::Number(_) => "integer",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
            Value::Bool(_) => "boolean",
            Value::Null => continue,
        };
        props.insert(key.clone(), typed(ty));
    }
    let action = effect
        .get("action")
        .and_then(Value::as_str)
        .ok_or("Missing operation action")?;
    if ["create", "assign"].contains(&action) {
        props.insert(
            "carried".into(),
            object([
                ("type", "array".into()),
                ("items", typed("string")),
                ("uniqueItems", true.into()),
            ]),
        );
    }
    if action == "modify" {
        props.insert(
            "remove".into(),
            object([("type", "array".into()), ("items", typed("string"))]),
        );
    }
    let mut kinds = BTreeSet::new();
    match effect.get("record") {
        Some(Value::String(kind)) => {
            kinds.insert(kind.as_str());
        }
        Some(Value::Array(rows)) => kinds.extend(rows.iter().filter_map(Value::as_str)),
        Some(Value::Object(group)) => {
            kinds.insert(
                group
                    .get("default")
                    .and_then(Value::as_str)
                    .ok_or("Missing default record")?,
            );
            kinds.extend(
                group
                    .get("alternatives")
                    .and_then(Value::as_array)
                    .ok_or("Missing other records")?
                    .iter()
                    .filter_map(Value::as_str),
            );
        }
        _ => {}
    }
    if kinds.len() > 1 {
        props.insert(
            "record".into(),
            object([(
                "enum",
                Value::from(kinds.iter().copied().collect::<Vec<_>>()),
            )]),
        );
    }
    if props.contains_key("values") && !kinds.is_empty() {
        let mut fields = Map::new();
        for kind in kinds {
            let record = &model[format!("Record_{kind}")];
            let declarations = record["properties"]["fields"]["properties"]
                .as_object()
                .ok_or_else(|| format!("Missing model schema for {kind}"))?;
            for (name, reference) in declarations {
                if effect
                    .get("fields")
                    .and_then(Value::as_array)
                    .is_some_and(|keys| !keys.iter().any(|key| key == name))
                {
                    continue;
                }
                let domain = reference["$ref"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("#/$defs/Field_"))
                    .ok_or("Missing model field reference")?;
                let field = &model[format!("Field_{domain}")];
                let entered = field["oneOf"]
                    .as_array()
                    .and_then(|forms| {
                        forms
                            .iter()
                            .find(|form| form["properties"].get("entered").is_some())
                    })
                    .unwrap_or(field);
                let shape = &entered["properties"]["entered"]["properties"]["value"];
                if !shape.is_object() {
                    return Err(format!("Missing model field schema for {domain}"));
                }
                defs.entry(domain).or_insert_with(|| shape.clone());
                let rule = object([("$ref", format!("#/$defs/{domain}").into())]);
                if fields.get(name).is_some_and(|earlier| earlier != &rule) {
                    return Err(format!("Inconsistent input domains for {name}"));
                }
                fields.insert(name.clone(), rule);
            }
        }
        props.insert(
            "values".into(),
            object([
                ("type", "object".into()),
                ("properties", Value::Object(fields)),
            ]),
        );
    }
    if let Some(marker) = effect.get("unanswered") {
        let field = marker
            .as_str()
            .ok_or("Expected a field name for unanswered")?;
        if action != "create"
            || field.trim().is_empty()
            || !effect
                .get("fields")
                .and_then(Value::as_array)
                .is_some_and(|keys| keys.contains(marker))
            || !props
                .get("values")
                .is_some_and(|values| values["properties"].get(field).is_some())
        {
            return Err("Only a declared creation field can be left unanswered".into());
        }
        props.insert(
            "unanswered".into(),
            object([("type", "string".into()), ("const", marker.clone())]),
        );
    } else if props.contains_key("unanswered") {
        return Err("Undeclared unanswered field in example".into());
    }
    Ok(object([
        ("type", "object".into()),
        ("properties", Value::Object(props)),
        ("examples", Value::from([item["example"].clone()])),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn resolved(mut schema: Value) -> Value {
        let defs = schema
            .as_object_mut()
            .unwrap()
            .remove("$defs")
            .unwrap_or_default();
        if let Some(fields) =
            schema.pointer_mut("/properties/arguments/properties/values/properties")
        {
            for rule in fields.as_object_mut().unwrap().values_mut() {
                if let Some(reference) = rule["$ref"].as_str() {
                    let domain = reference.strip_prefix("#/$defs/").unwrap();
                    assert_eq!(rule, &json!({"$ref":reference}));
                    *rule = defs.get(domain).unwrap().clone();
                }
            }
        }
        schema
    }

    #[test]
    fn the_complete_offer_matches_the_named_schemas_after_resolution() {
        let entries = swbpipe_app::Capabilities::installed()
            .unwrap()
            .descriptions(swbpipe_app::Layer::Assistant);
        let model: Value = serde_json::from_str(MODEL).unwrap();
        let offer = Catalog::from_descriptions(entries.clone()).unwrap();
        assert_eq!(offer.0.tools.len(), entries.len());
        for (tool, (name, item)) in offer.0.tools.into_iter().zip(entries) {
            assert_eq!(tool.name, name);
            assert_eq!(item["description"], tool.description);
            let named = input(&item, &model["$defs"]).unwrap();
            let mut previous = named.clone();
            let mut uses = field_uses(&previous);
            inline_single_use_fields(&mut previous, &mut uses);
            assert!(
                tool.input_schema.to_string().len() <= previous.to_string().len(),
                "{name}"
            );
            let mut separate = named.clone();
            compact_domains(&mut separate, field_uses(&named));
            assert!(
                tool.input_schema.to_string().len() <= separate.to_string().len(),
                "{name}"
            );
            assert_eq!(
                resolved(tool.input_schema).to_string(),
                resolved(named).to_string(),
                "{name}"
            );
        }
    }

    #[test]
    fn a_full_offer_still_fits_with_the_three_preparation_extensions() {
        // Why: The 114-tool offer fit alone but exceeded the bridge limit with the file controls.
        let mut entries = BTreeMap::new();
        for i in 0..114 {
            let name = format!("fixture_{i:03}");
            entries.insert(name.clone(), json!({
                "name":name, "description":"Enter a point in the open model.", "layers":["assistant"],
                "operation":{"action":"create","record":"node","fields":["x","y","number","source_frame"]},
                "example":{"values":{}}
            }));
        }
        check_preparation_extensions(entries, 117);
    }

    #[test]
    fn repeated_coordinate_and_label_fields_fit_with_the_preparation_extensions() {
        // Why: Every domain is shared here, so moving single-use fields cannot make room for the controls.
        let mut entries = BTreeMap::new();
        for i in 0..108 {
            let name = format!("add_point_{i:03}");
            entries.insert(name.clone(), json!({
                "name":name, "description":"Create a node at the entered coordinates.", "layers":["assistant"],
                "operation":{"action":"create","record":"node","fields":["x","y","z","name","notes"]},
                "example":{"target":format!("point_{i:03}"),"position":0,"values":{
                    "x":{"value":i+1,"unit":"m"},"y":{"value":0,"unit":"mm"},"z":{"value":0,"unit":"in"}
                }}
            }));
        }
        check_preparation_extensions(entries, 111);
    }

    fn check_preparation_extensions(mut entries: BTreeMap<String, Value>, expected: usize) {
        for name in ["prepare_print", "prepare_export", "prepare_save"] {
            entries.insert(
                name.to_owned(),
                json!({
                    "name":name, "description":"An invented capability supplied by the host.",
                    "layers":["assistant"], "arguments":{}
                }),
            );
        }
        let model: Value = serde_json::from_str(MODEL).unwrap();
        let offer = Catalog::from_descriptions(entries.clone()).unwrap();
        let mut named = offer.declarations();
        for (tool, item) in named["tools"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(entries.values())
        {
            tool["inputSchema"] = input(item, &model["$defs"]).unwrap();
        }
        let published = offer.declarations();
        assert_eq!(published["tools"].as_array().unwrap().len(), expected);
        assert!(serde_json::to_vec(&named).unwrap().len() > crate::protocol::CATALOG_BYTES);
        let bytes = serde_json::to_vec(&published).unwrap().len();
        assert!(
            bytes <= crate::protocol::CATALOG_BYTES,
            "{bytes} bytes for {expected} tools"
        );
    }

    #[test]
    fn compact_keys_keep_shared_metadata_distinct_and_inline_small_shapes() {
        let mut schema = envelope(json!({"properties":{"values":{"properties":{
            "x":{"$ref":"#/$defs/1"},"y":{"$ref":"#/$defs/1"},
            "p":{"$ref":"#/$defs/pressure"},"q":{"$ref":"#/$defs/pressure"},
            "a":{"$ref":"#/$defs/switch"},"b":{"$ref":"#/$defs/switch"},
            "r":{"$ref":"#/$defs/text"},"s":{"$ref":"#/$defs/text"},"t":{"$ref":"#/$defs/text"}
        }}}}));
        schema["$defs"] = json!({
            "1":{"type":"number","x-dimensions":["length"],"description":"Measured distance"},
            "pressure":{"type":"number","x-dimensions":["pressure"],"description":"Gauge pressure"},
            "switch":{"type":"boolean"},
            "text":{"pattern":"\\S","type":"string"}
        });
        let original = schema.clone();
        compact_fields(&mut schema);
        let fields = schema.pointer(FIELDS).unwrap();
        assert_eq!(schema["$defs"].as_object().unwrap().len(), 3);
        // Why: With the escaped pattern, three inline copies would cost one byte more than sharing.
        assert_eq!(fields["r"]["$ref"], "#/$defs/2");
        assert_eq!(fields["x"], fields["y"]);
        assert_eq!(fields["p"], fields["q"]);
        assert_eq!(fields["x"]["$ref"], "#/$defs/0");
        assert_eq!(fields["p"]["$ref"], "#/$defs/1");
        assert_eq!(fields["a"], typed("boolean"));
        assert_eq!(fields["a"], fields["b"]);
        assert!(schema.to_string().len() < original.to_string().len());
        assert_eq!(resolved(schema), resolved(original));
    }

    fn endpoints(from: Value, to: Value) -> Value {
        let mut schema = envelope(json!({"properties":{"values":{"properties":{
            "start":{"$ref":"#/$defs/from"},"end":{"$ref":"#/$defs/to"}
        }}}}));
        schema["$defs"] = json!({"from":from,"to":to});
        schema
    }

    #[test]
    fn equal_inline_and_shared_shapes_use_one_local_definition() {
        let list = json!({"type":"array","items":{"type":"string","x-record-kinds":["point"]}});
        let mut schema = endpoints(list.clone(), list);
        for extra in [None, Some("from"), Some("to")] {
            if let Some(domain) = extra {
                schema.pointer_mut(FIELDS).unwrap()[domain] =
                    json!({"$ref":format!("#/$defs/{domain}")});
            }
            let mut offer = schema.clone();
            compact_fields(&mut offer);
            let fields = offer.pointer(FIELDS).unwrap().as_object().unwrap();
            assert_eq!(
                offer.get("$defs").and_then(Value::as_object).map(Map::len),
                Some(1)
            );
            assert!(fields.values().all(|rule| rule == &fields["start"]));
            assert!(offer.to_string().len() < schema.to_string().len());
            assert_eq!(
                resolved(offer).to_string(),
                resolved(schema.clone()).to_string()
            );
        }
    }

    #[test]
    fn sharing_requires_identical_bytes_and_a_smaller_complete_schema() {
        let label = json!({"type":"string","pattern":"\\S"});
        let mut small = endpoints(label.clone(), label);
        // Why: Three references save one byte before accounting for the new definitions object.
        small.pointer_mut(FIELDS).unwrap()["other"] = json!({"$ref":"#/$defs/to"});
        let inline = resolved(small.clone());
        compact_fields(&mut small);
        assert_eq!(small, inline);

        let length = json!({"type":"number","x-dimensions":["length"],"default":0.0});
        for changed in [
            json!({"type":"number","x-dimensions":["length"],"default":-0.0}),
            json!({"type":"number","x-dimensions":["area"],"default":0.0}),
        ] {
            let mut schema = endpoints(length.clone(), changed);
            let original = resolved(schema.clone());
            compact_fields(&mut schema);
            assert_eq!(schema.to_string(), original.to_string());
        }
        for unsafe_shape in [
            json!({"items":{"$id":"relative","type":"string"}}),
            json!({"items":{"$ref":"#/$defs/from"}}),
        ] {
            let mut schema = endpoints(unsafe_shape.clone(), unsafe_shape);
            let original = schema.clone();
            compact_fields(&mut schema);
            assert_eq!(schema, original);
        }
    }

    #[test]
    fn widening_a_short_key_cannot_grow_the_offer() {
        let mut fields = Map::new();
        let mut defs = Map::new();
        for key in 'a'..='q' {
            let reference = json!({"$ref":format!("#/$defs/{key}")});
            fields.insert(format!("start_{key}"), reference.clone());
            fields.insert(format!("end_{key}"), reference);
            defs.insert(
                key.to_string(),
                json!({"type":"number","description":format!("Distance along {key}")}),
            );
        }
        let mut schema = envelope(json!({"properties":{"values":{"properties":fields}}}));
        schema["$defs"] = Value::Object(defs);
        let original = schema.clone();
        compact_fields(&mut schema);
        assert!(schema.to_string().len() <= original.to_string().len());
        assert_eq!(resolved(schema), resolved(original));
    }

    #[test]
    fn only_plain_unshared_domains_move() {
        let item =
            json!({"operation":{"action":"create","record":"point"},"example":{"values":{}}});
        let model = json!({
            "Record_point":{"properties":{"fields":{"properties":{
                "name":{"$ref":"#/$defs/Field_label"},
                "x":{"$ref":"#/$defs/Field_length"},
                "y":{"$ref":"#/$defs/Field_length"}
            }}}},
            "Field_label":{"properties":{"entered":{"properties":{"value":{"type":"string"}}}}},
            "Field_length":{"properties":{"entered":{"properties":{"value":{"type":"number"}}}}}
        });
        let mut schema = input(&item, &model).unwrap();
        let mut uses = field_uses(&schema);
        inline_single_use_fields(&mut schema, &mut uses);
        assert_eq!(schema["$defs"], json!({"length":{"type":"number"}}));
        assert_eq!(
            schema["properties"]["arguments"]["properties"]["values"]["properties"],
            json!({"name":{"type":"string"},"x":{"$ref":"#/$defs/length"},"y":{"$ref":"#/$defs/length"}})
        );

        let original = input(&item, &model).unwrap();
        let mut compact = original.clone();
        compact_fields(&mut compact);
        assert!(compact.get("$defs").is_none());
        assert_eq!(resolved(compact), resolved(original.clone()));

        let unchanged = |mut candidate: Value| {
            let before = candidate.clone();
            let mut uses = field_uses(&candidate);
            inline_single_use_fields(&mut candidate, &mut uses);
            assert_eq!(candidate, before);
            compact_fields(&mut candidate);
            assert_eq!(candidate, before);
        };
        let mut unused = original.clone();
        unused["$defs"]["spare"] = typed("number");
        unchanged(unused);
        let mut invalid = original.clone();
        invalid["$defs"]["length"] = Value::Null;
        unchanged(invalid);
        let mut missing = original.clone();
        missing["properties"]["arguments"] = json!({});
        unchanged(missing);
        let mut linked = original.clone();
        linked["properties"]["other"] = json!({"items":{"$ref":"#/$defs/label"}});
        unchanged(linked);
        for rule in [
            json!({"type":"number"}),
            json!({"$ref":"external#/$defs/length"}),
            json!({"$ref":"#/$defs/unknown"}),
            json!({"$ref":"#/$defs/length","title":"retain"}),
        ] {
            let mut candidate = original.clone();
            candidate["properties"]["arguments"]["properties"]["values"]["properties"]["x"] = rule;
            unchanged(candidate);
        }
        for shape in [
            json!({"items":{"$ref":"#/$defs/label"}}),
            json!({"anyOf":[{"$ref":"#/$defs/absent"}]}),
            json!({"$anchor":"here"}),
            json!({"$id":"nested"}),
            json!({"$dynamicRef":"#here"}),
            json!({"$dynamicAnchor":"here"}),
            json!({"items":[{"$schema":"other"}]}),
            json!({"$unknown":"future"}),
        ] {
            for domain in ["Field_length", "Field_label"] {
                let mut modified = model.clone();
                modified[domain]["properties"]["entered"]["properties"]["value"] = shape.clone();
                unchanged(input(&item, &modified).unwrap());
            }
        }
        for domain in ["", "a/b", "a~1b", "%6cabel"] {
            let mut candidate = original.clone();
            candidate["$defs"][domain] = json!({"type":"string"});
            candidate["properties"]["arguments"]["properties"]["values"]["properties"]["x"] =
                json!({"$ref":format!("#/$defs/{domain}")});
            unchanged(candidate);
        }
    }

    #[test]
    fn unlisted_layers_bad_names_and_unreadable_inputs_are_refused_before_startup() {
        let description = json!({"name":"fixture","description":"Short example","layers":["assistant"],"arguments":{}});
        let list = |item| BTreeMap::from([("fixture".to_owned(), item)]);
        let err = |item| Catalog::from_descriptions(list(item)).err().unwrap();
        assert!(Catalog::project(list(description.clone()), "{").is_err());
        assert!(
            Catalog::from_descriptions(BTreeMap::new())
                .err()
                .unwrap()
                .contains("at least one")
        );
        for (key, bad) in [
            ("name", json!("wrong")),
            ("layers", json!(["window"])),
            ("layers", Value::Null),
        ] {
            let mut invalid = description.clone();
            invalid[key] = bad;
            assert_eq!(err(invalid), "Expected an assistant capability");
        }
        let mut invalid = description.clone();
        invalid["description"] = Value::Null;
        assert_eq!(err(invalid), "Missing capability description");
        invalid = description;
        invalid["arguments"] = json!({"destination":"path"});
        assert_eq!(
            err(invalid.clone()),
            "Unsupported tool parameter destination"
        );
        invalid["arguments"] = json!({"valve":"flag","count":"integer","size":"number","values":"array","body":"object"});
        let declared: Vec<_> = invalid["arguments"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let offer = Catalog::from_descriptions(list(invalid)).unwrap();
        let tool = &offer.declarations()["tools"][0];
        assert_eq!(tool["name"], "fixture");
        assert_eq!(tool["description"], "Short example");
        let parameters = &tool["inputSchema"]["properties"]["arguments"];
        assert_eq!(parameters["additionalProperties"], false);
        assert_eq!(parameters["required"], json!(declared));
        assert_eq!(parameters["properties"]["valve"]["type"], "boolean");
        assert_eq!(parameters["properties"]["count"]["type"], "integer");
    }

    #[test]
    fn unanswered_requires_a_declared_creation_field() {
        let model: Value = serde_json::from_str(MODEL).unwrap();
        let item = json!({
            "operation":{"action":"create","record":"support_choice",
                "fields":["behaviour"],"unanswered":"behaviour"},
            "example":{"values":{}}
        });
        let project = |item: &Value| input(item, &model["$defs"]);
        let schema = project(&item).unwrap();
        assert_eq!(
            schema["properties"]["arguments"]["properties"]["unanswered"],
            json!({"type":"string","const":"behaviour"})
        );
        for (key, value) in [
            ("action", json!("assign")),
            ("fields", json!(["case"])),
            ("fields", Value::Null),
            ("record", json!("node")),
            ("unanswered", json!("")),
            ("unanswered", json!(true)),
        ] {
            let mut bad = item.clone();
            bad["operation"][key] = value;
            assert!(project(&bad).is_err(), "{bad}");
        }
        let mut undeclared = item;
        undeclared["operation"]
            .as_object_mut()
            .unwrap()
            .remove("unanswered");
        undeclared["example"]["unanswered"] = json!("behaviour");
        assert!(project(&undeclared).is_err());
    }

    #[test]
    fn only_resolved_if_02_fields_enter_the_schema() {
        let example = json!({"values":{},"names":["branch"],"use":true,"load":null});
        let item =
            |record| json!({"operation":{"action":"create","record":record},"example":example});
        for (invalid, reason) in [
            (json!({}), "Missing operation declaration"),
            (json!({"operation":{}}), "Missing operation example"),
            (
                json!({"operation":{},"example":{}}),
                "Missing operation action",
            ),
            (item(json!({})), "Missing default record"),
            (item(json!({"default":"joint"})), "Missing other records"),
            (item(json!("joint")), "Missing model schema for joint"),
        ] {
            assert_eq!(input(&invalid, &json!({})).unwrap_err(), reason);
        }
        let mut model = json!({"Record_joint":{"properties":{"fields":{"properties":{"x":{}}}}}});
        let operation = item(json!("joint"));
        assert_eq!(
            input(&operation, &model).unwrap_err(),
            "Missing model field reference"
        );
        model["Record_joint"]["properties"]["fields"]["properties"]["x"] =
            json!({"$ref":"#/$defs/Field_input"});
        assert_eq!(
            input(&operation, &model).unwrap_err(),
            "Missing model field schema for input"
        );
        let entry = json!({"properties":{"entered":{"properties":{"value":{"type":"number"}}}}});
        model["Field_input"] = entry.clone();
        let schema = input(&operation, &model).unwrap();
        assert_eq!(schema["$defs"]["input"], json!({"type":"number"}));
        let args = &schema["properties"]["arguments"]["properties"];
        assert_eq!(args["names"]["type"], "array");
        assert_eq!(args["use"]["type"], "boolean");
        assert!(args.get("load").is_none());
        assert_eq!(args["values"]["properties"]["x"]["$ref"], "#/$defs/input");
        model["Record_rest"] = model["Record_joint"].clone();
        model["Record_rest"]["properties"]["fields"]["properties"]["x"] =
            json!({"$ref":"#/$defs/Field_other"});
        model["Field_other"] = entry;
        assert_eq!(
            input(&item(json!(["joint", "rest"])), &model).unwrap_err(),
            "Inconsistent input domains for x"
        );
    }
}
