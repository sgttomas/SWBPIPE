//! Explicitly owned native session. Partial startup returns custody, not rollback.
use super::{
    http_relay::{Relay, State},
    loopback::Loopback,
    macos::{self, CleanupOutcome, LaunchConfig, Launched},
    protocol::{Event, ThreadOptions},
    relay_policy::{Provider, Secret},
    session_driver::{self, SessionDriver, StartError as DriverStart},
};
use crate::solve_jobs::SolveJobRegistry;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
pub(super) const INSTRUCTIONS:&str="Use only the declared SWBPIPE catalog tools. Model changes are proposals for the person's review; never apply or approve them. Preserve rationale and assumptions. Internal results are screening and development evidence, not professional acceptance or code compliance.";
pub(super) struct Paths {
    pub selected: super::supplier::SelectedSupplier,
    pub state: PathBuf,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    Admission,
    Relay,
    ToolOffer,
    Prepare,
    Resource(macos::Error),
    Spawn,
    Observation,
    Transport,
    Protocol,
    RemoteControl,
    ForeignTool,
    UnrecognisedTool,
    ArgumentBound,
    Cancelled,
}
impl Error {
    pub fn selection_failed(self) -> bool {
        matches!(self, Self::Resource(macos::Error::Supplier(reason)) if reason != super::supplier::Error::Admission)
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Admission => "admission",
            Self::Relay => "relay",
            Self::ToolOffer => "supplier_tool_offer_mismatch",
            Self::Prepare => "prepare",
            Self::Resource(reason) => match reason {
                macos::Error::InvalidConfiguration => "invalid_launch_configuration",
                macos::Error::StartupReservation => "startup_reservation",
                macos::Error::InvalidPath => "invalid_native_path",
                macos::Error::StaleScope => "stale_runtime_scope",
                macos::Error::Prepare => "private_runtime_prepare",
                macos::Error::Spawn => "supplier_spawn",
                macos::Error::Supplier(reason) => reason.code(),
            },
            Self::Spawn => "spawn",
            Self::Observation => "observation",
            Self::Transport => "transport",
            Self::Protocol => "protocol",
            Self::RemoteControl => "supplier_remote_control",
            Self::ForeignTool => "supplier_tool_report",
            Self::UnrecognisedTool => "supplier_tool_unrecognised",
            Self::ArgumentBound => "supplier_request_too_large",
            Self::Cancelled => "cancelled",
        }
    }
}
/// Terminal lifecycle standing is separate from successful cleanup and domain
/// outcomes. Cleanup must never erase its cause or leave a workspace open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Requested,
    SupplierExit(Option<i32>),
    Eof,
    Failure(Error),
}
impl End {
    pub fn failure(self) -> Option<&'static str> {
        match self {
            Self::Failure(reason) => Some(reason.class()),
            Self::SupplierExit(status) if status != Some(0) => Some("supplier_exit"),
            _ => None,
        }
    }
    /// The ending recorded when the session's driver ends. A cause the panel states
    /// stands whether or not the supplier has exited; otherwise, once it has exited,
    /// its exit is the ending, since the pipe ended because it did.
    fn on_driver_end(terminal: session_driver::Terminal, exited: Option<Option<i32>>, eof: bool) -> Self {
        match exited {
            Some(status) if !Self::told(terminal) => Self::SupplierExit(status),
            _ => Self::driver(terminal, eof),
        }
    }
    /// An ending whose cause the panel states, which no later exit replaces.
    fn told(terminal: session_driver::Terminal) -> bool {
        use session_driver::Terminal as T;
        matches!(terminal, T::Protocol | T::RemoteControl | T::ForeignTool | T::UnrecognisedTool | T::ArgumentBound)
    }
    fn driver(terminal: session_driver::Terminal, eof: bool) -> Self {
        match terminal {
            session_driver::Terminal::StopRequested => Self::Requested,
            session_driver::Terminal::Io if eof => Self::Eof,
            session_driver::Terminal::Protocol => Self::Failure(Error::Protocol),
            session_driver::Terminal::Admission => Self::Failure(Error::Admission),
            session_driver::Terminal::RemoteControl => Self::Failure(Error::RemoteControl),
            session_driver::Terminal::ForeignTool => Self::Failure(Error::ForeignTool),
            session_driver::Terminal::UnrecognisedTool => Self::Failure(Error::UnrecognisedTool),
            session_driver::Terminal::ArgumentBound => Self::Failure(Error::ArgumentBound),
            _ => Self::Failure(Error::Transport),
        }
    }
}
/// How long after the supplier's exit its pipe may take to end, before the exit
/// itself is recorded as the ending.
const EXIT_GRACE: std::time::Duration = std::time::Duration::from_millis(250);
pub(super) enum StartError {
    Refused(Error),
    Partial(Error, Live),
}
pub(super) struct Live {
    driver: Option<SessionDriver>,
    process: Option<Launched>,
    relay: Relay,
    model: String,
    context_window: u32,
    stage: u8,
    stopped: bool,
    eof_only: bool,
    /// When the supplier's exit was first observed, and its status. The session's
    /// own ending is read first, for a short while, so that a cause the supplier
    /// wrote just before it exited is the one recorded.
    exited: Option<(std::time::Instant, Option<i32>)>,
    end: Option<End>,
    pub cleanup: Option<CleanupOutcome>,
}
impl Live {
    pub fn start(
        registry: &SolveJobRegistry,
        paths: Paths,
        model: String,
        context_window: u32,
        provider: Provider,
        secret: Option<Secret>,
        token: &str,
        basis: &Value,
        cancel: &Arc<AtomicBool>,
    ) -> Result<Self, StartError> {
        let scope = Loopback::bind(registry).map_err(|_| StartError::Refused(Error::Admission))?;
        let relay = Relay::start(registry, scope, provider, secret)
            .map_err(|_| StartError::Refused(Error::Relay))?;
        let mut live = Self {
            driver: None,
            process: None,
            relay,
            model,
            context_window,
            stage: 0,
            stopped: false,
            eof_only: false,
            exited: None,
            end: None,
            cleanup: None,
        };
        let result = (|| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while live.relay.poll().state != State::Ready {
                if cancel.load(Ordering::Acquire) || Instant::now() >= deadline {
                    return Err(Error::Relay);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let lease = registry
                .acquire_interactive_ingress(macos::STARTUP_BYTES)
                .map_err(|_| Error::Admission)?;
            let endpoint = live.relay.endpoint().map_err(|_| Error::Relay)?;
            let prepared = macos::prepare(
                LaunchConfig {
                    selected: paths.selected,
                    state_dir: paths.state,
                    model: live.model.clone(),
                    context_window: live.context_window,
                    relay: endpoint,
                },
                lease,
            )
            .map_err(Error::Resource)?;
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            live.process = Some(prepared.spawn().map_err(|reason| match reason {
                macos::Error::Supplier(_) => Error::Resource(reason),
                _ => Error::Spawn,
            })?);
            let process = live.process.as_mut().unwrap();
            let observed = process.observe_scope();
            if observed.invalid.is_some() || observed.exit_observed {
                return Err(Error::Observation);
            }
            #[cfg(feature = "native-smoke")]
            if let Some(gate) = std::env::var_os("SWBPIPE_NATIVE_SMOKE_AGENT_GATE") {
                use std::io::Read;
                let (sdk, scope) = process.fixture_identity().ok_or(Error::Observation)?;
                eprintln!(
                    "[native-smoke-agent-scope] {}",
                    serde_json::json!({"appPid":std::process::id(),"sdkPid":sdk,"scope":scope})
                );
                // The original SDK Child remains unreaped here, before the
                // protocol gate. The owned controller establishes its rescue
                // anchor, then writes one fixed nonsecret readiness record.
                // In handshake mode (the agent journey) the gate holds the
                // original supplier until the controller answers READY or
                // REFUSE, or the app cancels, with no deadline, so admission
                // always happens inside native custody; otherwise it waits
                // ten seconds as the live-session fixture expects.
                let deadline = match gate_mode(std::env::var_os("SWBPIPE_NATIVE_SMOKE_AGENT_GATE_MODE")) {
                    Some(GateMode::Handshake) => None,
                    Some(GateMode::Timed) => Some(Instant::now() + Duration::from_secs(10)),
                    None => return Err(Error::Observation),
                };
                loop {
                    let mut bytes = Vec::new();
                    if let Ok(file) = std::fs::File::open(&gate) {
                        if file.take(8).read_to_end(&mut bytes).is_ok() {
                            match gate_answer(&bytes) {
                                Some(GateAnswer::Ready) => break,
                                Some(GateAnswer::Refuse) => return Err(Error::Cancelled),
                                None => {}
                            }
                        }
                    }
                    if cancel.load(Ordering::Acquire) || deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                        return Err(Error::Cancelled);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                let observed = process.observe_scope();
                if observed.invalid.is_some() || observed.exit_observed {
                    return Err(Error::Observation);
                }
            }
            let stdout = process.take_stdout().ok_or(Error::Transport)?;
            let stdin = process.take_stdin().ok_or(Error::Transport)?;
            let work_dir = process.work_dir().ok_or(Error::Prepare)?;
            match SessionDriver::start(stdout, stdin, registry.clone(), token, 16, basis, &work_dir) {
                Ok(driver) => live.driver = Some(driver),
                Err(DriverStart::Partial { custody, .. }) => {
                    live.driver = Some(custody);
                    return Err(Error::Transport);
                }
                Err(_) => return Err(Error::Transport),
            }
            Ok(())
        })();
        match result {
            Ok(()) => Ok(live),
            Err(error) => {
                live.stop();
                Err(StartError::Partial(error, live))
            }
        }
    }
    pub fn driver(&mut self) -> Option<&mut SessionDriver> {
        self.driver.as_mut()
    }
    pub fn terminal(&self) -> Option<End> {
        self.end
    }
    /// Records `error` as the ending unless one is recorded, and stops. Returns the
    /// ending's error as recorded: `stop` makes it a refused offer when the relay refused one.
    fn fail(&mut self, error: Error) -> Error {
        self.end.get_or_insert(End::Failure(error));
        self.stop();
        match self.end {
            Some(End::Failure(recorded)) => recorded,
            _ => error,
        }
    }
    pub fn ready(&self) -> bool {
        self.stage == 3 && !self.stopped && self.exited.is_none()
    }
    /// Sends the person's text. A submit the driver refuses because it ended the
    /// session, as for remote control, records that ending at once.
    pub fn submit_text(&mut self, text: &str) -> Result<session_driver::Submission, session_driver::Refusal> {
        let driver = self.driver.as_mut().ok_or(session_driver::Refusal::Closed)?;
        let result = driver.submit_text(text);
        // Only a stated cause is recorded here; anything else is left to the next poll,
        // so a supplier's exit or a clean end keeps its own ending.
        if let (Err(_), Some(terminal)) = (&result, driver.terminal()) {
            if !self.stopped && End::told(terminal) {
                self.end = Some(End::on_driver_end(terminal, self.exited.map(|(_, status)| status), false));
                self.stop();
            }
        }
        result
    }
    pub fn poll(&mut self) -> Result<Option<session_driver::EventBatch>, Error> {
        // Nothing more is read once the relay has refused an offer; `stop` records it.
        if !self.stopped && self.relay.offer_refused() {
            return Err(self.fail(Error::ToolOffer));
        }
        if let Some(process) = &mut self.process {
            let scope = process.observe_scope();
            if scope.invalid.is_some() {
                return Err(self.fail(Error::Observation));
            }
            if scope.exit_observed && self.exited.is_none() {
                self.exited = Some((std::time::Instant::now(), scope.exit_status_raw));
            }
        }
        if self.driver.is_none() {
            self.settle_exit(true);
            return Ok(None);
        }
        // Nothing more is asked of a supplier that has exited.
        if self.stage == 0 && !self.stopped && self.exited.is_none() {
            match self
                .driver
                .as_mut()
                .unwrap()
                .initialize("swbpipe", env!("CARGO_PKG_VERSION"))
            {
                Ok(_) => self.stage = 1,
                Err(session_driver::Refusal::Busy) => {}
                Err(_) => return self.refused_at_startup(),
            }
        }
        if self.stage == 2 && !self.stopped && self.exited.is_none() {
            let cwd = self
                .process
                .as_ref()
                .and_then(Launched::work_dir)
                .ok_or(Error::Prepare)?
                .to_str()
                .ok_or(Error::Prepare)?
                .to_owned();
            if let Err(reason) = self.process.as_ref().ok_or(Error::Prepare)?.recheck_selection() {
                return Err(self.fail(Error::Resource(reason)));
            }
            match self.driver.as_mut().unwrap().start_thread(&ThreadOptions {
                model: self.model.clone(),
                provider: "swbpipe_relay".into(),
                cwd,
                base_instructions: INSTRUCTIONS.into(),
            }) {
                Ok(_) => self.stage = 4,
                Err(session_driver::Refusal::Busy) => {}
                Err(_) => return self.refused_at_startup(),
            }
        }
        let observation = match self.driver.as_mut().unwrap().poll() {
            Ok(value) => value,
            Err(session_driver::Refusal::Busy) => {
                self.settle_exit(false);
                return Ok(None);
            }
            Err(_) => {
                if let Some((_, status)) = self.exited.filter(|_| !self.stopped) {
                    self.end = Some(End::SupplierExit(status));
                    self.stop();
                    return Ok(None);
                }
                return Err(self.fail(Error::Transport));
            }
        };
        if let Some(batch) = &observation.events {
            for event in batch.events() {
                match event {
                    Event::Initialized => self.stage = 2,
                    Event::ThreadStarted { .. } => self.stage = 3,
                    _ => {}
                }
            }
        }
        if let Some(terminal) = observation.terminal {
            if !self.stopped && !self.eof_only {
                self.end = Some(End::on_driver_end(
                    terminal,
                    self.exited.map(|(_, status)| status),
                    observation.io.reader_io == Some(super::stdio_pump::IoEnd::Eof),
                ));
                self.stop();
            }
        }
        self.settle_exit(false);
        Ok(observation.events)
    }
    /// Records the supplier's exit as the ending once the session's own ending has
    /// had its grace to arrive, or at once when there is no session to read.
    fn settle_exit(&mut self, now: bool) {
        if let Some((at, status)) = self.exited {
            if !self.stopped && (now || at.elapsed() >= EXIT_GRACE) {
                self.end = Some(End::SupplierExit(status));
                self.stop();
            }
        }
    }
    /// Initialize or thread start was refused: the driver's own ending, when it has one,
    /// is the cause; a protocol failure only when it has none.
    fn refused_at_startup(&mut self) -> Result<Option<session_driver::EventBatch>, Error> {
        let terminal = self.driver.as_ref().and_then(SessionDriver::terminal);
        match terminal {
            Some(terminal) if !self.stopped => {
                let end = End::on_driver_end(terminal, self.exited.map(|(_, status)| status), false);
                self.end = Some(end);
                self.stop();
                Err(match self.end {
                    Some(End::Failure(error)) => error,
                    _ => Error::Transport,
                })
            }
            _ => Err(self.fail(Error::Protocol)),
        }
    }
    /// Stops the session after the host decided to, keeping a stated cause the driver had
    /// already recorded rather than replacing it with a requested stop.
    pub fn stop_keeping_cause(&mut self) {
        if !self.stopped {
            if let Some(terminal) = self.driver.as_ref().and_then(SessionDriver::terminal) {
                if End::told(terminal) {
                    self.end = Some(End::on_driver_end(terminal, self.exited.map(|(_, status)| status), false));
                }
            }
        }
        self.stop();
    }
    /// A start refused after its relay began, still draining: no driver and no process.
    #[cfg(test)]
    pub fn draining(relay: Relay) -> Self {
        let mut live = Self {
            driver: None,
            process: None,
            relay,
            model: String::new(),
            context_window: 0,
            stage: 0,
            stopped: false,
            eof_only: false,
            exited: None,
            end: None,
            cleanup: None,
        };
        live.stop();
        live
    }
    #[cfg(any(test, feature = "native-smoke"))]
    pub fn request_eof(&mut self) {
        self.eof_only = true;
        if let Some(driver) = &mut self.driver {
            driver.stop();
        }
    }
    #[cfg(any(test, feature = "native-smoke"))]
    pub fn fixture_identity(&self) -> Option<(u32, &str)> {
        self.process.as_ref().and_then(|p| p.fixture_identity())
    }
    #[cfg(any(test, feature = "native-smoke"))]
    pub fn fixture_scope(&mut self) -> Option<super::process_scope::Status> {
        self.process.as_mut().map(Launched::observe_scope)
    }
    pub fn stop(&mut self) {
        if self.stopped {
            return;
        }
        // Every ending passes through here. A refused offer is the ending wherever it
        // lands, replacing whatever the caller recorded; a refusal after the stop changes nothing.
        if self.relay.offer_refused() {
            self.end = Some(End::Failure(Error::ToolOffer));
        } else {
            self.end.get_or_insert(End::Requested);
        }
        self.stopped = true;
        if let Some(driver) = &mut self.driver {
            driver.stop();
        }
        self.cleanup = Some(
            self.process
                .as_mut()
                .map(Launched::close)
                .unwrap_or(CleanupOutcome::GroupStopped),
        );
        self.relay.request_stop();
    }
    pub fn joined(&mut self) -> bool {
        if !self.stopped {
            return false;
        }
        let workers = self.driver.as_mut().is_none_or(SessionDriver::joined);
        workers && self.relay.poll().joined
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How the native-smoke agent gate waits for its controller.
#[cfg(any(test, feature = "native-smoke"))]
#[derive(Debug, PartialEq, Eq)]
enum GateMode {
    Timed,
    Handshake,
}
/// Absent: the timed gate. Only the exact value `handshake` selects the handshake;
/// any other value refuses the start.
#[cfg(any(test, feature = "native-smoke"))]
fn gate_mode(value: Option<std::ffi::OsString>) -> Option<GateMode> {
    match value {
        None => Some(GateMode::Timed),
        Some(value) if value == "handshake" => Some(GateMode::Handshake),
        Some(_) => None,
    }
}
#[cfg(any(test, feature = "native-smoke"))]
#[derive(Debug, PartialEq, Eq)]
enum GateAnswer {
    Ready,
    Refuse,
}
#[cfg(any(test, feature = "native-smoke"))]
fn gate_answer(bytes: &[u8]) -> Option<GateAnswer> {
    match bytes {
        b"READY\n" => Some(GateAnswer::Ready),
        b"REFUSE\n" => Some(GateAnswer::Refuse),
        _ => None,
    }
}

#[cfg(test)]
mod gate_tests {
    use super::{gate_answer, gate_mode, GateAnswer, GateMode};
    #[test]
    fn the_gate_reads_only_its_two_fixed_answers_and_its_exact_mode() {
        assert_eq!(gate_answer(b"READY\n"), Some(GateAnswer::Ready));
        assert_eq!(gate_answer(b"REFUSE\n"), Some(GateAnswer::Refuse));
        for partial in [&b""[..], b"READY", b"REFUS", b"ready\n", b"READY\nX"] {
            assert_eq!(gate_answer(partial), None);
        }
        assert_eq!(gate_mode(None), Some(GateMode::Timed));
        assert_eq!(gate_mode(Some("handshake".into())), Some(GateMode::Handshake));
        assert_eq!(gate_mode(Some("Handshake".into())), None);
        assert_eq!(gate_mode(Some("".into())), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_eof_and_malformed_protocol_keep_distinct_lifecycle_causes() {
        assert_eq!(End::driver(session_driver::Terminal::Io, true), End::Eof);
        assert_eq!(End::Eof.failure(), None);
        assert_eq!(
            End::driver(session_driver::Terminal::Protocol, false).failure(),
            Some("protocol")
        );
        assert_eq!(
            End::driver(session_driver::Terminal::Io, false).failure(),
            Some("transport")
        );
    }
    #[test]
    fn a_stated_cause_is_never_lost_to_the_suppliers_exit() {
        use session_driver::Terminal as T;
        for (terminal, class) in [
            (T::RemoteControl, "supplier_remote_control"),
            (T::ForeignTool, "supplier_tool_report"),
            (T::UnrecognisedTool, "supplier_tool_unrecognised"),
            (T::ArgumentBound, "supplier_request_too_large"),
            (T::Protocol, "protocol"),
        ] {
            for exited in [None, Some(Some(0)), Some(Some(1)), Some(None)] {
                assert_eq!(End::on_driver_end(terminal, exited, true).failure(), Some(class), "{terminal:?} {exited:?}");
            }
        }
        // The pipe ended because the supplier exited: its exit, with its status, is the ending.
        assert_eq!(End::on_driver_end(T::Io, Some(Some(0)), true), End::SupplierExit(Some(0)));
        assert_eq!(End::on_driver_end(T::Io, Some(Some(1)), true).failure(), Some("supplier_exit"));
        assert_eq!(End::on_driver_end(T::Io, None, true), End::Eof);
    }

    fn ready_relay(registry: &SolveJobRegistry) -> Relay {
        let scope = super::super::loopback::Loopback::bind(registry).unwrap();
        let mut relay = Relay::start(registry, scope, super::super::relay_policy::Provider::new("http://127.0.0.1:9/v1").unwrap(), None).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while relay.poll().state != super::super::http_relay::State::Ready {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        relay
    }
    fn live_over(registry: &SolveJobRegistry, input: Vec<u8>, stage: u8, exited: Option<(std::time::Instant, Option<i32>)>) -> Live {
        let basis = serde_json::json!({"workspaceHandle":"workspace-1","applicationGeneration":1,"modelRevision":2,"modelHash":null,"stateId":null,"runId":null});
        let driver = SessionDriver::start(std::io::Cursor::new(input), std::io::sink(), registry.clone(), "0123456789abcdef", 16, &basis, std::path::Path::new("/test")).unwrap();
        Live {
            driver: Some(driver),
            process: None,
            relay: ready_relay(registry),
            model: "test".into(),
            context_window: 32768,
            stage,
            stopped: false,
            eof_only: false,
            exited,
            end: None,
            cleanup: None,
        }
    }
    fn join(live: &mut Live) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !live.joined() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    /// Round 3 (A2, G2): a stated cause the driver read before initialize is the ending,
    /// not a protocol failure.
    #[test]
    fn a_startup_refusal_keeps_the_drivers_stated_cause() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let bound = super::super::catalog::Catalog::load().unwrap().limits().argument_bytes as usize;
        let over = format!(
            "{{\"id\":1,\"method\":\"item/tool/call\",\"params\":{{\"namespace\":\"swbpipe\",\"threadId\":\"t\",\"turnId\":\"u\",\"callId\":\"c\",\"tool\":\"swbpipe_read_model_summary\",\"arguments\":\"{}\"}}}}\n",
            "x".repeat(bound)
        );
        for (input, class) in [
            (b"{\"method\":\"remoteControl/status/changed\",\"params\":{\"status\":\"connected\"}}\n".to_vec(), "supplier_remote_control"),
            (over.into_bytes(), "supplier_request_too_large"),
        ] {
            let mut live = live_over(&registry, input, 0, None);
            std::thread::sleep(std::time::Duration::from_millis(30));
            let _ = live.poll();
            assert_eq!(live.terminal().and_then(End::failure), Some(class));
            join(&mut live);
        }
    }
    /// Round 3 (A4, G5): Send after a cause-free end records nothing itself; the next
    /// poll records the supplier's exit with its status.
    #[test]
    fn a_submit_after_a_cause_free_end_leaves_the_exit_its_ending() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let exited = Some((std::time::Instant::now() - EXIT_GRACE, Some(7 << 8)));
        let mut live = live_over(&registry, Vec::new(), 3, exited);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!live.ready(), "a session whose supplier has exited is not ready for text");
        assert!(live.submit_text("hello").is_err());
        assert_eq!(live.terminal(), None, "submit records no transport ending");
        let _ = live.poll();
        assert_eq!(live.terminal(), Some(End::SupplierExit(Some(7 << 8))));
        join(&mut live);
    }

    /// Round 3 (G6): the host stopping a session after it decided to keeps a stated cause
    /// the driver had already recorded; with none, the stop is a requested one.
    #[test]
    fn a_host_stop_keeps_a_stated_cause_the_driver_recorded() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let input = b"{\"method\":\"remoteControl/status/changed\",\"params\":{\"status\":\"errored\"}}\n".to_vec();
        let mut live = live_over(&registry, input, 3, None);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while live.driver().unwrap().terminal().is_none() {
            assert!(std::time::Instant::now() < deadline);
            let _ = live.driver().unwrap().poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        live.stop_keeping_cause();
        assert_eq!(live.terminal().and_then(End::failure), Some("supplier_remote_control"));
        join(&mut live);
        let mut quiet = live_over(&registry, Vec::new(), 3, None);
        quiet.stop_keeping_cause();
        assert_eq!(quiet.terminal(), Some(End::Requested));
        join(&mut quiet);
    }

    /// Has the session's own relay refuse a request as a changed offer, as it does for
    /// anything other than a responses request, and waits until it has recorded that.
    fn refuse_an_offer(live: &Live) {
        use std::io::{Read, Write};
        let scope = live.relay.scope();
        let wire = format!(
            "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Length: 2\r\n\r\n{{}}",
            scope.port(), scope.capability(),
        );
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", scope.port())).unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        stream.write_all(wire.as_bytes()).unwrap();
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response);
        assert!(response.starts_with(b"HTTP/1.1 400"), "{}", String::from_utf8_lossy(&response));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !live.relay.offer_refused() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Closing reader (P4 at the host's completion): the relay refused an offer, then the
    /// supplier closed its pipe and the host's completion failed. The host's stop keeps the
    /// refused offer as the ending, as the poll and startup do, over a requested stop and
    /// over a cause the driver recorded.
    #[test]
    fn a_host_stop_keeps_an_offer_the_relay_refused() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let mut ended = live_over(&registry, Vec::new(), 3, None);
        refuse_an_offer(&ended);
        ended.stop_keeping_cause();
        assert_eq!(ended.terminal().and_then(End::failure), Some("supplier_tool_offer_mismatch"));
        join(&mut ended);
        let input = b"{\"method\":\"remoteControl/status/changed\",\"params\":{\"status\":\"errored\"}}\n".to_vec();
        let mut told = live_over(&registry, input, 3, None);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while told.driver().unwrap().terminal().is_none() {
            assert!(std::time::Instant::now() < deadline);
            let _ = told.driver().unwrap().poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        refuse_an_offer(&told);
        told.stop_keeping_cause();
        assert_eq!(told.terminal().and_then(End::failure), Some("supplier_tool_offer_mismatch"));
        join(&mut told);
    }

    /// Every ending passes through `stop`: after one real relay refusal, each path that
    /// records an ending records the refused offer, whatever it would record otherwise.
    #[test]
    fn every_ending_after_a_refused_offer_is_the_offer_mismatch() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let remote = b"{\"method\":\"remoteControl/status/changed\",\"params\":{\"status\":\"errored\"}}\n".to_vec();
        let told = |registry: &SolveJobRegistry| {
            let mut live = live_over(registry, remote.clone(), 3, None);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while live.driver().unwrap().terminal().is_none() {
                assert!(std::time::Instant::now() < deadline);
                let _ = live.driver().unwrap().poll();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            live
        };
        let exited = || Some((std::time::Instant::now() - EXIT_GRACE, Some(7 << 8)));
        type Path = fn(&mut Live);
        let paths: [(&str, Live, Path); 9] = [
            ("a requested stop: the person's Close, app shutdown, the host's message limit", live_over(&registry, Vec::new(), 3, None), |live| live.stop()),
            ("a transport failure", live_over(&registry, Vec::new(), 3, None), |live| { let _ = live.fail(Error::Transport); }),
            ("an observation failure", live_over(&registry, Vec::new(), 3, None), |live| { let _ = live.fail(Error::Observation); }),
            ("the supplier's exit, settled", live_over(&registry, Vec::new(), 3, exited()), |live| live.settle_exit(true)),
            ("a startup refusal with the driver's stated cause", told(&registry), |live| { let _ = live.refused_at_startup(); }),
            ("a startup refusal with no stated cause", live_over(&registry, Vec::new(), 0, None), |live| { let _ = live.refused_at_startup(); }),
            ("the host's stop after a failed completion", live_over(&registry, Vec::new(), 3, None), |live| live.stop_keeping_cause()),
            ("Send refused with the driver's stated cause", told(&registry), |live| { let _ = live.submit_text("hello"); }),
            ("the driver's ending read in the poll", told(&registry), |live| { let _ = live.poll(); }),
        ];
        let mut missed = Vec::new();
        for (path, mut live, end) in paths {
            refuse_an_offer(&live);
            end(&mut live);
            if live.terminal().and_then(End::failure) != Some("supplier_tool_offer_mismatch") {
                missed.push((path, live.terminal()));
            }
            join(&mut live);
        }
        assert!(missed.is_empty(), "endings that lost the refused offer: {missed:#?}");
    }
}
