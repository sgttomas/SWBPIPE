//! Resolve one named rule input against the copies held by the calling project.
//! The caller guards the session, request, revisions and solve, and admits owned copies.
use super::{Libraries, Opened};
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
use serde_json::Value;
use std::sync::{Arc, Weak};
use swbpipe_libraries::{LibraryKind, SourcedQuantity};
use swbpipe_rules::{
    expression_evaluator::Unit,
    pack_file::{Pack, Source},
    rule_check_runner::LibraryValue,
    rule_pack_document::decode_dimension,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::services) struct Assignment {
    input_id: String,
    instance: String,
    record: String,
    field: String,
}

// Why: A positional array or a repeated key could swap the intended input and field.
impl<'de> Deserialize<'de> for Assignment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Names;
        impl<'de> Visitor<'de> for Names {
            type Value = Assignment;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("one named library assignment")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Assignment, M::Error> {
                let mut input_id = None;
                let mut instance = None;
                let mut record = None;
                let mut field = None;
                while let Some((key, text)) = map.next_entry::<String, String>()? {
                    let slot = match key.as_str() {
                        "input_id" => &mut input_id,
                        "instance" => &mut instance,
                        "record" => &mut record,
                        "field" => &mut field,
                        _ => {
                            return Err(M::Error::custom(
                                "Unexpected member in library assignment",
                            ));
                        }
                    };
                    if text.is_empty() || text.contains('\0') || slot.replace(text).is_some() {
                        return Err(M::Error::custom(
                            "Invalid or repeated library assignment name",
                        ));
                    }
                }
                Ok(Assignment {
                    input_id: input_id.ok_or_else(|| M::Error::missing_field("input_id"))?,
                    instance: instance.ok_or_else(|| M::Error::missing_field("instance"))?,
                    record: record.ok_or_else(|| M::Error::missing_field("record"))?,
                    field: field.ok_or_else(|| M::Error::missing_field("field"))?,
                })
            }
        }
        deserializer.deserialize_map(Names)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::services) enum Refusal {
    Input,
    Closed,
    Record,
    Field,
    Unit,
    Changed,
}

pub(in crate::services) struct Selected<'a> {
    opened: &'a Arc<Opened>,
    pack: &'a Source,
    assignment: &'a Assignment,
    kind: LibraryKind,
    quantity: &'a SourcedQuantity,
}

impl Selected<'_> {
    pub fn kind(&self) -> LibraryKind {
        self.kind
    }

    pub fn field(&self) -> &str {
        &self.assignment.field
    }

    pub fn quantity(&self) -> &SourcedQuantity {
        self.quantity
    }

    pub fn origin(&self) -> swbpipe_model_records::model::Origin {
        self.opened
            .library
            .origin(&self.assignment.record)
            .expect("the selected record is borrowed")
    }

    pub fn value(&self) -> LibraryValue {
        LibraryValue {
            input_id: self.assignment.input_id.clone(),
            value: self.quantity.value,
            unit: self.quantity.unit.clone(),
        }
    }

    pub fn associate(&self) -> Association {
        Association {
            opened: Arc::downgrade(self.opened),
            pack: self.pack.clone(),
            assignment: self.assignment.clone(),
        }
    }
}

// Why: A weak association detects a reused instance key without extending the library grant.
pub(in crate::services) struct Association {
    opened: Weak<Opened>,
    pack: Source,
    assignment: Assignment,
}

impl Association {
    pub fn uses(&self, instance: &str) -> bool {
        self.assignment.instance == instance
    }

    pub fn revalidate<'a>(
        &self,
        copies: &'a Libraries,
        pack: &'a Pack,
        assignment: &'a Assignment,
    ) -> Result<Selected<'a>, Refusal> {
        if self.pack != *pack.source() || self.assignment != *assignment {
            return Err(Refusal::Changed);
        }
        let selected = resolve(copies, pack, assignment)?;
        if !self.opened.ptr_eq(&Arc::downgrade(selected.opened)) {
            return Err(Refusal::Changed);
        }
        Ok(selected)
    }
}

pub(in crate::services) fn resolve<'a>(
    copies: &'a Libraries,
    pack: &'a Pack,
    assignment: &'a Assignment,
) -> Result<Selected<'a>, Refusal> {
    let document = pack.document();
    let input = document["required_inputs"]
        .as_array()
        .ok_or(Refusal::Input)?
        .iter()
        .find(|input| input["input_id"] == assignment.input_id)
        .ok_or(Refusal::Input)?;
    let reads = |rule: &Value| {
        rule["required_input_refs"].as_array().is_some_and(|refs| {
            refs.iter()
                .any(|r| r["ref_type"] == "required_input" && r["ref_id"] == assignment.input_id)
        })
    };
    if input["source_kind"] != "private_library_value"
        || !document["check_definitions"]
            .as_array()
            .is_some_and(|rules| rules.iter().any(reads))
    {
        return Err(Refusal::Input);
    }
    let opened = copies.get(&assignment.instance).ok_or(Refusal::Closed)?;
    let record = opened
        .library
        .records()
        .get(&assignment.record)
        .ok_or(Refusal::Record)?;
    let (quantity, field_dimension) = record.quantity(&assignment.field).ok_or(Refusal::Field)?;
    let intent = &input["quantity_intent"];
    let dimension = intent["dimension"]
        .as_str()
        .and_then(decode_dimension)
        .ok_or(Refusal::Input)?;
    // Why: IF-12 reads the supplied symbol under the rule's dimension. The same symbol
    // can describe a scale reading, an interval or an unrelated custom unit.
    let field = Unit::entered(&quantity.unit, field_dimension).map_err(|_| Refusal::Unit)?;
    let supplied = Unit::entered(&quantity.unit, dimension).map_err(|_| Refusal::Unit)?;
    if !field.converts_to(&supplied) {
        return Err(Refusal::Unit);
    }
    if let Some(symbol) = intent["unit_ref"].as_str().filter(|s| !s.is_empty()) {
        let target = Unit::entered(symbol, dimension).map_err(|_| Refusal::Unit)?;
        if !field.converts_to(&target) {
            return Err(Refusal::Unit);
        }
    }
    Ok(Selected {
        opened,
        pack: pack.source(),
        assignment,
        kind: record.kind,
        quantity,
    })
}

#[cfg(test)]
mod tests;
