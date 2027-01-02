//! The session owns the choice, the checked snapshot and the transition after a successful file act.
use super::*;
use crate::services::{Answer, DocumentFile, Picker, Prompt, Snapshot};

// Why: The person agreed to lose this work only. Anything added during the choice stops the act.
#[derive(Clone, Debug)]
struct Stamp {
    revision: u64,
    unsaved: BTreeMap<Work, u64>,
    running: BTreeSet<String>,
}

impl Stamp {
    fn changed(&self, now: &Self) -> Option<String> {
        let solves = |stamp: &Self| -> BTreeSet<_> {
            stamp
                .unsaved
                .iter()
                .filter(|(work, _)| matches!(work, Work::Solve(_)))
                .map(|(work, version)| (work.clone(), *version))
                .collect()
        };
        let what = if now.revision != self.revision
            || now.unsaved.get(&Work::Model) != self.unsaved.get(&Work::Model)
        {
            "The model was edited"
        } else if !solves(now).is_subset(&solves(self)) {
            "A solve finished"
        } else if !now.running.is_subset(&self.running) {
            "A solve started"
        } else if now.unsaved != self.unsaved {
            "The unsaved work changed"
        } else {
            return None;
        };
        Some(format!("{what} while you were choosing a file. Choose it again."))
    }
}

// Why: A model save covers only model edits. The pack stays open even on project replacement.
fn pending(guard: &CloseGuard, action: DocumentFile) -> BTreeMap<Work, u64> {
    let mut pending = guard.outstanding();
    pending.retain(|work, _| match work {
        Work::Model => true,
        Work::Pack => false,
        Work::History | Work::Import(_) | Work::Export(_) | Work::Solve(_) => {
            !matches!(action, DocumentFile::Persist(..))
        }
    });
    pending
}

const KEPT: &str = "The open work is unchanged.";
const UNSAVED: &str = "Nothing was saved. Any earlier file is as it was.";

// Why: A solve is recorded just before its job ends. Name it once.
pub(super) fn running(guard: &CloseGuard, jobs: &SolveJobRegistry) -> BTreeSet<String> {
    let unsaved = guard.outstanding();
    jobs.unfinished()
        .into_iter()
        .filter(|id| !unsaved.contains_key(&Work::Solve(id.clone())))
        .collect()
}

fn ending(action: DocumentFile) -> impl Fn(String) -> String + Copy {
    let end = match action {
        DocumentFile::Replace(..) => KEPT,
        _ => UNSAVED,
    };
    move |reason| format!("{}\n{end}", reason.trim_end())
}

impl<D> Open<'_, D> {
    fn file_stamp(
        &self,
        action: DocumentFile,
        jobs: &SolveJobRegistry,
    ) -> Result<Stamp, String> {
        let guard = self.guard();
        if guard.closing {
            return Err("The application is closing".into());
        }
        self.document.records()?;
        // Why: Only a replacement ends a running solve. A save leaves it to finish.
        let running = match action {
            DocumentFile::Replace(..) => running(&guard, jobs),
            _ => BTreeSet::new(),
        };
        Ok(Stamp {
            revision: self.revision,
            unsaved: pending(&guard, action),
            running,
        })
    }
}

impl<'a, D: Document + Serialize> Session<'a, D> {
    pub(super) fn claim_picker(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.0
            .picker
            .try_lock()
            .map_err(|_| "A file choice is already in progress".into())
    }

    #[cfg(test)]
    pub(super) fn document_file(
        &self,
        open: MutexGuard<'_, Open<'a, D>>,
        action: DocumentFile,
        requested: Option<u64>,
        picker: Option<&Picker<'_>>,
    ) -> Answer {
        let mut lease = admit_raw(&self.0.jobs, b"{}").map_err(|e| e.message())?;
        self.document_file_with_lease(open, action, requested, picker, &mut lease)
    }

    pub(super) fn document_file_with_lease(
        &self,
        open: MutexGuard<'_, Open<'a, D>>,
        action: DocumentFile,
        requested: Option<u64>,
        picker: Option<&Picker<'_>>,
        lease: &mut Lease,
    ) -> Answer {
        let _active = self.claim_picker()?;
        check_revision("model", requested, open.revision)?;
        let stamp = open.file_stamp(action, &self.0.jobs)?;
        let (prompt, unavailable) = match action {
            DocumentFile::Replace(dialog, _) => (
                Prompt::Open {
                    dialog,
                    loss: Loss::of(&stamp.unsaved, stamp.running.len()),
                },
                dialog.unavailable,
            ),
            DocumentFile::Persist(dialog, _) | DocumentFile::SaveProject(dialog, _) => {
                (Prompt::Save(dialog), dialog.unavailable)
            }
        };
        drop(open);
        let Some(path) = picker.ok_or(unavailable)?(prompt)? else {
            return Ok(Value::Null);
        };
        // Why: A replacement retires the old writer at commit. A save needs its finished history.
        let _writer = (!matches!(action, DocumentFile::Replace(..)))
            .then(|| self.0.project_writer.lock().unwrap());
        let checked = || {
            let state = self.state();
            match stamp.changed(&state.file_stamp(action, &self.0.jobs)?) {
                Some(reason) => Err(reason),
                None => Ok(state),
            }
        };
        let ending = ending(action);
        let (revision, mut receipt) = match action {
            DocumentFile::Persist(_, save) => {
                let mut state = checked().map_err(ending)?;
                let project = state.project()?;
                let snapshot = Snapshot {
                    model: state.document.records()?.model().clone(),
                };
                let revision = state.revision;
                drop(state);
                let receipt = save(&path, &project, &snapshot).map_err(ending)?;
                if let Some(&version) = stamp.unsaved.get(&Work::Model) {
                    self.saved(&Work::Model, version);
                }
                (revision, receipt)
            }
            DocumentFile::SaveProject(_, save) => {
                let mut state = checked().map_err(ending)?;
                let project = state.project()?;
                let model = state.document.records()?.model().clone();
                let revision = state.revision;
                drop(state);
                let receipt =
                    save(&path, &project, &model, &self.0.jobs).map_err(ending)?;
                let state = self.state();
                let mut guard = state.guard();
                for (work, version) in stamp.unsaved {
                    guard.saved(&work, version);
                }
                (revision, receipt)
            }
            DocumentFile::Replace(_, load) => {
                drop(checked().map_err(ending)?);
                let loaded = load(&path, &self.0.jobs).map_err(ending)?;
                let mut state = checked().map_err(ending)?;
                let revision = next(state.revision).map_err(ending)?;
                // Why: Pack edits can land during the picker. Price and retain that exact history under one lock.
                let history = state.document.records()?;
                let extra = history.replacement_bytes().map_err(ending)?;
                let total = lease.bytes().checked_add(extra)
                    .ok_or_else(|| ending("The remaining history is too large to price".into()))?;
                lease.grow_to(total).map_err(|e| ending(self.0.jobs.refuse(e).message()))?;
                let replacement_history = history.with_model(loaded.snapshot.model).map_err(ending)?;
                let mut events = self.0.events.lock().unwrap();
                let mut replacement = {
                    let mut previous = state.guard();
                    let mut now = stamp.clone();
                    now.unsaved = pending(&previous, action);
                    if let Some(reason) = stamp.changed(&now) {
                        return Err(ending(reason));
                    }
                    previous.closing = true;
                    previous.reopened()
                };
                for (work, version) in stamp.unsaved {
                    replacement.saved(&work, version);
                }
                state.close = Arc::new(Mutex::new(replacement));
                state.project = Some(loaded.project);
                if let Some(active) = state.active.take() {
                    events.send(value(Event::Ended {
                        key: &active.key,
                        reason: "Opened another model",
                    }));
                }
                events.model_revision = revision;
                events.opened_at = revision;
                events.sources.clear();
                events.announced.clear();
                for (solve, revision) in std::mem::take(&mut state.solved) {
                    events.send(value(Event::PreviewDiscarded {
                        solve: &solve,
                        revision,
                        current: false,
                    }));
                }
                state.services = Default::default();
                state.document = Held::Records(replacement_history);
                state.revision = revision;
                self.publish(
                    &mut events,
                    &state,
                    &[],
                    Documents {
                        model: true,
                        pack: false,
                    },
                );
                // Why: A worker awakened by cancellation must already see the new document revision.
                drop(events);
                self.0.jobs.dispose_all_results();
                (revision, loaded.receipt)
            }
        };
        receipt.insert("revision".into(), Value::from(revision));
        Ok(Value::Object(receipt))
    }
}

#[cfg(feature = "native-smoke")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentChoice {
    Open { unsaved: bool },
    Save,
}

#[cfg(feature = "native-smoke")]
impl<D: Document + Serialize> Session<'_, D> {
    /// Substitute only the document chooser in an isolated trial with a real solve process.
    pub fn native_smoke_document(
        &self,
        name: &str,
        raw: &str,
        pick: &dyn Fn(DocumentChoice) -> services::Choice,
    ) -> Answer {
        if !matches!(self.0.list.resolve(Layer::Window, name),
            Ok(Capability::Service(service)) if service.handler.document())
        {
            return Err("Expected a document choice".into());
        }
        self.window_with_dialog(name, raw, &|prompt| match prompt {
            Prompt::Open { loss, .. } => pick(DocumentChoice::Open {
                unsaved: loss.any(),
            }),
            Prompt::Save(_) => pick(DocumentChoice::Save),
        })
    }
}
