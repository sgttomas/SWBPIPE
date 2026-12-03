//! The native host owns a synchronous, continuously polled driver. Drive
//! the embedded engine on that same thread: no protocol thread or nested
//! blocking I/O. Only one admitted input frame is in flight at a time.
use super::{protocol::ThreadOptions, Refusal};
use chirality_engine_embedded::{
    ApprovalPolicy, EmbeddedConfig, EmbeddedEngine, EmbeddedError, EmbeddedEvent, EmbeddedEvents, EmbeddedLimits,
    HostTransport, OpenedThread, SandboxMode, ThreadPolicy,
};
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, Waker},
};
use tokio::{
    runtime::{Builder, Runtime},
    sync::mpsc,
};

pub(super) enum Reply {
    Initialized,
    Opened(OpenedThread),
    Started(String),
    Interrupted,
}
pub(super) enum Signal {
    Reply(Reply),
    Failed(&'static str, EmbeddedError),
    Event(EmbeddedEvent),
}
type Control = Pin<Box<dyn Future<Output = Result<Reply, EmbeddedError>> + Send>>;
pub(super) struct EngineLink {
    pub engine: Arc<EmbeddedEngine>,
    finished: Pin<Box<chirality_engine_embedded::Finished>>,
    connected_once: bool,
    rt: Runtime,
    events: EmbeddedEvents,
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<String>,
    control: Option<(&'static str, Control)>,
    cwd: PathBuf,
}
impl EngineLink {
    pub fn new(tools: String, limits: EmbeddedLimits, cwd: &Path) -> Result<Self, Refusal> {
        let (tx, input) = mpsc::channel(1);
        let (output, rx) = mpsc::channel(1);
        let (engine, events) = EmbeddedEngine::new(EmbeddedConfig {
            transport: HostTransport {
                from_codex: input,
                to_codex: output,
            },
            namespace: super::super::catalog::NAMESPACE.into(),
            namespace_description: super::super::catalog::NAMESPACE_DESCRIPTION.into(),
            tools,
            limits,
            work_dir: cwd.to_owned(),
        })
        .map_err(|_| Refusal::Configuration)?;
        let rt = Builder::new_current_thread()
            .build()
            .map_err(|_| Refusal::Configuration)?;
        Ok(Self {
            finished: Box::pin(engine.finished()),
            engine: Arc::new(engine),
            connected_once: false,
            rt,
            events,
            tx,
            rx,
            control: None,
            cwd: cwd.to_owned(),
        })
    }
    pub fn connect(&mut self) -> Result<(), Refusal> {
        let e = self.engine.clone();
        self.begin("initialize", async move {
            e.connect().await?;
            Ok(Reply::Initialized)
        })?;
        self.connected_once = true;
        Ok(())
    }
    pub fn open(&mut self, options: &ThreadOptions) -> Result<(), Refusal> {
        if Path::new(&options.cwd) != self.cwd {
            return Err(Refusal::InvalidControl);
        }
        let e = self.engine.clone();
        let options = chirality_engine_embedded::ThreadOptions {
            model: Some(options.model.clone()),
            provider: Some(options.provider.clone()),
            base_instructions: Some(options.base_instructions.clone()),
            policy: ThreadPolicy {
                sandbox: SandboxMode::ReadOnly,
                approval: ApprovalPolicy::Never,
            },
        };
        let cwd = self.cwd.clone();
        self.begin("thread/start", async move {
            use chirality_engine_embedded::Reported;
            let opened = e.open_thread(&options).await?;
            if !matches!(&opened.cwd, Reported::Value(v) if Path::new(v) == cwd)
                || !matches!(&opened.model, Reported::Value(v) if Some(v) == options.model.as_ref())
                || !matches!(&opened.model_provider, Reported::Value(v) if Some(v) == options.provider.as_ref())
            {
                return Err(EmbeddedError::Invalid {
                    reason: "supplier conversation configuration differs",
                });
            }
            Ok(Reply::Opened(opened))
        })
    }
    pub fn start(&mut self, text: String) -> Result<(), Refusal> {
        let e = self.engine.clone();
        self.begin(
            "turn/start",
            async move { Ok(Reply::Started(e.send_text(&text).await?.0)) },
        )
    }
    pub fn interrupt(&mut self) -> Result<(), Refusal> {
        let e = self.engine.clone();
        self.begin("turn/interrupt", async move {
            e.interrupt().await?;
            Ok(Reply::Interrupted)
        })
    }
    fn begin(
        &mut self,
        kind: &'static str,
        future: impl Future<Output = Result<Reply, EmbeddedError>> + Send + 'static,
    ) -> Result<(), Refusal> {
        if self.control.is_some() {
            return Err(Refusal::InvalidControl);
        }
        let mut future: Control = Box::pin(future);
        let _enter = self.rt.enter();
        match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Pending => {
                self.control = Some((kind, future));
                Ok(())
            }
            Poll::Ready(Err(EmbeddedError::Invalid { .. })) => Err(Refusal::InvalidControl),
            Poll::Ready(_) => Err(Refusal::Closed),
        }
    }
    pub fn waiting(&self) -> Option<&'static str> {
        self.control.as_ref().map(|(method, _)| *method)
    }
    pub fn output(&mut self) -> Option<String> {
        self.rx.try_recv().ok()
    }
    pub fn input(&self, frame: String) -> Result<(), Refusal> {
        if !self.connected_once {
            return Err(Refusal::Closed);
        }
        self.tx.try_send(frame).map_err(|_| Refusal::Closed)
    }
    pub fn signal(&mut self) -> Option<Signal> {
        // The consumer only processes the single admitted frame. Yielding
        // schedules it without waiting on any stream, supplier or person.
        self.rt.block_on(tokio::task::yield_now());
        if let Some((kind, call)) = &mut self.control {
            let _enter = self.rt.enter();
            if let Poll::Ready(answer) = call.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                let kind = *kind;
                self.control = None;
                return Some(match answer {
                    Ok(r) => Signal::Reply(r),
                    Err(e) => Signal::Failed(kind, e),
                });
            }
        }
        match self.events.try_recv() {
            Ok(e) => Some(Signal::Event(e)),
            Err(mpsc::error::TryRecvError::Empty) => None,
            Err(mpsc::error::TryRecvError::Disconnected) => Some(Signal::Event(EmbeddedEvent::Closed { fault: None })),
        }
    }
    pub fn close(&mut self) {
        self.engine.close();
        self.control = None;
    }
    pub fn finished(&mut self) -> bool {
        self.rt.block_on(tokio::task::yield_now());
        self.finished.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready()
    }
}

/// The embedded crate routes control replies; initialize and interrupt also
/// have host-required result shapes which its API does not expose.
pub(super) fn valid_reply_shape(raw: &str, waiting: Option<&str>) -> bool {
    use super::super::framing::member;
    if !matches!(waiting, Some("initialize" | "turn/interrupt")) {
        return true;
    }
    let result = match member(raw, "result") {
        Ok(Some(result)) => result.get(),
        Ok(None) => return true,
        Err(_) => return false,
    };
    if !result.starts_with('{') {
        return false;
    }
    waiting != Some("initialize") ||
        ["codexHome", "platformFamily", "platformOs", "userAgent"].iter().all(|key| {
            member(result, key).is_ok_and(|value| value.is_some_and(|v| v.get().starts_with('"')))
        })
}
