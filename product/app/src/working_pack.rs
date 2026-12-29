//! The rule pack open beside the model. Its edits share the model's history.
use open_pipe_stress_operation_applier::editor::{Catalogue, Change, Document};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_model_records::model::{Attribution, Author, Confirmation, Datum, Entry};
use swbpipe_rules::expression_evaluator::DEEPEST_PART;

struct PackEdits {
    text: Option<String>,
    limit: Option<String>,
}

// Why: An installation may omit either edit. Only the packaged catalogue says what it offers.
static EDITS: LazyLock<PackEdits> = LazyLock::new(|| {
    let packaged = crate::capabilities::OPERATIONS;
    let files: crate::resources::Files = serde_json::from_slice(packaged).expect("packaged operations");
    let list = Catalogue::from_resources(files).expect("validated operation catalogue");
    PackEdits {
        text: list.operation("write_rule_pack").ok().map(|op| op.name.clone()),
        limit: list.operation("set_rule_limit").ok().map(|op| op.name.clone()),
    }
});

/// The working pack, and who gave its text and each limit changed since, by its slot.
#[derive(Clone, Default, Serialize)]
pub struct WorkingPack {
    #[serde(serialize_with = "written")]
    content: Option<Arc<Value>>,
    text: Option<Attribution>,
    #[serde(serialize_with = "marks")]
    limits: Arc<BTreeMap<String, Attribution>>,
}

fn marks<S: serde::Serializer>(limits: &BTreeMap<String, Attribution>, to: S) -> Result<S::Ok, S::Error> {
    limits.serialize(to)
}

fn written<S: serde::Serializer>(content: &Option<Arc<Value>>, to: S) -> Result<S::Ok, S::Error> {
    content.as_deref().serialize(to)
}

fn draft(text: &str) -> Result<Value, String> {
    // Why: Four steps to the expression, two per aggregate and four to a table cell exceed the JSON default.
    const MAX_PATH: usize = 4 + 2 * DEEPEST_PART + 4;
    let refusal = Cell::new(None);
    let checked = Canonical::declared(text, |path| {
        if path.len() > MAX_PATH {
            refusal.set(Some("The document nests too deeply for a rule pack"));
        }
        // Why: This member would make serde_json reinterpret a string as another document.
        if path.last().is_some_and(|key| key == "$serde_json::private::RawValue") {
            refusal.set(Some("Reserved RawValue member in rule pack"));
        }
        None
    })?;
    if let Some(reason) = refusal.get() {
        return Err(reason.into());
    }
    // Why: The iterative check bounds every path, including empty containers, before this recursive read.
    let mut reader = serde_json::Deserializer::from_str(checked.text());
    reader.disable_recursion_limit();
    Value::deserialize(&mut reader).map_err(|error| error.to_string())
}

impl WorkingPack {
    fn replace(&mut self, target: &str, entry: &Entry) -> Result<(), String> {
        let Datum::Text(text) = &entry.value else {
            return Err("Write the rule pack as text".into());
        };
        if target != "rule_pack" {
            return Err("The working pack is named rule_pack".into());
        }
        let content = draft(text)?;
        if !content.is_object() {
            return Err("A rule pack is one JSON object".into());
        }
        self.content = Some(Arc::new(content));
        self.text = Some(entry.source.clone());
        self.limits = Arc::default();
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
        let value = json!({"value": limit.value, "unit_ref": limit.unit});
        if held["supplied_value"]["value"].as_f64().map(f64::to_bits) == Some(limit.value.to_bits())
            && held["supplied_value"]["unit_ref"] == limit.unit {
            return Err(format!("The limit {slot} is unchanged"));
        }
        held["supplied_value"] = value;
        Arc::make_mut(&mut self.limits).insert(slot.into(), entry.source.clone());
        Ok(())
    }
}

impl Document for WorkingPack {
    fn history_key(operation: &str, target: &str, field: &str) -> (String, String) {
        // Why: Confirming the pack does not replace it or change which limits belong to it.
        if Some(operation) == EDITS.text.as_deref() && field == "confirm" {
            return (operation.into(), field.into());
        }
        (operation.into(), target.into())
    }

    fn history_parent(operation: &str, _: &str, field: &str) -> Option<(String, String)> {
        let parent = EDITS.text.as_ref()?;
        (Some(operation) == EDITS.limit.as_deref() || field == "confirm").then(|| (parent.clone(), "rule_pack".into()))
    }

    fn validate_change(&self, before: &Self, change: &Change) -> Result<(), String> {
        if change.entries.contains_key("text") {
            if let (Some(old), Some(new)) = (&before.content, &self.content) {
                // Why: An edit and a rewrite can spell the same limit as 80.0 and 80.
                if Canonical::parse(&old.to_string())?.text() == Canonical::parse(&new.to_string())?.text() {
                    return Err("The rule pack is unchanged".into());
                }
            }
        }
        Ok(())
    }

    fn write(&mut self, operation: &str, target: &str, entries: &BTreeMap<String, Entry>) -> Result<(), String> {
        if let Some(confirm) = entries.get("confirm") {
            if confirm.source.author != Author::Person {
                return Err("Only the person can confirm a rule pack change".into());
            }
            if entries.len() != 1 || confirm.value != Datum::Flag(true) {
                return Err("Confirm the existing value without editing it".into());
            }
            let source = match operation {
                name if Some(name) == EDITS.text.as_deref() && target == "rule_pack" => self.text.as_mut(),
                name if Some(name) == EDITS.limit.as_deref() => Arc::make_mut(&mut self.limits).get_mut(target),
                _ => None,
            }.filter(|entry| entry.pending).ok_or("No pending rule pack change here")?;
            source.pending = false;
            source.confirmation = Some(Confirmation { by: Author::Person, change: operation.into() });
            return Ok(());
        }
        let given = |field: &str| entries.get(field).ok_or_else(|| format!("Give the {field}"));
        match operation {
            name if Some(name) == EDITS.text.as_deref() => self.replace(target, given("text")?),
            name if Some(name) == EDITS.limit.as_deref() => self.set_limit(target, given("limit")?),
            _ => Err(format!("{operation} does not change a rule pack")),
        }
    }

    // Why: An unfinished pack is open like any other. Evaluation says what it lacks.
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn limit_marks_share_until_written_and_keep_their_wire_shape() {
    use swbpipe_model_records::model::{Origin, Quantity};
    let mut pack = WorkingPack::default();
    let pending = |value| Entry {
        value,
        source: Attribution {
            origin: Origin::EnteredByAssistant {},
            author: Author::Assistant,
            pending: true,
            confirmation: None,
            note: None,
        },
    };
    let text = pending(Datum::Text(r#"{"value_slots":[{"slot_id":"a"}]}"#.into()));
    let limit = |value| {
        pending(Datum::Quantity(Quantity {
            value,
            unit: "mm".into(),
        }))
    };
    pack.replace("rule_pack", &text).unwrap();
    pack.set_limit("a", &limit(90.)).unwrap();
    let old = pack.clone();
    assert!(Arc::ptr_eq(&old.limits, &pack.limits));
    let wire = serde_json::to_value(&old).unwrap();
    assert_eq!(wire["limits"], json!({"a":limit(90.).source}));
    pack.set_limit("a", &limit(70.)).unwrap();
    assert!(!Arc::ptr_eq(&old.limits, &pack.limits));
    let mut confirm = pending(Datum::Flag(true));
    confirm.source.author = Author::Person;
    let mut copy = old.clone();
    copy.write("set_rule_limit", "a", &BTreeMap::from([("confirm".into(), confirm)]))
        .unwrap();
    assert!(Arc::ptr_eq(
        copy.content.as_ref().unwrap(),
        old.content.as_ref().unwrap()
    ));
    assert!(!Arc::ptr_eq(&copy.limits, &old.limits));
    assert!(!copy.limits["a"].pending);
    let mut replaced = old.clone();
    replaced.replace("rule_pack", &text).unwrap();
    assert_eq!(serde_json::to_value(&replaced).unwrap()["limits"], json!({}));
    assert_eq!(serde_json::to_value(&old).unwrap(), wire);
}
