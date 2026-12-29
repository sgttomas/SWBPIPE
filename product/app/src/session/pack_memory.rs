//! Temporary working-pack allocations above the command's raw admission.
//! Model work, previously retained history and readers' later use are separate.
//! A change survives its step in the transaction or movement, reply and queued
//! events. Only parsing and the private draft can reuse space between steps.
//! Count each additional reader while publication is locked. The window takes
//! the original event even if it joins during admission.
use super::{Change, Document, Events, History, Lease, Mutex, MutexGuard, Serialize, SolveJobRegistry, Travel, Value};
use std::io::{self, Write};
use swbpipe_model_records::model::Datum;

const TOO_LARGE: &str = "The working rule pack is too large to price";

// Why: Opening delimiters allow one member even on malformed input. Each unquoted comma allows another.
#[derive(Default)]
struct Count {
    bytes: u64,
    containers: u64,
    commas: u64,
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
                    b'{' | b'[' => self.containers += 1,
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

// Why: All sizes grow linearly with resident bytes and step count. Narrow before multiplying by readers.
#[derive(Clone, Copy, Default)]
struct Size {
    tree: u128,
    scratch: u128,
}

impl Count {
    fn of(value: &impl Serialize) -> Result<Self, String> {
        let mut count = Self::default();
        serde_json::to_writer(&mut count, value).map_err(|e| e.to_string())?;
        Ok(count)
    }

    fn size(self) -> Size {
        let bytes = u128::from(self.bytes);
        let containers = u128::from(self.containers);
        let members = containers + u128::from(self.commas);
        Size {
            // Why: Allow a first map node, further nodes per five members, growing arrays and strings.
            tree: 4096 + 1024 * containers + 256 * members + 8 * bytes,
            // Why: Canonical comparison holds paths, grouped entries, number spellings and growing buffers.
            scratch: 65536 + 2048 * members + 64 * bytes,
        }
    }
}

#[derive(Default)]
struct Draft<'a> {
    size: Size,
    work: u128,
    last_limit: Option<&'a str>,
}

impl<'a> Draft<'a> {
    fn write(&mut self, text: &str, compare: bool) -> Result<(), String> {
        let mut count = Count::default();
        count.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        let mut next = count.size();
        // Why: The working document adds the wrapper, text attribution, origin and empty limit map.
        next.tree += 8192;
        next.scratch += 16384;
        let old = if compare { self.size.scratch } else { 0 };
        self.work = self.work.max(self.size.tree + next.tree + old + next.scratch);
        self.size = next;
        self.last_limit = None;
        Ok(())
    }

    fn limit(&mut self, target: &'a str, unit: Option<&str>) {
        // Why: A repeated assignment replaces the same supplied quantity and mark. Confirmation adds one record.
        if let Some(unit) = unit {
            if self.last_limit != Some(target) {
                let key = target.len() as u128;
                self.size.tree += 8192 + 8 * key;
                self.size.scratch += 16384 + 384 * key;
            }
            self.last_limit = Some(target);
            self.size.tree += 16 * unit.len() as u128;
            self.size.scratch += 384 * unit.len() as u128;
        } else {
            self.size.tree += 2048;
            self.size.scratch += 8192;
        }
        self.work = self.work.max(2 * self.size.tree);
    }

    fn replay(&mut self, change: &'a Change) -> Result<(), String> {
        let datum = |field: &str| change.entries.get(field).map(|e| &e.value);
        if let Some(Datum::Text(text)) = datum("text") {
            self.write(text, false)?;
        } else {
            let unit = match datum("limit") {
                Some(Datum::Quantity(limit)) => Some(limit.unit.as_str()),
                _ => None,
            };
            self.limit(&change.target, unit);
        }
        // Why: Replaying clones the call and entry and compares two growing encodings, including escaped text.
        self.work = self
            .work
            .max(self.size.tree + 16384 + 16 * u128::from(Count::of(change)?.bytes));
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Cost {
    local: u128,
    events: u128,
}

impl Cost {
    fn publish(&mut self, tree: u128) {
        // Why: Building the pack event briefly holds the projected document alongside its wire copy.
        self.local += tree;
        self.events += tree + 4096;
    }

    fn total(&self, outer: u64, readers: usize) -> Result<u64, String> {
        let local = u64::try_from(self.local).map_err(|_| TOO_LARGE)?;
        let events = u64::try_from(self.events).map_err(|_| TOO_LARGE)?;
        let copies = (readers as u64).checked_add(1).ok_or(TOO_LARGE)?;
        outer
            .checked_add(local)
            .and_then(|n| n.checked_add(events.checked_mul(copies)?))
            .ok_or_else(|| TOO_LARGE.into())
    }

    pub(super) fn preview(&self, lease: &mut Lease, jobs: &SolveJobRegistry) -> Result<(), String> {
        let total = self.total(lease.bytes(), 0)?;
        lease.grow_to(total).map_err(|e| jobs.refuse(e).message())
    }

    pub(super) fn reserve<'a>(
        &self,
        lease: &mut Lease,
        jobs: &SolveJobRegistry,
        events: &'a Mutex<Events>,
    ) -> Result<MutexGuard<'a, Events>, String> {
        let outer = lease.bytes();
        loop {
            let locked = events.lock().unwrap();
            let needed = self.total(outer, locked.readers.len())?;
            if needed <= lease.bytes() {
                return Ok(locked);
            }
            // Why: Pool admission and refusal reporting must never run under the event lock. A reader may join.
            drop(locked);
            lease.grow_to(needed).map_err(|e| jobs.refuse(e).message())?;
        }
    }
}

pub(super) fn edit(current: &impl Serialize, steps: &[Value], request: &str, preview: bool) -> Result<Cost, String> {
    let mut draft = Draft {
        size: Count::of(current)?.size(),
        ..Default::default()
    };
    let mut cost = Cost::default();
    for step in steps {
        let args = &step["arguments"];
        let values = &args["values"];
        if let Some(text) = values["text"].as_str() {
            draft.write(text, true)?;
        } else if values.get("limit").is_some() || values.get("confirm").is_some() {
            draft.limit(
                args["target"].as_str().unwrap_or_default(),
                values["limit"]["unit"].as_str(),
            );
        }
        let bytes = u128::from(Count::of(step)?.bytes) + request.len() as u128;
        // Why: Retain the call, two native changes, dependencies, and one reply with its entry and origin.
        cost.local += 24576 + 16 * bytes;
        if !preview {
            // Why: The change event adds an outer record to the entry, quantity, attribution and origin.
            cost.events += 12288 + 2 * bytes;
        }
    }
    cost.local += draft.work;
    if !preview {
        cost.publish(draft.size.tree);
    }
    Ok(cost)
}

pub(super) fn travel<D: Document + Serialize>(
    history: &History<'_, D>,
    action: Travel,
    publish: bool,
    request: &str,
) -> Result<Cost, String> {
    let plan = history.travel_inputs(action)?;
    let mut cost = Cost::default();
    if publish {
        let mut message = 8192 + request.len() as u128;
        for change in plan.selected().flatten() {
            let size = Count::of(change)?.size().tree;
            // Why: Movement owns a native copy of every selected change, including the original draft text.
            cost.local += size;
            message += size;
        }
        cost.local += message;
        cost.events += message;
    }
    let mut draft = Draft::default();
    let mut cached = 0;
    let mut largest = 0;
    for tx in plan.replayed() {
        let mut changed = false;
        for change in tx.iter().filter(|c| c.records.is_empty()) {
            if draft.size.tree == 0 {
                draft.size = Count::of(plan.seed)?.size();
            }
            draft.replay(change)?;
            changed = true;
        }
        if changed {
            cached += draft.size.tree;
            largest = largest.max(draft.size.tree);
        }
    }
    // Why: Only replayed writes allocate new trees. One insertion precedes eviction of the oldest copy.
    cost.local += cached.min(largest * (History::<D>::MAX_DOCUMENT_COPIES as u128 + 1)) + draft.work;
    if publish {
        if draft.size.tree == 0 {
            draft.size = Count::of(plan.seed)?.size();
        }
        cost.publish(draft.size.tree);
    }
    if let Some((opening, steps)) = plan.alternatives() {
        // Why: Failure advice may try different live subsets. These trials share the cache and run one at a time.
        let mut root = 0;
        let mut growth = Draft::default();
        for change in steps.flatten().filter(|c| c.records.is_empty()) {
            if root == 0 {
                root = Count::of(opening)?.size().tree;
            }
            if change.entries.contains_key("text") {
                let mut replacement = Draft::default();
                replacement.replay(change)?;
                root = root.max(replacement.size.tree);
                growth.work = growth.work.max(replacement.work);
            } else {
                growth.replay(change)?;
            }
        }
        cost.local += 2 * root + growth.work;
    }
    Ok(cost)
}

#[cfg(test)]
#[path = "pack_memory_tests.rs"]
mod checks;
