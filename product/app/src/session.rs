//! Both callers enter one serialized state transition. The window receives copies, never an editable document.
mod document;
mod files;
mod project;
mod pack_memory;
#[cfg(feature = "native-smoke")]
pub use files::DocumentChoice;
#[cfg(test)]
mod recorded_pages;
use crate::capabilities::{Capabilities, Capability, Handler, Layer, Service};
use crate::close_guard::{CloseDecision, CloseGuard, CloseKind, Loss, Work};
use crate::command_ingress::{Request, admit_raw};
use crate::memory_pool::{Lease, WindowCredit};
use crate::solve_jobs::{SolveBytes, SolveJobRegistry};
use crate::wire::{Changes, Event, HistoryView, Outcome, Pack, Step, value};
use crate::{engineering, self_weight, services, solve_command, views};
use document::Held;
use open_pipe_stress_operation_applier::editor::{
    Change, Document, Documents, Editor, History, RequestScope, Sources, Travel,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, LinkedList};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use swbpipe_model_records::model::{Author, Model};

pub trait Binding: Send + Sync {
    fn handler(&self) -> Handler;
    fn call(&self, arguments: &Value) -> Result<Value, String>;
}
pub type Bindings = BTreeMap<String, Box<dyn Binding>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RequestKey {
    pub session: String,
    pub request: String,
    pub sequence: u64,
}

struct ActiveRequest {
    key: RequestKey,
    // Why: Dropping the receiver wakes only this request's observers. No event payload is queued.
    _lifetime: tauri::async_runtime::Receiver<std::convert::Infallible>,
}

struct Open<'a, D> {
    document: Held<History<'a, D>>,
    revision: u64,
    pack_revision: u64,
    active: Option<ActiveRequest>,
    next_request: u64,
    close: Arc<Mutex<CloseGuard>>,
    project: Option<swbpipe_project_store::Project>,
    solved: BTreeMap<String, u64>,
    services: services::State,
}

impl<'a, D> Open<'a, D> {
    fn new(document: Held<History<'a, D>>, revision: u64) -> Self {
        Self {
            document,
            revision,
            pack_revision: 1,
            active: None,
            next_request: 0,
            close: Arc::default(),
            project: None,
            solved: BTreeMap::new(),
            services: services::State::default(),
        }
    }

    fn active_key(&self) -> Option<&RequestKey> {
        self.active.as_ref().map(|active| &active.key)
    }

    fn expect(&self, call: &Request, documents: Documents) -> Result<(), String> {
        if documents.model {
            check_revision("model", call.expected.model, self.revision)?;
        }
        if documents.pack {
            check_revision("pack", call.expected.pack, self.pack_revision)?;
        }
        Ok(())
    }

    fn next_versions(&self, documents: Documents) -> Result<(u64, u64), String> {
        let model = if documents.model {
            next(self.revision)?
        } else {
            self.revision
        };
        let pack = if documents.pack {
            next(self.pack_revision)?
        } else {
            self.pack_revision
        };
        Ok((model, pack))
    }

    fn advance(&mut self, events: &mut Events, documents: Documents, versions: (u64, u64)) {
        self.revision = versions.0;
        self.pack_revision = versions.1;
        events.model_revision = self.revision;
        if documents.model {
            self.guard().changed(Work::Model);
        }
        if documents.pack {
            self.guard().changed(Work::Pack);
        }
    }
}

fn step_number(args: &Value) -> Result<u64, String> {
    args["step"]
        .as_u64()
        .ok_or_else(|| "Supply the history step number".into())
}

#[derive(Default)]
struct Events {
    model_revision: u64,
    opened_at: u64,
    readers: Vec<mpsc::Sender<Value>>,
    sources: BTreeMap<String, Arc<Held<Model>>>,
    announced: BTreeSet<String>,
    window: Option<Arc<dyn Fn(Value) + Send + Sync>>,
    // Why: Each queue node goes away with its message, even after a large backlog.
    pending: LinkedList<(Value, Option<Arc<WindowCredit>>)>,
    delivering: Option<std::thread::ThreadId>,
    idle: Arc<Condvar>,
}

// Why: A callback can unwind while another writer is waiting for its turn.
struct Delivering<'a>(&'a Mutex<Events>);

impl Drop for Delivering<'_> {
    fn drop(&mut self) {
        let mut events = self.0.lock().unwrap_or_else(|error| error.into_inner());
        events.delivering = None;
        events.idle.notify_all();
    }
}

impl Events {
    fn send(&mut self, message: Value) {
        self.send_with_credit(message, None);
    }

    fn send_with_credit(&mut self, message: Value, credit: Option<&Arc<WindowCredit>>) {
        self.readers
            .retain(|client| client.send(message.clone()).is_ok());
        if self.window.is_some() {
            self.pending.push_back((message, credit.cloned()));
        }
    }

    // Why: Callbacks may read the session, so deliver in order outside both locks before replying.
    fn deliver(shared: &Mutex<Self>) {
        let mut events = shared.lock().unwrap();
        let current = std::thread::current().id();
        while let Some(owner) = events.delivering {
            if owner == current {
                return;
            }
            let idle = Arc::clone(&events.idle);
            events = idle.wait(events).unwrap();
        }
        if events.pending.is_empty() {
            return;
        }
        let send = Arc::clone(events.window.as_ref().unwrap());
        events.delivering = Some(current);
        let _owner = Delivering(shared);
        drop(events);
        loop {
            let Some((message, credit)) = shared.lock().unwrap().pending.pop_front() else {
                return;
            };
            send(message);
            drop(credit);
        }
    }
}

struct Core<'a, D> {
    list: &'a Capabilities,
    open: Mutex<Open<'a, D>>,
    events: Arc<Mutex<Events>>,
    jobs: SolveJobRegistry,
    bindings: Bindings,
    picker: Mutex<()>,
    project_writer: Arc<Mutex<()>>,
    #[cfg(feature = "native-smoke")]
    client: std::sync::OnceLock<WindowClient>,
}

impl<D> Drop for Core<'_, D> {
    fn drop(&mut self) {
        self.jobs.dispose_all_results();
    }
}

pub struct Session<'a, D>(Arc<Core<'a, D>>);

#[cfg(feature = "native-smoke")]
mod supplied;

#[cfg(feature = "native-smoke")]
type WindowClient = fn(crate::Desktop, Vec<(String, String)>) -> Result<Vec<Value>, String>;

#[cfg(feature = "native-smoke")]
impl crate::Desktop {
    pub fn install_scripted_client(&self, client: WindowClient) -> Result<(), String> {
        self.0.client.set(client).map_err(|_| "A scripted client is already installed".into())
    }

    pub(crate) fn scripted_turn(&self, calls: Vec<(String, String)>) -> Result<Vec<Value>, String> {
        let client = self.0.client.get().ok_or("No scripted client in this window")?;
        client(self.clone(), calls)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CloseAttempt {
    request_id: u64,
    attempt: u64,
}

pub(crate) struct CloseQuestion {
    pub attempt: CloseAttempt,
    pub kind: CloseKind,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CloseAnswer {
    Close(CloseKind),
    Keep,
    // Why: The work changed while the question was open, so it named the wrong loss.
    AskAgain,
}

/// A private in-memory copy of acknowledged work, without jobs or active requests.
pub struct Checkpoint<'a, D> {
    list: &'a Capabilities,
    state: Open<'a, D>,
    project: Result<Option<swbpipe_project_store::ProjectSnapshot>, String>,
}

impl<'a, D> Checkpoint<'a, D> {
    fn initial(list: &'a Capabilities, state: Open<'a, D>) -> Self {
        Self { list, state, project: Ok(None) }
    }
}

impl<D> Clone for Session<'_, D> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

pub struct Assistant<'a, D> {
    session: Session<'a, D>,
    key: RequestKey,
    lifetime: tauri::async_runtime::Sender<std::convert::Infallible>,
}

impl<'a, D: Document + Serialize> Session<'a, D> {
    pub fn open(
        list: &'a Capabilities,
        model: Model,
        pack: D,
        inputs: Sources,
        jobs: SolveJobRegistry,
        bindings: Bindings,
    ) -> Result<Self, String> {
        let editor = History::new(Editor::new(&list.operations, model, pack)?.with_sources(inputs));
        let state = Open::new(Held::Records(editor), 1);
        Self::resume(Checkpoint::initial(list, state), jobs, bindings)
    }

    pub fn checkpoint(&self) -> Checkpoint<'a, D> {
        let _writer = self.0.project_writer.lock().unwrap();
        let held = self.state();
        // Why: The same guard covers publication of the record and its unsaved marker.
        let guard = held.guard();
        let project = held.project.as_ref().map(|p| p.checkpoint(&self.0.jobs))
            .transpose().map_err(|e| e.to_string());
        Checkpoint {
            list: self.0.list,
            project,
            state: Open {
                document: held.document.clone(),
                revision: held.revision,
                pack_revision: held.pack_revision,
                active: None,
                next_request: held.next_request,
                close: Arc::new(Mutex::new(guard.reopened())),
                project: None,
                solved: BTreeMap::new(),
                services: services::State::default(),
            },
        }
    }

    pub fn resume(
        checkpoint: Checkpoint<'a, D>,
        mut jobs: SolveJobRegistry,
        bindings: Bindings,
    ) -> Result<Self, String> {
        let Checkpoint { list, state: mut open, project } = checkpoint;
        open.project = project?.map(|copy| copy.resume(&jobs))
            .transpose().map_err(|e| e.to_string())?;
        for item in list.bindings() {
            if !bindings
                .get(&item.name)
                .is_some_and(|binding| binding.handler() == item.handler)
            {
                return Err(format!("Missing or incompatible binding for {}", item.name));
            }
        }
        if bindings.len() != list.bindings().count() {
            return Err("A host binding has no declaration".into());
        }
        let events = Arc::new(Mutex::new(Events {
            model_revision: open.revision,
            ..Events::default()
        }));
        let subscribers = Arc::clone(&events);
        jobs.notify(move |report| {
            let mut events = subscribers.lock().unwrap();
            if report.revision < events.opened_at {
                return;
            }
            if report.result_available {
                events.announced.insert(report.job_id.clone());
            } else {
                events.sources.remove(&report.job_id);
            }
            let current = events.model_revision == report.revision;
            events.send(value(Event::Outcome {
                revision: report.revision,
                current,
                report: &report,
            }));
            drop(events);
            Events::deliver(&subscribers);
        });
        Ok(Self(Arc::new(Core {
            list,
            open: Mutex::new(open),
            events,
            jobs,
            bindings,
            picker: Mutex::new(()),
            project_writer: Arc::default(),
            #[cfg(feature = "native-smoke")]
            client: std::sync::OnceLock::new(),
        })))
    }

    fn state(&self) -> MutexGuard<'_, Open<'a, D>> {
        self.0.open.lock().unwrap()
    }

    pub(crate) fn disconnect(&self) {
        self.state().active = None;
        let mut events = self.0.events.lock().unwrap();
        events.readers.clear();
        events.window = None;
        let pending = std::mem::take(&mut events.pending);
        drop(events);
        drop(pending);
    }

    pub(crate) fn connect(&self, window: impl Fn(Value) + Send + Sync + 'static) {
        self.0.events.lock().unwrap().window = Some(Arc::new(window));
    }

    pub fn subscribe(&self) -> mpsc::Receiver<Value> {
        let (sender, receiver) = mpsc::channel();
        self.0.events.lock().unwrap().readers.push(sender);
        receiver
    }

    pub fn window_commands(&self) -> BTreeMap<String, Value> {
        self.0.list.descriptions(Layer::Window)
    }

    pub fn current(&self) -> (u64, Model) {
        let open = self.state();
        (
            open.revision,
            open.document.records().unwrap().model().clone(),
        )
    }

    pub fn unsaved(&self) -> BTreeMap<Work, u64> {
        self.state().guard().outstanding()
    }

    pub fn acknowledged(&self, work: Work) -> Result<u64, String> {
        let state = self.state();
        let mut guard = state.guard();
        if guard.closing {
            return Err("The application is closing".into());
        }
        Ok(guard.changed(work))
    }

    pub fn saved(&self, work: &Work, stamp: u64) -> bool {
        self.state().guard().saved(work, stamp)
    }

    pub fn request_close(&self, kind: CloseKind) -> CloseDecision {
        let state = self.state();
        let mut guard = state.guard();
        let running = files::running(&guard, &self.0.jobs);
        guard.request(kind, running)
    }

    pub fn resolve_close(&self, id: u64, attempt: u64, discard: bool) -> Option<CloseKind> {
        let state = self.state();
        let mut guard = state.guard();
        let running = files::running(&guard, &self.0.jobs);
        guard.resolve(id, attempt, discard, &running)
    }

    // Why: A session that cannot say is taken as open, so that the application asks.
    pub(crate) fn closed(&self) -> bool {
        let Ok(state) = self.0.open.lock() else {
            return false;
        };
        state.close.lock().is_ok_and(|guard| guard.closing)
    }

    // Why: A save must not start between checking for a writer and committing to close.
    pub(crate) fn try_writer(&self) -> std::sync::TryLockResult<MutexGuard<'_, ()>> {
        self.0.project_writer.try_lock()
    }

    pub(crate) fn finish_writing(&self) {
        drop(self.0.project_writer.lock());
    }

    #[cfg(test)]
    pub(crate) fn while_writing(&self, act: impl FnOnce()) {
        let _writer = self.0.project_writer.lock().unwrap();
        act();
    }

    #[cfg(test)]
    pub(crate) fn fail_while_locked(&self) {
        let _state = self.state();
        panic!("a command failed while it held the session");
    }

    pub(crate) fn close_question(&self, kind: CloseKind) -> Option<CloseQuestion> {
        let state = self.state();
        let mut guard = state.guard();
        let running = files::running(&guard, &self.0.jobs);
        let loss = Loss::of(&guard.outstanding(), running.len());
        let CloseDecision::Ask { request_id, attempt, kind } = guard.request(kind, running) else {
            return None;
        };
        let act = match kind {
            CloseKind::Window => "Closing the window",
            CloseKind::Quit => "Quitting",
        };
        let text = loss.sentence(act).expect("a held close has something to lose");
        Some(CloseQuestion { attempt: CloseAttempt { request_id, attempt }, kind, text })
    }

    pub(crate) fn answer_close(&self, shown: CloseAttempt, discard: bool) -> CloseAnswer {
        match self.resolve_close(shown.request_id, shown.attempt, discard) {
            Some(kind) => CloseAnswer::Close(kind),
            None if discard => CloseAnswer::AskAgain,
            None => CloseAnswer::Keep,
        }
    }

    pub fn begin(&self, session: &str, request: &str) -> Result<Assistant<'a, D>, String> {
        let mut state = self.state();
        if state.guard().closing
            || session.trim().is_empty()
            || request.trim().is_empty()
            || state.active.is_some()
        {
            return Err("The assistant needs a new session and request".into());
        }
        state.next_request = next(state.next_request)?;
        let key = RequestKey {
            session: session.to_owned(),
            request: request.to_owned(),
            sequence: state.next_request,
        };
        let (lifetime, guard) = tauri::async_runtime::channel(1);
        state.active = Some(ActiveRequest {
            key: key.clone(),
            _lifetime: guard,
        });
        self.0
            .events
            .lock()
            .unwrap()
            .send(value(Event::Started { key: &key }));
        drop(state);
        Events::deliver(&self.0.events);
        Ok(Assistant {
            session: self.clone(),
            key,
            lifetime,
        })
    }

    fn finish(
        &self,
        open: &mut Open<'a, D>,
        key: &RequestKey,
        reason: &str,
    ) -> Result<Value, String> {
        if open.active_key() != Some(key) || reason.trim().is_empty() {
            return Err("The assistant request is no longer active or has no ending reason".into());
        }
        open.active = None;
        let reported = value(Event::Ended { key, reason });
        self.0.events.lock().unwrap().send(reported.clone());
        Ok(reported)
    }

    pub fn window(&self, name: &str, raw: &str) -> Result<Value, String> {
        self.invoke(None, name, raw, None).map(crate::Reply::into_value)
    }

    pub(crate) fn opens_file_dialog(&self, name: &str) -> bool {
        matches!(self.0.list.resolve(Layer::Window, name),
            Ok(Capability::Service(service)) if service.handler.chooser())
    }

    pub(crate) fn blocking_command(&self, name: &str) -> bool {
        self.opens_file_dialog(name) || self.reads_project(name)
    }

    fn reads_project(&self, name: &str) -> bool {
        self.0.list.implementations.get(name)
            .is_some_and(|binding| matches!(binding.implementation, services::Implementation::ReadProject(_)))
    }

    pub(crate) fn window_with_chooser(
        &self,
        name: &str,
        raw: &str,
        choose: &dyn Fn() -> services::Choice,
    ) -> Result<Value, String> {
        if !matches!(self.0.list.resolve(Layer::Window, name),
            Ok(Capability::Service(service)) if service.handler == Handler::ChooseSave)
        {
            return Err("Expected an export choice".into());
        }
        self.window_with_dialog(name, raw, &|_| choose())
    }

    #[cfg_attr(
        not(any(test, feature = "native-smoke")),
        expect(dead_code, reason = "The external picker check verifies this test entry stays private in ordinary builds")
    )]
    pub(crate) fn window_with_dialog(
        &self,
        name: &str,
        raw: &str,
        choose: &services::Picker<'_>,
    ) -> Result<Value, String> {
        self.window_with_reply(name, raw, choose).map(crate::Reply::into_value)
    }

    pub(crate) fn window_with_reply(
        &self,
        name: &str,
        raw: &str,
        choose: &services::Picker<'_>,
    ) -> Result<crate::Reply, String> {
        self.invoke(None, name, raw, Some(choose))
    }

    pub fn solved(&self, job: &str, revision: u64) -> Result<Arc<SolveBytes>, String> {
        let state = self.state();
        self.checked_result(&state.solved, job, revision)
    }

    fn checked_result(
        &self,
        solved: &BTreeMap<String, u64>,
        job: &str,
        revision: u64,
    ) -> Result<Arc<SolveBytes>, String> {
        self.with_solution(solved, job, revision, |_, held| Ok(held))
    }

    fn with_solution<T>(
        &self,
        solved: &BTreeMap<String, u64>,
        job: &str,
        revision: u64,
        read: impl FnOnce(&Held<Model>, Arc<SolveBytes>) -> Result<T, String>,
    ) -> Result<T, String> {
        if solved.get(job) != Some(&revision) {
            return Err("Unknown solve or revision".into());
        }
        let held = self.0.jobs.result(job).map_err(|e| e.message())?;
        if held.revision != revision {
            return Err("Result belongs to a different revision".into());
        }
        let events = self.0.events.lock().unwrap();
        let source = events.sources.get(job).ok_or("Solved source is no longer held")?;
        if held.state != source.state_id() {
            return Err("Result belongs to a different model state".into());
        }
        read(source, held)
    }

    fn invoke(
        &self,
        assistant: Option<&RequestKey>,
        name: &str,
        raw: &str,
        choose: Option<&services::Picker<'_>>,
    ) -> Result<crate::Reply, String> {
        let (layer, writer) = if assistant.is_some() {
            (Layer::Assistant, Author::Assistant)
        } else {
            (Layer::Window, Author::Person)
        };
        let capability = self.0.list.resolve(layer, name)?;
        let mut lease = admit_raw(&self.0.jobs, raw.as_bytes()).map_err(|e| e.message())?;
        let binding = self.0.list.implementations.get(name);
        let call = Request::parse_with_integers(&capability, raw, binding.map_or(&[], |r| r.integers))?;
        let mut open = self.state();
        if open.guard().closing {
            return Err("The application is closing".into());
        }
        if let Some(key) = assistant {
            if open.active_key() != Some(key) || call.request != key.request {
                return Err("The call does not belong to the active assistant request".into());
            }
        }
        if let Some(binding) = binding {
            if let services::Implementation::ReadProject(read) = binding.implementation {
                let owner = open.close.clone();
                drop(open);
                let value = self.read_project(owner, assistant, &call, read, &mut lease)?;
                return Ok(crate::Reply::project(value, lease));
            }
            let state = &mut *open;
            let context = services::Context {
                layer,
                revision: state.revision,
                model: state.document.records()?.model(),
                catalogue: self.0.list,
                pack: &|| state.document.records().map_or(Value::Null, |open| value(open.other())),
                pack_revision: state.pack_revision,
                result: &|job, revision| self.checked_result(&state.solved, job, revision),
                source: &|job, revision, project| {
                    self.with_solution(&state.solved, job, revision, |source, held| {
                        project(source.records()?, &held)
                    })
                },
                state: &mut state.services,
            };
            return match binding.implementation {
                services::Implementation::Read(read) => read(context, &call),
                services::Implementation::ReadProject(_) => unreachable!(),
                services::Implementation::Document(action) => {
                    let answer = self.document_file_with_lease(open, action, call.expected.model, choose, &mut lease);
                    Events::deliver(&self.0.events);
                    answer
                }
                services::Implementation::ChooseSave(dialog, prepare) => {
                    let choose = choose.ok_or(dialog.unavailable)?;
                    let _active = self.claim_picker()?;
                    let save = prepare(context, &call)?;
                    drop(open);
                    // Why: Returning only the value would release the save's encoded receipt before delivery.
                    let memory = crate::MemoryGrant::new(self.0.jobs.pool());
                    return save(&|| choose(services::Prompt::Save(dialog)), &memory);
                }
            }.map(crate::Reply::from);
        }
        let result = match capability {
            Capability::Operation(_) => {
                let step = value(Step {
                    id: &call.id,
                    operation: name,
                    arguments: &call.arguments,
                });
                self.edit(&mut open, writer, &call, &[step], false, &mut lease)
            }
            Capability::Service(service) => self.service(&mut open, writer, service, &call, &mut lease),
        };
        drop(open);
        Events::deliver(&self.0.events);
        result.map(crate::Reply::from)
    }

    fn travel(
        &self,
        state: &mut Open<'a, D>,
        writer: Author,
        call: &Request,
        lease: &mut Lease,
        action: Travel,
    ) -> Result<Value, String> {
        let documents = state.document.records()?.affected(action)?;
        state.expect(call, documents)?;
        let versions = state.next_versions(documents)?;
        let cost = pack_memory::travel(state.document.records()?, action, documents.pack, &call.request)?;
        let mut delivery = cost.delivery(lease, &self.0.jobs, &self.0.events)?;
        // Why: The affected documents came from this editor under the same lock.
        let editor = state.document.records_mut().unwrap();
        let movement = editor.travel(writer, &call.request, action)?;
        state.advance(&mut delivery.events, documents, versions);
        let message = value(Event::History {
            movement: &movement,
            model: state.revision,
            pack: state.pack_revision,
        });
        delivery.events.send_with_credit(message.clone(), delivery.window.as_ref());
        self.publish_with_credit(&mut delivery.events, state, &[], documents, delivery.window.as_ref());
        Ok(message)
    }

    fn edit(
        &self,
        state: &mut Open<'a, D>,
        writer: Author,
        call: &Request,
        steps: &[Value],
        preview: bool,
        lease: &mut Lease,
    ) -> Result<Value, String> {
        let mut model = false;
        let mut pack = false;
        for step in steps {
            let name = text(step, "operation")?;
            let cap = self.0.list.resolve(Layer::Window, name)?;
            if let Capability::Service(_) = cap {
                return Err(format!("{name} is not an edit"));
            }
            if cap.pack() {
                pack = true;
            } else {
                model = true;
            }
        }
        let documents = Documents { model, pack };
        state.expect(call, documents)?;
        let cost = if pack {
            pack_memory::edit(state.document.records()?.other(), steps, &call.request, preview)?
        } else {
            Default::default()
        };
        if preview {
            cost.preview(lease, &self.0.jobs)?;
            let raw = serde_json::to_string(steps).unwrap();
            let effects = state
                .document
                .records()?
                .check(writer, &call.request, &raw)?;
            return Ok(value(Changes {
                step: None,
                changes: &effects,
                model: state.revision,
                pack: state.pack_revision,
            }));
        }
        let versions = state.next_versions(documents)?;
        let mut delivery = cost.delivery(lease, &self.0.jobs, &self.0.events)?;
        let raw = serde_json::to_string(steps).unwrap();
        let editor = state.document.records_mut()?;
        let changes = match writer {
            Author::Person => editor.apply(writer, &call.request, &raw)?,
            Author::Assistant => {
                let key = &state.active.as_ref().unwrap().key;
                let scope = RequestScope {
                    session: key.session.clone(),
                    sequence: key.sequence,
                };
                editor.apply_assistant(scope, &call.request, &raw)?
            }
        };
        let step = editor.steps().next_back().unwrap().step;
        state.advance(&mut delivery.events, documents, versions);
        self.publish_with_credit(&mut delivery.events, state, &changes, documents, delivery.window.as_ref());
        Ok(value(Changes {
            changes: &changes,
            model: state.revision,
            pack: state.pack_revision,
            step: Some(step),
        }))
    }

    fn publish(
        &self,
        events: &mut Events,
        state: &Open<'a, D>,
        changes: &[Change],
        documents: Documents,
    ) {
        self.publish_with_credit(events, state, changes, documents, None);
    }

    fn publish_with_credit(
        &self,
        events: &mut Events,
        state: &Open<'a, D>,
        changes: &[Change],
        documents: Documents,
        credit: Option<&Arc<WindowCredit>>,
    ) {
        // Why: Only a completed edit, history step or project open can publish a new view.
        let editor = state.document.records().unwrap();
        for change in changes {
            let message = value(Event::Change {
                change,
                model: state.revision,
                pack: state.pack_revision,
            });
            events.send_with_credit(message, credit);
        }
        if documents.model {
            // Why: Opening the same bytes again still starts a different document.
            events.send(value(Event::View {
                view: views::model_view(editor.model(), state.revision),
                opened_at: (events.opened_at != 0).then_some(events.opened_at),
            }));
        }
        if documents.pack {
            let message = value(Event::Pack {
                revision: state.pack_revision,
                document: value(editor.other()),
            });
            events.send_with_credit(message, credit);
        }
    }

    fn service(
        &self,
        open: &mut Open<'a, D>,
        writer: Author,
        service: &Service,
        call: &Request,
        lease: &mut Lease,
    ) -> Result<Value, String> {
        let args = &call.arguments;
        let jobs = &self.0.jobs;
        match service.handler {
            Handler::Catalogue => {
                let layer = match writer {
                    Author::Assistant => Layer::Assistant,
                    Author::Person => Layer::Window,
                };
                Ok(value(self.0.list.descriptions(layer)))
            }
            Handler::History => Ok(value(HistoryView {
                model: open.revision,
                pack: open.pack_revision,
                steps: open.document.records()?.steps().collect(),
            })),
            Handler::Undo => self.travel(open, writer, call, lease, Travel::Undo),
            Handler::Redo => self.travel(open, writer, call, lease, Travel::Redo),
            Handler::UndoChange => {
                self.travel(open, writer, call, lease, Travel::UndoStep(step_number(args)?))
            }
            Handler::RedoChange => {
                self.travel(open, writer, call, lease, Travel::RedoStep(step_number(args)?))
            }
            Handler::UndoRequest => {
                self.travel(open, writer, call, lease, Travel::UndoRequest(step_number(args)?))
            }
            Handler::Model => Ok(views::model_view(
                open.document.records()?.model(),
                open.revision,
            )),
            Handler::Pack => Ok(value(Pack {
                revision: open.pack_revision,
                document: open.document.records()?.other(),
            })),
            Handler::Record => {
                views::details(open.document.records()?.model(), open.revision, args)
            }
            Handler::CanonicalValue => engineering::canonical(text(args, "text")?),
            Handler::DisplayNumbers => engineering::display(&args["numbers"]),
            Handler::ConvertQuantities => {
                Ok(open_pipe_stress_operation_applier::convert_display_quantities(args))
            }
            Handler::DeriveShearModulus => engineering::shear(
                &args["elastic_modulus"],
                text(args, "unit")?,
                &args["poisson_ratio"],
            ),
            Handler::CheckDocument => {
                engineering::document(text(args, "text")?, text(args, "scope")?)
            }
            Handler::PreviewConditionSource => engineering::preview(text(args, "text")?),
            Handler::Batch | Handler::Preview => {
                let changes = args["changes"]
                    .as_array()
                    .ok_or("Supply a batch of changes")?;
                self.edit(
                    open,
                    writer,
                    call,
                    changes,
                    service.handler == Handler::Preview,
                    lease,
                )
            }
            Handler::Weight => {
                check_revision("model", call.expected.model, open.revision)?;
                self_weight::generate_self_weight_operation_plan(
                    open.document.records()?.model(),
                    args.clone(),
                )
            }
            Handler::Solve => {
                check_revision("model", call.expected.model, open.revision)?;
                let mode = text(args, "mode")?;
                let source = open.document.snapshot();
                let publishing = open.publishing(jobs, &source, &self.0.list.kinds, writer, mode, self.0.project_writer.clone())?;
                let (input, state) = open.document.projection()?;
                let mut events = self.0.events.lock().unwrap();
                let receipt = solve_command::start_preview_mechanics_job(
                    &publishing,
                    open.revision,
                    state,
                    &input,
                    mode,
                )?;
                open.solved.retain(|key, _| jobs.known(key));
                open.solved.insert(receipt.job_id.clone(), open.revision);
                if receipt.state != "failed" {
                    events
                        .sources
                        .insert(receipt.job_id.clone(), source);
                }
                events.send(value(Event::Progress {
                    revision: open.revision,
                    solve: &receipt.job_id,
                    state: receipt.state,
                }));
                if receipt.state == "failed" {
                    let report = jobs.status(&receipt.job_id).unwrap();
                    events.send(value(Event::Outcome {
                        revision: open.revision,
                        current: true,
                        report: &report,
                    }));
                }
                Ok(value(receipt))
            }
            Handler::Status
            | Handler::Result
            | Handler::ResultPage
            | Handler::ResultArray
            | Handler::SolvedRecord
            | Handler::DiscardPreview => {
                let id = text(args, "solve")?;
                let revision = open.solved.get(id).ok_or("Unknown solve")?;
                let status = solve_command::poll_preview_mechanics_job(jobs, id)?;
                let current = *revision == open.revision;
                if service.handler == Handler::Status {
                    return Ok(value(Outcome {
                        solve: id,
                        revision: *revision,
                        current,
                        report: &status,
                        state: None,
                    }));
                }
                if args["revision"].as_u64() != Some(*revision) {
                    return Err("Solve and revision disagree".into());
                }
                if service.handler == Handler::DiscardPreview {
                    let mut events = self.0.events.lock().unwrap();
                    // Why: A fast reader can see the worker finish before its outcome event is sent.
                    if !events.announced.contains(id) {
                        return Err("No completed preview is available for this solve".into());
                    }
                    match jobs.dispose_result(id) {
                        Ok(true) => {}
                        _ => return Err("The preview is no longer held".into()),
                    }
                    events.sources.remove(id);
                    events.announced.remove(id);
                    let discarded = value(Event::PreviewDiscarded {
                        solve: id,
                        revision: *revision,
                        current,
                    });
                    events.send(discarded.clone());
                    return Ok(discarded);
                }
                self.with_solution(&open.solved, id, *revision, |source, held| {
                    if service.handler == Handler::SolvedRecord {
                        let source = source.records()?;
                        let mut detail = views::solved_details(source, *revision, args)?;
                        detail["current"] = Value::Bool(current);
                        detail["solve"] = Value::String(id.into());
                        return Ok(detail);
                    }
                    if [Handler::ResultPage, Handler::ResultArray].contains(&service.handler) {
                        return crate::publication::read(
                            &held,
                            source.label_source(),
                            current,
                            &self.0.list.kinds,
                            service.handler,
                            args,
                        );
                    }
                    Ok(value(Outcome {
                        solve: id,
                        state: Some(held.state.clone()),
                        revision: *revision,
                        current,
                        report: &status,
                    }))
                })
            }
            Handler::Stop => {
                let key = RequestKey {
                    session: text(args, "session")?.into(),
                    request: text(args, "request")?.into(),
                    sequence: args["sequence"]
                        .as_u64()
                        .ok_or("A request sequence is required")?,
                };
                self.finish(open, &key, "Stopped by the person")
            }
            _ => self
                .0
                .bindings
                .get(&service.name)
                .ok_or("Missing native binding")?
                .call(args),
        }
    }
}

impl<'a, D: Document + Serialize> Assistant<'a, D> {
    pub fn key(&self) -> &RequestKey {
        &self.key
    }
    /// Wait for this request to end without subscribing to model or result events.
    pub fn ended(&self) -> impl std::future::Future<Output = ()> + Send + 'static + use<D> {
        let lifetime = self.lifetime.clone();
        async move { lifetime.closed().await }
    }

    fn active(&self) -> Result<MutexGuard<'_, Open<'a, D>>, String> {
        let state = self.session.state();
        if state.active_key() != Some(&self.key) || state.guard().closing {
            return Err("The request has ended".into());
        }
        Ok(state)
    }

    /// A continuation must recheck its request without rebuilding the tool catalogue.
    pub fn is_active(&self) -> bool {
        self.active().is_ok()
    }

    pub fn tools(&self) -> Result<BTreeMap<String, Value>, String> {
        let _state = self.active()?;
        Ok(self.session.0.list.descriptions(Layer::Assistant))
    }

    /// A recorded reply can outlive a preview. The native registration identifies its source.
    pub fn reads_project(&self, name: &str) -> bool {
        self.session.0.list.resolve(Layer::Assistant, name).is_ok() && self.session.reads_project(name)
    }

    pub fn call(&self, name: &str, raw: &str) -> Result<Value, String> {
        self.call_with_reply(name, raw).map(crate::Reply::into_value)
    }

    /// Keep the native reply charged while the tool bridge encodes it.
    pub fn call_with_reply(&self, name: &str, raw: &str) -> Result<crate::Reply, String> {
        self.session.invoke(Some(&self.key), name, raw, None)
    }
    pub fn end(&self, reason: &str) -> Result<Value, String> {
        let mut state = self.session.state();
        let result = self.session.finish(&mut state, &self.key, reason);
        drop(state);
        Events::deliver(&self.session.0.events);
        result
    }
}

fn next(value: u64) -> Result<u64, String> {
    value
        .checked_add(1)
        .ok_or_else(|| "No further revision number is available".into())
}

pub(crate) fn check_revision(name: &str, expected: Option<u64>, current: u64) -> Result<(), String> {
    if name == "model" && expected.is_none() {
        return Err(format!(
            "Missing expected.model. The current model revision is {current}. \
             For editable models, call read_model first. Retry with the intended revision in expected.model."
        ));
    }
    if expected != Some(current) {
        return Err(format!("Expected the current {name} revision {current}"));
    }
    Ok(())
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key].as_str().ok_or_else(|| format!("Missing {key}"))
}

#[cfg(test)]
mod tests;
