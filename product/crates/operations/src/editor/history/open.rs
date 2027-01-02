//! Replay a document the native side already read and checked, without a file handle.
use super::{
    states::COPIES, Dependency, Document, History, Opened, Step, Ties, Transaction, Undone,
};
use std::sync::{Arc, Weak};

const OVERFLOW: &str = "The opened document history is too large to price";
const PREVIOUS: &str = "the previous document";

/// A native document whose file can be opened beside the model.
pub trait OpenDocument: Document {
    /// The same key that a whole replacement writes and its edits and
    /// confirmations read as their parent, even without a registered writer.
    fn replacement_key() -> (String, String);

    /// Bound the heap of one full detached copy, including shared data.
    /// Sum the pool prices of the individual allocations at capacity, each
    /// rounded up to a power of two with a minimum of 16 bytes. History
    /// prices the Arc holding D. Return usize::MAX if pricing overflows.
    fn retained_bytes(&self) -> usize;
}

/// Cumulative charge for opened content in one history, including undone
/// opens. This is separate from the model cache and ordinary edit storage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenCost {
    pub retained_open_bytes: usize,
    pub peak_open_bytes: usize,
    largest: usize,
    buffers: usize,
}

// Why: The native pool rounds each allocation separately, including both blocks during a resize.
fn price(bytes: usize) -> Result<usize, String> {
    if bytes == 0 {
        return Ok(0);
    }
    bytes
        .checked_next_power_of_two()
        .map(|p| p.max(16))
        .ok_or_else(|| OVERFLOW.into())
}

fn shared<T>() -> Result<usize, String> {
    let header = (2 * size_of::<usize>()).max(align_of::<T>());
    price(size_of::<T>().checked_add(header).ok_or(OVERFLOW)?)
}

impl<D: Document> History<'_, D> {
    /// The latest applied open, regardless of subsequent edits or saves.
    pub fn last_open_step(&self) -> Option<u64> {
        self.last_open_identity().map(|(step, _)| step)
    }

    /// Distinguish equal step numbers in different histories. The weak handle
    /// identifies the original transaction through edits and replay. Drop it
    /// with the history to release the outer allocation.
    pub fn last_open_identity(&self) -> Option<(u64, Weak<D>)> {
        let i = self
            .steps
            .iter()
            .rposition(|step| step.applied && step.transaction.opened.is_some())?;
        let opened = self.steps[i].transaction.opened.as_ref()?;
        Some((self.steps[i].transaction.number, Arc::downgrade(&opened.document)))
    }
}

impl<D: OpenDocument> History<'_, D> {
    /// Before creating a history or carrying a document across a model
    /// replacement, reserve this peak alongside the still-live old history.
    pub fn opening_cost(document: &D) -> Result<OpenCost, String> {
        let copy = document
            .retained_bytes()
            .checked_add(shared::<D>()?)
            .ok_or(OVERFLOW)?;
        Ok(OpenCost {
            retained_open_bytes: copy,
            peak_open_bytes: copy.checked_mul(2 * COPIES + 5).ok_or(OVERFLOW)?,
            largest: copy,
            buffers: 0,
        })
    }

    /// The opening document remains reachable even if another one replaced it.
    pub fn current_open_cost(&self) -> Result<OpenCost, String> {
        match self.open_cost {
            Some(cost) => Ok(cost),
            None => Self::opening_cost(self.opening.other()),
        }
    }

    /// Includes the original document and all redo steps. MAX means unpriceable.
    pub fn retained_open_bytes(&self) -> usize {
        self.current_open_cost()
            .map_or(usize::MAX, |cost| cost.retained_open_bytes)
    }

    /// Peak for resuming this history. MAX means unpriceable.
    pub fn peak_open_bytes(&self) -> usize {
        self.current_open_cost()
            .map_or(usize::MAX, |cost| cost.peak_open_bytes)
    }

    /// Reserve this peak before installing. After releasing a session lock,
    /// reprice and verify the reservation under lock, even after model-only edits.
    /// Separately cover decoding, ordinary edits and their growth, model caches,
    /// other live histories, caller requests, replies and source associations.
    pub fn open_cost(&self, request: &str, document: &D) -> Result<OpenCost, String> {
        self.price_open(request, document, &D::replacement_key())
    }

    fn price_open(
        &self,
        request: &str,
        document: &D,
        key: &(String, String),
    ) -> Result<OpenCost, String> {
        if request.trim().is_empty() {
            return Err("Identify the open request".into());
        }
        let copy = document
            .retained_bytes()
            .checked_add(shared::<D>()?)
            .ok_or(OVERFLOW)?;
        let previous = self.current_open_cost()?;
        let largest = previous.largest.max(copy);

        // Why: Vec grows from four slots or doubles. The old buffer may still be live during growth.
        let capacity = self.steps.capacity();
        let new_capacity = if self.steps.len() == capacity {
            capacity.checked_mul(2).ok_or(OVERFLOW)?.max(4)
        } else {
            capacity
        };
        let buffer = |slots: usize| price(slots.checked_mul(size_of::<Step<D>>()).ok_or(OVERFLOW)?);
        // Why: Undo may grow the redo vector to one group per step, including earlier edits.
        let count = self.steps.len().checked_add(1).ok_or(OVERFLOW)?;
        let groups = count.checked_mul(2).ok_or(OVERFLOW)?.max(4);
        let redo = price(groups.checked_mul(size_of::<Undone>()).ok_or(OVERFLOW)?)?;
        let buffers = buffer(new_capacity)?
            .checked_add(redo)
            .ok_or(OVERFLOW)?
            .max(previous.buffers);
        // Why: Each open retains one dependency tree node and a flag per earlier step.
        let charges = [
            copy,
            buffers - previous.buffers,
            shared::<Transaction<D>>()?,
            price(12 * size_of::<((String, String), Dependency)>())?,
            price(key.0.capacity())?,
            price(key.1.capacity())?,
            price(PREVIOUS.len())?,
            price(request.len())?,
            price(self.steps.len())?,
            // Why: A personal open can be undone only as a single step.
            price(size_of::<usize>())?,
        ];
        let retained_open_bytes = charges
            .into_iter()
            .try_fold(previous.retained_open_bytes, usize::checked_add)
            .ok_or(OVERFLOW)?;
        // Why: Both caches, current, staged and both sides of a write may each hold a full copy.
        let old_buffer = buffer(capacity)?;
        // Why: Travel also holds the live mask, one writer tree node and a one-step selection.
        let extra = [
            largest.checked_mul(2 * COPIES + 4).ok_or(OVERFLOW)?,
            old_buffer,
            redo,
            price(count)?,
            price(12 * size_of::<(usize, usize)>())?,
            price(4 * size_of::<usize>())?,
        ];
        let peak_open_bytes = extra
            .into_iter()
            .try_fold(retained_open_bytes, usize::checked_add)
            .ok_or(OVERFLOW)?;
        Ok(OpenCost {
            retained_open_bytes,
            peak_open_bytes: peak_open_bytes.max(previous.peak_open_bytes),
            largest,
            buffers,
        })
    }

    /// Install the person's validated document as one step. The native
    /// caller checks authority, expected revision and memory admission first.
    /// No operation, value attribution or confirmation is generated.
    pub fn open_other(&mut self, request: &str, document: D) -> Result<u64, String> {
        let key = D::replacement_key();
        let cost = self.price_open(request, &document, &key)?;
        document.validate()?;
        let dependency = Dependency {
            written: true,
            since: None,
            previous: self.last_writer(&key),
            input: PREVIOUS.into(),
        };
        let document = Arc::new(document);
        let record = Transaction {
            number: self.last + 1,
            opened: Some(Opened {
                request: request.into(),
                document: Arc::clone(&document),
            }),
            scope: None,
            changes: Vec::new(),
            inputs: Vec::new(),
            dependencies: [(key, dependency)].into(),
            ties: Ties::new(&[], self.applied()),
        };
        self.current.other = document;
        self.push(record);
        self.open_cost = Some(cost);
        Ok(self.last)
    }
}
