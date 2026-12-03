//! SWBPIPE's embedded capability contract. Callers must admit and reserve
//! resources for untrusted bytes before constructing a `Value`. JSON numeric
//! tokens may round when materialized as binary64; the caller must also check
//! their exact lexical values against integer and boundary constraints before
//! materialization. This module validates the resulting value structure only;
//! session binding and operation semantics belong to the dispatcher and the
//! native operation engine.

use serde_json::{json, Map, Number, Value};
use std::collections::{HashMap, HashSet};

pub const NAMESPACE: &str = "swbpipe";
pub const NAMESPACE_DESCRIPTION: &str = "SWBPIPE tools.";

// The one runtime catalog (DEL-16-06 governs its requirements); the registered
// check tools/agent_catalog_resource.py binds its bytes to the host-witness pin.
const SOURCE: &str = include_str!("../../resources/agent-capability-catalog.json");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Summary,
    Nodes,
    ReadRecords,
    ProposeOperations,
    ObserveProposal,
    Solve,
    ReadResults,
}

impl Tool {
    pub const ALL: [Self; 7] = [
        Self::Summary,
        Self::Nodes,
        Self::ReadRecords,
        Self::ProposeOperations,
        Self::ObserveProposal,
        Self::Solve,
        Self::ReadResults,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Summary => "swbpipe_read_model_summary",
            Self::Nodes => "swbpipe_read_nodes",
            Self::ReadRecords => "swbpipe_read_records",
            Self::ProposeOperations => "swbpipe_propose_operations",
            Self::ObserveProposal => "swbpipe_observe_proposal",
            Self::Solve => "swbpipe_solve",
            Self::ReadResults => "swbpipe_read_results",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Read,
    ProposalOnly,
    Solve,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    pub argument_bytes: u64,
    pub result_bytes: u64,
    pub page_rows: u64,
    pub pending_calls: u64,
    pub proposal_operations: u64,
}

/// Bounded diagnostic: neither catalog data nor caller-supplied values are echoed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Error(&'static str);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Error {}

struct Descriptor {
    description: String,
    effect: Effect,
    input: Value,
    output: Value,
}
/// One admitted native discriminator row. The declared schema closes the
/// change kinds and field paths; these rows admit only their listed
/// combinations, with no prompt cost.
struct Admitted {
    operation_kind: String,
    object_type: String,
    change_kind: String,
    field_paths: Vec<String>,
}
pub struct Catalog {
    limits: Limits,
    tools: HashMap<&'static str, Descriptor>,
    admitted: Vec<Admitted>,
}

impl Catalog {
    pub fn load() -> Result<Self, Error> {
        Self::from_source(SOURCE)
    }

    fn from_source(source: &str) -> Result<Self, Error> {
        let root: Value =
            serde_json::from_str(source).map_err(|_| Error("invalid catalog JSON"))?;
        if root.get("catalogVersion").and_then(Value::as_str) != Some("swbpipe-catalog/5")
            || root.get("schemaDialect").and_then(Value::as_str)
                != Some("https://json-schema.org/draft/2020-12/schema")
        {
            return Err(Error("unsupported catalog version or dialect"));
        }
        let defs = root
            .get("definitions")
            .and_then(Value::as_object)
            .ok_or(Error("invalid catalog definitions"))?;
        // Check even unreferenced definitions, so later use cannot reveal a silently
        // ignored assertion or a broken/cyclic reference.
        for schema in defs.values() {
            expand(schema, defs, &mut Vec::new())?;
        }
        let limit = root
            .get("limits")
            .and_then(Value::as_object)
            .ok_or(Error("invalid catalog limits"))?;
        let get_limit = |key: &str| -> Result<u64, Error> {
            limit
                .get(key)
                .and_then(Value::as_u64)
                .filter(|n| *n > 0)
                .ok_or(Error("invalid catalog limit"))
        };
        let limits = Limits {
            argument_bytes: get_limit("argumentBytes")?,
            result_bytes: get_limit("resultBytes")?,
            page_rows: get_limit("pageRows")?,
            pending_calls: get_limit("pendingCalls")?,
            proposal_operations: get_limit("proposalOperations")?,
        };
        let entries = root
            .get("tools")
            .and_then(Value::as_array)
            .ok_or(Error("invalid catalog tools"))?;
        let mut tools = HashMap::new();
        for entry in entries {
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .ok_or(Error("invalid tool name"))?;
            let tool = Tool::from_name(name).ok_or(Error("unsupported tool"))?;
            let effect = match entry.get("effect").and_then(Value::as_str) {
                Some("read") => Effect::Read,
                Some("proposal_only") => Effect::ProposalOnly,
                Some("solve") => Effect::Solve,
                _ => return Err(Error("unsupported tool effect")),
            };
            let expected = match tool {
                Tool::ProposeOperations => Effect::ProposalOnly,
                Tool::Solve => Effect::Solve,
                _ => Effect::Read,
            };
            if effect != expected {
                return Err(Error("unexpected tool effect"));
            }
            let description = entry
                .get("description")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or(Error("invalid tool description"))?
                .to_owned();
            let input = expand(
                entry
                    .get("inputSchema")
                    .ok_or(Error("missing input schema"))?,
                defs,
                &mut Vec::new(),
            )?;
            let output = expand(
                entry
                    .get("outputSchema")
                    .ok_or(Error("missing output schema"))?,
                defs,
                &mut Vec::new(),
            )?;
            if tools
                .insert(
                    tool.name(),
                    Descriptor {
                        description,
                        effect,
                        input,
                        output,
                    },
                )
                .is_some()
            {
                return Err(Error("duplicate tool"));
            }
        }
        if tools.len() != Tool::ALL.len() {
            return Err(Error("missing tool"));
        }
        let admitted = admitted_operations(&root, defs)?;
        Ok(Self {
            limits,
            tools,
            admitted,
        })
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }
    pub fn effect(&self, tool: Tool) -> Effect {
        self.tools[tool.name()].effect
    }

    /// Function declarations inside the host namespace; outputs remain internal.
    pub fn declarations(&self) -> Vec<Value> {
        Tool::ALL.into_iter().map(|tool| {
            let d = &self.tools[tool.name()];
            json!({"type": "function", "name": tool.name(), "description": d.description, "inputSchema": d.input})
        }).collect()
    }

    pub fn validate_input(&self, tool: Tool, value: &Value) -> Result<(), Error> {
        if matches_schema(&self.tools[tool.name()].input, value) {
            Ok(())
        } else {
            Err(Error("input does not match catalog schema"))
        }
    }
    pub fn validate_output(&self, tool: Tool, value: &Value) -> Result<(), Error> {
        if matches_schema(&self.tools[tool.name()].output, value) {
            Ok(())
        } else {
            Err(Error("output does not match catalog schema"))
        }
    }

    /// After structural validation, enforce host proposal context policy. The
    /// effective cap is host configuration, reported by summary. The catalog's
    /// count is a default, not a schema constant. Bytes remain separately capped
    /// before materialization by the host's actual admission budget.
    pub fn validate_proposal_context(
        &self,
        value: &Value,
        effective_operation_cap: u64,
    ) -> Result<(), Error> {
        self.validate_input(Tool::ProposeOperations, value)?;
        let operations = value["operations"]
            .as_array()
            .ok_or(Error("invalid proposal context"))?;
        if effective_operation_cap == 0 || operations.len() as u64 > effective_operation_cap {
            return Err(Error("proposal operation limit exceeded"));
        }
        for op in operations {
            let field = |path: &[&str]| -> &str {
                path.iter()
                    .try_fold(op, |v, k| v.get(*k))
                    .and_then(Value::as_str)
                    .unwrap_or("")
            };
            let (kind, object, change, path) = (
                field(&["operation_kind"]),
                field(&["target", "object_type"]),
                field(&["change", "change_kind"]),
                field(&["change", "field_path"]),
            );
            if !self.admitted.iter().any(|a| {
                a.operation_kind == kind
                    && a.object_type == object
                    && a.change_kind == change
                    && a.field_paths.iter().any(|p| p == path)
            }) {
                return Err(Error("operation kind is not admitted"));
            }
        }
        let ids: HashSet<&str> = operations
            .iter()
            .filter_map(|op| op["operation_id"].as_str())
            .collect();
        let mut assumption_ids = HashSet::new();
        for assumption in value["assumptions"]
            .as_array()
            .ok_or(Error("invalid proposal context"))?
        {
            let id = assumption["assumptionId"]
                .as_str()
                .ok_or(Error("invalid proposal context"))?;
            if !assumption_ids.insert(id) {
                return Err(Error("duplicate assumption id"));
            }
            for affected in assumption["affectedOperationIds"]
                .as_array()
                .ok_or(Error("invalid proposal context"))?
            {
                if !affected.as_str().is_some_and(|id| ids.contains(id)) {
                    return Err(Error("unknown affected operation"));
                }
            }
        }
        Ok(())
    }
}

/// Load the admitted rows; each value must be one the declared intent schema
/// itself admits, and no combination may repeat.
fn admitted_operations(root: &Value, defs: &Map<String, Value>) -> Result<Vec<Admitted>, Error> {
    let intent = expand(
        defs.get("operationIntent")
            .ok_or(Error("missing operation intent"))?,
        defs,
        &mut Vec::new(),
    )?;
    let declared = |pointer: &str, value: &str| {
        intent
            .pointer(pointer)
            .and_then(Value::as_array)
            .is_some_and(|values| values.iter().any(|v| v.as_str() == Some(value)))
    };
    let rows = root
        .get("admittedOperations")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
        .ok_or(Error("invalid admitted operations"))?;
    let mut admitted = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for row in rows {
        let row = row
            .as_object()
            .filter(|r| r.len() == 4)
            .ok_or(Error("invalid admitted operation"))?;
        let text = |key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or(Error("invalid admitted operation"))
        };
        let (operation_kind, object_type, change_kind) =
            (text("operationKind")?, text("objectType")?, text("changeKind")?);
        let field_paths: Vec<String> = row
            .get("fieldPaths")
            .and_then(Value::as_array)
            .filter(|paths| !paths.is_empty())
            .ok_or(Error("invalid admitted operation"))?
            .iter()
            .map(|p| p.as_str().map(str::to_owned).ok_or(Error("invalid admitted operation")))
            .collect::<Result<_, _>>()?;
        if !declared("/properties/operation_kind/enum", &operation_kind)
            || !declared("/properties/target/properties/object_type/enum", &object_type)
            || !declared("/properties/change/properties/change_kind/enum", &change_kind)
            || !field_paths
                .iter()
                .all(|p| declared("/properties/change/properties/field_path/enum", p))
        {
            return Err(Error("admitted operation outside the declared schema"));
        }
        for path in &field_paths {
            if !seen.insert((operation_kind.clone(), object_type.clone(), change_kind.clone(), path.clone())) {
                return Err(Error("duplicate admitted operation"));
            }
        }
        admitted.push(Admitted {
            operation_kind,
            object_type,
            change_kind,
            field_paths,
        });
    }
    Ok(admitted)
}

// Expand and validate the controlled subset at load, rejecting unrecognized
// keywords (annotations other than `description` included). $ref siblings
// are rejected explicitly rather than losing their 2020-12 meaning.
fn expand(
    schema: &Value,
    defs: &Map<String, Value>,
    stack: &mut Vec<String>,
) -> Result<Value, Error> {
    let obj = schema
        .as_object()
        .ok_or(Error("schema must be an object"))?;
    if let Some(reference) = obj.get("$ref") {
        if obj.len() != 1 {
            return Err(Error("reference siblings unsupported"));
        }
        let name = reference
            .as_str()
            .and_then(|s| s.strip_prefix("#/definitions/"))
            .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('~'))
            .ok_or(Error("unsupported schema reference"))?;
        if stack.iter().any(|s| s == name) {
            return Err(Error("cyclic schema reference"));
        }
        let target = defs.get(name).ok_or(Error("unresolved schema reference"))?;
        stack.push(name.to_owned());
        let result = expand(target, defs, stack);
        stack.pop();
        return result;
    }
    let mut out = Map::new();
    for (key, value) in obj {
        let expanded = match key.as_str() {
            "type" => {
                let valid_type = |v: &Value| {
                    matches!(
                        v.as_str(),
                        Some(
                            "object"
                                | "array"
                                | "string"
                                | "number"
                                | "integer"
                                | "boolean"
                                | "null"
                        )
                    )
                };
                if !(valid_type(value)
                    || value
                        .as_array()
                        .is_some_and(|a| !a.is_empty() && a.iter().all(valid_type)))
                {
                    return Err(Error("unsupported schema type"));
                }
                value.clone()
            }
            "properties" => {
                let props = value
                    .as_object()
                    .ok_or(Error("invalid schema properties"))?;
                let mut result = Map::new();
                for (name, sub) in props {
                    result.insert(name.clone(), expand(sub, defs, stack)?);
                }
                Value::Object(result)
            }
            "additionalProperties" => {
                if value.is_boolean() {
                    value.clone()
                } else {
                    expand(value, defs, stack)?
                }
            }
            "items" => expand(value, defs, stack)?,
            "anyOf" => {
                let choices = value
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or(Error("invalid schema anyOf"))?;
                Value::Array(
                    choices
                        .iter()
                        .map(|s| expand(s, defs, stack))
                        .collect::<Result<_, _>>()?,
                )
            }
            "required" => {
                let names = value.as_array().ok_or(Error("invalid schema required"))?;
                let mut seen = HashSet::new();
                if !names
                    .iter()
                    .all(|v| v.as_str().is_some_and(|s| seen.insert(s)))
                {
                    return Err(Error("invalid schema required"));
                }
                value.clone()
            }
            "enum" => {
                if !value.as_array().is_some_and(|a| !a.is_empty()) {
                    return Err(Error("invalid schema enum"));
                }
                value.clone()
            }
            "const" => value.clone(),
            "minItems" | "maxItems" | "minLength" | "maxLength" | "maxProperties" => {
                if value.as_u64().is_none() {
                    return Err(Error("invalid schema count"));
                }
                value.clone()
            }
            "minimum" | "maximum" => {
                // The catalog currently has small integral boundaries. Refuse a
                // future boundary that cannot be compared exactly to binary64.
                if !value
                    .as_i64()
                    .is_some_and(|n| (-9_007_199_254_740_992..=9_007_199_254_740_992).contains(&n))
                {
                    return Err(Error("unsupported numeric boundary"));
                }
                value.clone()
            }
            "pattern" => {
                if value.as_str() != Some("^[0-9a-f]{64}$") {
                    return Err(Error("unsupported schema pattern"));
                }
                value.clone()
            }
            "uniqueItems" => {
                if !value.is_boolean() {
                    return Err(Error("invalid uniqueItems"));
                }
                value.clone()
            }
            // Projected guidance for the model; it asserts nothing and confers nothing.
            "description" => {
                if !value
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && s.len() <= 4096)
                {
                    return Err(Error("invalid schema description"));
                }
                value.clone()
            }
            _ => return Err(Error("unsupported schema keyword")),
        };
        out.insert(key.clone(), expanded);
    }
    Ok(Value::Object(out))
}

fn number_is_integer(n: &Number) -> bool {
    n.is_i64()
        || n.is_u64()
        || n.as_f64()
            .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
}
fn type_matches(kind: &str, value: &Value) -> bool {
    match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.as_number().is_some_and(number_is_integer),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => false,
    }
}
// Mathematical equality for JSON numbers, including integer/float values,
// without rounding a large integer through f64.
fn number_equal(a: &Number, b: &Number) -> bool {
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
        return x == y;
    }
    if let (Some(x), Some(y)) = (a.as_u64(), b.as_u64()) {
        return x == y;
    }
    fn float_integer(f: f64, n: &Number) -> bool {
        if !f.is_finite() || f.fract() != 0.0 {
            return false;
        }
        if f >= 0.0 && f < 18_446_744_073_709_551_616.0 {
            n.as_u64().is_some_and(|x| x == f as u64)
        } else if f >= -9_223_372_036_854_775_808.0 && f < 0.0 {
            n.as_i64().is_some_and(|x| x == f as i64)
        } else {
            false
        }
    }
    if a.is_f64() && !b.is_f64() {
        return float_integer(a.as_f64().unwrap(), b);
    }
    if b.is_f64() && !a.is_f64() {
        return float_integer(b.as_f64().unwrap(), a);
    }
    a.is_f64() && b.is_f64() && a.as_f64() == b.as_f64()
}
fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => number_equal(x, y),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| json_equal(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| json_equal(v, w)))
        }
        _ => a == b,
    }
}
fn number_at_least(n: &Number, bound: i64) -> bool {
    if let Some(i) = n.as_i64() {
        i >= bound
    } else if let Some(u) = n.as_u64() {
        bound < 0 || u >= bound as u64
    } else {
        n.as_f64().is_some_and(|f| f >= bound as f64)
    }
}
fn number_at_most(n: &Number, bound: i64) -> bool {
    if let Some(i) = n.as_i64() {
        i <= bound
    } else if let Some(u) = n.as_u64() {
        bound >= 0 && u <= bound as u64
    } else {
        n.as_f64().is_some_and(|f| f <= bound as f64)
    }
}
fn matches_schema(schema: &Value, value: &Value) -> bool {
    let s = schema.as_object().expect("expanded schema is validated");
    if let Some(types) = s.get("type") {
        let valid = if let Some(t) = types.as_str() {
            type_matches(t, value)
        } else {
            types
                .as_array()
                .unwrap()
                .iter()
                .any(|t| type_matches(t.as_str().unwrap(), value))
        };
        if !valid {
            return false;
        }
    }
    if s.get("const").is_some_and(|v| !json_equal(v, value)) {
        return false;
    }
    if s.get("enum")
        .is_some_and(|v| !v.as_array().unwrap().iter().any(|x| json_equal(x, value)))
    {
        return false;
    }
    if s.get("anyOf").is_some_and(|v| {
        !v.as_array()
            .unwrap()
            .iter()
            .any(|x| matches_schema(x, value))
    }) {
        return false;
    }
    if let Some(n) = value.as_number() {
        if s.get("minimum")
            .is_some_and(|v| !number_at_least(n, v.as_i64().unwrap()))
            || s.get("maximum")
                .is_some_and(|v| !number_at_most(n, v.as_i64().unwrap()))
        {
            return false;
        }
    }
    if let Some(text) = value.as_str() {
        let len = text.chars().count() as u64;
        if s.get("minLength")
            .is_some_and(|v| len < v.as_u64().unwrap())
            || s.get("maxLength")
                .is_some_and(|v| len > v.as_u64().unwrap())
        {
            return false;
        }
        if s.contains_key("pattern")
            && !(text.len() == 64
                && text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        {
            return false;
        }
    }
    if let Some(array) = value.as_array() {
        let len = array.len() as u64;
        if s.get("minItems").is_some_and(|v| len < v.as_u64().unwrap())
            || s.get("maxItems").is_some_and(|v| len > v.as_u64().unwrap())
        {
            return false;
        }
        if let Some(item) = s.get("items") {
            if !array.iter().all(|v| matches_schema(item, v)) {
                return false;
            }
        }
        if s.get("uniqueItems") == Some(&Value::Bool(true)) {
            for i in 0..array.len() {
                if array[..i].iter().any(|v| json_equal(v, &array[i])) {
                    return false;
                }
            }
        }
    }
    if let Some(object) = value.as_object() {
        if s.get("maxProperties")
            .is_some_and(|v| object.len() as u64 > v.as_u64().unwrap())
        {
            return false;
        }
        if s.get("required").is_some_and(|v| {
            !v.as_array()
                .unwrap()
                .iter()
                .all(|name| object.contains_key(name.as_str().unwrap()))
        }) {
            return false;
        }
        let props = s.get("properties").and_then(Value::as_object);
        for (name, item) in object {
            if let Some(sub) = props.and_then(|p| p.get(name)) {
                if !matches_schema(sub, item) {
                    return false;
                }
            } else if let Some(additional) = s.get("additionalProperties") {
                if additional == &Value::Bool(false)
                    || (additional.is_object() && !matches_schema(additional, item))
                {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash() -> Value {
        json!({"algorithm":"sha256", "canonicalization":"rfc8785_jcs", "payload_scope":"model_payload", "payload_ref":"model", "value":"a".repeat(64), "hash_status":"computed_local_preview"})
    }
    fn basis() -> Value {
        json!({"workspaceHandle":"workspace", "applicationGeneration":1, "modelRevision":0, "modelHash":hash(), "stateId":null, "runId":null})
    }
    /// Agent form: the host stamps status, attribution, validation and boundary records.
    fn operation() -> Value {
        json!({"operation_id":"op1", "operation_kind":"modify",
            "target":{"object_type":"Node", "ref":"n1"},
            "change":{"change_id":"c1", "change_kind":"set_field", "field_label":"x", "field_path":"position.x", "before":"0", "after":"1", "unit":"m", "dimension":"length", "source_note":"source"},
            "rationale":"why"})
    }
    // The W9-A journey's agent-form proposals; the operation applier test solves them.
    const W9A: &str = include_str!("../../../../../fixtures/model_operations/agent_w9a_journey.json");
    fn w9a(route: &str) -> Value {
        let fixture: Value = serde_json::from_str(W9A).unwrap();
        let mut input = json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash()});
        input["operations"] = fixture["routes"][route]["operations"].clone();
        input["assumptions"] = fixture["routes"][route]["assumptions"].clone();
        input
    }
    fn proposal() -> Value {
        json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash(), "operations":[operation()], "assumptions":[]})
    }
    fn assumption(id: &str, refs: Value) -> Value {
        json!({"assumptionId":id, "statement":"reason", "affectedOperationIds":refs})
    }

    #[test]
    fn catalog_projection_and_empty_summary() {
        let catalog = Catalog::load().unwrap();
        let declarations = catalog.declarations();
        assert_eq!(declarations.len(), 7);
        fn no_refs(value: &Value) -> bool {
            match value {
                Value::Object(o) => !o.contains_key("$ref") && o.values().all(no_refs),
                Value::Array(a) => a.iter().all(no_refs),
                _ => true,
            }
        }
        for (declaration, tool) in declarations.iter().zip(Tool::ALL) {
            let o = declaration.as_object().unwrap();
            assert_eq!(o.len(), 4);
            assert_eq!(o["type"], "function");
            assert_eq!(o["name"], tool.name());
            assert!(o["description"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(no_refs(&o["inputSchema"]));
            assert_eq!(Tool::from_name(tool.name()), Some(tool));
        }
        assert_eq!(
            catalog.effect(Tool::ProposeOperations),
            Effect::ProposalOnly
        );
        assert_eq!(catalog.effect(Tool::Solve), Effect::Solve);
        assert!(catalog.validate_input(Tool::Summary, &json!({})).is_ok());
        for bad in [json!({"workspaceHandle":"x"}), json!(null), json!([])] {
            assert!(catalog.validate_input(Tool::Summary, &bad).is_err());
        }
    }

    #[test]
    fn proposal_native_literals_and_structure() {
        let catalog = Catalog::load().unwrap();
        let valid = proposal();
        assert!(catalog
            .validate_input(Tool::ProposeOperations, &valid)
            .is_ok());
        // Values outside the closed schema, and admitted values recombined
        // outside the admitted rows.
        for (path, replacement) in [
            ("/operations/0/operation_kind", json!("create")),
            ("/operations/0/target/object_type", json!("Pipe")),
            ("/operations/0/change/field_path", json!("diameter")),
            ("/operations/0/change/dimension", json!("mass")),
            ("/operations/0/target/object_type", json!("Support")),
        ] {
            let mut bad = valid.clone();
            *bad.pointer_mut(path).unwrap() = replacement;
            assert!(catalog
                .validate_proposal_context(&bad, 16)
                .is_err());
        }
        // Host-stamped fields and unknown members are refused, not overwritten.
        for (key, value) in [
            ("invented", json!(true)),
            ("author_type", json!("user")),
            ("operation_status", json!("accepted")),
            ("queue_id", json!("q")),
            ("source", json!({"source_ref":"s", "source_channel":"c", "source_role":"user"})),
            ("audit_boundary", json!({"mutation_route":"structured_operations_only", "direct_model_mutation_allowed":false, "requires_user_acceptance":false, "mutates_accepted_model_state":false})),
            ("validation", json!({})),
        ] {
            let mut bad = valid.clone();
            bad["operations"][0][key] = value;
            assert!(catalog
                .validate_input(Tool::ProposeOperations, &bad)
                .is_err(), "{key}");
        }
        let mut bad = valid;
        bad.as_object_mut().unwrap().remove("assumptions");
        assert!(catalog
            .validate_input(Tool::ProposeOperations, &bad)
            .is_err());
    }

    #[test]
    fn w9a_build_kinds_are_admitted_and_others_refused() {
        let catalog = Catalog::load().unwrap();
        for route in ["PF", "EX"] {
            let input = w9a(route);
            catalog.validate_proposal_context(&input, catalog.limits().proposal_operations).unwrap();
            // One call carries the whole build within the argument budget.
            assert!(serde_json::to_vec(&input).unwrap().len() as u64 <= catalog.limits().argument_bytes, "{route}");
        }
        let base = w9a("EX")["operations"].as_array().unwrap().clone();
        let find = |kind: &str| base.iter().find(|o| o["change"]["change_kind"] == kind).unwrap().clone();
        let admit = |op: &Value| catalog.validate_proposal_context(&json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash(), "operations":[op], "assumptions":[]}), 16).is_ok();
        // Kinds outside the closed schema, and admitted kinds on another object
        // or field, never reach the queue through this catalog.
        let mut refused = Vec::new();
        for (kind, change_kind) in [("modify", "insert_bend_at_corner"), ("modify", "apply_library_record"), ("insert", "insert_component_symbol"), ("create", "create_combination"), ("modify", "set_model_setting")] {
            let mut op = find("create_node");
            op["operation_kind"] = json!(kind);
            op["change"]["change_kind"] = json!(change_kind);
            refused.push(op);
        }
        let mut k = find("set_field");
        k["target"]["object_type"] = json!("Component");
        k["change"]["field_path"] = json!("modifiers.flexibility_factor_user_value.value");
        refused.push(k);
        let mut load = find("create_primitive_load");
        load["change"]["dimension"] = json!("mass");
        refused.push(load);
        let mut regions = find("update_load");
        regions["change"]["field_path"] = json!("primitive_loads");
        refused.push(regions);
        for op in &refused {
            assert!(!admit(op), "{op}");
        }
        for op in &base {
            assert!(admit(op), "{op}");
        }
    }

    fn agent_op(kind: &str, change_kind: &str, object: &str, path: &str, before: &str, after: &str) -> Value {
        json!({"operation_id":"op1", "operation_kind":kind, "target":{"object_type":object, "ref":"r1"},
            "change":{"change_id":"c1", "change_kind":change_kind, "field_label":"l", "field_path":path, "before":before, "after":after, "unit":"none", "dimension":"dimensionless", "source_note":"s"},
            "rationale":"why"})
    }

    #[test]
    fn component_support_and_delete_kinds_are_admitted_and_modifiers_refused() {
        let catalog = Catalog::load().unwrap();
        let admit = |op: &Value| catalog.validate_proposal_context(&json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash(), "operations":[op], "assumptions":[]}), 16).is_ok();
        for op in [
            agent_op("insert", "insert_component_symbol", "Component", "components", "not_present", "{}"),
            agent_op("modify", "set_field", "Component", "objective_connector.hardware", "{\"kind\":\"untied\"}", "{}"),
            agent_op("modify", "set_field", "Component", "objective_connector.pressure_model", "{\"kind\":\"unpressurized\"}", "{}"),
            agent_op("modify", "update_support", "Support", "configuration", "{}", "{}"),
            agent_op("delete", "delete_component", "Component", "components", "{}", "deleted"),
            agent_op("delete", "delete_support", "Support", "supports", "Anchor", "not_present"),
            agent_op("delete", "delete_pipe_run", "Element", "pipe_segments", "Run; a->b; material=m", "not_present"),
            agent_op("delete", "delete_node", "Node", "nodes", "A; x=0; y=0; z=0", "not_present"),
        ] {
            assert!(admit(&op), "{op}");
        }
        // The person enters every k and SIF: no modifiers path, realization,
        // bend insertion, library record or other component field is admitted,
        // by the closed schema or by the admitted rows.
        for (kind, change_kind, object, path) in [
            ("modify", "set_field", "Component", "modifiers.flexibility_factor_user_value.value"),
            ("modify", "set_field", "Component", "modifiers.sif_user_value.value"),
            ("modify", "set_field", "Component", "modifiers.branch_header_sif_user_value.value"),
            ("modify", "set_field", "Component", "bend_realization"),
            ("modify", "insert_bend_at_corner", "Node", "bend_at_corner"),
            ("modify", "apply_library_record", "Component", "library_record"),
            ("modify", "update_support", "Support", "nonlinear"),
            ("insert", "insert_component_symbol", "Component", "modifiers"),
            ("modify", "set_field", "Component", "position.x"),
            ("modify", "set_field", "Support", "configuration"),
            ("modify", "update_load", "Load", "primitive_loads"),
            ("delete", "delete_component", "Support", "supports"),
            ("create", "create_node", "Element", "nodes"),
            ("modify", "set_field", "Model", "configuration"),
        ] {
            assert!(!admit(&agent_op(kind, change_kind, object, path, "x", "{}")), "{change_kind} {object} {path}");
        }
    }

    /// swbpipe-catalog/5's reach: units, settings, materials, sections and their
    /// binding, element and component geometry fields, the reference configuration,
    /// analysis states, pressure regions, equivalent-static inputs, combinations,
    /// condition sets, rule-pack references and a support's provenance record.
    #[test]
    fn reach_kinds_are_admitted_and_person_entered_routes_refused() {
        let catalog = Catalog::load().unwrap();
        let admit = |op: &Value| catalog.validate_proposal_context(&json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash(), "operations":[op], "assumptions":[]}), 16).is_ok();
        let mut admitted = vec![
            agent_op("modify", "set_project_unit", "Project", "project.units.length", "m", "mm"),
            agent_op("modify", "set_project_unit", "Project", "project.units.temperature", "not_present", "degC"),
            agent_op("modify", "set_model_setting", "Project", "model_settings.node_proximity_tolerance", "not_present", "5"),
            agent_op("modify", "set_model_setting", "Project", "model_settings.shear_model", "not_present", "euler_bernoulli"),
            agent_op("modify", "set_field", "Material", "elastic_modulus.value", "200", "{}"),
            agent_op("modify", "set_field", "Material", "shear_modulus.value", "80", "{}"),
            agent_op("modify", "set_field", "Material", "thermal_expansion_coefficient.value", "0.000012", "{}"),
            agent_op("modify", "set_field", "Material", "constitutive_properties", "{}", "{}"),
            agent_op("modify", "set_field", "Material", "temperature_points", "not_present", "[]"),
            agent_op("modify", "set_field", "Material", "expansion_laws", "not_present", "[]"),
            agent_op("delete", "delete_material", "Material", "materials", "{}", "deleted"),
            agent_op("create", "create_section", "Section", "sections", "not_present", "{}"),
            agent_op("delete", "delete_section", "Section", "sections", "{}", "deleted"),
            agent_op("modify", "assign_section", "Element", "section_ref", "{}", "{}"),
            agent_op("modify", "set_field", "Element", "material", "m", "m2"),
            agent_op("modify", "set_field", "Model", "reference_configurations", "not_present", "[]"),
            agent_op("modify", "update_load", "Load", "analysis_state", "not_present", "{}"),
            agent_op("modify", "update_load", "Load", "pressure_regions", "[]", "[{}]"),
            agent_op("modify", "update_load", "Load", "equivalent_static.wind.exposure", "{}", "{}"),
            agent_op("modify", "set_field", "Load", "equivalent_static.wind.direction", "TBD", "global_x"),
            agent_op("delete", "delete_load_case", "Load", "load_cases", "c; l; k; s; primitives=0", "not_present"),
            agent_op("create", "create_combination", "Combination", "combinations", "not_present", "{}"),
            agent_op("create", "create_combination_term", "Combination", "terms", "not_present", "{}"),
            agent_op("delete", "delete_combination", "Combination", "combinations", "{}", "not_present"),
            agent_op("create", "create_condition_set", "ConditionSet", "condition_sets", "not_present", "{}"),
            agent_op("modify", "update_condition_set", "ConditionSet", "condition_sets", "{}", "{}"),
            agent_op("delete", "delete_condition_set", "ConditionSet", "condition_sets", "{}", "not_present"),
            agent_op("modify", "assign_condition_set", "Element", "condition_set_ref", "not_present", "{}"),
            agent_op("modify", "set_load_case_condition_use", "Load", "condition_use", "not_present", "{}"),
            agent_op("create", "add_rule_pack_ref", "RulePackRef", "rule_pack_refs", "not_present", "{}"),
            agent_op("delete", "remove_rule_pack_ref", "RulePackRef", "rule_pack_refs", "{}", "not_present"),
            agent_op("modify", "update_support", "Support", "provenance_record", "not_present", "{}"),
        ];
        for path in ["outside_diameter", "wall_thickness", "corrosion_allowance", "mill_tolerance", "material_density", "contents_density", "insulation_thickness", "insulation_density"] {
            admitted.push(agent_op("modify", "set_field", "Element", &format!("section.{path}.value"), "TBD", "{}"));
        }
        for path in ["bend_radius.value", "bend_angle.value", "center_of_gravity", "eccentric_offset", "weight.value", "branch_connection_type", "rigid_pipe_ref", "effective_area.value"] {
            admitted.push(agent_op("modify", "set_field", "Component", &format!("geometry.{path}"), "TBD", "{}"));
        }
        for op in &admitted {
            assert!(admit(op), "{op}");
        }
        // Not admitted: every person-entered route (modifiers, their source, bend
        // realization and insertion, library records), the self-weight generator,
        // index-addressed edits, and the admitted kinds on another object or path.
        for (kind, change_kind, object, path) in [
            ("modify", "set_field", "Component", "modifiers.source_reference"),
            ("modify", "set_field", "Component", "modifiers.stiffness_scaling_user_value.value"),
            ("modify", "set_field", "Component", "modifiers.linear_stiffness_user_value.value"),
            ("modify", "set_field", "Component", "modifiers.branch_branch_sif_user_value.value"),
            ("modify", "set_field", "Component", "mechanics_interface.solver_consumption"),
            ("modify", "set_field", "Component", "provenance_record"),
            ("modify", "set_field", "Component", "geometry"),
            ("modify", "update_load", "Load", "generated_self_weight"),
            ("modify", "set_field", "Load", "primitive_loads.0.magnitude.value"),
            ("delete", "delete_primitive_load", "Load", "primitive_loads.0"),
            ("delete", "delete_combination_term", "Combination", "terms.0"),
            ("modify", "clear_model_setting", "Project", "model_settings.shear_model"),
            ("modify", "detach_section", "Element", "section_ref"),
            ("modify", "set_field", "Section", "properties.outside_diameter.value"),
            ("modify", "set_field", "Project", "tags"),
            ("modify", "set_field", "Model", "project.units.length"),
            ("modify", "set_project_unit", "Model", "project.units.length"),
            ("modify", "set_field", "Material", "materials"),
            ("modify", "assign_section", "Element", "material"),
            ("modify", "update_load", "Load", "condition_use"),
            ("modify", "set_field", "Element", "section.outside_diameter"),
            ("create", "create_combination", "Load", "combinations"),
            ("modify", "update_support", "Component", "provenance_record"),
            ("delete", "delete_material", "Section", "sections"),
        ] {
            assert!(!admit(&agent_op(kind, change_kind, object, path, "x", "{}")), "{change_kind} {object} {path}");
        }
    }

    /// REQ-007: no admitted row names a person-entered path or route, and the
    /// summary lists exactly the admitted rows' kinds.
    #[test]
    fn no_admitted_row_names_a_person_entered_route() {
        let catalog = Catalog::load().unwrap();
        for row in &catalog.admitted {
            assert!(!matches!(row.change_kind.as_str(), "insert_bend_at_corner" | "apply_library_record"), "{}", row.change_kind);
            for path in &row.field_paths {
                assert!(!path.starts_with("modifiers") && !path.contains("bend_realization") && path != "generated_self_weight" && !path.starts_with("mechanics_interface"), "{path}");
                assert!(!(row.object_type == "Component" && path.as_str() == "provenance_record"), "{path}");
            }
        }
        let root: Value = serde_json::from_str(SOURCE).unwrap();
        let kinds: Vec<&str> = root["definitions"]["summaryData"]["properties"]["admittedOperationKinds"]["items"]["enum"]
            .as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
        assert_eq!(root["definitions"]["summaryData"]["properties"]["admittedOperationKinds"]["maxItems"], json!(kinds.len()));
        // Each row's kind/object/change is listed, and each listed kind names a row.
        for row in &catalog.admitted {
            let prefix = format!("{}/{}/{}", row.operation_kind, row.object_type, row.change_kind);
            assert!(kinds.iter().any(|k| *k == prefix || k.starts_with(&format!("{prefix}/"))), "{prefix}");
        }
        for kind in &kinds {
            let parts: Vec<&str> = kind.splitn(4, '/').collect();
            assert!(catalog.admitted.iter().any(|row| row.operation_kind == parts[0] && row.object_type == parts[1] && row.change_kind == parts[2]
                && parts.get(3).is_none_or(|group| row.field_paths.iter().any(|p| p == group || p.starts_with(&format!("{group}."))))), "{kind}");
        }
    }

    /// One figure is the argument byte limit and the schema's bound, in
    /// characters, on a change's before and after and on a record read's record
    /// text and before texts: an analysis state is one field, written whole,
    /// and its removal names the stored state as its before. This holds the four
    /// figures equal and each schema bound at the figure and one over; that a
    /// stored state is in fact read back is the desktop session's to show.
    #[test]
    fn the_text_bounds_of_a_change_and_of_a_record_read_equal_the_argument_bound() {
        let catalog = Catalog::load().unwrap();
        let bound = catalog.limits().argument_bytes;
        assert_eq!(bound, 28672);
        let source: Value = serde_json::from_str(SOURCE).unwrap();
        for pointer in [
            "/definitions/operationIntent/properties/change/properties/before/maxLength",
            "/definitions/operationIntent/properties/change/properties/after/maxLength",
            "/definitions/record/properties/recordText/maxLength",
            "/definitions/record/properties/before/additionalProperties/maxLength",
        ] {
            assert_eq!(source.pointer(pointer).and_then(Value::as_u64), Some(bound), "{pointer}");
        }
        let (at, over) = ("é".repeat(bound as usize), "é".repeat(bound as usize + 1));
        for key in ["before", "after"] {
            let mut input = proposal();
            input["operations"][0]["change"][key] = json!(at);
            assert!(catalog.validate_input(Tool::ProposeOperations, &input).is_ok(), "{key}");
            input["operations"][0]["change"][key] = json!(over);
            assert!(catalog.validate_input(Tool::ProposeOperations, &input).is_err(), "{key}");
        }
        let read = |record_text: &str, state: &str| json!({"status":"ok", "basis":basis(), "message":"ok", "data":{"family":"load_cases",
            "records":[{"id":"load:L1", "recordText":record_text, "before":{"analysis_state":state}}], "nextCursor":null}});
        assert!(catalog.validate_output(Tool::ReadRecords, &read(&at, &at)).is_ok());
        assert!(catalog.validate_output(Tool::ReadRecords, &read(&over, "{}")).is_err());
        assert!(catalog.validate_output(Tool::ReadRecords, &read("{}", &over)).is_err());
    }

    #[test]
    fn admitted_rows_must_lie_inside_the_declared_schema() {
        let mut root: Value = serde_json::from_str(SOURCE).unwrap();
        root["admittedOperations"][0]["fieldPaths"] = json!(["modifiers.sif_user_value.value"]);
        assert!(Catalog::from_source(&root.to_string()).is_err());
        for (key, value) in [("changeKind", "insert_bend_at_corner"), ("changeKind", "apply_library_record"), ("objectType", "Pipe"), ("operationKind", "apply")] {
            let mut root: Value = serde_json::from_str(SOURCE).unwrap();
            root["admittedOperations"][0][key] = json!(value);
            assert!(Catalog::from_source(&root.to_string()).is_err(), "{key} {value}");
        }
        let mut root: Value = serde_json::from_str(SOURCE).unwrap();
        root["admittedOperations"][0]["fieldPaths"] = json!(["bend_realization"]);
        assert!(Catalog::from_source(&root.to_string()).is_err());
        let mut root: Value = serde_json::from_str(SOURCE).unwrap();
        let first = root["admittedOperations"][0].clone();
        root["admittedOperations"].as_array_mut().unwrap().push(first);
        assert!(Catalog::from_source(&root.to_string()).is_err());
        let mut root: Value = serde_json::from_str(SOURCE).unwrap();
        root["admittedOperations"] = json!([]);
        assert!(Catalog::from_source(&root.to_string()).is_err());
    }

    #[test]
    fn read_records_admits_the_declared_families_only() {
        let catalog = Catalog::load().unwrap();
        assert_eq!(catalog.effect(Tool::ReadRecords), Effect::Read);
        let mut input = json!({"workspaceHandle":"workspace", "basis":basis(), "family":"components", "page":{"cursor":null, "limit":50}});
        for family in ["components", "supports", "pipe_segments", "nodes", "materials", "sections", "load_cases", "primitive_loads", "combinations", "condition_sets", "rule_pack_refs", "project"] {
            input["family"] = json!(family);
            assert!(catalog.validate_input(Tool::ReadRecords, &input).is_ok());
        }
        for family in ["lines", "results", "equipment_interfaces", "analysis_state", "reference_configurations", ""] {
            input["family"] = json!(family);
            assert!(catalog.validate_input(Tool::ReadRecords, &input).is_err());
        }
        let mut output = json!({"status":"ok", "basis":basis(), "message":"ok", "data":{"family":"supports", "records":[{"id":"s", "recordText":"{}", "before":{"delete":"Anchor", "configuration":"{}"}}], "nextCursor":null}});
        assert!(catalog.validate_output(Tool::ReadRecords, &output).is_ok());
        output["data"]["records"][0]["before"]["invented"] = json!(1);
        assert!(catalog.validate_output(Tool::ReadRecords, &output).is_err());
    }

    #[test]
    fn thread_start_declarations_fit_one_frame() {
        let catalog = Catalog::load().unwrap();
        let params = json!({"model":"m".repeat(256), "modelProvider":"p".repeat(256), "cwd":"c".repeat(1024),
            "baseInstructions":"b".repeat(super::super::protocol::MAX_CONTROL_BYTES), "ephemeral":true,
            "sandbox":"read-only", "approvalPolicy":"never", "environments":[], "dynamicTools":[{"type":"namespace","name":NAMESPACE,"description":NAMESPACE_DESCRIPTION,"tools":catalog.declarations()}]});
        let frame = json!({"jsonrpc":"2.0", "id":u64::MAX, "method":"thread/start", "params":params});
        let bytes = serde_json::to_vec(&frame).unwrap().len();
        assert!(bytes < super::super::framing::MAX_FRAME_BYTES, "{bytes}");
    }

    #[test]
    fn proposal_context_limits_and_membership() {
        let catalog = Catalog::load().unwrap();
        let mut input = proposal();
        input["assumptions"] = json!([assumption("a", json!(["op1"]))]);
        assert!(catalog.validate_proposal_context(&input, 1).is_ok());
        assert!(catalog.validate_proposal_context(&input, 0).is_err());
        input["assumptions"] = json!([
            assumption("a", json!(["op1"])),
            assumption("a", json!(["op1"]))
        ]);
        assert!(catalog.validate_proposal_context(&input, 16).is_err());
        input["assumptions"] = json!([assumption("a", json!(["absent"]))]);
        assert!(catalog.validate_proposal_context(&input, 16).is_err());
        input["assumptions"] = json!([assumption("a", json!(["op1", "op1"]))]);
        assert!(catalog
            .validate_input(Tool::ProposeOperations, &input)
            .is_err());
        input["assumptions"] = json!((0..17)
            .map(|i| assumption(&i.to_string(), json!(["op1"])))
            .collect::<Vec<_>>());
        assert!(catalog
            .validate_input(Tool::ProposeOperations, &input)
            .is_err());
        input["assumptions"] = json!([]);
        input["operations"] = json!(vec![operation(); 17]);
        assert!(catalog
            .validate_input(Tool::ProposeOperations, &input)
            .is_ok());
        assert!(catalog.validate_proposal_context(&input, 16).is_err());
        assert!(catalog.validate_proposal_context(&input, 17).is_ok());
    }

    #[test]
    fn hashes_pages_and_unicode_lengths() {
        let catalog = Catalog::load().unwrap();
        let mut input = json!({"workspaceHandle":"é".repeat(160), "basis":basis(), "page":{"cursor":null, "limit":50}});
        assert!(catalog.validate_input(Tool::Nodes, &input).is_ok());
        input["workspaceHandle"] = json!("é".repeat(161));
        assert!(catalog.validate_input(Tool::Nodes, &input).is_err());
        input["workspaceHandle"] = json!("workspace");
        for limit in [json!(0), json!(51), json!(1.5), json!(u64::MAX)] {
            input["page"]["limit"] = limit;
            assert!(catalog.validate_input(Tool::Nodes, &input).is_err());
        }
        input["page"]["limit"] = json!(1.0);
        assert!(catalog.validate_input(Tool::Nodes, &input).is_ok());
        for bad in ["A".repeat(64), "a".repeat(63), "g".repeat(64)] {
            input["basis"]["modelHash"]["value"] = json!(bad);
            assert!(catalog.validate_input(Tool::Nodes, &input).is_err());
        }
    }

    #[test]
    fn output_nullable_fields_and_bounds() {
        let catalog = Catalog::load().unwrap();
        let mut output =
            json!({"status":"unavailable", "basis":basis(), "message":"unavailable", "data":null});
        assert!(catalog.validate_output(Tool::ReadResults, &output).is_ok());
        output["data"] = json!({"runHandle":"run", "runId":"id", "evaluatedModelHash":hash(), "values":[{"id":"v", "kind":"stress", "entityRef":"n", "value":null, "exactDecimal":null, "unit":"Pa", "availability":"withheld", "reason":null, "case":null, "component":null, "coordinateSystem":null, "location":null, "signConvention":null}], "nextCursor":null, "standing":{"route":"r", "health":"h", "checks":[]}});
        assert!(catalog.validate_output(Tool::ReadResults, &output).is_ok());
        output["data"]["values"][0]["value"] = json!("1");
        assert!(catalog.validate_output(Tool::ReadResults, &output).is_err());
        output["data"]["values"] = json!(vec![
            json!({"id":"v", "kind":"stress", "entityRef":"n", "value":null, "exactDecimal":null, "unit":"Pa", "availability":"withheld", "reason":null, "case":null, "component":null, "coordinateSystem":null, "location":null, "signConvention":null});
            51
        ]);
        assert!(catalog.validate_output(Tool::ReadResults, &output).is_err());
        let summary = json!({"status":"ok", "basis":basis(), "message":"ok", "data":{"workspaceHandle":"w", "projectId":"project:p", "schemaVersion":"0.9.0", "pressureContract":null, "pressureProfileBefore":"{\"schema_version\":\"0.9.0\"}", "projectUnits":{"length":"m"}, "objectCounts":{}, "admittedOperationKinds":["create/Node/create_node"], "componentsAwaitingUserModifiers":{"count":0, "ids":[]}, "loadCases":{"count":1, "ids":["lc-1"]}, "combinations":{"count":0, "ids":[]}, "limits":{"argumentBytes":1, "resultBytes":1, "pageRows":1, "pendingCalls":1, "proposalOperations":1}}});
        // Exercise object additionalProperties separately, regardless of other summary fields.
        let d = &catalog.tools[Tool::Summary.name()].output;
        let counts = d
            .pointer("/properties/data/anyOf/0/properties/objectCounts")
            .unwrap();
        assert!(matches_schema(counts, &json!({"nodes":0, "pipes":12})));
        assert!(!matches_schema(counts, &json!({"nodes":-1})));
        assert!(!matches_schema(
            counts,
            &json!((0..33)
                .map(|i| (i.to_string(), json!(0)))
                .collect::<Map<String, Value>>())
        ));
        assert!(catalog.validate_output(Tool::Summary, &summary).is_ok());
    }

    #[test]
    fn solve_and_result_members_of_version_5_are_closed_and_bounded() {
        let catalog = Catalog::load().unwrap();
        let mut solve = json!({"workspaceHandle":"workspace", "basis":basis(), "claimedModelHash":hash()});
        assert!(catalog.validate_input(Tool::Solve, &solve).is_ok());
        for (mode, ok) in [("sparse_interactive", true), ("dense_scrutiny", true), ("invented", false), ("", false)] {
            solve["solverMode"] = json!(mode);
            assert_eq!(catalog.validate_input(Tool::Solve, &solve).is_ok(), ok, "{mode}");
        }
        let diagnostic = json!({"code":"C", "severity":"blocking", "message":"m", "affectedRefs":["node:a"]});
        let mut out = json!({"status":"rejected", "basis":basis(), "message":"Refused", "data":{"runHandle":null, "runId":null, "evaluatedModelHash":hash(),
            "health":"MODEL_INCOMPLETE", "solverMode":"sparse_interactive", "diagnostics":[diagnostic], "diagnosticsNotListed":40, "failure":null}});
        assert!(catalog.validate_output(Tool::Solve, &out).is_ok());
        let bad = |path: &str, value: Value| {
            let mut o = out.clone();
            *o.pointer_mut(path).unwrap() = value;
            catalog.validate_output(Tool::Solve, &o).is_err()
        };
        assert!(bad("/data/diagnostics", json!(vec![diagnostic.clone(); 17])));
        assert!(bad("/data/diagnostics/0/message", json!("m".repeat(501))));
        assert!(bad("/data/diagnostics/0/code", json!("c".repeat(161))));
        assert!(bad("/data/diagnostics/0/severity", json!("fatal")));
        assert!(bad("/data/diagnostics/0/affectedRefs", json!(vec!["r"; 9])));
        assert!(bad("/data/diagnosticsNotListed", json!(-1)));
        assert!(bad("/data/failure", json!({"kind":"invented", "message":"m"})));
        assert!(bad("/data/solverMode", json!("invented")));
        out["status"] = json!("failed");
        out["data"]["failure"] = json!({"kind":"result_too_large", "message":"m"});
        assert!(catalog.validate_output(Tool::Solve, &out).is_ok());
        let read = |filter: Value| json!({"workspaceHandle":"workspace", "basis":basis(), "runHandle":"run", "page":{"cursor":null, "limit":50}, "filter":filter});
        for (case, ok) in [
            (json!({"refType":"load_case", "refId":"lc-1"}), true),
            (json!({"refType":"combination", "refId":"c-1"}), true),
            (json!({"refType":"envelope", "refId":"e"}), false),
            (json!({"refType":"load_case", "refId":""}), false),
            (json!({"refType":"load_case", "refId":"x".repeat(161)}), false),
            (json!({"refType":"load_case", "refId":"lc-1", "invented":true}), false),
        ] {
            assert_eq!(catalog.validate_input(Tool::ReadResults, &read(json!({"kinds":[], "entityRefs":[], "case":case}))).is_ok(), ok, "{case}");
        }
        let summary_ids = &catalog.tools[Tool::Summary.name()].output.pointer("/properties/data/anyOf/0/properties/loadCases").unwrap().clone();
        assert!(matches_schema(summary_ids, &json!({"count":40, "ids":vec!["lc"; 32]})));
        assert!(!matches_schema(summary_ids, &json!({"count":40, "ids":vec!["lc"; 33]})));
        assert!(!matches_schema(summary_ids, &json!({"count":1, "ids":["x".repeat(161)]})));
    }

    #[test]
    fn reject_unknown_assertions_bad_references_and_cycles() {
        let mut root: Value = serde_json::from_str(SOURCE).unwrap();
        root["definitions"]["summaryInput"]["not"] = json!({});
        assert!(Catalog::from_source(&root.to_string()).is_err());
        root["definitions"]["summaryInput"].as_object_mut().unwrap().remove("not");
        for bad in [json!(""), json!(1), json!("d".repeat(4097))] {
            root["definitions"]["summaryInput"]["description"] = bad;
            assert!(Catalog::from_source(&root.to_string()).is_err());
        }
        root["definitions"]["summaryInput"]["description"] = json!("guidance only");
        assert!(Catalog::from_source(&root.to_string()).is_ok());
        root["definitions"]["summaryInput"].as_object_mut().unwrap().remove("description");
        root["definitions"]["summaryInput"]
            .as_object_mut()
            .unwrap()
            .remove("not");
        root["definitions"]["summaryInput"]["$ref"] = json!("#/definitions/absent");
        assert!(Catalog::from_source(&root.to_string()).is_err());
        root["definitions"]["summaryInput"] = json!({"$ref":"#/definitions/summaryInput"});
        assert!(Catalog::from_source(&root.to_string()).is_err());
        root["definitions"]["summaryInput"] = json!({"$ref":"#/definitions/absent"});
        assert!(Catalog::from_source(&root.to_string()).is_err());
    }

    #[test]
    fn numeric_equality_does_not_round_large_integers() {
        let schema = json!({"uniqueItems":true});
        assert!(!matches_schema(&schema, &json!([1, 1.0])));
        assert!(matches_schema(
            &schema,
            &json!([9007199254740993_u64, 9007199254740992.0])
        ));
        assert!(number_at_least(json!(u64::MAX).as_number().unwrap(), 0));
        assert!(!number_at_most(json!(u64::MAX).as_number().unwrap(), 50));
    }
}
