//! Measure the live allocation envelopes on this test thread, including both blocks of a resize.
#[path = "support/editor.rs"]
mod fixture;
use open_pipe_stress_canonical_json::model::{Author, Entry};
use open_pipe_stress_operation_applier::editor::{
    Catalogue, Document, Editor, History, OpenDocument, Travel,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
    path::Path,
};

#[derive(Clone, Copy, Default, Debug)]
struct Usage {
    live: isize,
    peak: isize,
}

thread_local! {
    static USAGE: Cell<Option<Usage>> = const { Cell::new(None) };
}

fn envelope(size: usize) -> usize {
    if size == 0 {
        0
    } else {
        size.checked_next_power_of_two()
            .unwrap_or(usize::MAX)
            .max(16)
    }
}

fn record(bytes: isize) {
    let _ = USAGE.try_with(|cell| {
        if let Some(mut seen) = cell.get() {
            seen.live = seen.live.saturating_add(bytes);
            seen.peak = seen.peak.max(seen.live);
            cell.set(Some(seen));
        }
    });
}

struct Meter;
// SAFETY: Forward unchanged to System. The default realloc allocates before freeing the old block.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            record(envelope(layout.size()) as isize);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        record((envelope(layout.size()) as isize).saturating_neg());
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn measure(act: impl FnOnce()) -> Usage {
    USAGE.set(Some(Usage::default()));
    act();
    USAGE.take().unwrap()
}

#[derive(Clone, Default)]
struct Pack(Vec<u8>);
impl Document for Pack {
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
    fn write(&mut self, _: &str, target: &str, _: &BTreeMap<String, Entry>) -> Result<(), String> {
        let index = target.parse::<usize>().unwrap();
        self.0[index] = 1;
        Ok(())
    }
}
impl OpenDocument for Pack {
    fn replacement_key() -> (String, String) {
        ("pack".into(), "all".into())
    }
    fn retained_bytes(&self) -> usize {
        envelope(self.0.capacity())
    }
}
fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}
fn history(list: &Catalogue, pack: Pack) -> History<'_, Pack> {
    History::new(Editor::new(list, fixture::document(), pack).unwrap())
}

#[test]
fn repeated_opens_and_travel_fit_the_reservation_at_buffer_growth_boundaries() {
    let list = catalogue();
    for (count, length) in [(200, 1), (1, 262_145), (40, 65_537), (257, 1), (513, 1)] {
        let mut h = history(&list, Pack::default());
        let request = "r".repeat(length);
        let usage = measure(|| {
            for _ in 0..count {
                h.open_other(&request, Pack::default()).unwrap();
            }
            for _ in 0..2 {
                for action in [Travel::Undo, Travel::Redo] {
                    for _ in 0..count {
                        h.travel(Author::Person, "go", action).unwrap();
                    }
                }
            }
            for _ in 0..count {
                h.travel(Author::Person, "go", Travel::Undo).unwrap();
            }
        });
        println!(
            "{count} opens, request {length}, {usage:?}, retained {}, peak {}",
            h.retained_open_bytes(),
            h.peak_open_bytes()
        );
        assert!(usage.live > 0 && usage.live as usize <= h.retained_open_bytes());
        assert!(usage.peak as usize <= h.peak_open_bytes());
        assert_eq!(h.last_open_step(), None);
    }
}

#[test]
fn a_carried_root_stays_priced_after_a_smaller_open_and_independent_edits() {
    let list = catalogue();
    let slot = list.operation("set_rule_limit").unwrap();
    let mut old = history(&list, Pack::default());
    let size = 262_145;
    old.open_other("first", Pack(vec![0; size])).unwrap();
    let admission = History::opening_cost(old.other()).unwrap();
    let mut h = history(&list, old.other().clone());
    assert_eq!(h.current_open_cost().unwrap(), admission);
    assert_eq!(h.last_open_step(), None);
    let root = h.retained_open_bytes();
    let root_peak = h.peak_open_bytes();
    let usage = measure(|| {
        h.open_other("tiny", Pack(vec![0; 64])).unwrap();
        h.travel(Author::Person, "back", Travel::Undo).unwrap();
        for i in 0..34 {
            let edit = serde_json::json!({"id":"limit","operation":slot.name,"arguments":{
                "target":i.to_string(),"values":{"limit":{"value":80,"unit":"MPa"}}}});
            h.apply(Author::Person, "edit", &edit.to_string()).unwrap();
        }
        h.travel(Author::Person, "back", Travel::UndoStep(2))
            .unwrap();
    });
    println!(
        "carried root {root}/{root_peak}, {usage:?}, peak {}",
        h.peak_open_bytes()
    );
    assert_eq!(h.other().0[0], 0);
    assert_eq!(h.other().0[33], 1);
    assert!(root >= envelope(size));
    assert!(root_peak >= 64 * envelope(size));
    assert!(usage.peak as usize <= h.peak_open_bytes());
}
