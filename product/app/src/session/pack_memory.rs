//! Temporary work above the raw command's reservation. The editor owns its
//! retained state. Only new allocations during this invocation are priced here.
//!
//! Count the serialized seed without building a second tree. For every draft,
//! an opening delimiter allows a first member, even on malformed input, and
//! each comma outside strings allows another. Every counter is bounded by
//! the checked byte count. Object slots at the value_slots depth include all
//! possible limit targets, including those reached by selective replay.
//!
//! One detached tree allows 1024 bytes per container for its first map node,
//! 256 per member for further nodes, short keys and growing 32-byte value
//! arrays, eight times the text for string capacity and 4 KiB for the root.
//! The canonical reader holds paths, grouped entries and quoted atoms while
//! rendering. Allow 2 KiB per member for these and number spellings, and
//! sixteen buffers at four times the text for parsing, rendering, growth and
//! comparing the two documents. Float parsing and short buffers share 64 KiB.
//!
//! A batch replaces its private draft one step at a time. Only the largest
//! scratch and tree need survive any step. Replay can also fill the cache.
//! Its maxima follow committed inputs across undo and redo, including edits
//! to independent slots. A fresh edit uses only the current and proposed
//! documents, regardless of the size of earlier packs.
use super::{Document, History, Lease, Serialize, SolveJobRegistry, Value};
use std::io::{self, Write};

const TOO_LARGE: &str = "The working rule pack is too large to price";

// Why: The outer request sees a string and cannot count the draft's objects or arrays.
#[derive(Default)]
struct Count {
    bytes: u64,
    containers: u64,
    commas: u64,
    slots: u64,
    slot_depth: u64,
    depth: u64,
    quoted: bool,
    escaped: bool,
}

impl Write for Count {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(buf.len() as u64)
            .ok_or_else(|| io::Error::other(TOO_LARGE))?;
        for &b in buf {
            if self.escaped {
                self.escaped = false;
            } else if b == b'"' {
                self.quoted = !self.quoted;
            } else if self.quoted {
                self.escaped = b == b'\\';
            } else {
                match b {
                    b'{' | b'[' => {
                        self.containers += 1;
                        self.slots += u64::from(b == b'{' && self.depth == self.slot_depth);
                        self.depth += 1;
                    }
                    b'}' | b']' => self.depth = self.depth.saturating_sub(1),
                    b',' => self.commas += 1,
                    _ => {}
                }
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Replay {
    tree: u64,
    scratch: u64,
    slots: u64,
    unit: Option<u64>,
}

impl Replay {
    fn observe(&mut self, count: Count) -> Result<(), String> {
        let bytes = u128::from(count.bytes);
        let containers = u128::from(count.containers);
        let members = containers + u128::from(count.commas);
        // Why: A first B-tree node costs 1024. Each five more entries can need another node.
        let tree = 4096 + 1024 * containers + 256 * members + 8 * bytes;
        let scratch = 65536 + 2048 * members + 64 * bytes;
        self.tree = self.tree.max(u64::try_from(tree).map_err(|_| TOO_LARGE)?);
        self.scratch = self.scratch.max(u64::try_from(scratch).map_err(|_| TOO_LARGE)?);
        self.slots = self.slots.max(count.slots);
        Ok(())
    }

    fn include(&mut self, other: Self) {
        self.tree = self.tree.max(other.tree);
        self.scratch = self.scratch.max(other.scratch);
        self.slots = self.slots.max(other.slots);
        self.unit = self.unit.max(other.unit);
    }

    fn price(self, copies: u64, edits: u64) -> Option<u64> {
        let slots = self.slots.min(edits);
        let (mut tree, mut scratch) = (self.tree, self.scratch);
        if let Some(unit) = self.unit {
            // Why: A limit can add a supplied quantity and a pending or confirmed attribution at each slot.
            let growth = unit.checked_mul(16)?.checked_add(8192)?;
            tree = tree.checked_add(slots.checked_mul(growth)?)?;
            // Why: A later whole replacement compares against the edited document in canonical form.
            let work = unit.checked_mul(384)?.checked_add(16384)?;
            scratch = scratch.checked_add(slots.checked_mul(work)?)?;
        }
        tree.checked_mul(copies)?.checked_add(scratch)
    }

    pub(super) fn edit(
        self,
        current: &impl Serialize,
        steps: &[Value],
        lease: &mut Lease,
        jobs: &SolveJobRegistry,
    ) -> Result<Self, String> {
        let mut current_size = Self::default();
        // Why: The serialized working document wraps the pack in content, one step above its value slots.
        let mut count = Count {
            slot_depth: 3,
            ..Count::default()
        };
        serde_json::to_writer(&mut count, current).map_err(|e| e.to_string())?;
        current_size.observe(count)?;
        let mut plan = Self::default();
        let mut limits = 0;
        for step in steps {
            let values = &step["arguments"]["values"];
            if let Some(text) = values["text"].as_str() {
                let mut count = Count {
                    slot_depth: 2,
                    ..Count::default()
                };
                count.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
                plan.observe(count)?;
            }
            if let Some(unit) = values["limit"]["unit"].as_str() {
                limits += 1;
                plan.unit = plan.unit.max(Some(unit.len() as u64));
            }
        }
        let mut replay = self;
        // Why: Only the seed and whole writes are roots. Slot growth is already counted separately.
        if replay.tree == 0 {
            replay = current_size;
        }
        replay.include(plan);
        plan.include(current_size);
        // Why: Allow a live edit, its predecessor, an insertion before eviction and both pack projections.
        grow(lease, jobs, plan.price(5, limits))?;
        Ok(replay)
    }

    pub(super) fn reserve<D: Document>(self, lease: &mut Lease, jobs: &SolveJobRegistry) -> Result<(), String> {
        // Why: Replay shares existing snapshots but may refill the cache before dropping the old state.
        let copies = History::<D>::MAX_DOCUMENT_COPIES as u64;
        grow(
            lease,
            jobs,
            self.price(copies.checked_add(5).ok_or(TOO_LARGE)?, self.slots),
        )
    }
}

fn grow(lease: &mut Lease, jobs: &SolveJobRegistry, extra: Option<u64>) -> Result<(), String> {
    let extra = extra.ok_or(TOO_LARGE)?;
    if extra == 0 {
        return Ok(());
    }
    let total = lease.bytes().checked_add(extra).ok_or(TOO_LARGE)?;
    lease.grow_to(total).map_err(|e| jobs.refuse(e).message())
}

#[cfg(test)]
#[path = "pack_memory_tests.rs"]
mod checks;
