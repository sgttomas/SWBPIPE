//! A decoded object presented as a content source that keeps every promise of `SourceObject`:
//! its members listed once each, peeked without staging, walked in ascending UTF-16 order of the
//! name, each object and list given only by walk (a `provenance` member as a value), and only its
//! listed names answered.
#![allow(dead_code)]

use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_decision::{Member, Peek, SourceList, SourceObject, WalkStopped};
use serde_json::{Map, Value};
use std::borrow::Cow;

pub struct ObjectSource<'a>(pub &'a Map<String, Value>);
pub struct ListSource<'a>(pub &'a Vec<Value>);

fn by_walk(name: &str, value: &Value) -> bool {
    name != "provenance" && (value.is_object() || value.is_array())
}

fn hand<'v>(value: &'v Value, visit: &mut dyn FnMut(Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
    match value {
        Value::Object(map) => visit(Member::Object(&ObjectSource(map))),
        Value::Array(items) => visit(Member::List(&ListSource(items))),
        scalar => visit(Member::Value(scalar)),
    }
}

impl SourceObject for ObjectSource<'_> {
    fn member_names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }

    fn peek(&self, name: &str) -> Option<Peek<'_>> {
        let value = self.0.get(name)?;
        Some(match value {
            Value::Object(_) if by_walk(name, value) => Peek::Object,
            Value::Array(_) if by_walk(name, value) => Peek::List,
            _ => Peek::Value(Cow::Borrowed(value)),
        })
    }

    fn walk(&self, visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        let mut members: Vec<(&String, &Value)> = self.0.iter().collect();
        members.sort_by(|a, b| utf16_cmp(a.0, b.0));
        for (name, value) in members {
            if by_walk(name, value) {
                hand(value, &mut |member| visit(name, member))?;
            } else {
                visit(name, Member::Value(value))?;
            }
        }
        Ok(())
    }
}

impl SourceList for ListSource<'_> {
    fn walk(&self, visit: &mut dyn FnMut(Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        for entry in self.0 {
            hand(entry, visit)?;
        }
        Ok(())
    }
}
