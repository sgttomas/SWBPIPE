//! The native owner polls the embedded engine and the private stdio pump.
//! Each poll admits at most one input frame. A derived event batch and any
//! outbound reply retain their admission through the last owner.
mod engine_link;
use chirality_engine_embedded::{EmbeddedLimits, RemoteControl};
use engine_link::{EngineLink, Reply, Signal};
use std::path::Path;

use super::{
    catalog::{Catalog, Tool},
    protocol::{self, Event, HostPolicy, ThreadOptions},
    stdio_pump::{self, Pump},
};
use crate::{memory_pool::Lease, solve_jobs::SolveJobRegistry};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::sync::Arc;

/// SWBPIPE’s own catalog, runtime, outstanding host references and control
/// bookkeeping. The embedded engine’s published maximum is reserved separately.
pub const SESSION_BYTES: u64 = 8 * 1024 * 1024;
/// Additional per-frame/control allowance: <=64 KiB outcome/text plus encoded
/// text/wrapper, or <=17 detach events/IDs. Frame materialization is separate.
pub const DERIVED_BYTES: u64 = 2 * 1024 * 1024;
const BASIS_BYTES: usize = 16 * 1024;
/// Catalog v2 permits 16 concurrent calls, plus one turn-completion event.
pub const MAX_EVENTS_PER_POLL: usize = 17;
/// Bounded: at most this many queued frames are read for a cause at the pump's end.
const DRAIN_STEPS: usize = 4096;
/// How long the end of the pipe waits out the pump's lock held by its own workers.
const BUSY_WAIT: std::time::Duration = std::time::Duration::from_millis(50);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Configuration,
    Admission,
    InvalidControl,
    InvalidCompletion,
    Oversized,
    Closed,
    /// A fixed control has not changed protocol state; retain/retry its input.
    /// Polling may instead have deferred one owned batch for its next attempt.
    Busy,
    Transport(stdio_pump::Fault),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    StopRequested,
    Io,
    Protocol,
    Admission,
    Send,
    /// Codex's remote control was not reported disabled.
    RemoteControl,
    /// Codex named a tool outside the catalog.
    ForeignTool,
    /// Codex reported tool activity naming no tool.
    UnrecognisedTool,
    /// Codex sent a tool call whose arguments exceed the catalog's bound.
    ArgumentBound,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submission {
    Queued,
    Detached,
}

/// Borrowed inspection only: moving a payload out would sever its backing.
/// Dispatchers retaining copies must admit those copies themselves. Debug never
/// emits payloads, private paths, identities or credentials.
pub struct EventBatch {
    events: Vec<Event>,
    _backing: Arc<Lease>,
    _session: Arc<Lease>,
}
impl EventBatch {
    #[cfg(test)]
    pub(super) fn into_test_events(self) -> Vec<Event> {
        self.events
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }
}
impl std::fmt::Debug for EventBatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EventBatch")
    }
}
#[derive(Debug)]
pub struct Observation {
    pub io: stdio_pump::Status,
    pub terminal: Option<Terminal>,
    pub events: Option<EventBatch>,
}
/// Partial is custody, not rollback. Keep observing until actual joined workers.
pub enum StartError {
    Refused(Refusal),
    Partial {
        fault: stdio_pump::Fault,
        custody: SessionDriver,
    },
}
impl std::fmt::Debug for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => f.debug_tuple("Refused").field(r).finish(),
            Self::Partial { fault, .. } => f.debug_tuple("PartialCustody").field(fault).finish(),
        }
    }
}
pub struct SessionDriver {
    link: EngineLink,
    policy: HostPolicy,
    basis: Value,
    registry: SolveJobRegistry,
    pump: Pump,
    terminal: Option<Terminal>,
    last_rejection: Option<protocol::RpcRejection>,
    lost: Option<EventBatch>,
    deferred: Option<EventBatch>,
    // Engine input and anything it produces keep the incoming frame's lease.
    input: Option<Arc<Lease>>,
    remote_control_before_first_turn: Option<bool>,
    session: Arc<Lease>,
}
impl SessionDriver {
    /// Why the session ended, once it has.
    pub fn terminal(&self) -> Option<Terminal> {
        self.terminal
    }
    /// Why the pump's end ends the session. Frames already read whole and not yet
    /// examined are never dispatched; they are read only for a stated cause Codex may
    /// have written just before the end, which then is the ending. That holds whatever
    /// ended the pipe, a write fault or a full read queue included, except a read fault:
    /// a frame cut short by it is never examined. A busy lock is waited out, within a
    /// bound, and never taken for an empty queue.
    fn ending(&mut self, status: &stdio_pump::Status) -> Terminal {
        let pipe = io_terminal(status);
        if self.terminal.is_some() || status.fault == Some(stdio_pump::Fault::Read) {
            return pipe;
        }
        let busy_until = std::time::Instant::now() + BUSY_WAIT;
        let mut examined = 0;
        while examined < DRAIN_STEPS {
            let frame = match self.pump.try_receive() {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                Err(stdio_pump::Fault::Busy) if std::time::Instant::now() < busy_until => {
                    std::thread::yield_now();
                    continue;
                }
                Err(_) => break,
            };
            examined += 1;
            if let Some((stop, detail)) = protocol::told_cause(&frame.raw) {
                self.last_rejection = Some(detail);
                return match stop {
                    protocol::Stop::RemoteControl => Terminal::RemoteControl,
                    protocol::Stop::ForeignTool => Terminal::ForeignTool,
                    protocol::Stop::UnrecognisedTool => Terminal::UnrecognisedTool,
                };
            }
        }
        pipe
    }
    pub fn last_rejection(&self) -> Option<protocol::RpcRejection> {
        self.last_rejection
    }
    pub fn start<R: Read + Send + 'static, W: Write + Send + 'static>(
        source: R,
        sink: W,
        registry: SolveJobRegistry,
        token: &str,
        proposal_cap: u64,
        error_basis: &Value,
        work_dir: &Path,
    ) -> Result<Self, StartError> {
        if !(16..=128).contains(&token.len())
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || proposal_cap == 0
            || !bounded_value(error_basis, BASIS_BYTES)
        {
            return Err(StartError::Refused(Refusal::Configuration));
        }
        let mut lease = registry
            .acquire_interactive_ingress(SESSION_BYTES)
            .map_err(|_| StartError::Refused(Refusal::Admission))?;
        let catalog = Catalog::load().map_err(|_| StartError::Refused(Refusal::Configuration))?;
        let host = catalog.limits();
        if host.result_bytes > 65536
            || host.argument_bytes > 65536
            || host.pending_calls > (MAX_EVENTS_PER_POLL - 1) as u64
        {
            return Err(StartError::Refused(Refusal::Configuration));
        }
        validate_basis(&catalog, error_basis).map_err(StartError::Refused)?;
        let limits = EmbeddedLimits {
            pending_calls: host.pending_calls as u32,
            calls_per_turn: protocol::MAX_CALLS_PER_TURN,
            argument_bytes: host.argument_bytes as u32,
            result_bytes: host.result_bytes as u32,
            event_bytes: 256 * 1024,
        };
        lease
            .grow_to(SESSION_BYTES + chirality_engine_embedded::EmbeddedEngine::max_bytes(&limits))
            .map_err(|_| StartError::Refused(Refusal::Admission))?;
        let tools =
            serde_json::to_string(&catalog.declarations()).map_err(|_| StartError::Refused(Refusal::Configuration))?;
        let link = EngineLink::new(tools, limits, work_dir).map_err(StartError::Refused)?;
        let policy = HostPolicy::new(catalog, token.to_owned(), proposal_cap);
        let started = Pump::start(source, sink, registry.clone(), host);
        Self::finish_start(link, policy, error_basis.clone(), registry, Arc::new(lease), started)
    }
    fn finish_start(
        link: EngineLink,
        policy: HostPolicy,
        basis: Value,
        registry: SolveJobRegistry,
        session: Arc<Lease>,
        started: Result<Pump, stdio_pump::StartError>,
    ) -> Result<Self, StartError> {
        let (pump, partial) = match started {
            Ok(p) => (p, None),
            Err(stdio_pump::StartError::Refused(f)) => return Err(StartError::Refused(Refusal::Transport(f))),
            Err(stdio_pump::StartError::Partial { fault, custody }) => (custody, Some(fault)),
        };
        let mut s = Self {
            link,
            policy,
            basis,
            registry,
            pump,
            terminal: None,
            last_rejection: None,
            lost: None,
            deferred: None,
            input: None,
            remote_control_before_first_turn: None,
            session,
        };
        if let Some(fault) = partial {
            s.close(Terminal::Io);
            Err(StartError::Partial { fault, custody: s })
        } else {
            Ok(s)
        }
    }
    fn backing(&self) -> Result<Arc<Lease>, Refusal> {
        self.registry
            .acquire_interactive_ingress(DERIVED_BYTES)
            .map(Arc::new)
            .map_err(|_| Refusal::Admission)
    }
    fn close(&mut self, why: Terminal) {
        if self.terminal.is_none() {
            self.terminal = Some(why);
            self.deferred = None;
            self.link.close();
            self.pump.request_stop();
            self.lost = Some(EventBatch {
                events: self.policy.disconnect(),
                _backing: self.session.clone(),
                _session: self.session.clone(),
            });
        }
    }
    fn live(&mut self) -> Result<(), Refusal> {
        if self.terminal.is_some() {
            return Err(Refusal::Closed);
        }
        let status = self.pump.observe().map_err(map_fault)?;
        if ended(&status) {
            let why = self.ending(&status);
            self.close(why);
            return Err(Refusal::Closed);
        }
        Ok(())
    }
    fn queue(&mut self, frame: String, backing: Arc<Lease>) -> Result<Submission, Refusal> {
        if let Err(f) = self.pump.try_send_raw(frame, backing) {
            self.close(if f == stdio_pump::Fault::ForbiddenMethod {
                Terminal::Protocol
            } else {
                Terminal::Send
            });
            return Err(Refusal::Transport(f));
        }
        Ok(Submission::Queued)
    }

    /// Every admitted control or delivered tool answer wrote one frame into
    /// the engine's channel. Queued means the pump actually took that frame.
    fn flush(&mut self, backing: Arc<Lease>) -> Result<Submission, Refusal> {
        let Some(frame) = self.link.output() else {
            self.close(Terminal::Protocol);
            return Err(Refusal::Closed);
        };
        self.queue(frame, backing)
    }
    pub fn initialize(&mut self, name: &str, version: &str) -> Result<Submission, Refusal> {
        self.live()?;
        if !control(name, 128) || !control(version, 128) {
            return Err(Refusal::InvalidControl);
        }
        let backing = self.backing()?;
        self.link.connect()?;
        self.flush(backing)
    }
    pub fn start_thread(&mut self, opts: &ThreadOptions) -> Result<Submission, Refusal> {
        self.live()?;
        if !control(&opts.model, 1024)
            || !control(&opts.provider, 1024)
            || !control(&opts.cwd, 1024)
            || opts.base_instructions.is_empty()
            || opts.base_instructions.len() > protocol::MAX_CONTROL_BYTES
            || opts.base_instructions.contains('\0')
        {
            return Err(Refusal::InvalidControl);
        }
        let backing = self.backing()?;
        self.link.open(opts)?;
        self.flush(backing)
    }
    pub fn submit_text(&mut self, text: &str) -> Result<Submission, Refusal> {
        self.live()?;
        if text.is_empty()
            || text.len() > protocol::MAX_TEXT_BYTES
            || text.contains('\0')
            || !self.policy.can_start()
            || self.link.waiting().is_some()
        {
            return Err(Refusal::InvalidControl);
        }
        if self.link.engine.remote_control() != Some(RemoteControl::Disabled) {
            self.last_rejection = Some(protocol::RpcRejection {
                method: "turn/start",
                code: None,
                class: match self.link.engine.remote_control() {
                    None => "no_status_before_first_turn",
                    Some(status) => protocol::remote_word(status),
                },
            });
            self.close(Terminal::RemoteControl);
            return Err(Refusal::Closed);
        }
        let backing = self.backing()?;
        self.link.start(text.to_owned())?;
        self.flush(backing)
    }
    pub fn interrupt(&mut self) -> Result<Submission, Refusal> {
        self.live()?;
        let backing = self.backing()?;
        self.link.interrupt()?;
        self.flush(backing)
    }
    pub fn complete(
        &mut self,
        reference: &str,
        outcome: Value,
        outcome_backing: Arc<Lease>,
    ) -> Result<Submission, Refusal> {
        self.live()?;
        if outcome_backing.bytes() < std::mem::size_of::<Value>() as u64 {
            return Err(Refusal::Admission);
        }
        if !control(reference, 160) {
            return Err(Refusal::InvalidCompletion);
        }
        if !bounded_value(&outcome, 65536) {
            return Err(Refusal::Oversized);
        }
        let backing = self.backing()?;
        let delivered = self
            .policy
            .complete(&self.link.engine, reference, outcome)
            .map_err(|_| Refusal::InvalidCompletion)?;
        drop(outcome_backing);
        if !delivered {
            return Ok(Submission::Detached);
        }
        self.flush(backing)
    }
    pub fn set_error_basis(&mut self, basis: &Value) -> Result<(), Refusal> {
        self.live()?;
        if !bounded_value(basis, BASIS_BYTES) {
            return Err(Refusal::Oversized);
        }
        let _temporary = self.backing()?;
        validate_basis(&self.policy.catalog, basis)?;
        self.basis = basis.clone();
        Ok(())
    }
    pub fn stop(&mut self) {
        self.close(Terminal::StopRequested);
    }
    pub fn joined(&mut self) -> bool {
        if self.terminal.is_none() || !self.link.finished() {
            return false;
        }
        self.input = None;
        self.pump.observe().is_ok_and(|s| {
            s.reader_completion != stdio_pump::Completion::Unconfirmed
                && s.writer_completion != stdio_pump::Completion::Unconfirmed
        })
    }
    fn process(&mut self, signal: Signal, events: &mut Vec<Event>) -> Result<(), ()> {
        use chirality_engine_embedded::Reported;
        match signal {
            Signal::Failed(method, chirality_engine_embedded::EmbeddedError::Codex { code, message }) => {
                let class = if message.contains("dynamic tool input schema") {
                    "dynamic_tool_schema_unsupported"
                } else if message.contains("configuration") || message.contains("config load") {
                    "configuration_load_error"
                } else if message.contains("tool name") {
                    "tool_name_invalid"
                } else {
                    match code {
                        -32600 => "invalid_request",
                        -32601 => "method_not_found",
                        -32602 => "invalid_params",
                        _ => "request_rejected",
                    }
                };
                self.last_rejection = Some(protocol::RpcRejection {
                    method,
                    code: Some(code),
                    class,
                });
                Err(())
            }
            Signal::Failed(..) => Err(()),
            Signal::Event(event) => self.policy.observe(
                event,
                &self.link.engine,
                &self.basis,
                self.link.waiting() == Some("turn/start"),
                events,
            ),
            Signal::Reply(Reply::Initialized) => {
                events.push(Event::Initialized);
                Ok(())
            }
            Signal::Reply(Reply::Interrupted) => {
                events.push(Event::InterruptAcknowledged);
                Ok(())
            }
            Signal::Reply(Reply::Started(id)) => self.policy.started(id, true, events),
            Signal::Reply(Reply::Opened(open)) => {
                if open.approval_policy != Reported::Value("never".into())
                    || open.sandbox_type != Reported::Value("readOnly".into())
                    || open.network_access != Reported::Value(false)
                    || open.ephemeral != Reported::Value(true)
                    || open.environments != Reported::Value(0)
                {
                    return Err(());
                }
                self.policy.thread = Some(open.thread.0.clone());
                events.push(Event::ThreadStarted {
                    thread_id: open.thread.0,
                });
                Ok(())
            }
        }
    }
    fn step(&mut self) -> Result<Option<EventBatch>, Refusal> {
        if self.input.is_none() {
            let Some(mut frame) = self.pump.try_receive().map_err(map_fault)? else {
                return Ok(None);
            };
            if frame.duplicate_member || !engine_link::valid_reply_shape(&frame.raw, self.link.waiting()) {
                self.close(Terminal::Protocol);
                return Ok(None);
            }
            if frame.lease.grow_to(frame.lease.bytes() + DERIVED_BYTES).is_err() {
                self.close(Terminal::Admission);
                return Ok(None);
            }
            if self.link.input(frame.raw).is_err() {
                self.close(Terminal::Protocol);
                return Ok(None);
            }
            self.input = Some(Arc::new(frame.lease));
        }
        let Some(signal) = self.link.signal() else {
            return Ok(None);
        };
        let backing = self.input.take().expect("one signal per admitted frame");
        let mut events = Vec::new();
        if self.process(signal, &mut events).is_err() {
            if let Some(detail) = self.policy.stop_detail() {
                self.last_rejection = Some(detail);
            }
            self.close(match self.policy.stop() {
                Some(protocol::Stop::RemoteControl) => Terminal::RemoteControl,
                Some(protocol::Stop::ForeignTool) => Terminal::ForeignTool,
                Some(protocol::Stop::UnrecognisedTool) => Terminal::UnrecognisedTool,
                None => Terminal::Protocol,
            });
            return Ok(None);
        }
        if self.remote_control_before_first_turn.is_none()
            && events.iter().any(|e| matches!(e, Event::TurnStarted { .. }))
        {
            self.remote_control_before_first_turn = Some(true);
            #[cfg(feature = "native-smoke")]
            eprintln!("[native-smoke-agent-host] remote control status seen before first turn: yes");
        }
        if let Some(frame) = self.link.output() {
            // queue marks a terminal send failure; poll suppresses the batch.
            let _ = self.queue(frame, backing.clone());
        }
        Ok(Some(EventBatch {
            events,
            _backing: backing,
            _session: self.session.clone(),
        }))
    }
    pub fn poll(&mut self) -> Result<Observation, Refusal> {
        let first = self.pump.observe().map_err(map_fault)?;
        if ended(&first) {
            let why = self.ending(&first);
            self.close(why);
        }
        if self.terminal.is_some() {
            return Ok(Observation {
                io: first,
                terminal: self.terminal,
                events: self.lost.take(),
            });
        }
        let batch = if self.deferred.is_some() {
            self.deferred.take()
        } else {
            self.step()?
        };
        let status = match self.pump.observe() {
            Ok(s) => s,
            Err(stdio_pump::Fault::Busy) => {
                self.deferred = batch;
                return Err(Refusal::Busy);
            }
            Err(f) => {
                self.close(Terminal::Io);
                return Err(map_fault(f));
            }
        };
        if ended(&status) {
            let why = self.ending(&status);
            self.close(why);
        }
        Ok(Observation {
            io: status,
            terminal: self.terminal,
            events: if self.terminal.is_some() {
                self.lost.take()
            } else {
                batch
            },
        })
    }
}
/// Why the pump ended: a frame refused by rule is the supplier's protocol, an
/// over-bound tool call its own cause, anything else the transport.
fn io_terminal(s: &stdio_pump::Status) -> Terminal {
    match s.fault {
        Some(stdio_pump::Fault::Frame) => Terminal::Protocol,
        Some(stdio_pump::Fault::ArgumentBound) => Terminal::ArgumentBound,
        _ => Terminal::Io,
    }
}
fn ended(s: &stdio_pump::Status) -> bool {
    s.stop_requested
        || s.fault.is_some()
        || s.reader_io.is_some()
        || s.writer_io.is_some()
        || matches!(
            s.reader_completion,
            stdio_pump::Completion::Joined | stdio_pump::Completion::Panicked
        )
        || matches!(
            s.writer_completion,
            stdio_pump::Completion::Joined | stdio_pump::Completion::Panicked
        )
}
fn map_fault(f: stdio_pump::Fault) -> Refusal {
    if f == stdio_pump::Fault::Busy {
        Refusal::Busy
    } else {
        Refusal::Transport(f)
    }
}
pub(super) fn control(s: &str, cap: usize) -> bool {
    !s.is_empty() && s.len() <= cap && !s.chars().any(char::is_control)
}
pub(super) fn validate_basis(catalog: &Catalog, basis: &Value) -> Result<(), Refusal> {
    let output =
        json!({"status":"execution_error","basis":basis,"message":"Tool request could not be admitted.","data":null});
    for tool in Tool::ALL {
        catalog
            .validate_output(tool, &output)
            .map_err(|_| Refusal::Configuration)?;
    }
    Ok(())
}
// Allocation-free, depth/node/size precheck before streaming a caller Value.
// This checks size; caller remains responsible for admission of existing heap.
pub(super) fn bounded_value(v: &Value, cap: usize) -> bool {
    fn walk(v: &Value, depth: usize, nodes: &mut usize, bytes: &mut usize) -> bool {
        if depth > 32 || *nodes == 0 {
            return false;
        }
        *nodes -= 1;
        let size = match v {
            Value::String(s) => s.len(),
            _ => 8,
        };
        let Some(left) = bytes.checked_sub(size) else {
            return false;
        };
        *bytes = left;
        match v {
            Value::Array(a) => a.iter().all(|v| walk(v, depth + 1, nodes, bytes)),
            Value::Object(o) => o.iter().all(|(k, v)| {
                let Some(left) = bytes.checked_sub(k.len()) else {
                    return false;
                };
                *bytes = left;
                walk(v, depth + 1, nodes, bytes)
            }),
            _ => true,
        }
    }
    struct Cap(usize);
    impl Write for Cap {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0 = self
                .0
                .checked_sub(b.len())
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    walk(v, 0, &mut 8192, &mut cap.saturating_mul(2)) && serde_json::to_writer(Cap(cap), v).is_ok()
}

#[cfg(test)]
mod tests;
