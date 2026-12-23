//! One session-bound Engine bridge for one native request, with no provider or window dependency.
use super::catalog::Catalog;
use super::dispatcher::Dispatcher;
use super::protocol::{CATALOG_BYTES, MAX_CALLS_PER_TURN, MAX_TEXT_BYTES};
use chirality_engine_core::api::{ProjectId, ThreadId, TurnId};
use chirality_engine_mcp::{Bridge, Contained, Endpoint, Limits, Refusal, TurnLease};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use swbpipe_app::{Assistant, Desktop, RequestKey};

struct Active(Arc<Assistant<'static, ()>>);

impl Drop for Active {
    fn drop(&mut self) {
        let _ = self.0.end("The tool connection closed.");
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
        let active = Active(Arc::new(session.begin(thread, request)?));
        Self::serve(active, session).await
    }

    async fn serve(active: Active, session: Desktop) -> Result<Self, String> {
        let catalog = Catalog::from_descriptions(active.0.tools()?)?;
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
        let dispatcher = Arc::new(Dispatcher::new(active.0.clone(), move |solve, revision| {
            session.solved(solve, revision).is_ok()
        }));
        let bridge = Bridge::start_contained(&catalog.0, limits, contained, move |call| {
            let service = dispatcher.clone();
            async move { service.call(call) }
        })
        .await
        .map_err(|e| e.to_string())?;
        let host = Self::bind(Arc::new(bridge), active, refusal, catalog.declarations())?;
        // Why: The Engine serves discovery itself, even after the application refuses tool calls.
        let ended = host.active.0.ended();
        let listener = Arc::downgrade(&host.bridge);
        tokio::spawn(async move {
            ended.await;
            if let Some(bridge) = listener.upgrade() {
                bridge.close().await;
            }
        });
        Ok(host)
    }

    fn bind(
        bridge: Arc<Bridge>,
        active: Active,
        refusal: Arc<Mutex<Option<Refusal>>>,
        catalogue: Value,
    ) -> Result<Self, String> {
        let key = active.0.key();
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
        self.active.0.key()
    }

    pub fn last_refusal(&self) -> Option<Refusal> {
        *self.refusal.lock().unwrap()
    }

    pub async fn close(self, reason: &str) -> Result<(), String> {
        self.bridge.deactivate();
        drop(self.lease);
        let result = self.active.0.end(reason);
        self.bridge.close().await;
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
        let active = Active(Arc::new(held.begin("room", "call").unwrap()));
        active.0.end("stopped").unwrap();
        assert!(LiveHost::serve(active, held.clone()).await.is_err());
        assert!(held.begin("room", "next").is_ok());
    }

    #[tokio::test]
    async fn an_end_before_the_listener_task_first_runs_needs_no_further_events() {
        let host = LiveHost::start(example(), "room", "call").await.unwrap();
        // Why: On this single-thread runtime the spawned task cannot run until we yield.
        assert_eq!(Arc::strong_count(&host.bridge), 1);
        host.active.0.end("Finished").unwrap();
        let closed = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            host.endpoint().wait_for_discovery(),
        )
        .await
        .expect("Ending the request must retire discovery")
        .unwrap_err();
        assert!(closed.to_string().contains("closed"));
    }

    #[tokio::test]
    async fn the_published_catalogue_names_exactly_what_the_endpoint_serves() {
        let host = LiveHost::start(example(), "room", "call").await.unwrap();
        let tools = host.catalogue()["tools"].as_array().unwrap();
        let names: Vec<_> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
        assert_eq!(names, host.endpoint().servers()[0].tool_names());
        assert!(tools.iter().all(|tool| tool["inputSchema"].is_object()));
    }

    #[tokio::test]
    async fn an_already_bound_endpoint_cannot_be_bound_again() {
        for (thread, reason) in [("other", "another thread"), ("room", "already active")] {
            let server = LiveHost::start(example(), "room", "original")
                .await
                .unwrap();
            let second = example();
            let next = Active(Arc::new(second.begin(thread, "second").unwrap()));
            let error = LiveHost::bind(server.bridge, next, server.refusal, server.catalogue)
                .err()
                .unwrap();
            assert!(error.contains(reason), "{error}");
            assert!(second.begin("room", "fresh").is_ok());
        }
    }
}
