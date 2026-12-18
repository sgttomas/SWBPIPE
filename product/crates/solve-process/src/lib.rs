//! The revision-bound solver process. The application supplies its own admission and progress hooks.
mod grant;
mod ingress;
mod mechanics;
mod solve_worker;
mod worker_alloc;

pub use grant::{Grant, PressureLevel, ResampleStop, ResidencyProbe, ResourceRefusal};
pub use ingress::allocation_envelope;
#[cfg(any(test, feature = "measure-ingress"))]
pub use ingress::counting;
pub use solve_worker::{
    CurrentExeLauncher, GRANT_GRANULE_BYTES, PROCESS_RESERVE_BYTES, SupervisorHooks, WORKER_FLAG,
    WorkerControl, WorkerLauncher, WorkerOutcome, WorkerTask, WorkerTerms, initial_grant,
    panic_message, run_solve_worker, supervise,
};
pub use worker_alloc::resident_envelope;

#[cfg(test)]
#[path = "../tests/support/allocation.rs"]
mod allocation_trial;
