//! A deliberate personal open grants access to this snapshot in this project.
use super::{Implementation, Registration, Retention, SourceDialog, State, open_library};
use crate::memory_pool::{AdmissionClass, CommandLease, CommandLedger, Lease};
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use std::{collections::BTreeMap, ops::Range, path::Path, sync::Arc};
use swbpipe_libraries::Library;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Retain(SourceDialog {
            title: "Open library for use",
            filter: "Library",
            extension: "json",
            warning: "",
            act: "Opening a library for use",
            unavailable: "Use the window to choose a library for use",
        }, prepare),
        integers: &[],
    }
}

pub(super) mod assignment;

pub(super) type Libraries = BTreeMap<String, Arc<Opened>>;

pub(super) struct Opened {
    pub library: Library,
    pub text: String,
    // Why: The checked record names and the projection share the same sorted order.
    records: Vec<(String, Range<usize>)>,
    _grant: CommandLease,
}

impl Opened {
    pub fn ordinal(&self, index: usize) -> Option<&str> {
        self.records
            .get(index)
            .map(|(_, span)| &self.text[span.clone()])
    }

    pub fn named(&self, name: &str) -> Option<&str> {
        self.ordinal(
            self.records
                .binary_search_by(|(id, _)| id.as_str().cmp(name))
                .ok()?,
        )
    }
}

#[derive(Deserialize)]
struct Projection<'a> {
    #[serde(borrow)]
    records: Vec<&'a RawValue>,
}

fn indexed(library: Library, answer: &Value, grant: CommandLease) -> Result<Opened, String> {
    let text = serde_json::to_string(answer).map_err(|e| e.to_string())?;
    // Why: Borrow the exact encoded spans, including escapes, without reparsing any quantities.
    let parts: Projection<'_> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let records = library
        .records()
        .keys()
        .zip(parts.records)
        .map(|(id, part)| {
            let raw = part.get();
            let start = raw.as_ptr() as usize - text.as_ptr() as usize;
            (id.clone(), start..start + raw.len())
        })
        .collect();
    Ok(Opened {
        library,
        text,
        records,
        _grant: grant,
    })
}

fn prepare(path: &Path, mut grant: Lease) -> Result<Retention, String> {
    let request = grant.bytes();
    let library = open_library::load(path, &mut grant)?;
    let large = "The library is too large to keep open";
    let refused = "Memory unavailable to keep this library open";
    let projection = open_library::prices::retained(&library)
        .and_then(|n| n.checked_add(4096))
        .ok_or(large)?;
    let mut reply = CommandLedger::seed(grant);
    reply
        .grow_to(reply.bytes().checked_add(projection).ok_or(large)?)
        .map_err(|_| refused)?;
    let mut answer = open_library::snapshot(&library);
    let instance = if library.records().is_empty() {
        None
    } else {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| "Cannot identify the open library")?;
        Some(format!("{:032x}", u128::from_be_bytes(bytes)))
    };
    answer["instance"] = json!(instance);
    let wire = open_library::prices::serialization(&answer).ok_or(large)?;
    let response = request
        .checked_add(projection)
        .and_then(|n| n.checked_add(wire))
        .ok_or(large)?;
    let pending = if let Some(id) = instance {
        // Why: Allow a tree each for the checked data and the name index, plus the encoded snapshot.
        let retained = projection
            .checked_mul(2)
            .and_then(|n| n.checked_add(wire))
            .ok_or(large)?;
        let held = reply
            .ledger()
            .acquire(retained, AdmissionClass::Interactive)
            .map_err(|_| refused)?;
        Some((id, Arc::new(indexed(library, &answer, held)?)))
    } else {
        drop(library);
        None
    };
    reply.grow_to(response).map_err(|_| refused)?;
    let (reply, _) = reply.into_custody();
    Ok(Retention {
        reply,
        publish: Box::new(move |state: &mut State| {
            if let Some((id, held)) = pending {
                let entry = state.get::<Libraries>().entry(id);
                let std::collections::btree_map::Entry::Vacant(slot) = entry else {
                    return Err("Choose the library again to identify it".into());
                };
                slot.insert(held);
            }
            Ok(answer)
        }),
    })
}

#[cfg(test)]
mod tests;
