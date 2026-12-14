extern crate self as open_pipe_stress_straight_pipe;

#[cfg(test)]
use open_pipe_stress_frame_kernel::open_pipe_stress_straight_pipe::StraightPipeSectionProperties;
use open_pipe_stress_frame_kernel::open_pipe_stress_straight_pipe::{
    GlobalPointForce, SpannedGlobalUniformLoad, StraightPipeAxialEffect, StraightPipeElement,
    UniformLoadSpan,
};

#[path = "../../../../reference/core/loads/user_loads/src/lib.rs"]
mod suite;
pub use suite::*;
