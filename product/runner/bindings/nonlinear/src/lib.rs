extern crate self as open_pipe_stress_nonlinear_integration;
extern crate self as open_pipe_stress_nonlinear_supports;
extern crate self as open_pipe_stress_solver_diagnostics;

use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::{
    solve_active_set_frame, ConvergenceControl, ConvergencePolicyStatus,
    DerivedFrictionNormalReaction, FrictionNormalReaction, NonlinearFrameSolveInput,
    NonlinearFrameSolveResult, NonlinearIntegrationError,
};
use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_supports::{
    evaluate_active_set_iteration, ActivationSense, ActiveSetIteration, ActiveSetIterationInput,
    ActiveSetState, GapDirection, NonlinearSupport, NonlinearSupportError, SupportStateRecord,
    TrialSupportState,
};
use open_pipe_stress_frame_kernel::open_pipe_stress_solver_diagnostics::{
    DiagnosticSeverity, SolverDiagnosticCode, SolverDiagnosticReport, SolverStatus,
};

// Why: The retained fixture check resolves its hand calculations from the reference manifest.
#[cfg(test)]
macro_rules! env {
    ("CARGO_MANIFEST_DIR") => {
        concat!(
            ::std::env!("CARGO_MANIFEST_DIR"),
            "/../../../reference/validation/benchmarks/nonlinear"
        )
    };
}

#[path = "../../../../reference/validation/benchmarks/nonlinear/src/lib.rs"]
mod suite;
pub use suite::*;
