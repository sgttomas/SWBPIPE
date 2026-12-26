//! The native assistant tool boundary. Only the host starts a request.
mod catalog;
mod dispatcher;
mod live_host;
mod numeric;
mod protocol;

pub use catalog::Catalog;
pub use chirality_engine_mcp::Endpoint;
pub use live_host::LiveHost;
pub use swbpipe_app::{Binding, Bindings, Desktop, Handler, MemoryGrant, Reservation, run_with_host};
#[cfg(feature = "scripted-memory")]
pub use swbpipe_app::ScriptedMemory;

#[cfg(test)]
fn example() -> Desktop {
    use std::sync::OnceLock;
    use swbpipe_app::{Capabilities, Session, SolveJobRegistry, blank};
    static LIST: OnceLock<Capabilities> = OnceLock::new();
    Session::open(
        LIST.get_or_init(|| Capabilities::installed().unwrap()),
        blank(),
        swbpipe_app::WorkingPack::default(),
        Default::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap()
}
