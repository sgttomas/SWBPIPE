extern crate self as open_pipe_stress_curved_bend;
extern crate self as open_pipe_stress_linear_supports;
extern crate self as open_pipe_stress_solver_diagnostics;
extern crate self as open_pipe_stress_straight_pipe;

use open_pipe_stress_frame_kernel::open_pipe_stress_curved_bend::CurvedBendMacroElement;
use open_pipe_stress_frame_kernel::open_pipe_stress_linear_supports::{
    apply_linear_supports, prepare_boundary, FrameDof, LinearSupport, QuantityDimension,
    SupportQuantity,
};
use open_pipe_stress_frame_kernel::open_pipe_stress_solver_diagnostics::{
    diagnostics_from_support_application_error, DiagnosticSeverity, SolverDiagnosticCode,
};
use open_pipe_stress_frame_kernel::open_pipe_stress_straight_pipe::{
    LocalLoadDirection, PipeEnd, PointLocalForce, SpannedUniformLocalLoad, StraightPipeAxialEffect,
    StraightPipeElement, StraightPipeSectionProperties, UniformLoadSpan, UniformLocalLoad,
};
pub use open_pipe_stress_primitive_loads::load_diagnostics::{
    diagnostic_from_primitive_load_error, diagnostic_from_primitive_load_finding,
};

#[path = "../../../../reference/validation/benchmarks/mechanics/src/lib.rs"]
mod suite;
pub use suite::*;
