//! Model replacement keeps the other document open, including its undone edits.
use super::{Document, Editor, History, Model, Step, Ties, Transaction, Undone};
use std::{io, sync::Arc};

#[derive(Default)]
struct Length(u128);

impl io::Write for Length {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0 += data.len() as u128;
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<D> Transaction<D> {
    fn mixed(&self) -> bool {
        self.changes.iter().any(|c| c.records.is_empty()) && self.changes.iter().any(|c| !c.records.is_empty())
    }

    fn surviving(self: &Arc<Self>) -> Option<Arc<Self>> {
        if self.changes.iter().all(|c| c.records.is_empty()) {
            // Why: This includes personal opens. Their original Arc identifies the file.
            return Some(Arc::clone(self));
        }
        if !self.mixed() {
            return None;
        }
        let (changes, inputs) = self
            .changes
            .iter()
            .zip(&self.inputs)
            .filter(|(change, _)| change.records.is_empty())
            .map(|(change, input)| (change.clone(), super::Input::pack(&input.call)))
            .unzip();
        Some(Arc::new(Self {
            number: self.number,
            opened: None,
            scope: self.scope.clone(),
            changes,
            inputs,
            dependencies: self.dependencies.clone(),
            ties: Ties::independent(),
        }))
    }
}

impl<'a, D: Document> History<'a, D> {
    fn has_pack_steps(&self) -> bool {
        self.steps.iter().any(|step| {
            let tx = &step.transaction;
            tx.opened.is_some() || tx.changes.iter().any(|change| change.records.is_empty())
        })
    }

    /// Price the extra history while both models are present. Model storage,
    /// the retained pack, its opens and the incoming file are priced separately.
    pub fn replacement_bytes(&self) -> Result<u64, String> {
        if !self.has_pack_steps() {
            return Ok(0);
        }
        let mut bytes = 0u128;
        for step in &self.steps {
            let tx = &step.transaction;
            if !tx.mixed() {
                continue;
            }
            // Why: Both the entered change and its replay call survive. Size their owned strings and tree nodes.
            bytes += 4096
                + tx.scope
                    .as_ref()
                    .map_or(0, |scope| 2 * scope.session.len() as u128);
            for (change, input) in tx
                .changes
                .iter()
                .zip(&tx.inputs)
                .filter(|(c, _)| c.records.is_empty())
            {
                let mut size = Length::default();
                serde_json::to_writer(&mut size, &(change, &input.call)).map_err(|e| e.to_string())?;
                bytes += 8192 + 32 * size.0;
            }
            for ((key, target), dependency) in &tx.dependencies {
                bytes += 4096 + 2 * (key.len() as u128 + target.len() as u128 + dependency.input.len() as u128);
            }
        }
        // Why: Old to new positions, live and undone step lists and the prior selection for each undo group.
        bytes += 256 * self.steps.len() as u128;
        for group in &self.redo {
            bytes += 512 + 32 * (group.steps.len() as u128 + group.before.len() as u128);
        }
        u64::try_from(bytes).map_err(|_| "The remaining history is too large to price".into())
    }

    /// Stage a model replacement after admitting replacement_bytes. No old
    /// source records or model snapshots are replayed on the incoming model.
    pub fn with_model(&self, model: Model) -> Result<Self, String> {
        let current = Editor::new(self.current.operations, model, self.other().clone())?;
        let mut opening = current.clone();
        opening.other = Arc::clone(&self.opening.other);
        let mut next = Self {
            states: super::States::new(&opening),
            opening: Arc::new(opening),
            current,
            steps: Vec::new(),
            redo: Vec::new(),
            last: 0,
            open_cost: self.open_cost,
        };
        if !self.has_pack_steps() {
            return Ok(next);
        }
        // Why: Surviving pack steps keep their numbers. Even discarded model numbers must stay retired in this history.
        next.last = self.last;
        let mut positions = Vec::with_capacity(self.steps.len());
        for old in &self.steps {
            let position = old.transaction.surviving().map(|transaction| {
                let index = next.steps.len();
                next.steps.push(Step {
                    applied: old.applied,
                    transaction,
                });
                index
            });
            positions.push(position);
        }
        let kept = |indices: &[usize]| -> Vec<_> { indices.iter().filter_map(|&i| positions[i]).collect() };
        for group in &self.redo {
            let steps = kept(&group.steps);
            if !steps.is_empty() {
                next.redo.push(Undone {
                    steps,
                    before: kept(&group.before),
                });
            }
        }
        Ok(next)
    }
}
