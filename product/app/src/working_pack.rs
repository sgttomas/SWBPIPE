//! The rule pack open beside the model. Its edits share the model's history.
use open_pipe_stress_operation_applier::editor::Document;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_model_records::model::{Attribution, Datum, Entry};

/// The working pack, and who gave each part of it.
#[derive(Clone, Default, Serialize)]
pub struct WorkingPack {
    #[serde(serialize_with = "written")]
    content: Option<Arc<Value>>,
    /// The source of the whole text and of each limit changed since, by its slot.
    text: Option<Attribution>,
    limits: BTreeMap<String, Attribution>,
}

fn written<S: serde::Serializer>(content: &Option<Arc<Value>>, to: S) -> Result<S::Ok, S::Error> {
    content.as_deref().serialize(to)
}

impl WorkingPack {
    fn replace(&mut self, target: &str, entry: &Entry) -> Result<(), String> {
        let Datum::Text(text) = &entry.value else {
            return Err("Write the rule pack as text".into());
        };
        if target != "rule_pack" {
            return Err("The working pack is named rule_pack".into());
        }
        let content: Value =
            serde_json::from_str(Canonical::parse(text)?.text()).map_err(|error| error.to_string())?;
        if !content.is_object() {
            return Err("A rule pack is one JSON object".into());
        }
        self.content = Some(Arc::new(content));
        self.text = Some(entry.source.clone());
        self.limits.clear();
        Ok(())
    }

    fn set_limit(&mut self, slot: &str, entry: &Entry) -> Result<(), String> {
        let Datum::Quantity(limit) = &entry.value else {
            return Err("Give the limit as a number with its unit".into());
        };
        let content = self.content.as_mut().ok_or("No rule pack is open")?;
        let slots = Arc::make_mut(content).get_mut("value_slots").and_then(Value::as_array_mut);
        let mut named = slots.into_iter().flatten().filter(|one| one["slot_id"].as_str() == Some(slot));
        let (Some(held), None) = (named.next(), named.next()) else {
            return Err(format!("The rule pack does not hold one limit named {slot}"));
        };
        held["supplied_value"] = json!({"value": limit.value, "unit_ref": limit.unit});
        self.limits.insert(slot.into(), entry.source.clone());
        Ok(())
    }
}

impl Document for WorkingPack {
    fn write(&mut self, operation: &str, target: &str, entries: &BTreeMap<String, Entry>) -> Result<(), String> {
        let given = |field: &str| entries.get(field).ok_or_else(|| format!("Give the {field}"));
        match operation {
            "write_rule_pack" => self.replace(target, given("text")?),
            "set_rule_limit" => self.set_limit(target, given("limit")?),
            _ => Err(format!("{operation} does not change a rule pack")),
        }
    }

    // Why: An unfinished pack is open like any other. Evaluation says what it lacks.
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}
