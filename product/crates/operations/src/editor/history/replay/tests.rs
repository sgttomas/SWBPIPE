//! Compare what each retained edit reads and writes, independently of a whole-session replay.
#![cfg(test)]
use super::*;
use crate::editor::{Catalogue, RecordProvider, Snapshot, Sources, Travel, Values};
use open_pipe_stress_canonical_json::model::{Author, Datum, Field, Quantity};
use serde_json::json;
use std::path::Path;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

#[path = "../../../../tests/support/editor.rs"]
mod fixture;

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn equivalent(original: &RecordChange, replayed: &RecordChange, target: &str) -> bool {
    super::equivalent(original, replayed, target, |_, _| false)
}

fn pair(before: &Record, after: &Record) -> RecordChange {
    let snapshot = |row: &Record| {
        Some(Snapshot {
            position: Some(0),
            record: row.clone(),
        })
    };
    RecordChange {
        before: snapshot(before),
        after: snapshot(after),
    }
}

#[test]
fn a_different_identity_kind_owner_or_kept_attribute_is_never_a_matching_snapshot() {
    let data = fixture::document();
    let row = data.get("pipe").unwrap();
    let original = pair(row, row);
    let mut moved = original.clone();
    moved.before.as_mut().unwrap().position = Some(14);
    assert!(equivalent(&original, &moved, "pipe"));
    for kind in 0..4 {
        let mut different = row.clone();
        match kind {
            0 => different.id.push('x'),
            1 => different.kind = "valve".into(),
            2 => different.source.note = Some("another row".into()),
            _ => different.kept[0].bytes[1] = 12,
        }
        for altered in [pair(row, &different), pair(&different, row)] {
            assert!(!equivalent(&original, &altered, "pipe"));
        }
        let mut created = original.clone();
        created.before = None;
        let mut other = pair(row, &different);
        other.before = None;
        assert!(!equivalent(&created, &other, "pipe"));
        let mut deleted = original.clone();
        deleted.after = None;
        let mut other = pair(&different, row);
        other.after = None;
        assert!(!equivalent(&deleted, &other, "pipe"));
    }
}

#[test]
fn a_collateral_write_must_be_the_same_membership_change_with_surviving_items_in_order() {
    let data = fixture::document();
    let row = data.get("case").unwrap();
    let members = |names: &str| {
        let mut r = row.clone();
        r.fields
            .get_mut("loads")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .value = Datum::List(names.split_whitespace().map(String::from).collect());
        r
    };
    let change = |from, to| pair(&members(from), &members(to));
    let original = change("a b c", "a c d");
    let retained = change("a x b c", "a x c d");
    assert!(equivalent(&original, &retained, "load"));
    assert!(!equivalent(&original, &retained, "case"));
    for different in [
        change("a x b c", "a x d c e"),
        change("a x b c", "a c d"),
        change("a x b c", "x a c d"),
        change("a b c", "a b c"),
        change("a x b c", "a x b c"),
        change("a c b", "a c e"),
    ] {
        assert!(!equivalent(&original, &different, "load"));
        assert!(!equivalent(&different, &original, "load"));
    }
    let resisted = |entered: &str, offered: &str, author: Author| {
        let list = |names: &str| Datum::List(names.split_whitespace().map(String::from).collect());
        let mut r = row.clone();
        let mut entry = row.fields["loads"].entered.clone().unwrap();
        entry.value = list(entered);
        entry.source.author = author;
        let field = Field {
            entered: Some(entry),
            offered: Some(list(offered)),
        };
        r.fields.insert("resisted_loads".into(), field);
        r
    };
    let [person, tool] = [Author::Person, Author::Assistant];
    let step = |from: [&str; 2], to: [&str; 2], author| {
        pair(
            &resisted(from[0], from[1], tool),
            &resisted(to[0], to[1], author),
        )
    };
    let first = step(["b c", "c b"], ["c", "c"], person);
    let again = step(["a b c", "c a b"], ["a c", "c a"], person);
    assert!(equivalent(&first, &again, "b"));
    assert!(!equivalent(&first, &again, "case"));
    for different in [
        step(["a b c", "c a b"], ["a c", "c a"], tool),
        step(["a b c", "c a b"], ["c a", "c a"], person),
        step(["a b c", "c a b"], ["a c", "a c"], person),
        step(["a b c", "c a b"], ["c", "c a"], person),
        step(["a b c", "c a b"], ["a c", "c"], person),
        step(["a b c", "c a b"], ["a c", "c a b"], person),
        step(["a b c", "c a b"], ["a b c", "c a"], tool),
    ] {
        assert!(!equivalent(&first, &different, "b"));
        assert!(!equivalent(&different, &first, "b"));
    }
    let mut before = row.clone();
    let mut after = members("b");
    for r in [&mut before, &mut after] {
        let value = r.fields.remove("loads").unwrap();
        r.fields.insert("extra".into(), value);
    }
    assert!(!equivalent(
        &pair(&before, &after),
        &pair(&after, &before),
        "elsewhere"
    ));
}

#[test]
fn a_retained_write_cannot_gain_or_lose_related_rows() {
    let list = catalogue();
    let mut h = History::new(Editor::new(&list, fixture::document(), ()).unwrap());
    let delete = list.operation("delete_line").unwrap();
    let call = json!({"id":"line","operation":delete.name,"arguments":delete.example});
    h.apply(Author::Assistant, "group", &call.to_string())
        .unwrap();
    let tx = &h.steps[0].transaction;
    let original = &tx.changes[0];
    assert_eq!(original.records.len(), 2);
    for fewer in [true, false] {
        let mut altered = original.clone();
        if fewer {
            altered.records.pop();
        } else {
            altered.records.push(original.records[0].clone());
        }
        let mut staged = (*h.opening).clone();
        let reason = tx.inputs[0]
            .apply(&mut staged, &altered, |_, _| false)
            .unwrap_err();
        assert!(matches!(reason, Refusal::Reason(r) if r.contains("depends on the selected work")));
    }
}

struct CountingSource(Arc<AtomicUsize>);
impl RecordProvider for CountingSource {
    fn select(&self, kind: &str, entry: &str) -> Result<(Values, Origin), String> {
        assert_eq!(kind, "section");
        self.0.fetch_add(1, Ordering::SeqCst);
        let size = if entry == "bad" { -1. } else { 12. };
        let values = Values::from([(
            "wall_thickness".to_owned(),
            Datum::Quantity(Quantity {
                value: size,
                unit: "mm".into(),
            }),
        )]);
        Ok((
            values,
            Origin::Library {
                file: "test".into(),
                version: "1".into(),
                content_sha256: "a".repeat(64),
                record: entry.into(),
            },
        ))
    }
}

#[test]
fn redo_uses_the_original_typed_selection_even_after_checkpointing() {
    let list = catalogue();
    let calls = Arc::new(AtomicUsize::new(0));
    let mut sources = Sources::default();
    sources
        .add_provider("sample", CountingSource(calls.clone()))
        .unwrap();
    let mut h = History::new(
        Editor::new(&list, fixture::document(), ())
            .unwrap()
            .with_sources(sources),
    );
    let select = |entry: &str| {
        json!({"id":"read","operation":"apply_library_record","arguments":{
        "target":"section","provider":"sample","entry":entry}})
        .to_string()
    };
    let before = h.model().stored().to_owned();
    assert!(h
        .apply(Author::Assistant, "request", &select("bad"))
        .is_err());
    assert_eq!(h.steps().count(), 0);
    assert_eq!(h.model().stored(), before);
    let change = h
        .apply(Author::Assistant, "request", &select("size"))
        .unwrap();
    let after = h.model().stored().to_owned();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let mut checkpoint = h.clone();
    checkpoint
        .travel(Author::Person, "back", Travel::Undo)
        .unwrap();
    assert_eq!(checkpoint.model().stored(), before);
    assert_eq!(
        checkpoint
            .travel(Author::Person, "restore", Travel::Redo)
            .unwrap()
            .changes,
        change
    );
    assert_eq!(checkpoint.model().stored(), after);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
