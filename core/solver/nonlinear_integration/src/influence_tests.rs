//! DEL-04-04: a sliding friction force with a derived normal is the
//! coefficient times the normal the solve publishes, to rounding, in the loop
//! and in the held-status solve. The influence of the unit friction load on
//! the normal comes from that load alone, so its rounding does not grow with
//! the case load (it was the difference of two load-sized reactions).
//!
//! The model: a 600 mm pipe, 4 m, leaning off every axis, anchored at node 0,
//! and a 10 mm near-solid fitting (OD 1.5 m, wall 0.7 m) to node 2, where a
//! rest on UY gives the shoe's normal and the shoe slides on UX. The load
//! (1 MN down, 0.5 MN along X) acts at node 2.
use crate::*;
use open_pipe_stress_frame_kernel::{FrameDof, FrameElement, FrameNode, FrameSection};
use open_pipe_stress_nonlinear_supports::{ActivationSense, SupportStateRecord};

const MODES: [LinearSolveMode; 2] = [LinearSolveMode::DenseScrutiny, LinearSolveMode::SparseInteractive];
const MU: f64 = 0.3;
/// Measured at the repair (aarch64 macOS): loop 9.6e-8 (dense) and 3.6e-7
/// (sparse); held 2.5e-8 and 8.7e-8. With the influence taken as a difference
/// of load-sized reactions they were 8.4e-2, 3.2e-2, 1.3e-1 and 4.5e-2. The
/// bound is about 28 times the largest repaired value, for another platform's
/// rounding, and some 3000 times below the smallest unrepaired one.
const BOUND: f64 = 1.0e-5;

fn pipe(od: f64, wall: f64) -> FrameSection {
    let id = od - 2.0 * wall;
    let pi = std::f64::consts::PI;
    let area = pi / 4.0 * (od.powi(2) - id.powi(2));
    let second = pi / 64.0 * (od.powi(4) - id.powi(4));
    FrameSection::new(200.0e9, 80.0e9, area, second, second, 2.0 * second).unwrap()
}

/// The skewed model with loads `(fx, fy)` at node 2. `one_way` makes the rest
/// a one-way support (positive reaction); otherwise it is a linear restraint.
fn skewed(fx: f64, fy: f64, one_way: bool) -> NonlinearFrameSolveInput {
    let norm = (1.0_f64 + 0.04 + 0.49).sqrt();
    let dir = [1.0 / norm, 0.2 / norm, 0.7 / norm];
    let at = |s: f64| [dir[0] * s, dir[1] * s, dir[2] * s];
    let nodes = [
        FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap(),
        FrameNode::new(1, at(4.0)).unwrap(),
        FrameNode::new(2, at(4.01)).unwrap(),
    ];
    let elements = vec![
        FrameElement::new(nodes[0], nodes[1], pipe(0.6, 0.02), [0.0, 0.0, 1.0]).unwrap(),
        FrameElement::new(nodes[1], nodes[2], pipe(1.5, 0.7), [0.0, 0.0, 1.0]).unwrap(),
    ];
    let mut force = vec![0.0; 3 * DOF_PER_NODE];
    force[node_dof_index(2, FrameDof::Ux)] = fx;
    force[node_dof_index(2, FrameDof::Uy)] = fy;
    let mut base = (0..6).collect::<Vec<_>>();
    let mut supports = vec![NonlinearSupport::friction("F", 2, FrameDof::Ux, MU).unwrap()];
    let mut seeds = vec![SupportStateRecord::new("F", ActiveSetState::Sliding)];
    let source = if one_way {
        supports.push(NonlinearSupport::one_way("W", 2, FrameDof::Uy, ActivationSense::PositiveReaction));
        seeds.push(SupportStateRecord::new("W", ActiveSetState::Active));
        "W"
    } else {
        base.push(node_dof_index(2, FrameDof::Uy));
        "fixed_y"
    };
    NonlinearFrameSolveInput {
        base_prescribed: Vec::new(),
        ground_motion: Vec::new(),
        node_count: 3,
        elements,
        connectors: Vec::new(),
        curved_bend_elements: Vec::new(),
        force,
        base_restrained_dofs: base,
        nonlinear_supports: supports,
        initial_states: seeds,
        friction_normal_reactions: Vec::new(),
        derived_friction_normal_reactions: vec![
            DerivedFrictionNormalReaction::from_support_reaction("F", 2, FrameDof::Uy, source).unwrap(),
        ],
        convergence: ConvergenceControl::new("influence-test", ConvergencePolicyStatus::Accepted, 0.0, 0.0, 10)
            .unwrap(),
    }
}

/// |F| against mu*N on the final iterate: the applied sliding force and the
/// source's reaction there (the normal the solve publishes), relative to mu*N.
fn relative_mismatch(iteration: &NonlinearFrameIteration) -> f64 {
    let force = iteration
        .applied_sliding_friction_forces
        .iter()
        .find(|f| f.support_id == "F")
        .expect("the shoe slides with an applied force")
        .force;
    let normal = iteration.reactions[node_dof_index(2, FrameDof::Uy)].abs();
    (force.abs() - MU * normal) / (MU * normal)
}

#[test]
fn the_loops_sliding_force_is_mu_times_its_published_normal() {
    for mode in MODES {
        let input = skewed(5.0e5, -1.0e6, true);
        let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
        assert!(result.converged, "{mode:?}");
        let shoe = result.final_states.iter().find(|s| s.support_id == "F").unwrap();
        assert_eq!(shoe.state, ActiveSetState::Sliding, "{mode:?}");
        let rel = relative_mismatch(result.iterations.last().unwrap());
        assert!(rel.abs() <= BOUND, "loop {mode:?}: |F| - mu N relative to mu N is {rel:e}");
    }
}

#[test]
fn the_held_sliding_force_is_mu_times_its_published_normal() {
    for mode in MODES {
        let operating = skewed(5.0e5, -1.0e6, false);
        let source = solve_active_set_frame_with_mode(&operating, mode).unwrap();
        assert!(source.converged, "{mode:?}");
        let held = solve_held_status_iteration(
            &skewed(4.0e5, -1.0e6, false),
            &[],
            &source.final_states,
            source.iterations.last(),
            mode,
            None,
        )
        .unwrap();
        assert!(held.result.converged, "{mode:?}");
        let rel = relative_mismatch(held.result.iterations.last().unwrap());
        assert!(rel.abs() <= BOUND, "held {mode:?}: |F| - mu N relative to mu N is {rel:e}");
    }
}
