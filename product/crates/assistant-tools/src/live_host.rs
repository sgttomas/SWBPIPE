//! One session-bound Engine bridge for one native request, with no provider or window dependency.
use super::catalog::Catalog;
use super::dispatcher::Dispatcher;
use super::protocol::{CATALOG_BYTES, MAX_CALLS_PER_TURN, MAX_TEXT_BYTES, Replies};
use chirality_engine_core::api::{ProjectId, ThreadId, TurnId};
use chirality_engine_mcp::{Bridge, Contained, Endpoint, Limits, Refusal, TurnLease};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use swbpipe_app::{Assistant, Desktop, RequestKey, WorkingPack};

struct Active {
    actor: Arc<Assistant<'static, WorkingPack>>,
    pending: Arc<Mutex<Replies>>,
}

impl Active {
    fn new(actor: Assistant<'static, WorkingPack>) -> Self {
        Self {
            actor: Arc::new(actor),
            pending: Arc::default(),
        }
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        let _ = self.actor.end("The tool connection closed.");
        // Why: The ending task may already have upgraded its weak reference. Never wait
        // here for a call in progress, which owns the answer until it finishes.
        if let Ok(mut replies) = self.pending.try_lock() {
            *replies = Replies::default();
        }
    }
}

pub struct LiveHost {
    bridge: Arc<Bridge>,
    lease: TurnLease,
    active: Active,
    refusal: Arc<Mutex<Option<Refusal>>>,
    catalogue: Value,
}

impl LiveHost {
    pub async fn start(session: Desktop, thread: &str, request: &str) -> Result<Self, String> {
        let active = Active::new(session.begin(thread, request)?);
        Self::serve(active, session).await
    }

    async fn serve(active: Active, session: Desktop) -> Result<Self, String> {
        let catalog = Catalog::from_descriptions(active.actor.tools()?)?;
        let refusal = Arc::new(Mutex::new(None));
        let signal = refusal.clone();
        let limits = Limits {
            argument_bytes: MAX_TEXT_BYTES,
            response_bytes: MAX_TEXT_BYTES,
            concurrent_calls: 1,
            calls_per_turn: MAX_CALLS_PER_TURN,
            ..Limits::default()
        };
        let contained = Contained {
            connections: 2,
            calls: MAX_CALLS_PER_TURN,
            catalog_bytes: CATALOG_BYTES,
            refused: Arc::new(move |reason| *signal.lock().unwrap() = Some(reason)),
        };
        // Why: A stopped bridge can still own its dispatcher. Give it a weak reference to the answer.
        let dispatcher = Arc::new(Dispatcher::new(
            active.actor.clone(),
            move |solve, revision| session.solved(solve, revision).is_ok(),
            &active.pending,
        ));
        let bridge = Bridge::start_contained(&catalog.0, limits, contained, move |call| {
            let service = dispatcher.clone();
            async move { service.call(call) }
        })
        .await
        .map_err(|e| e.to_string())?;
        let host = Self::bind(Arc::new(bridge), active, refusal, catalog.declarations())?;
        // Why: The Engine serves discovery itself, even after the application refuses tool calls.
        let ended = host.active.actor.ended();
        let listener = Arc::downgrade(&host.bridge);
        let pending = Arc::downgrade(&host.active.pending);
        tokio::spawn(async move {
            ended.await;
            if let Some(bridge) = listener.upgrade() {
                bridge.close().await;
            }
            if let Some(replies) = pending.upgrade() {
                Self::discard(&replies);
            }
        });
        Ok(host)
    }

    fn discard(pending: &Mutex<Replies>) {
        *pending.lock().unwrap_or_else(|e| e.into_inner()) = Replies::default();
    }

    fn bind(
        bridge: Arc<Bridge>,
        active: Active,
        refusal: Arc<Mutex<Option<Refusal>>>,
        catalogue: Value,
    ) -> Result<Self, String> {
        let key = active.actor.key();
        let id = ThreadId(key.session.clone());
        bridge.hold(id.clone()).map_err(|e| e.to_string())?;
        let lease = bridge
            .begin(
                id,
                TurnId(key.request.clone()),
                ProjectId(key.sequence.to_string()),
            )
            .map_err(|e| e.to_string())?;
        Ok(Self {
            bridge,
            lease,
            active,
            refusal,
            catalogue,
        })
    }

    pub fn endpoint(&self) -> &Endpoint {
        self.bridge.endpoint()
    }

    /// The tools this request serves, as its endpoint declares them.
    pub fn catalogue(&self) -> &Value {
        &self.catalogue
    }

    pub fn key(&self) -> &RequestKey {
        self.active.actor.key()
    }

    pub fn last_refusal(&self) -> Option<Refusal> {
        *self.refusal.lock().unwrap()
    }

    pub async fn close(self, reason: &str) -> Result<(), String> {
        self.bridge.deactivate();
        drop(self.lease);
        let result = self.active.actor.end(reason);
        self.bridge.close().await;
        Self::discard(&self.active.pending);
        result.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::example;

    #[tokio::test]
    async fn a_request_ended_before_start_cannot_publish_its_tools() {
        let held = example();
        let active = Active::new(held.begin("room", "call").unwrap());
        active.actor.end("stopped").unwrap();
        assert!(LiveHost::serve(active, held.clone()).await.is_err());
        assert!(held.begin("room", "next").is_ok());
    }

    #[tokio::test]
    async fn an_end_before_the_listener_task_first_runs_needs_no_further_events() {
        let host = LiveHost::start(example(), "room", "call").await.unwrap();
        // Why: On this single-thread runtime the spawned task cannot run until we yield.
        assert_eq!(Arc::strong_count(&host.bridge), 1);
        host.active.actor.end("Finished").unwrap();
        let closed = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            host.endpoint().wait_for_discovery(),
        )
        .await
        .expect("Ending the request must retire discovery")
        .unwrap_err();
        assert!(closed.to_string().contains("closed"));
    }

    #[cfg(feature = "scripted-memory")]
    #[tokio::test]
    async fn ending_the_host_returns_the_pending_grant_even_if_the_bridge_is_still_held() {
        let memory = swbpipe_app::ScriptedMemory::new(1 << 20);
        let other = memory.grant().reserve(1024).unwrap();
        for action in ["drop", "close", "stop"] {
            let held = example();
            let host = LiveHost::start(held.clone(), "room", "call").await.unwrap();
            let _bridge = host.bridge.clone();
            let ending = host.active.pending.clone();
            assert!(
                ending
                    .lock()
                    .unwrap()
                    .trial_page(&memory.grant(), MAX_TEXT_BYTES)
                    .success
            );
            assert!(memory.reserved_bytes() > other.bytes());
            match action {
                "drop" => drop(host),
                "close" => host.close("done").await.unwrap(),
                _ => {
                    let stop =
                        serde_json::json!({"request":"call","id":"stop","arguments":host.key()});
                    held.window("stop_request", &stop.to_string()).unwrap();
                    tokio::time::timeout(std::time::Duration::from_secs(2), async {
                        while memory.reserved_bytes() != other.bytes() {
                            tokio::task::yield_now().await;
                        }
                    })
                    .await
                    .unwrap();
                }
            }
            // Why: On the current-thread runtime drop cannot rely on a task scheduled for later.
            assert_eq!(memory.reserved_bytes(), other.bytes());
        }
    }

    #[tokio::test]
    async fn an_already_bound_endpoint_cannot_be_bound_again() {
        for (thread, reason) in [("other", "another thread"), ("room", "already active")] {
            let server = LiveHost::start(example(), "room", "original")
                .await
                .unwrap();
            let second = example();
            let next = Active::new(second.begin(thread, "second").unwrap());
            let error = LiveHost::bind(server.bridge, next, server.refusal, server.catalogue)
                .err()
                .unwrap();
            assert!(error.contains(reason), "{error}");
            assert!(second.begin("room", "fresh").is_ok());
        }
    }
}
