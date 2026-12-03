use super::*;
use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Input {
    state: Mutex<(VecDeque<u8>, bool, bool)>, // bytes, EOF, fault
    wake: Condvar,
}
impl Input {
    fn frame(&self, v: Value) {
        let mut s = self.state.lock().unwrap();
        s.0.extend(serde_json::to_vec(&v).unwrap());
        s.0.push_back(b'\n');
        self.wake.notify_all();
    }
    /// One raw frame, for bytes a json macro cannot express.
    fn raw(&self, bytes: &[u8]) {
        let mut s = self.state.lock().unwrap();
        s.0.extend(bytes);
        s.0.push_back(b'\n');
        self.wake.notify_all();
    }
    fn end(&self, fault: bool) {
        let mut s = self.state.lock().unwrap();
        s.1 = true;
        s.2 = fault;
        self.wake.notify_all();
    }
}
struct Source(Arc<Input>);
impl Read for Source {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let mut s = self.0.state.lock().unwrap();
        while s.0.is_empty() && !s.1 {
            s = self.0.wake.wait(s).unwrap();
        }
        if s.2 {
            return Err(io::Error::from(io::ErrorKind::Other));
        }
        let n = bytes.len().min(s.0.len());
        for b in &mut bytes[..n] {
            *b = s.0.pop_front().unwrap();
        }
        Ok(n)
    }
}
#[derive(Default)]
struct Output {
    state: Mutex<(Vec<u8>, usize, bool, bool)>, // bytes, flushes, stalled, release/fail
    wake: Condvar,
}
struct Sink(Arc<Output>);
impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut s = self.0.state.lock().unwrap();
        while s.2 && !s.3 {
            s = self.0.wake.wait(s).unwrap();
        }
        if s.3 {
            return Err(io::Error::from(io::ErrorKind::Other));
        }
        s.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.state.lock().unwrap().1 += 1;
        self.0.wake.notify_all();
        Ok(())
    }
}
fn basis() -> Value {
    json!({"workspaceHandle":"workspace-1","applicationGeneration":1,"modelRevision":2,"modelHash":null,"stateId":null,"runId":null})
}
fn outcome() -> Value {
    json!({"status":"unavailable","basis":basis(),"message":"Unavailable","data":null})
}
fn options() -> ThreadOptions {
    ThreadOptions {
        model: "test".into(),
        provider: "test".into(),
        cwd: "/test".into(),
        base_instructions: "test".into(),
    }
}
struct Harness {
    driver: Option<SessionDriver>,
    input: Arc<Input>,
    output: Arc<Output>,
    registry: SolveJobRegistry,
}
impl Harness {
    fn new() -> Self {
        let registry =
            SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let input = Arc::new(Input::default());
        let output = Arc::new(Output::default());
        let driver = SessionDriver::start(
            Source(input.clone()),
            Sink(output.clone()),
            registry.clone(),
            "0123456789abcdef",
            16,
            &basis(),
            Path::new("/test"),
        )
        .unwrap();
        Self {
            driver: Some(driver),
            input,
            output,
            registry,
        }
    }
    fn d(&mut self) -> &mut SessionDriver {
        self.driver.as_mut().unwrap()
    }
    fn control<T>(&mut self, mut action: impl FnMut(&mut SessionDriver) -> Result<T, Refusal>) -> Result<T, Refusal> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match action(self.d()) {
                Err(Refusal::Busy) => {
                    assert!(Instant::now() < deadline, "control contention timeout");
                    std::thread::sleep(Duration::from_millis(1));
                }
                result => return result,
            }
        }
    }
    // Bounded fixture wait; yields between observations, never busy-spins.
    fn wait(&mut self, mut done: impl FnMut(&Observation) -> bool) -> Observation {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.d().poll() {
                Ok(o) if done(&o) => return o,
                Ok(_) | Err(Refusal::Busy) => {}
                Err(e) => panic!("unexpected static refusal: {e:?}"),
            }
            assert!(Instant::now() < deadline, "fixture observation timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn event(&mut self) -> EventBatch {
        self.wait(|o| o.events.as_ref().is_some_and(|b| !b.events().is_empty()))
            .events
            .unwrap()
    }
    fn sent(&self, count: usize) -> Vec<Value> {
        let s = self.output.state.lock().unwrap();
        let (s, _) = self
            .output
            .wake
            .wait_timeout_while(s, Duration::from_secs(5), |s| s.1 < count)
            .unwrap();
        assert!(s.1 >= count, "fixture flush timeout");
        s.0.split(|b| *b == b'\n')
            .filter(|b| !b.is_empty())
            .map(|b| serde_json::from_slice(b).unwrap())
            .collect()
    }
    fn ready(&mut self) {
        self.ready_with(true)
    }
    // `status`: whether the supplier reports "disabled" straight after its
    // reply to initialize, as 0.160.0 is observed to do.
    fn ready_with(&mut self, status: bool) {
        assert_eq!(self.control(|d| d.initialize("test", "1")), Ok(Submission::Queued));
        assert_eq!(self.sent(1)[0]["method"], "initialize");
        // Queueing alone did not initialize the protocol.
        assert_eq!(
            self.control(|d| d.start_thread(&options())),
            Err(Refusal::InvalidControl)
        );
        self.input.frame(json!({"id":1,"result":{"codexHome":"/test","platformFamily":"test","platformOs":"test","userAgent":"test"}}));
        assert!(matches!(self.event().events(), [Event::Initialized]));
        assert_eq!(self.sent(2)[1]["method"], "initialized");
        if status {
            self.input.frame(json!({"method":"remoteControl/status/changed","params":{"status":"disabled","installationId":"i","serverName":"s"}}));
        }
        assert_eq!(self.control(|d| d.start_thread(&options())), Ok(Submission::Queued));
        let sent = self.sent(3);
        assert_eq!(sent[2]["method"], "thread/start");
        assert_eq!(
            sent[2]["params"]["dynamicTools"][0]["tools"].as_array().unwrap().len(),
            7
        );
        assert_eq!(sent[2]["params"]["approvalPolicy"], "never");
        assert_eq!(self.control(|d| d.submit_text("early")), Err(Refusal::InvalidControl));
        self.input.frame(json!({"id":2,"result":{"thread":{"id":"thread-1","ephemeral":true,"environments":[]},"cwd":"/test","model":"test","modelProvider":"test","approvalPolicy":"never","sandbox":{"type":"readOnly","networkAccess":false}}}));
        assert!(matches!(self.event().events(), [Event::ThreadStarted { .. }]));
    }
    fn active(&mut self) {
        self.ready();
        assert_eq!(self.control(|d| d.submit_text("hello")), Ok(Submission::Queued));
        self.sent(4);
        self.input
            .frame(json!({"id":3,"result":{"turn":{"id":"turn-1","items":[],"status":"inProgress"}}}));
        assert!(matches!(self.event().events(), [Event::TurnStarted { .. }]));
    }
    fn call(&self, id: &str) {
        self.input.frame(json!({"id":id,"method":"item/tool/call","params":{"threadId":"thread-1","turnId":"turn-1","callId":id,"namespace":"swbpipe","tool":Tool::Summary.name(),"arguments":{}}}));
    }
    fn complete(&mut self, reference: &str, value: Value) -> Result<Submission, Refusal> {
        let lease = Arc::new(self.registry.acquire_interactive_ingress(DERIVED_BYTES).unwrap());
        let result = self.control(|d| d.complete(reference, value.clone(), lease.clone()));
        drop(value);
        drop(lease);
        result
    }
    fn finish(&mut self) {
        // Unconditional release paths also run on assertion unwind.
        self.input.end(false);
        {
            let mut s = self.output.state.lock().unwrap();
            s.3 = true;
            self.output.wake.notify_all();
        }
        if let Some(driver) = &mut self.driver {
            driver.stop();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Ok(o) = driver.poll() {
                    if o.io.reader_completion == stdio_pump::Completion::Joined
                        && o.io.writer_completion == stdio_pump::Completion::Joined
                    {
                        break;
                    }
                }
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}
impl Drop for Harness {
    fn drop(&mut self) {
        self.finish();
    }
}
fn reference(batch: &EventBatch) -> String {
    match batch.events() {
        [Event::ToolRequested { request_ref, .. }] => request_ref.as_str().to_owned(),
        _ => panic!("expected leased request"),
    }
}

#[test]
fn only_safe_remote_status_labels_are_logged() {
    assert_eq!(protocol::remote_word(RemoteControl::Other), "unrecognized");
    assert_eq!(protocol::remote_word(RemoteControl::Disabled), "disabled");
}
fn remote_control(status: Value) -> Value {
    json!({"method":"remoteControl/status/changed","params":{"status":status,"installationId":"install-marker","serverName":"server-marker"}})
}
#[test]
fn remote_control_disabled_continues_and_is_recorded_before_first_turn() {
    let mut h = Harness::new();
    h.input.frame(remote_control(json!("disabled")));
    h.active();
    assert_eq!(h.d().remote_control_before_first_turn, Some(true));
    h.call("rpc");
    let r = reference(&h.event());
    // A later disabled report, mid-turn, also continues.
    h.input.frame(remote_control(json!("disabled")));
    let o = h.wait(|o| o.events.is_some() || o.terminal.is_some());
    assert_eq!(o.terminal, None);
    // Nothing from the notification is emitted toward the host or webview.
    assert!(o.events.as_ref().unwrap().events().is_empty());
    assert_eq!(h.complete(&r, outcome()), Ok(Submission::Queued));
    h.sent(5);
    assert_eq!(h.d().remote_control_before_first_turn, Some(true));
}
#[test]
fn first_turn_without_a_disabled_status_ends_the_session_unsent() {
    let mut h = Harness::new();
    h.ready_with(false);
    assert_eq!(h.d().remote_control_before_first_turn, None);
    assert_eq!(h.control(|d| d.submit_text("hello")), Err(Refusal::Closed));
    let o = h.wait(|o| o.terminal.is_some());
    assert_eq!(o.terminal, Some(Terminal::RemoteControl));
    assert!(o.events.unwrap().events().is_empty());
    // Only initialize, initialized and thread/start were ever written.
    assert_eq!(h.output.state.lock().unwrap().1, 3);
    assert!(h.sent(3).iter().all(|v| v["method"] != "turn/start"));
    assert_eq!(h.control(|d| d.submit_text("again")), Err(Refusal::Closed));
}
#[test]
fn invalid_turn_input_is_refused_as_before_and_a_late_status_still_admits_the_turn() {
    let mut h = Harness::new();
    h.ready_with(false);
    assert_eq!(h.control(|d| d.submit_text("")), Err(Refusal::InvalidControl));
    assert_eq!(h.wait(|_| true).terminal, None);
    h.input.frame(remote_control(json!("disabled")));
    let o = h.wait(|o| o.events.is_some() || o.terminal.is_some());
    assert_eq!(o.terminal, None);
    assert_eq!(h.control(|d| d.submit_text("hello")), Ok(Submission::Queued));
    assert_eq!(h.sent(4)[3]["method"], "turn/start");
}
#[test]
fn status_arriving_after_the_deadline_does_not_revive_the_session() {
    let mut h = Harness::new();
    h.ready_with(false);
    assert_eq!(h.control(|d| d.submit_text("hello")), Err(Refusal::Closed));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::RemoteControl));
    h.input.frame(remote_control(json!("disabled")));
    let o = h.wait(|_| true);
    // The first cause stands.
    assert_eq!(o.terminal, Some(Terminal::RemoteControl));
    assert!(o.events.is_none());
    assert_eq!(h.control(|d| d.submit_text("hello")), Err(Refusal::Closed));
    assert!(h.sent(3).iter().all(|v| v["method"] != "turn/start"));
}
#[test]
fn disabled_at_start_then_another_status_mid_session_ends_it() {
    let mut h = Harness::new();
    h.active();
    assert_eq!(h.d().remote_control_before_first_turn, Some(true));
    h.call("rpc");
    let r = reference(&h.event());
    h.input.frame(remote_control(json!("connecting")));
    let o = h.wait(|o| o.terminal.is_some());
    assert_eq!(o.terminal, Some(Terminal::RemoteControl));
    assert!(matches!(o.events.unwrap().events(), [Event::ToolLost { request_ref, .. }] if request_ref.as_str() == r));
    assert!(h.wait(|_| true).events.is_none());
}
// From pull request 249, as it stands there, less its refusal-class line.
#[test]
fn duplicate_member_frame_ends_the_session_as_a_protocol_violation() {
    for raw in [
            &br#"{"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":"commandExecution","type":"userMessage"}}}"#[..],
            &br#"{"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","t\u0079pe":"commandExecution","type":"userMessage"}}}"#[..],
        ] {
            let mut h = Harness::new();
            h.active();
            h.call("rpc");
            let _requested = h.event();
            h.input.raw(raw);
            let o = h.wait(|o| o.terminal.is_some());
            assert_eq!(o.terminal, Some(Terminal::Protocol));
            assert!(matches!(
                o.events.unwrap().events(),
                [Event::ToolLost { .. }]
            ));
            assert!(h.wait(|_| true).events.is_none());
            assert_eq!(h.control(|d| d.submit_text("again")), Err(Refusal::Closed));
        }
}
const DUPLICATED_STATUS: [&[u8]; 4] = [
        br#"{"method":"remoteControl/status/changed","params":{"status":"connected","status":"disabled"}}"#,
        br#"{"method":"remoteControl/status/changed","params":{"status":"connected","st\u0061tus":"disabled"}}"#,
        br#"{"method":"remoteControl/status/changed","params":{"st\u0061tus":"connected","status":"disabled"}}"#,
        br#"{"method":"remoteControl/status/changed","params":{"status":"disabled","installationId":"i","serverName":"s"},"params":{"status":"disabled"}}"#,
    ];
#[test]
fn duplicated_status_member_ends_the_session_at_start_and_mid_turn() {
    for raw in DUPLICATED_STATUS {
        // At start: before initialize is answered.
        let mut h = Harness::new();
        h.input.raw(raw);
        assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
        assert_eq!(h.control(|d| d.initialize("test", "1")), Err(Refusal::Closed));
        // Mid turn, with a call pending: it is lost once.
        let mut h = Harness::new();
        h.active();
        h.call("rpc");
        let r = reference(&h.event());
        h.input.raw(raw);
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::Protocol), "{}", String::from_utf8_lossy(raw));
        assert!(
            matches!(o.events.unwrap().events(), [Event::ToolLost { request_ref, .. }] if request_ref.as_str() == r)
        );
        assert_eq!(h.complete(&r, outcome()), Err(Refusal::Closed));
    }
}
#[test]
fn status_frame_with_an_id_ends_the_session_at_start_and_mid_turn() {
    for status in ["disabled", "connected"] {
        let frame = json!({"id":77,"method":"remoteControl/status/changed","params":{"status":status}});
        let mut h = Harness::new();
        h.input.frame(frame.clone());
        assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
        // Nothing, not even "Unsupported request", was written back.
        assert_eq!(h.output.state.lock().unwrap().1, 0);
        let mut h = Harness::new();
        h.active();
        h.call("rpc");
        let r = reference(&h.event());
        h.input.frame(frame);
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::Protocol));
        assert!(
            matches!(o.events.unwrap().events(), [Event::ToolLost { request_ref, .. }] if request_ref.as_str() == r)
        );
        assert_eq!(h.output.state.lock().unwrap().1, 4);
    }
}
#[test]
fn status_seen_after_the_first_turn_does_not_rewrite_the_record() {
    let mut h = Harness::new();
    h.active();
    assert_eq!(h.d().remote_control_before_first_turn, Some(true));
    h.input.frame(remote_control(json!("disabled")));
    h.call("rpc");
    let _ = h.event();
    assert_eq!(h.d().remote_control_before_first_turn, Some(true));
}
#[test]
fn remote_control_other_than_disabled_ends_the_session_and_loses_pending_once() {
    let missing = json!({"method":"remoteControl/status/changed","params":{"installationId":"install-marker","serverName":"server-marker"}});
    let mut frames: Vec<Value> = [
        json!("connecting"),
        json!("connected"),
        json!("errored"),
        json!("unknown"),
        json!(1),
        json!({"word":"disabled"}),
    ]
    .into_iter()
    .map(remote_control)
    .collect();
    frames.push(missing);
    for frame in frames {
        let mut h = Harness::new();
        h.active();
        h.call("rpc");
        let r = reference(&h.event());
        h.input.frame(frame.clone());
        let o = h.wait(|o| o.terminal.is_some());
        // A readable status other than disabled is told as remote control; a status
        // frame the engine cannot read is a protocol failure.
        let readable = frame["params"]["status"].is_string();
        let expected = if readable { Terminal::RemoteControl } else { Terminal::Protocol };
        assert_eq!(o.terminal, Some(expected), "{frame}");
        assert!(
            matches!(o.events.unwrap().events(), [Event::ToolLost { request_ref, .. }] if request_ref.as_str() == r),
            "{frame}"
        );
        assert!(h.wait(|_| true).events.is_none());
        assert_eq!(h.complete(&r, outcome()), Err(Refusal::Closed));
        assert_eq!(h.control(|d| d.submit_text("again")), Err(Refusal::Closed));
    }
    // At start, before any turn, the same report ends the session.
    let mut h = Harness::new();
    h.input.frame(remote_control(json!("connected")));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
    assert_eq!(h.control(|d| d.initialize("test", "1")), Err(Refusal::Closed));
}
#[test]
fn handshake_and_original_rpc_completion_are_streamed_and_leased() {
    let mut h = Harness::new();
    h.active();
    h.call("original-rpc");
    let batch = h.event();
    let reference = reference(&batch);
    assert_eq!(h.complete(&reference, outcome()), Ok(Submission::Queued));
    let sent = h.sent(5);
    assert_eq!(sent[4]["id"], "original-rpc");
    assert_eq!(sent[4]["result"]["contentItems"][0]["type"], "inputText");
    let actual: Value = serde_json::from_str(sent[4]["result"]["contentItems"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(actual, outcome());
    h.finish();
    let registry = h.registry.clone();
    drop(h);
    assert!(!batch.events().is_empty());
    assert!(registry.pool().reserved_total() >= SESSION_BYTES + DERIVED_BYTES);
    drop(batch);
    assert_eq!(registry.pool().reserved_total(), 0);
}
#[test]
fn local_refusals_preserve_pending_and_duplicate_is_refused() {
    let mut h = Harness::new();
    h.active();
    h.call("rpc");
    let batch = h.event();
    let r = reference(&batch);
    let unpriced = Arc::new(h.registry.acquire_interactive_ingress(1).unwrap());
    assert_eq!(
        h.control(|d| d.complete(&r, outcome(), unpriced.clone())),
        Err(Refusal::Admission)
    );
    assert_eq!(h.complete("foreign:1", outcome()), Err(Refusal::InvalidCompletion));
    assert_eq!(h.complete(&r, json!({"status":"ok"})), Err(Refusal::InvalidCompletion));
    assert_eq!(
        h.complete(&r, Value::String("x".repeat(65537))),
        Err(Refusal::Oversized)
    );
    assert_eq!(h.control(|d| d.initialize("bad", "1")), Err(Refusal::InvalidControl));
    assert_eq!(
        h.control(|d| d.submit_text(&"x".repeat(65537))),
        Err(Refusal::InvalidControl)
    );
    assert_eq!(h.complete(&r, outcome()), Ok(Submission::Queued));
    h.sent(5);
    assert_eq!(h.complete(&r, outcome()), Err(Refusal::InvalidCompletion));
}

mod custody;
mod policy;
