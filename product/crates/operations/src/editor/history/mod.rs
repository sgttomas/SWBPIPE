//! Applied editor transactions and selective undo on the native side.
mod confirmations;
mod open;
mod replay;
mod replacement;
mod states;
mod ties;
pub(super) use confirmations::Entries;
pub use open::{OpenCost, OpenDocument};

use super::{Change, Document, Editor, Model};
use open_pipe_stress_canonical_json::model::Author;
use replay::Input;
use serde::Serialize;
use std::collections::BTreeMap;
use states::States;
use std::sync::Arc;
use ties::Ties;

#[derive(Default)]
pub(super) struct Capture {
    pub selected: Option<super::sources::Selected>,
    pub entries: Entries,
}

// Why: Validated records contain only finite quantities. Their stored spelling distinguishes the two zeros.
pub(super) fn identical<T: Serialize>(a: T, b: T) -> bool {
    serde_json::to_vec(&a).unwrap() == serde_json::to_vec(&b).unwrap()
}

/// Distinguishes separate sessions or repeated uses of the same request name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RequestScope {
    pub session: String,
    pub sequence: u64,
}

/// Step numbers are one-based and never reused within a history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    Undo,
    Redo,
    UndoStep(u64),
    RedoStep(u64),
    UndoRequest(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Documents {
    pub model: bool,
    pub pack: bool,
}

impl Documents {
    fn include<D>(&mut self, transaction: &Transaction<D>) {
        self.pack |= transaction.opened.is_some();
        for change in &transaction.changes {
            if change.records.is_empty() {
                self.pack = true;
            } else {
                self.model = true;
            }
        }
    }
}

/// A description of a step without any of the model snapshots.
#[derive(Debug, PartialEq, Serialize)]
pub struct StepInfo<'a> {
    pub step: u64,
    pub applied: bool,
    /// A personal open has no authored edits or operation arguments.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opened: bool,
    pub author: Author,
    pub request: &'a str,
    pub scope: Option<&'a RequestScope>,
    pub documents: Documents,
    pub changes: Vec<EditInfo<'a>>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct EditInfo<'a> {
    pub id: &'a str,
    pub operation: &'a str,
    pub target: &'a str,
}

/// The initiating actor and request are separate from the original changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Movement {
    pub author: Author,
    pub request: String,
    pub redo: bool,
    pub steps: Vec<u64>,
    pub documents: Documents,
    pub changes: Vec<Change>,
}

struct Opened<D> {
    request: String,
    document: Arc<D>,
}

struct Transaction<D> {
    number: u64,
    opened: Option<Opened<D>>,
    scope: Option<RequestScope>,
    changes: Vec<Change>,
    inputs: Vec<Input>,
    dependencies: BTreeMap<(String, String), Dependency>,
    ties: Ties,
}

#[derive(Clone)]
struct Dependency {
    written: bool,
    since: Option<u64>,
    previous: Option<u64>,
    input: String,
}

impl<D> Transaction<D> {
    fn replay_input(&self) -> (Option<&D>, impl Iterator<Item = &Change>) {
        (self.opened.as_ref().map(|open| open.document.as_ref()), self.changes.iter())
    }

    fn actor(&self) -> (Author, &str) {
        match &self.opened {
            Some(opened) => (Author::Person, &opened.request),
            None => (self.changes[0].author, &self.changes[0].request),
        }
    }

    fn edits(&self, id: &str) -> bool {
        self.changes.iter().any(|change| {
            let mut rows = change.records.iter().filter_map(|r| r.after.as_ref().or(r.before.as_ref()));
            rows.any(|s| s.record.id == id) && !change.corrected.iter().any(|c| c == id)
        })
    }

    fn same_request(&self, other: &Self) -> bool {
        self.actor() == other.actor() && self.scope == other.scope
    }
}

#[derive(Clone)]
struct Step<D> {
    applied: bool,
    transaction: Arc<Transaction<D>>,
}

// Why: The steps applied just before a request was undone were valid together, so they can return.
#[derive(Clone)]
struct Undone {
    steps: Vec<usize>,
    before: Vec<usize>,
}

/// An in-memory checkpoint includes both documents, the applied steps and the redo groups.
#[derive(Clone)]
pub struct History<'a, D> {
    opening: Arc<Editor<'a, D>>,
    current: Editor<'a, D>,
    steps: Vec<Step<D>>,
    last: u64,
    open_cost: Option<OpenCost>,
    redo: Vec<Undone>,
    states: States<D>,
}

/// Borrow the predecessor and transactions without restoring a model or cloning any changes.
pub struct TravelInputs<'h, 'a, D> {
    history: &'h History<'a, D>,
    selected: Vec<usize>,
    start: usize,
    pub seed: &'h D,
}

impl<D> TravelInputs<'_, '_, D> {
    /// Changes copied into the movement, including those being removed.
    pub fn selected(&self) -> impl Iterator<Item = &[Change]> {
        self.selected
            .iter()
            .map(|&i| self.history.steps[i].transaction.changes.as_slice())
    }

    /// Transactions that would run after the predecessor, in order, including any replayed prefix.
    pub fn replayed(&self) -> impl Iterator<Item = (Option<&D>, impl Iterator<Item = &Change>)> {
        self.history
            .steps
            .iter()
            .enumerate()
            .skip(self.start)
            .filter(|(i, step)| step.applied != self.selected.binary_search(i).is_ok())
            .map(|(_, step)| step.transaction.replay_input())
    }

    /// A turn, weight or offset conflict can try other orders without filling the cache.
    /// These trials can start earlier and restore steps outside the original selection.
    pub fn alternatives(&self) -> Option<(&D, impl Iterator<Item = (Option<&D>, impl Iterator<Item = &Change>)>)>
    where
        D: Document,
    {
        let first = self.selected[0];
        let undo = self.history.steps[first].applied;
        let later = || {
            self.history
                .steps
                .iter()
                .enumerate()
                .skip(first + 1)
                .any(|(i, step)| step.applied && self.selected.binary_search(&i).is_err())
        };
        if undo && !later() {
            return None;
        }
        let tied = self
            .selected()
            .flatten()
            .any(|c| !c.turned.is_empty() || !c.relied.is_empty());
        let offset = self
            .replayed()
            .flat_map(|(_, changes)| changes)
            .any(|c| c.entries.keys().any(|key| key.starts_with(replay::OFFSET)));
        if !tied && !offset {
            return None;
        }
        let steps = self
            .history
            .steps
            .iter()
            .map(|s| s.transaction.replay_input());
        Some((self.history.opening.other(), steps))
    }
}

impl<'a, D: Document> History<'a, D> {
    /// Maximum cached copies of the other document beyond the opening state.
    /// A new insertion can coexist with them before eviction. The live editor
    /// and a replay in progress are separate.
    pub const MAX_DOCUMENT_COPIES: usize = states::COPIES;

    pub fn new(editor: Editor<'a, D>) -> Self {
        Self {
            states: States::new(&editor),
            open_cost: None,
            opening: Arc::new(editor.clone()),
            current: editor,
            steps: Vec::new(),
            last: 0,
            redo: Vec::new(),
        }
    }

    pub fn model(&self) -> &Model {
        self.current.model()
    }

    pub fn other(&self) -> &D {
        self.current.other()
    }

    pub fn steps(&self) -> impl DoubleEndedIterator<Item = StepInfo<'_>> {
        self.steps.iter().map(|entry| {
            let original = &entry.transaction;
            let mut documents = Documents::default();
            documents.include(original);
            let (author, request) = original.actor();
            StepInfo {
                step: entry.transaction.number,
                applied: entry.applied,
                opened: original.opened.is_some(),
                author,
                request,
                scope: original.scope.as_ref(),
                documents,
                changes: original
                    .changes
                    .iter()
                    .map(|change| EditInfo {
                        id: &change.id,
                        operation: &change.operation,
                        target: &change.target,
                    })
                    .collect(),
            }
        })
    }

    pub fn check(&self, author: Author, request: &str, text: &str) -> Result<Vec<Change>, String> {
        self.current.check(author, request, text)
    }

    pub fn apply(
        &mut self,
        author: Author,
        request: &str,
        text: &str,
    ) -> Result<Vec<Change>, String> {
        self.commit(author, request, None, text)
    }

    pub fn apply_assistant(
        &mut self,
        scope: RequestScope,
        request: &str,
        text: &str,
    ) -> Result<Vec<Change>, String> {
        if scope.session.trim().is_empty() || scope.sequence == 0 {
            return Err("Identify the assistant session and request sequence".into());
        }
        self.commit(Author::Assistant, request, Some(scope), text)
    }

    fn commit(
        &mut self,
        author: Author,
        request: &str,
        scope: Option<RequestScope>,
        text: &str,
    ) -> Result<Vec<Change>, String> {
        let mut inputs = Vec::new();
        let (next, changes) =
            self.current
                .prepare(author, request, text, |model, call, captured| {
                    // Why: A slot may share a name with a model record. Only model inputs capture its placement.
                    let effect = &self.current.operations.operation(&call.operation).unwrap().effect;
                    inputs.push(if matches!(effect, super::Action::Other { .. }) {
                        Input::pack(call)
                    } else {
                        Input::new(model, call, captured, None)
                    });
                })?;
        // Why: A confirmation and an assignment can address the same stored value through different arguments.
        let mut dependencies = BTreeMap::new();
        for change in changes.iter().filter(|c| c.records.is_empty()) {
            for field in change.entries.keys() {
                let key = D::history_key(&change.operation, &change.target, field);
                let parent = D::history_parent(&change.operation, &change.target, field);
                let input = || format!("{}.{field}", change.target);
                let since = parent.and_then(|parent| {
                    let previous = self.last_writer(&parent);
                    let seen = dependencies.entry(parent).or_insert_with(|| Dependency {
                        written: false,
                        since: None,
                        previous,
                        input: input(),
                    });
                    if seen.written { Some(self.last + 1) } else { previous }
                });
                // Why: A replacement starts a new chain even when both documents use the same name.
                let previous = self.last_writer(&key).filter(|i| Some(*i) >= since);
                let value = dependencies.entry(key).or_insert_with(|| Dependency {
                    written: true,
                    since,
                    previous,
                    input: input(),
                });
                value.written = true;
            }
        }
        let record = Transaction {
            number: self.last + 1,
            opened: None,
            ties: Ties::new(&changes, self.applied()),
            scope,
            inputs,
            changes: changes.clone(),
            dependencies,
        };
        self.current = next;
        self.push(record);
        Ok(changes)
    }

    pub fn import_record(
        &mut self,
        author: Author,
        request: &str,
        file: &str,
        source_record: &str,
        creation: &str,
    ) -> Result<Change, String> {
        let (next, change, call, origin) =
            self.current
                .prepare_import(author, request, file, source_record, creation)?;
        let input = Input::new(next.model(), &call, Capture::default(), Some(origin));
        self.current = next;
        self.push(Transaction {
            number: self.last + 1,
            opened: None,
            scope: None,
            ties: Ties::new(std::slice::from_ref(&change), self.applied()),
            inputs: vec![input],
            changes: vec![change.clone()],
            dependencies: BTreeMap::new(),
        });
        Ok(change)
    }

    fn last_writer(&self, key: &(String, String)) -> Option<u64> {
        self.steps.iter().rev().find(|step| {
            step.applied && step.transaction.dependencies.get(key).is_some_and(|d| d.written)
        }).map(|step| step.transaction.number)
    }

    fn push(&mut self, record: Transaction<D>) {
        self.last = record.number;
        self.steps.push(Step {
            applied: true,
            transaction: Arc::new(record),
        });
        let step = self.steps.len() - 1;
        // Why: An open already holds its snapshot. Caching it again would also copy the model index.
        if self.steps[step].transaction.opened.is_none() {
            self.states.add(step, &self.current);
        }
    }

    fn applied(&self) -> Vec<bool> {
        self.steps.iter().map(|s| s.applied).collect()
    }

    fn index(&self, step: u64) -> Result<usize, String> {
        self.steps.binary_search_by_key(&step, |entry| entry.transaction.number)
            .map_err(|_| format!("Unknown history step {step}"))
    }

    fn select(&self, action: Travel) -> Result<Vec<usize>, String> {
        let selected = match action {
            Travel::Undo => self
                .steps
                .iter()
                .rposition(|s| s.applied)
                .into_iter()
                .collect(),
            Travel::Redo => self
                .redo
                .last()
                .map(|g| g.steps.clone())
                .unwrap_or_default(),
            Travel::UndoStep(step) | Travel::RedoStep(step) => {
                let index = self.index(step)?;
                vec![index]
            }
            Travel::UndoRequest(step) => {
                let anchor = &self.steps[self.index(step)?].transaction;
                if anchor.actor().0 != Author::Assistant {
                    return Err("Select a step of an assistant request".into());
                }
                self.steps
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| {
                        (s.applied && s.transaction.same_request(anchor)).then_some(i)
                    })
                    .collect()
            }
        };
        if selected.is_empty() {
            return Err("No matching history step".into());
        }
        for &i in &selected {
            if self.steps[i].applied == action.redo() {
                return Err(format!("Step {} is already in that state", self.steps[i].transaction.number));
            }
        }
        Ok(selected)
    }

    fn documents(&self, selected: &[usize]) -> Documents {
        let mut affected = Documents::default();
        for &index in selected {
            affected.include(&self.steps[index].transaction);
        }
        affected
    }

    pub fn affected(&self, action: Travel) -> Result<Documents, String> {
        self.select(action).map(|steps| self.documents(&steps))
    }

    /// Restore the selection, or retain both current documents and every history entry.
    pub fn travel(
        &mut self,
        author: Author,
        request: &str,
        action: Travel,
    ) -> Result<Movement, String> {
        if request.trim().is_empty() {
            return Err("Identify the history request".into());
        }
        let selected = self.select(action)?;
        self.keep_order(&selected, action.redo())?;
        let mut live = self.applied();
        for &i in &selected {
            live[i] = action.redo();
        }
        self.restore(&live, &selected, action.redo())?;
        let movement = Movement {
            author,
            request: request.to_owned(),
            redo: action.redo(),
            steps: selected.iter().map(|&i| self.steps[i].transaction.number).collect(),
            documents: self.documents(&selected),
            changes: selected
                .iter()
                .flat_map(|&i| self.steps[i].transaction.changes.iter().cloned())
                .collect(),
        };
        if action.redo() {
            for group in &mut self.redo {
                group.steps.retain(|i| selected.binary_search(i).is_err());
            }
            self.redo.retain(|g| !g.steps.is_empty());
        } else {
            // Why: Only a request spanning multiple steps needs its prior selection for advice.
            let before = if selected.len() > 1 {
                (0..self.steps.len())
                    .filter(|&i| self.steps[i].applied)
                    .collect()
            } else {
                Vec::new()
            };
            self.redo.push(Undone {
                steps: selected.clone(),
                before,
            });
        }
        for i in selected {
            self.steps[i].applied = action.redo();
        }
        Ok(movement)
    }
}

impl Travel {
    fn redo(self) -> bool {
        match self {
            Self::Redo | Self::RedoStep(_) => true,
            _ => false,
        }
    }
}
