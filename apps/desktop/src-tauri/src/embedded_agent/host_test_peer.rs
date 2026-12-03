//! A scripted stdio peer for host-boundary tests. Requests go through the
//! production session driver so admission, call identities and completion
//! envelopes are the same ones the dispatcher sees in the application.
use super::{
    catalog::Tool,
    protocol::{Event, ThreadOptions},
    session_driver::{Refusal, SessionDriver, Submission, DERIVED_BYTES},
};
use crate::{
    memory_pool::{test_host::ScriptedHost, MemoryPool},
    solve_jobs::SolveJobRegistry,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{self, PipeWriter, Write},
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

struct Outbound {
    frames: mpsc::Sender<Value>,
    bytes: Vec<u8>,
}
impl Write for Outbound {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if !self.bytes.is_empty() {
            let frame = serde_json::from_slice(&self.bytes)?;
            self.frames
                .send(frame)
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
            self.bytes.clear();
        }
        Ok(())
    }
}

pub(super) struct Peer {
    driver: SessionDriver,
    input: Option<PipeWriter>,
    output: mpsc::Receiver<Value>,
    events: VecDeque<Event>,
    registry: SolveJobRegistry,
}
impl Peer {
    pub fn active(token: &str, basis: &Value, mut observe: impl FnMut(&Event)) -> Self {
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let (reader, input) = io::pipe().unwrap();
        let (frames, output) = mpsc::channel();
        let sink = Outbound {
            frames,
            bytes: Vec::new(),
        };
        let cwd = std::env::temp_dir();
        let driver =
            SessionDriver::start(reader, sink, registry.clone(), token, 16, basis, &cwd).unwrap();
        let mut peer = Self {
            driver,
            input: Some(input),
            output,
            events: VecDeque::new(),
            registry,
        };

        peer.control(|d| d.initialize("swbpipe-test", "1"));
        let init = peer.method("initialize");
        peer.frame(json!({"id":init["id"],"result":{"codexHome":"/invented","platformFamily":"unix","platformOs":"macos","userAgent":"fixture"}}));
        peer.frame(json!({"method":"remoteControl/status/changed","params":{"status":"disabled"}}));
        peer.method("initialized");
        peer.event(|e| matches!(e, Event::Initialized));
        let options = ThreadOptions {
            model: "fixture".into(),
            provider: "swbpipe_relay".into(),
            cwd: cwd.to_str().unwrap().into(),
            base_instructions: "fixture".into(),
        };
        peer.control(|d| d.start_thread(&options));
        let start = peer.method("thread/start");
        let thread = json!({"id":"thread-1","ephemeral":true,"environments":[]});
        peer.frame(json!({"id":start["id"],"result":{
            "thread":thread,"model":options.model,"modelProvider":options.provider,"cwd":cwd,
            "approvalPolicy":"never","sandbox":{"type":"readOnly","networkAccess":false}
        }}));
        peer.frame(json!({"method":"thread/started","params":{"thread":thread}}));
        observe(&peer.event(|e| matches!(e, Event::ThreadStarted { .. })));
        peer.control(|d| d.submit_text("fixture"));
        let turn_start = peer.method("turn/start");
        let turn = json!({"id":"turn-1","items":[],"status":"inProgress"});
        peer.frame(json!({"id":turn_start["id"],"result":{"turn":turn}}));
        peer.frame(json!({"method":"turn/started","params":{"threadId":"thread-1","turn":turn}}));
        observe(&peer.event(|e| matches!(e, Event::TurnStarted { .. })));
        peer
    }

    fn control(
        &mut self,
        mut action: impl FnMut(&mut SessionDriver) -> Result<Submission, Refusal>,
    ) {
        self.wait(|this| match action(&mut this.driver) {
            Ok(Submission::Queued) => Some(()),
            Err(Refusal::Busy) => None,
            other => panic!("fixture control was refused: {other:?}"),
        });
    }
    fn wait<T>(&mut self, mut accept: impl FnMut(&mut Self) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.driver.poll() {
                Ok(obs) => {
                    assert!(
                        obs.terminal.is_none(),
                        "fixture session ended: {:?}",
                        obs.terminal
                    );
                    if let Some(batch) = obs.events {
                        self.events.extend(batch.into_test_events());
                    }
                }
                Err(Refusal::Busy) => {}
                Err(e) => panic!("fixture poll failed: {e:?}"),
            }
            if let Some(value) = accept(self) {
                return value;
            }
            assert!(Instant::now() < deadline, "fixture peer timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn event(&mut self, wanted: impl Fn(&Event) -> bool) -> Event {
        self.wait(|this| {
            this.events
                .iter()
                .position(&wanted)
                .map(|i| this.events.remove(i).unwrap())
        })
    }
    fn method(&mut self, method: &str) -> Value {
        let frame = self.wait(|this| this.output.try_recv().ok());
        assert_eq!(frame["method"], method);
        frame
    }
    fn frame(&mut self, frame: Value) {
        let dst = self.input.as_mut().unwrap();
        serde_json::to_writer(&mut *dst, &frame).unwrap();
        dst.write_all(b"\n").unwrap();
    }
    fn call_frame(&mut self, index: u64, tool: Tool, arguments: Value) {
        self.frame(json!({"id":100+index,"method":"item/tool/call","params":{
            "namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1",
            "callId":format!("call-{index}"),"tool":tool.name(),"arguments":arguments
        }}));
    }
    pub fn request(&mut self, index: u64, tool: Tool, arguments: Value) -> Event {
        self.call_frame(index, tool, arguments);
        self.event(|e| matches!(e, Event::ToolRequested { call_id, .. } if *call_id == format!("call-{index}")))
    }
    pub fn refused(&mut self, index: u64, tool: Tool, arguments: Value) -> bool {
        self.call_frame(index, tool, arguments);
        let response = self.wait(|this| this.output.try_recv().ok());
        response["id"] == 100 + index
            && response["result"]["success"] == false
            && !self
                .events
                .iter()
                .any(|e| matches!(e, Event::ToolRequested { .. }))
    }
    pub fn complete(&mut self, reference: &str, outcome: Value) {
        let backing = Arc::new(
            self.registry
                .acquire_interactive_ingress(DERIVED_BYTES)
                .unwrap(),
        );
        self.control(|d| d.complete(reference, outcome.clone(), backing.clone()));
        let response = self.wait(|this| this.output.try_recv().ok());
        assert!(
            response["result"]["success"].is_boolean(),
            "fixture completion missing"
        );
    }
    pub fn end_turn(&mut self, mut observe: impl FnMut(&Event)) {
        self.frame(json!({"method":"turn/completed","params":{"threadId":"thread-1","turn":{"id":"turn-1","status":"completed","items":[]}}}));
        loop {
            let event = self.wait(|this| this.events.pop_front());
            observe(&event);
            if matches!(event, Event::TurnCompleted { .. }) {
                break;
            }
        }
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.input.take();
        self.driver.stop();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.driver.joined() {
            if Instant::now() >= deadline {
                if !std::thread::panicking() {
                    panic!("fixture driver did not join");
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
