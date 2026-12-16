//! Both callers enter one serialized state transition. The window receives copies, never an editable document.
use crate::capabilities::{Capabilities, Capability, Handler, Layer, Service};
use crate::close_guard::{CloseDecision, CloseGuard, CloseKind, Work};
use crate::command_ingress::{Request, admit_raw};
use crate::solve_jobs::{SolveBytes, SolveJobRegistry};
use crate::wire::{Changes, Event, Outcome, Pack, Step, value};
use crate::{self_weight, solve_command, views};
use open_pipe_stress_operation_applier::editor::{Change, Document, Editor, Sources};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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

struct Open<'a, D> {
    editor: Editor<'a, D>,
    revision: u64,
    pack_revision: u64,
    active: Option<RequestKey>,
    next_request: u64,
    close: CloseGuard,
    solved: BTreeMap<String, u64>,
    table: crate::native_csv_stream::Preview,
}

#[derive(Default)]
struct Events {
    model_revision: u64,
    readers: Vec<mpsc::Sender<Value>>,
    sources: BTreeMap<String, Model>,
    announced: BTreeSet<String>,
    window: Option<Arc<dyn Fn(Value) + Send + Sync>>,
    pending: VecDeque<Value>,
    delivering: Option<std::thread::ThreadId>,
    idle: Arc<Condvar>,
}

impl Events {
    fn send(&mut self, message: Value) {
        self.readers
            .retain(|client| client.send(message.clone()).is_ok());
        if self.window.is_some() {
            self.pending.push_back(message);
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
        drop(events);
        loop {
            let mut events = shared.lock().unwrap();
            let Some(message) = events.pending.pop_front() else {
                events.delivering = None;
                events.idle.notify_all();
                return;
            };
            drop(events);
            send(message);
        }
    }
}

struct Core<'a, D> {
    list: &'a Capabilities,
    open: Mutex<Open<'a, D>>,
    events: Arc<Mutex<Events>>,
    jobs: SolveJobRegistry,
    bindings: Bindings,
    csv: crate::native_result_download::SaveAdmission,
}

impl<D> Drop for Core<'_, D> {
    fn drop(&mut self) {
        self.jobs.dispose_all_results();
    }
}

pub struct Session<'a, D>(Arc<Core<'a, D>>);
impl<D> Clone for Session<'_, D> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

pub struct Assistant<'a, D> {
    session: Session<'a, D>,
    key: RequestKey,
}

impl<'a, D: Document + Serialize> Session<'a, D> {
    pub fn open(
        list: &'a Capabilities,
        model: Model,
        pack: D,
        inputs: Sources,
        mut jobs: SolveJobRegistry,
        bindings: Bindings,
    ) -> Result<Self, String> {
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
        let open = Open {
            editor: Editor::new(&list.operations, model, pack)?.with_sources(inputs),
            revision: 1,
            pack_revision: 1,
            active: None,
            next_request: 0,
            close: CloseGuard::default(),
            solved: BTreeMap::new(),
            table: Default::default(),
        };
        let events = Arc::new(Mutex::new(Events {
            model_revision: 1,
            ..Events::default()
        }));
        let subscribers = Arc::clone(&events);
        jobs.notify(move |report| {
            let mut events = subscribers.lock().unwrap();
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
            csv: Default::default(),
        })))
    }

    fn state(&self) -> MutexGuard<'_, Open<'a, D>> {
        self.0.open.lock().unwrap()
    }

    pub(crate) fn disconnect(&self) {
        let mut events = self.0.events.lock().unwrap();
        events.readers.clear();
        events.window = None;
        events.pending.clear();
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
        (open.revision, open.editor.model().clone())
    }

    pub fn unsaved(&self) -> BTreeMap<Work, u64> {
        self.state().close.outstanding()
    }

    pub fn acknowledged(&self, work: Work) -> Result<u64, String> {
        let mut state = self.state();
        if state.close.closing {
            return Err("The application is closing".into());
        }
        Ok(state.close.changed(work))
    }

    pub fn saved(&self, work: &Work, stamp: u64) -> bool {
        self.state().close.saved(work, stamp)
    }

    pub fn request_close(&self, kind: CloseKind) -> CloseDecision {
        self.state().close.request(kind)
    }

    pub fn resolve_close(&self, id: u64, attempt: u64, discard: bool) -> Option<CloseKind> {
        self.state().close.resolve(id, attempt, discard)
    }

    pub fn begin(&self, session: &str, request: &str) -> Result<Assistant<'a, D>, String> {
        let mut state = self.state();
        if state.close.closing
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
        state.active = Some(key.clone());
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
        })
    }

    fn finish(
        &self,
        open: &mut Open<'a, D>,
        key: &RequestKey,
        reason: &str,
    ) -> Result<Value, String> {
        if open.active.as_ref() != Some(key) || reason.trim().is_empty() {
            return Err("The assistant request is no longer active or has no ending reason".into());
        }
        open.active = None;
        let reported = value(Event::Ended { key, reason });
        self.0.events.lock().unwrap().send(reported.clone());
        Ok(reported)
    }

    pub fn window(&self, name: &str, raw: &str) -> Result<Value, String> {
        self.invoke(None, name, raw, None)
    }

    pub(crate) fn opens_file_dialog(&self, name: &str) -> bool {
        match self.0.list.resolve(Layer::Window, name) {
            Ok(Capability::Service(service)) => service.handler == Handler::SaveTable,
            _ => false,
        }
    }

    /// The trusted native window supplies the chooser. Its destination never comes from the caller's JSON.
    pub fn window_with_chooser(
        &self,
        name: &str,
        raw: &str,
        choose: &dyn Fn() -> Result<Option<std::path::PathBuf>, String>,
    ) -> Result<Value, String> {
        self.invoke(None, name, raw, Some(choose))
    }

    pub fn solved(&self, job: &str, revision: u64) -> Result<Arc<SolveBytes>, String> {
        let state = self.state();
        if state.solved.get(job) != Some(&revision) {
            return Err("Unknown solve or revision".into());
        }
        self.result_at(job, revision)
    }

    fn result_at(&self, job: &str, revision: u64) -> Result<Arc<SolveBytes>, String> {
        let bytes = self.0.jobs.result(job).map_err(|e| e.message())?;
        if bytes.revision != revision {
            return Err("Result belongs to a different revision".into());
        }
        Ok(bytes)
    }

    fn invoke(
        &self,
        assistant: Option<&RequestKey>,
        name: &str,
        raw: &str,
        choose: Option<&dyn Fn() -> Result<Option<std::path::PathBuf>, String>>,
    ) -> Result<Value, String> {
        let (layer, writer) = if assistant.is_some() {
            (Layer::Assistant, Author::Assistant)
        } else {
            (Layer::Window, Author::Person)
        };
        let capability = self.0.list.resolve(layer, name)?;
        let _lease = admit_raw(&self.0.jobs, raw.as_bytes()).map_err(|e| e.message())?;
        let call = Request::parse(&capability, raw)?;
        let mut open = self.state();
        if open.close.closing {
            return Err("The application is closing".into());
        }
        if let Some(key) = assistant {
            if open.active.as_ref() != Some(key) || call.request != key.request {
                return Err("The call does not belong to the active assistant request".into());
            }
        }
        let result = match capability {
            Capability::Operation(_) => {
                let step = value(Step {
                    id: &call.id,
                    operation: name,
                    arguments: &call.arguments,
                });
                self.edit(&mut open, writer, &call, &[step], false)
            }
            Capability::Service(service) if service.handler == Handler::SaveTable => {
                let plan = open.table.selected(&call.arguments)?;
                let (job, revision) = plan.solve();
                let held = self.result_at(job, revision)?;
                drop(open);
                let choose = choose.ok_or("Save results from the native window")?;
                return plan.save(&held, self.0.list.kinds.clone(), &self.0.csv, choose);
            }
            Capability::Service(service) => self.service(&mut open, writer, service, &call),
        };
        drop(open);
        Events::deliver(&self.0.events);
        result
    }

    fn edit(
        &self,
        state: &mut Open<'a, D>,
        writer: Author,
        call: &Request,
        steps: &[Value],
        preview: bool,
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
        if model {
            check_revision("model", call.expected.model, state.revision)?;
        }
        if pack {
            check_revision("pack", call.expected.pack, state.pack_revision)?;
        }
        let raw = serde_json::to_string(steps).unwrap();
        if preview {
            let effects = state.editor.check(writer, &call.request, &raw)?;
            return Ok(value(Changes {
                changes: &effects,
                model: state.revision,
                pack: state.pack_revision,
            }));
        }
        let revision = if model {
            next(state.revision)?
        } else {
            state.revision
        };
        let pack_revision = if pack {
            next(state.pack_revision)?
        } else {
            state.pack_revision
        };
        let mut events = self.0.events.lock().unwrap();
        let changes = state.editor.apply(writer, &call.request, &raw)?;
        state.revision = revision;
        state.pack_revision = pack_revision;
        events.model_revision = revision;
        if model {
            state.close.changed(Work::Model);
        }
        if pack {
            state.close.changed(Work::Pack);
        }
        self.publish(&mut events, state, &changes, model, pack);
        Ok(value(Changes {
            changes: &changes,
            model: revision,
            pack: pack_revision,
        }))
    }

    fn publish(
        &self,
        events: &mut Events,
        state: &Open<'a, D>,
        changes: &[Change],
        model: bool,
        pack: bool,
    ) {
        for change in changes {
            events.send(value(Event::Change {
                change,
                model: state.revision,
                pack: state.pack_revision,
            }));
        }
        if model {
            events.send(value(Event::View {
                view: views::model_view(state.editor.model(), state.revision),
            }));
        }
        if pack {
            events.send(value(Event::Pack {
                revision: state.pack_revision,
                document: value(state.editor.other()),
            }));
        }
    }

    fn service(
        &self,
        open: &mut Open<'a, D>,
        writer: Author,
        service: &Service,
        call: &Request,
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
            Handler::Model => Ok(views::model_view(open.editor.model(), open.revision)),
            Handler::Pack => Ok(value(Pack {
                revision: open.pack_revision,
                document: open.editor.other(),
            })),
            Handler::Record => views::details(open.editor.model(), open.revision, args),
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
                )
            }
            Handler::Weight => {
                check_revision("model", call.expected.model, open.revision)?;
                self_weight::generate_self_weight_operation_plan(open.editor.model(), args.clone())
            }
            Handler::Solve => {
                check_revision("model", call.expected.model, open.revision)?;
                let input = open.editor.model().straight_static_input()?;
                let mut events = self.0.events.lock().unwrap();
                let receipt = solve_command::start_preview_mechanics_job(
                    jobs,
                    open.revision,
                    open.editor.model().state_id(),
                    &input,
                    text(args, "mode")?,
                )?;
                open.solved.retain(|key, _| jobs.known(key));
                open.solved.insert(receipt.job_id.clone(), open.revision);
                if receipt.state != "failed" {
                    events
                        .sources
                        .insert(receipt.job_id.clone(), open.editor.model().clone());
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
            | Handler::PrepareTable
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
                let held = self.result_at(id, *revision)?;
                let events = self.0.events.lock().unwrap();
                let source = events
                    .sources
                    .get(id)
                    .ok_or("Solved source is no longer held")?;
                if service.handler == Handler::SolvedRecord {
                    let mut detail = views::details(source, *revision, args)?;
                    detail["current"] = Value::Bool(current);
                    detail["solve"] = Value::String(id.into());
                    return Ok(detail);
                }
                if service.handler == Handler::PrepareTable {
                    return held.with_reader(self.0.list.kinds.clone(), |table| {
                        open.table
                            .prepare(table, current, writer == Author::Person, args)
                    });
                }
                if [Handler::ResultPage, Handler::ResultArray].contains(&service.handler) {
                    return crate::publication::read(
                        &held,
                        &source.state_id(),
                        current,
                        &self.0.list.kinds,
                        service.handler,
                        args,
                    );
                }
                Ok(value(Outcome {
                    solve: id,
                    state: Some(source.state_id()),
                    revision: *revision,
                    current,
                    report: &status,
                }))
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

impl<D: Document + Serialize> Assistant<'_, D> {
    pub fn key(&self) -> &RequestKey {
        &self.key
    }
    pub fn tools(&self) -> Result<BTreeMap<String, Value>, String> {
        let state = self.session.state();
        if state.active.as_ref() != Some(&self.key) || state.close.closing {
            return Err("The request has ended".into());
        }
        Ok(self.session.0.list.descriptions(Layer::Assistant))
    }
    pub fn call(&self, name: &str, raw: &str) -> Result<Value, String> {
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

fn check_revision(name: &str, expected: Option<u64>, current: u64) -> Result<(), String> {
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
