//! The session owns the choice, the checked snapshot and the transition after a successful file act.
use super::*;
use crate::services::{Answer, DocumentFile, Picker, Prompt, Snapshot};

// Why: Pack edits belong to another file. Saving a model alone never clears a solve.
fn stamps(guard: &CloseGuard, action: DocumentFile) -> BTreeMap<Work, u64> {
    let mut pending = guard.outstanding();
    pending.retain(|work, _| match work {
        Work::Model => true,
        Work::Solve(_) => !matches!(action, DocumentFile::Persist(..)),
        _ => false,
    });
    pending
}

const CHANGED: &str = "The unsaved work changed while choosing a file";

impl<D> Open<'_, D> {
    fn file_stamp(
        &self,
        action: DocumentFile,
        requested: Option<u64>,
    ) -> Result<BTreeMap<Work, u64>, String> {
        let guard = self.guard();
        if guard.closing {
            return Err("The application is closing".into());
        }
        self.document.records()?;
        check_revision("model", requested, self.revision)?;
        Ok(stamps(&guard, action))
    }
}

impl<'a, D: Document + Serialize> Session<'a, D> {
    pub(super) fn claim_picker(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.0
            .picker
            .try_lock()
            .map_err(|_| "A file choice is already in progress".into())
    }

    pub(super) fn document_file(
        &self,
        open: MutexGuard<'_, Open<'a, D>>,
        action: DocumentFile,
        requested: Option<u64>,
        picker: Option<&Picker<'_>>,
    ) -> Answer {
        let _active = self.claim_picker()?;
        let stamp = open.file_stamp(action, requested)?;
        let (prompt, unavailable) = match action {
            DocumentFile::Replace(dialog, _) => (
                Prompt::Open {
                    dialog,
                    unsaved: !stamp.is_empty(),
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
            if state.file_stamp(action, requested)? != stamp {
                return Err(CHANGED.to_string());
            }
            Ok(state)
        };
        let (revision, mut receipt) = match action {
            DocumentFile::Persist(_, save) => {
                let mut state = checked()?;
                let project = state.project()?;
                let snapshot = Snapshot {
                    model: state.document.records()?.model().clone(),
                };
                let revision = state.revision;
                drop(state);
                let receipt = save(&path, &project, &snapshot)?;
                if let Some(&version) = stamp.get(&Work::Model) {
                    self.saved(&Work::Model, version);
                }
                (revision, receipt)
            }
            DocumentFile::SaveProject(_, save) => {
                let mut state = checked()?;
                let project = state.project()?;
                let model = state.document.records()?.model().clone();
                let revision = state.revision;
                drop(state);
                let receipt = save(&path, &project, &model, &self.0.jobs)?;
                let state = self.state();
                let mut guard = state.guard();
                for (work, version) in stamp {
                    guard.saved(&work, version);
                }
                (revision, receipt)
            }
            DocumentFile::Replace(_, load) => {
                drop(checked()?);
                let loaded = load(&path, &self.0.jobs)?;
                let mut state = checked()?;
                let revision = next(state.revision)?;
                let pack = state.document.records()?.other().clone();
                let editor = Editor::new(&self.0.list.operations, loaded.snapshot.model, pack)?;
                let mut events = self.0.events.lock().unwrap();
                let mut replacement = {
                    let mut previous = state.guard();
                    if stamps(&previous, action) != stamp {
                        return Err(CHANGED.to_string());
                    }
                    previous.closing = true;
                    previous.reopened()
                };
                for (work, version) in stamp {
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
                state.document = Held::Records(History::new(editor));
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
            Prompt::Open { unsaved, .. } => pick(DocumentChoice::Open { unsaved }),
            Prompt::Save(_) => pick(DocumentChoice::Save),
        })
    }
}
