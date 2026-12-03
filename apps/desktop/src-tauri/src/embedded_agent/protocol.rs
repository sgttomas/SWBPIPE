//! SWBPIPE's admitted application events and supplier policy. The embedded engine
//! handles the wire protocol and correlates every call with a native turn.
use super::catalog::{Catalog, Tool};
use chirality_engine_embedded::{CallRef, EmbeddedEngine, EmbeddedEvent, Method, RemoteControl};
use serde::Serialize;
use serde_json::{json, Value};
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
pub const MAX_CONTROL_BYTES: usize = 16 * 1024;
pub const MAX_CALLS_PER_TURN: u32 = 1024;

/// Allowlisted rejection telemetry. No supplier text, paths, tool names or key.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct RpcRejection {
    pub method: &'static str,
    pub code: Option<i64>,
    pub class: &'static str,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestRef(String);
impl RequestRef {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug)]
pub enum Event {
    Initialized,
    ThreadStarted {
        thread_id: String,
    },
    TurnStarted {
        turn_id: String,
    },
    TurnCompleted {
        turn_id: String,
        status: String,
    },
    InterruptAcknowledged,
    ThreadStatus {
        status: String,
    },
    MessageDelta {
        item_id: String,
        text: String,
    },
    MessageFinal {
        item_id: String,
        text: String,
    },
    ToolRequested {
        request_ref: RequestRef,
        thread_id: String,
        turn_id: String,
        call_id: String,
        tool: Tool,
        arguments: Value,
    },
    /// The vendor turn ended. The host must still resolve the domain operation;
    /// completion returns `Detached` and emits no response to the vendor.
    ToolDetached {
        request_ref: RequestRef,
        thread_id: String,
        turn_id: String,
        call_id: String,
        tool: Tool,
    },
    /// Connection is gone; this reference is invalid and must not be retried.
    ToolLost {
        request_ref: RequestRef,
        thread_id: String,
        turn_id: String,
        call_id: String,
        tool: Tool,
    },
}
/// All values are trusted host configuration, never model tool arguments.
#[derive(Clone)]
pub struct ThreadOptions {
    pub model: String,
    pub provider: String,
    pub cwd: String,
    pub base_instructions: String,
}
struct HeldCall {
    reference: RequestRef,
    call: CallRef,
    tool: Tool,
    detached: bool,
}

pub(super) struct HostPolicy {
    pub catalog: Catalog,
    token: String,
    proposal_cap: u64,
    pub thread: Option<String>,
    turn: Option<String>,
    confirmed: bool,
    calls: Vec<HeldCall>,
}

impl HostPolicy {
    pub fn new(catalog: Catalog, token: String, proposal_cap: u64) -> Self {
        Self {
            catalog,
            token,
            proposal_cap,
            thread: None,
            turn: None,
            confirmed: false,
            calls: Vec::new(),
        }
    }
    pub fn can_start(&self) -> bool {
        self.thread.is_some() && self.turn.is_none() && self.calls.is_empty()
    }
    pub fn started(&mut self, turn: String, confirmed: bool, events: &mut Vec<Event>) -> Result<(), ()> {
        if let Some(id) = &self.turn {
            if *id != turn {
                return Err(());
            }
        } else {
            self.turn = Some(turn.clone());
            events.push(Event::TurnStarted { turn_id: turn });
        }
        self.confirmed |= confirmed;
        Ok(())
    }
    /// Only catalog-checked, bounded arguments leave this module as a host action.
    pub fn observe(
        &mut self,
        event: EmbeddedEvent,
        engine: &EmbeddedEngine,
        basis: &Value,
        starting: bool,
        events: &mut Vec<Event>,
    ) -> Result<(), ()> {
        match event {
            EmbeddedEvent::RemoteControl { status } => {
                #[cfg(feature = "native-smoke")]
                eprintln!(
                    "[native-smoke-agent-host] remote control status {}",
                    remote_word(status)
                );
                if status != RemoteControl::Disabled {
                    return Err(());
                }
            }
            EmbeddedEvent::Call { call, tool, arguments } => {
                if self.turn.as_deref() != Some(&call.turn.0) || !self.confirmed || !engine.call_live(&call) {
                    return Err(());
                }
                let tool = Tool::from_name(&tool).ok_or(())?;
                let arguments: Value = serde_json::from_str(&arguments).map_err(|_| ())?;
                if self.catalog.validate_input(tool, &arguments).is_err()
                    || (tool == Tool::ProposeOperations
                        && self
                            .catalog
                            .validate_proposal_context(&arguments, self.proposal_cap)
                            .is_err())
                {
                    let error = json!({"status":"execution_error","basis":basis,"message":"Tool request could not be admitted.","data":null});
                    self.catalog.validate_output(tool, &error).map_err(|_| ())?;
                    engine.answer(&call, false, &error.to_string()).map_err(|_| ())?;
                    return Ok(());
                }
                let sequence = call.generation.checked_add(1).ok_or(())?;
                let reference = RequestRef(format!("{}:{}", self.token, sequence));
                events.push(Event::ToolRequested {
                    request_ref: reference.clone(),
                    thread_id: self.thread.clone().ok_or(())?,
                    turn_id: call.turn.0.clone(),
                    call_id: call.call_id.clone(),
                    tool,
                    arguments,
                });
                self.calls.push(HeldCall {
                    reference,
                    call,
                    tool,
                    detached: false,
                });
            }
            EmbeddedEvent::Notification {
                method,
                turn,
                item,
                status,
                json,
            } => match method {
                Method::ThreadStarted | Method::TokenUsage | Method::RateLimits | Method::Retrying => {}
                Method::ThreadStatus => {
                    let status = status.filter(|s| matches!(s.as_str(), "idle" | "active")).ok_or(())?;
                    events.push(Event::ThreadStatus { status });
                }
                Method::TurnStarted => {
                    if status.as_deref() != Some("inProgress") || (self.turn.is_none() && !starting) {
                        return Err(());
                    }
                    self.started(turn.ok_or(())?.0, false, events)?;
                }
                Method::TurnCompleted => {
                    let id = turn.ok_or(())?.0;
                    if !self.confirmed || self.turn.as_ref() != Some(&id) {
                        return Err(());
                    }
                    let status = status
                        .filter(|s| matches!(s.as_str(), "completed" | "interrupted" | "failed"))
                        .ok_or(())?;
                    for c in &mut self.calls {
                        if c.call.turn.0 == id && !c.detached {
                            c.detached = true;
                            events.push(Event::ToolDetached {
                                request_ref: c.reference.clone(),
                                thread_id: self.thread.clone().ok_or(())?,
                                turn_id: id.clone(),
                                call_id: c.call.call_id.clone(),
                                tool: c.tool,
                            });
                        }
                    }
                    self.turn = None;
                    self.confirmed = false;
                    events.push(Event::TurnCompleted { turn_id: id, status });
                }
                Method::ItemStarted
                | Method::ItemCompleted
                | Method::AgentMessageDelta
                | Method::ReasoningSummaryDelta
                | Method::ReasoningSummaryPart
                | Method::ReasoningDelta => {
                    if !self.confirmed || turn.as_ref().map(|id| &id.0) != self.turn.as_ref() {
                        return Err(());
                    }
                    let item = item.ok_or(())?;
                    match method {
                        Method::ItemStarted | Method::ItemCompleted => {
                            if !matches!(
                                item.item_type.as_deref(),
                                Some("userMessage" | "agentMessage" | "reasoning" | "dynamicToolCall")
                            ) {
                                return Err(());
                            }
                            if method == Method::ItemCompleted && item.item_type.as_deref() == Some("agentMessage") {
                                events.push(Event::MessageFinal {
                                    item_id: item.id,
                                    text: message(&json, "/item/text")?,
                                });
                            }
                        }
                        Method::AgentMessageDelta => events.push(Event::MessageDelta {
                            item_id: item.id,
                            text: message(&json, "/delta")?,
                        }),
                        _ => {}
                    }
                }
                Method::ThreadClosed | Method::Error | Method::Warning | Method::ConfigWarning => return Err(()),
            },
            EmbeddedEvent::Refused { .. }
            | EmbeddedEvent::Unheld { .. }
            | EmbeddedEvent::Unmapped { .. }
            | EmbeddedEvent::Closed { .. } => return Err(()),
        }
        Ok(())
    }
    pub fn complete(&mut self, engine: &EmbeddedEngine, reference: &str, outcome: Value) -> Result<bool, ()> {
        let pos = self
            .calls
            .iter()
            .position(|c| c.reference.as_str() == reference)
            .ok_or(())?;
        let held = &self.calls[pos];
        self.catalog.validate_output(held.tool, &outcome).map_err(|_| ())?;
        let text = serde_json::to_string(&outcome).map_err(|_| ())?;
        if text.len() as u64 > self.catalog.limits().result_bytes {
            return Err(());
        }
        let live = !held.detached && engine.call_live(&held.call);
        if live {
            let status = outcome["status"].as_str();
            let success = status != Some("execution_error")
                && !(held.tool == Tool::Solve && matches!(status, Some("failed" | "rejected")));
            engine.answer(&held.call, success, &text).map_err(|_| ())?;
        }
        self.calls.remove(pos);
        Ok(live)
    }
    pub fn disconnect(&mut self) -> Vec<Event> {
        self.calls
            .drain(..)
            .map(|held| Event::ToolLost {
                request_ref: held.reference,
                thread_id: self.thread.clone().expect("a call holds a thread"),
                turn_id: held.call.turn.0,
                call_id: held.call.call_id,
                tool: held.tool,
            })
            .collect()
    }
}
fn message(json: &str, path: &str) -> Result<String, ()> {
    let obj: Value = serde_json::from_str(json).map_err(|_| ())?;
    obj.pointer(path)
        .and_then(Value::as_str)
        .filter(|s| s.len() <= MAX_TEXT_BYTES)
        .map(str::to_owned)
        .ok_or(())
}
#[cfg(any(test, feature = "native-smoke"))]
pub(super) fn remote_word(status: RemoteControl) -> &'static str {
    match status {
        RemoteControl::Disabled => "disabled",
        RemoteControl::Connecting => "connecting",
        RemoteControl::Connected => "connected",
        RemoteControl::Errored => "errored",
        RemoteControl::Other => "unrecognized",
    }
}
