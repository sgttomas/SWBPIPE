//! Pool charge for a detached working pack. History accounts for the outer Arc.
use super::{Attribution, Value, WorkingPack};
use crate::ingress::allocation_envelope;
use swbpipe_model_records::model::Origin;

fn price(bytes: usize) -> usize {
    allocation_envelope(bytes as u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(usize::MAX)
}

// Why: B-tree nodes have 11 slots and up to 12 edges. Each non-root holds at least five entries.
fn nodes<T>(len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let leaf = 11 * size_of::<(String, T)>() + 2 * size_of::<usize>();
    if len < 11 {
        return price(leaf);
    }
    price(leaf + 12 * size_of::<usize>()).saturating_mul(1 + (len - 1) / 5)
}

fn text(s: &String) -> usize {
    price(s.capacity())
}

fn value(v: &Value) -> usize {
    match v {
        Value::String(s) => text(s),
        Value::Array(items) => {
            let bytes = price(items.capacity().saturating_mul(size_of::<Value>()));
            items
                .iter()
                .fold(bytes, |n, item| n.saturating_add(value(item)))
        }
        Value::Object(map) => map
            .iter()
            .fold(nodes::<Value>(map.len()), |n, (key, item)| {
                n.saturating_add(text(key)).saturating_add(value(item))
            }),
        _ => 0,
    }
}

fn mark(a: &Attribution) -> usize {
    let origin = match &a.origin {
        Origin::Entered {} | Origin::EnteredByAssistant {} => 0,
        Origin::Proposed { proposal } => text(proposal),
        Origin::Carried { record, field } => text(record).saturating_add(text(field)),
        Origin::Imported { file, record } => text(file).saturating_add(text(record)),
        Origin::Library {
            file,
            record,
            version,
            content_sha256,
        } => text(file)
            .saturating_add(text(record))
            .saturating_add(text(version))
            .saturating_add(text(content_sha256)),
    };
    origin
        .saturating_add(a.note.as_ref().map_or(0, text))
        .saturating_add(a.confirmation.as_ref().map_or(0, |c| text(&c.change)))
}

pub(super) fn shared<T>() -> usize {
    let header = (2 * size_of::<usize>()).max(align_of::<T>());
    price(header + size_of::<T>())
}

pub(super) fn heap(pack: &WorkingPack) -> usize {
    let content = pack
        .content
        .as_deref()
        .map_or(0, |v| shared::<Value>().saturating_add(value(v)));
    let base = content.saturating_add(pack.text.as_ref().map_or(0, mark));
    let Some(limits) = pack.limits.as_deref() else {
        return base;
    };
    let base = base
        .saturating_add(shared::<std::collections::BTreeMap<String, Attribution>>())
        .saturating_add(nodes::<Attribution>(limits.len()));
    limits.iter().fold(base, |n, (slot, source)| {
        n.saturating_add(text(slot)).saturating_add(mark(source))
    })
}
