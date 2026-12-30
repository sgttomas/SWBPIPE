//! Dispatch only to the request that the host opened on the native desktop.
use super::catalog::NAMESPACE;
use super::numeric;
use super::protocol::{Continue, Replies};
use chirality_engine_core::api::ToolOutput;
use chirality_engine_mcp::RawToolCall;
use std::sync::{Arc, Mutex, Weak};
use swbpipe_app::{Assistant, WorkingPack};

pub struct Dispatcher<F> {
    actor: Arc<Assistant<'static, WorkingPack>>,
    held: F,
    replies: Weak<Mutex<Replies>>,
}

impl<F: Fn(&str, u64) -> bool> Dispatcher<F> {
    pub fn new(
        actor: Arc<Assistant<'static, WorkingPack>>,
        held: F,
        replies: &Arc<Mutex<Replies>>,
    ) -> Self {
        Self {
            actor,
            held,
            replies: Arc::downgrade(replies),
        }
    }

    pub fn call(&self, call: RawToolCall) -> ToolOutput {
        let key = self.actor.key();
        if call.namespace != NAMESPACE
            || call.thread.0 != key.session
            || call.turn.0 != key.request
            || call.project.0 != key.sequence.to_string()
        {
            return ToolOutput::failure("The tool call belongs to another request.");
        }
        let Some(pending) = self.replies.upgrade() else {
            return ToolOutput::failure("The request has ended.");
        };
        let Ok(mut replies) = pending.lock() else {
            return ToolOutput::failure("This tool request is unavailable.");
        };
        // Why: Recognize only the cursor object. The application checks the original bytes of every ordinary call.
        if let Ok(cursor) = serde_json::from_str::<Continue>(call.arguments.get()) {
            if !self.actor.is_active() {
                *replies = Replies::default();
                return ToolOutput::failure("The request has ended.");
            }
            if replies
                .pending_solve()
                .is_some_and(|(job, revision)| !(self.held)(job, revision))
            {
                *replies = Replies::default();
                return ToolOutput::failure("The solve is no longer held.");
            }
            return replies.continuation(&call.tool, &cursor.next);
        }
        *replies = Replies::default();
        match numeric::invoke(&self.actor, &call.tool, &call.arguments) {
            Ok(answer) => replies.start(
                &call.tool,
                &call.item.0,
                answer,
                self.actor.reads_project(&call.tool),
            ),
            Err(error) => ToolOutput::failure(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirality_engine_core::api::{ItemId, ProjectId, ThreadId, ToolContent, TurnId};
    use serde_json::value::RawValue;

    fn read() -> RawToolCall {
        RawToolCall {
            project: ProjectId("1".into()),
            thread: ThreadId("room".into()),
            turn: TurnId("inspect".into()),
            item: ItemId("first".into()),
            namespace: NAMESPACE.into(),
            tool: "read_model".into(),
            arguments: RawValue::from_string(
                r#"{"request":"inspect","id":"read","arguments":{}}"#.to_owned(),
            )
            .unwrap(),
        }
    }

    fn refused(answer: ToolOutput, reason: &str) {
        assert!(!answer.success);
        let [ToolContent::Text(text)] = answer.content.as_slice() else {
            panic!("expected one refusal")
        };
        assert_eq!(text, reason);
    }

    #[test]
    fn only_the_active_session_and_request_may_obtain_an_answer_or_its_remaining_pages() {
        let held = crate::example();
        let pending = Arc::default();
        let service = Dispatcher::new(
            Arc::new(held.begin("room", "inspect").unwrap()),
            |_, _| unreachable!(),
            &pending,
        );
        assert!(service.call(read()).success);
        for wrong in [
            RawToolCall {
                namespace: "another".into(),
                ..read()
            },
            RawToolCall {
                thread: ThreadId("next".into()),
                ..read()
            },
            RawToolCall {
                turn: TurnId("second".into()),
                ..read()
            },
            RawToolCall {
                project: ProjectId("2".into()),
                ..read()
            },
        ] {
            refused(
                service.call(wrong),
                "The tool call belongs to another request.",
            );
        }
        let reply = service.call(RawToolCall {
            tool: "read_capabilities".into(),
            ..read()
        });
        assert!(reply.success);
        let [ToolContent::Text(text)] = reply.content.as_slice() else {
            panic!("expected one page")
        };
        let page: serde_json::Value = serde_json::from_str(text).unwrap();
        let cursor = page["swbpipe_page"]["next"].as_str().unwrap();
        service.actor.end("done").unwrap();
        let continuation = serde_json::json!({"next":cursor});
        refused(
            service.call(RawToolCall {
                tool: "read_capabilities".into(),
                arguments: RawValue::from_string(continuation.to_string()).unwrap(),
                ..read()
            }),
            "The request has ended.",
        );
        assert_eq!(held.current().0, 1);
    }

    #[test]
    fn a_poisoned_reply_store_cannot_serve_a_partial_call() {
        let held = crate::example();
        let pending = Arc::default();
        let service = Dispatcher::new(
            Arc::new(held.begin("room", "inspect").unwrap()),
            |_, _| unreachable!(),
            &pending,
        );
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = pending.lock().unwrap();
            panic!("interrupted reply");
        }));
        refused(service.call(read()), "This tool request is unavailable.");
        assert_eq!(held.current().0, 1);
    }
}
