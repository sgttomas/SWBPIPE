//! The relay checks the actual Responses request before opening its upstream connection.
//! Expected parameters come from the host catalog. Codex 0.171 sends a reduced schema;
//! the dispatcher still validates every call against the full schema.
use super::super::{
    catalog::{Catalog, NAMESPACE, NAMESPACE_DESCRIPTION},
    framing,
    relay_policy::Failure,
};
use crate::{ingress, solve_jobs::SolveJobRegistry};
use serde_json::{json, Value};

pub(super) struct Offer {
    functions: Vec<Value>,
}

impl Offer {
    pub fn load() -> Result<Self, Failure> {
        let catalog = Catalog::load().map_err(|_| Failure::Configuration)?;
        let mut functions = Vec::new();
        for tool in catalog.declarations() {
            let input = &tool["inputSchema"];
            let mut schema = parameters(input, 0, false)?;
            // 0.171 compacts its normalized schema beyond 5,000 encoded bytes.
            // The expanded v5 inputs have no descriptions or definition tables.
            if serde_json::to_vec(&schema)
                .map_err(|_| Failure::Configuration)?
                .len()
                > 5000
            {
                schema = parameters(input, 0, true)?;
            }
            functions.push(
                json!({"name":tool["name"],"description":tool["description"],
                "type":"function","strict":false,"parameters":schema}),
            );
        }
        functions.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(Self { functions })
    }

    pub fn inspect(&self, body: &[u8], registry: &SolveJobRegistry) -> Result<(), Failure> {
        let bound = ingress::prescan(body).map_err(|_| Failure::ToolOffer)?;
        // Price duplicate-key inspection and serde materialization separately from the retained
        // HTTP body. All temporaries die before this lease; forward the original bytes only.
        let price = framing::reservation_bytes(bound).ok_or(Failure::Admission)?;
        let _lease = registry
            .acquire_interactive_ingress(price)
            .map_err(|_| Failure::Admission)?;
        if !framing::unique_object_members(body) {
            return Err(Failure::ToolOffer);
        }
        let mut request: Value = serde_json::from_slice(body).map_err(|_| Failure::ToolOffer)?;
        let obj = request.as_object_mut().ok_or(Failure::ToolOffer)?;
        // Refuse a remote prompt, inherited response/conversation, unrecognized tool channel
        // or future envelope we cannot inspect. Ordinary message text and call results are data.
        if !obj.keys().all(|key| {
            matches!(
                key.as_str(),
                "model"
                    | "stream"
                    | "service_tier"
                    | "input"
                    | "tools"
                    | "tool_choice"
                    | "parallel_tool_calls"
                    | "reasoning"
                    | "store"
                    | "stream_options"
                    | "include"
                    | "prompt_cache_key"
                    | "prompt_cache_options"
                    | "text"
                    | "client_metadata"
                    | "request_country"
            )
        }) || !obj
            .get("tool_choice")
            .is_none_or(|v| v.as_str() == Some("auto"))
        {
            return Err(Failure::ToolOffer);
        }
        let input = obj
            .get("input")
            .and_then(Value::as_array)
            .ok_or(Failure::ToolOffer)?;
        if !input.iter().all(|item| self.known_history_item(item)) {
            return Err(Failure::ToolOffer);
        }
        let tools = obj
            .get_mut("tools")
            .and_then(Value::as_array_mut)
            .ok_or(Failure::ToolOffer)?;
        let [namespace] = tools.as_mut_slice() else {
            return Err(Failure::ToolOffer);
        };
        if namespace["type"] != "namespace"
            || namespace["name"] != NAMESPACE
            || namespace["description"] != NAMESPACE_DESCRIPTION
            || namespace.as_object().is_none_or(|map| map.len() != 4)
        {
            return Err(Failure::ToolOffer);
        }
        let actual = namespace
            .get_mut("tools")
            .and_then(Value::as_array_mut)
            .ok_or(Failure::ToolOffer)?;
        if actual.len() != self.functions.len() {
            return Err(Failure::ToolOffer);
        }
        actual.sort_unstable_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        if *actual != self.functions {
            return Err(Failure::ToolOffer);
        }
        Ok(())
    }

    fn known_history_item(&self, item: &Value) -> bool {
        let content = |key: &str, kinds: &[&str]| {
            item[key].as_array().is_some_and(|parts| {
                parts
                    .iter()
                    .all(|p| p["type"].as_str().is_some_and(|kind| kinds.contains(&kind)))
            })
        };
        // Accept history that represents conversation or one of our own calls.
        // Tool-search results, tool-reference blocks and additional_tools can extend
        // the effective offer even when the request's top-level list looks correct.
        match item["type"].as_str() {
            Some("message") => content(
                "content",
                &["input_text", "output_text", "input_image", "input_audio"],
            ),
            Some("agent_message") => content("content", &["input_text", "encrypted_content"]),
            Some("reasoning") => {
                (item["summary"].is_null() || content("summary", &["summary_text"]))
                    && (item["content"].is_null()
                        || content("content", &["reasoning_text", "text"]))
            }
            Some("function_call") => {
                item["namespace"] == NAMESPACE
                    && self.functions.iter().any(|f| f["name"] == item["name"])
            }
            Some("function_call_output") => {
                item["output"].is_string()
                    || content(
                        "output",
                        &[
                            "input_text",
                            "input_image",
                            "input_audio",
                            "encrypted_content",
                        ],
                    )
            }
            _ => false,
        }
    }

    #[cfg(test)]
    fn request(&self) -> Value {
        json!({"model":"fixture","stream":true,"input":[{"type":"message","role":"user","content":[{"type":"input_text","text":"hello"}]}],
            "tools":[{"type":"namespace","name":NAMESPACE,"description":NAMESPACE_DESCRIPTION,"tools":self.functions}]})
    }
}

// Supported subset of the expanded SWBPIPE input schemas. Unknown catalog constructs
// require qualification before they can be offered. Bounds removed by the supplier
// stay present in the host's Catalog::validate_input and lexical argument guards.
fn parameters(schema: &Value, depth: usize, compact: bool) -> Result<Value, Failure> {
    let object = schema.as_object().ok_or(Failure::Configuration)?;
    if compact
        && depth >= 3
        && ["items", "properties", "additionalProperties", "anyOf"]
            .iter()
            .any(|k| object.contains_key(*k))
    {
        return Ok(json!({}));
    }
    let mut out = serde_json::Map::new();
    for (name, value) in object {
        let projected = match name.as_str() {
            "type" | "required" | "additionalProperties" | "enum" | "minItems" => value.clone(),
            "const" => {
                out.insert("enum".into(), json!([value]));
                continue;
            }
            "properties" => Value::Object(
                value
                    .as_object()
                    .ok_or(Failure::Configuration)?
                    .iter()
                    .map(|(key, child)| Ok((key.clone(), parameters(child, depth + 1, compact)?)))
                    .collect::<Result<_, Failure>>()?,
            ),
            "items" => parameters(value, depth + 1, compact)?,
            "anyOf" => Value::Array(
                value
                    .as_array()
                    .ok_or(Failure::Configuration)?
                    .iter()
                    .map(|v| parameters(v, depth + 1, compact))
                    .collect::<Result<_, _>>()?,
            ),
            "pattern" | "maxLength" | "minLength" | "minimum" | "maximum" | "maxItems"
            | "uniqueItems" => continue,
            _ => return Err(Failure::Configuration),
        };
        out.insert(name.clone(), projected);
    }
    if out.contains_key("enum") && !out.contains_key("type") {
        out.insert("type".into(), json!("string"));
    }
    if out.get("type").is_some_and(|v| v == "object") {
        out.entry("properties").or_insert_with(|| json!({}));
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
pub(super) fn fixture_request() -> Vec<u8> {
    serde_json::to_vec(&Offer::load().unwrap().request()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
    use sha2::{Digest, Sha256};

    #[test]
    fn projection_matches_the_actual_0171_responses_request() {
        // SHA-256 of the actual scripted Codex 0.171.0 provider's tools array,
        // compact JSON, object keys sorted, namespace members sorted by tool name.
        let fixture = Offer::load().unwrap().request();
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&fixture["tools"]).unwrap())
            ),
            "a48ed7366fe0ac93051a271d93d589950988d65728395e8959d5c7685c49c791"
        );
    }

    #[test]
    fn rejects_extra_or_changed_authority_in_either_channel() {
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let offer = Offer::load().unwrap();
        let check = |v: &Value| offer.inspect(&serde_json::to_vec(v).unwrap(), &registry);
        let mut reordered = offer.request();
        reordered["tools"][0]["tools"]
            .as_array_mut()
            .unwrap()
            .reverse();
        assert_eq!(check(&reordered), Ok(()));
        for change in [
            ("extra tool", "/tools/0/tools/0/name", json!("other")),
            (
                "description alone changed",
                "/tools/0/tools/0/description",
                json!("other"),
            ),
            (
                "schema changed",
                "/tools/0/tools/0/parameters",
                json!({"type":"object"}),
            ),
            (
                "nested namespace",
                "/tools/0/tools/0/type",
                json!("namespace"),
            ),
            ("server tool", "/tools/0/type", json!("web_search")),
            ("second channel", "/input/0/type", json!("additional_tools")),
            (
                "deferred offer",
                "/input/0/type",
                json!("tool_search_output"),
            ),
        ] {
            let mut mutated = offer.request();
            *mutated.pointer_mut(change.1).unwrap() = change.2;
            assert_eq!(check(&mutated), Err(Failure::ToolOffer), "{}", change.0);
        }
        let mut hidden = offer.request();
        hidden["input"][0]["content"][0]["type"] = json!("tool_reference");
        assert_eq!(check(&hidden), Err(Failure::ToolOffer));
        let mut inherited = offer.request();
        inherited["previous_response_id"] = json!("other context");
        assert_eq!(check(&inherited), Err(Failure::ToolOffer));
        // A request field alone can widen the offer: every unrecognized field is refused.
        let mut widened = offer.request();
        widened["additional_tools"] = json!([{"type":"function","name":"other","parameters":{"type":"object"}}]);
        assert_eq!(check(&widened), Err(Failure::ToolOffer));
        let mut missing = offer.request();
        missing["tools"][0]["tools"].as_array_mut().unwrap().pop();
        assert_eq!(check(&missing), Err(Failure::ToolOffer));
        let mut appended = offer.request();
        appended["tools"][0]["tools"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"function","name":"other","description":"","strict":false,"parameters":{"type":"object"}}));
        assert_eq!(check(&appended), Err(Failure::ToolOffer));
        let mut second = offer.request();
        let namespace = second["tools"][0].clone();
        second["tools"].as_array_mut().unwrap().push(namespace);
        assert_eq!(check(&second), Err(Failure::ToolOffer));
        let raw = serde_json::to_string(&offer.request()).unwrap();
        let repeated = raw.replace("\"tools\":[{", "\"tools\":[],\"tools\":[{");
        assert_eq!(
            offer.inspect(repeated.as_bytes(), &registry),
            Err(Failure::ToolOffer)
        );
    }
}
