//! Replay a document the native side already read and checked, without a file handle.
use super::{
    number, states::COPIES, Dependency, Document, History, Opened, Step, Ties, Transaction,
};
use std::sync::Arc;

const PREVIOUS: &str = "the previous document";

/// A native document whose file can be opened beside the model.
pub trait OpenDocument: Document {
    /// The same key that a whole replacement writes and its edits and
    /// confirmations read as their parent, even without a registered writer.
    fn replacement_key() -> (String, String);

    /// Conservative bytes for one full copy, including D and all heap data
    /// even if shared. Return usize::MAX if the bound cannot be represented.
    fn retained_bytes(&self) -> usize;
}

/// Cumulative charge for opened content in one history, including undone
/// opens. This is separate from the model cache and ordinary edit storage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenCost {
    pub retained_open_bytes: usize,
    pub peak_open_bytes: usize,
    largest: usize,
}

impl<D: Document> History<'_, D> {
    pub fn retained_open_bytes(&self) -> usize {
        self.open_cost.retained_open_bytes
    }

    /// The peak to cover when resuming this history, including its redo steps.
    pub fn peak_open_bytes(&self) -> usize {
        self.open_cost.peak_open_bytes
    }

    /// The latest applied open, regardless of subsequent edits or saves.
    pub fn last_open_step(&self) -> Option<u64> {
        self.steps
            .iter()
            .rposition(|step| step.applied && step.transaction.opened.is_some())
            .map(number)
    }
}

impl<D: OpenDocument> History<'_, D> {
    /// Before installing, reserve this peak under the same session lock.
    /// Separately cover file decoding, ordinary edit data (including growth
    /// after opening), other live histories and native source associations.
    pub fn open_cost(&self, request: &str, document: &D) -> Result<OpenCost, String> {
        if request.trim().is_empty() {
            return Err("Identify the open request".into());
        }
        let overflow = "The opened document history is too large to price";
        // Why: The Arc header must also align the following document.
        let header = (2 * size_of::<usize>()).max(align_of::<D>());
        let copy = document
            .retained_bytes()
            .max(size_of::<D>())
            .checked_add(header)
            .ok_or(overflow)?;
        let largest = self.open_cost.largest.max(copy);
        // Why: Each open keeps an applied flag for every preceding step, a
        // transaction, one dependency tree node and the text of its one key.
        let key = D::replacement_key();
        let charges = [
            copy,
            2 * size_of::<Step<D>>(),
            size_of::<Transaction<D>>() + 2 * size_of::<usize>(),
            12 * size_of::<((String, String), Dependency)>(),
            key.0.capacity(),
            key.1.capacity(),
            PREVIOUS.len(),
            request.len(),
            self.steps.len(),
        ];
        let retained_open_bytes = charges
            .into_iter()
            .try_fold(self.retained_open_bytes(), usize::checked_add)
            .ok_or(overflow)?;
        // Why: A replay may retain both caches, the current and staged documents,
        // and the versions on both sides of a write. All may have detached on edit.
        let peak_open_bytes = largest
            .checked_mul(2 * COPIES + 4)
            .and_then(|n| n.checked_add(retained_open_bytes))
            .ok_or(overflow)?;
        Ok(OpenCost {
            retained_open_bytes,
            peak_open_bytes,
            largest,
        })
    }

    /// Install the person's validated document as one step. The native
    /// caller checks authority, expected revision and memory admission first.
    /// No operation, value attribution or confirmation is generated.
    pub fn open_other(&mut self, request: &str, document: D) -> Result<u64, String> {
        let cost = self.open_cost(request, &document)?;
        document.validate()?;
        let key = D::replacement_key();
        let dependency = Dependency {
            written: true,
            since: None,
            previous: self.last_writer(&key),
            input: PREVIOUS.into(),
        };
        let document = Arc::new(document);
        let record = Transaction {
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
        self.open_cost = cost;
        Ok(number(self.steps.len() - 1))
    }
}
