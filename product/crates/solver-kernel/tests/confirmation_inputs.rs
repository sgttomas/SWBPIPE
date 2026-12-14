use open_pipe_stress_frame_kernel::{
    load_ledger::LoadLedger,
    open_pipe_stress_nonlinear_integration::{
        confirmation::{confirm_converged_state, Confirmation},
        solve_active_set_frame_with_mode_and_springs_assembled, ConvergenceControl,
        ConvergencePolicyStatus, FrictionNormalReaction, LinearSolveMode, NonlinearFrameSolveInput,
        NonlinearIntegrationError,
    },
    open_pipe_stress_nonlinear_supports::{ActiveSetState, NonlinearSupport, SupportStateRecord},
    FrameDof, FrameElement, FrameNode, FrameSection,
};

#[test]
fn dense_confirmation_uses_the_sparse_solve_and_its_assembled_force() {
    let mut loads = LoadLedger::new();
    loads.push("tip", 6, 40.0);
    let force = loads.finish(12).unwrap();
    let section = FrameSection::new(2e11, 8e10, 0.0035, 1.15e-5, 1.15e-5, 2.3e-5).unwrap();
    let element = FrameElement::new(
        FrameNode::new(0, [0.0; 3]).unwrap(),
        FrameNode::new(1, [2.0, 0.0, 0.0]).unwrap(),
        section,
        [0.0, 0.0, 1.0],
    )
    .unwrap();
    let input = NonlinearFrameSolveInput {
        node_count: 2,
        elements: vec![element],
        connectors: vec![],
        curved_bend_elements: vec![],
        force: force.values().to_vec(),
        base_restrained_dofs: (0..6).collect(),
        base_prescribed: vec![],
        ground_motion: vec![],
        nonlinear_supports: vec![NonlinearSupport::friction("shoe", 1, FrameDof::Ux, 0.25).unwrap()],
        initial_states: vec![SupportStateRecord::new("shoe", ActiveSetState::Sliding)],
        friction_normal_reactions: vec![FrictionNormalReaction::new("shoe", 80.0).unwrap()],
        derived_friction_normal_reactions: vec![],
        convergence: ConvergenceControl::new(
            "test",
            ConvergencePolicyStatus::Accepted,
            0.0,
            0.0,
            12,
        )
        .unwrap(),
    };
    let solve = solve_active_set_frame_with_mode_and_springs_assembled(
        &input,
        &force,
        LinearSolveMode::SparseInteractive,
        &[],
    )
    .unwrap();
    assert!(solve.converged);
    let confirm = |loads| {
        confirm_converged_state(
            &input,
            &[],
            &solve,
            loads,
            &[],
            &[],
            LinearSolveMode::DenseScrutiny,
        )
    };
    let Confirmation::Established(result) = confirm(&force).unwrap() else {
        panic!("expected confirmation of the sliding state")
    };
    assert_eq!(result.supports["shoe"].row.published, -20.0);

    let mut other = LoadLedger::new();
    other.push("tip", 6, 40.0_f64.next_up());
    let error = confirm(&other.finish(12).unwrap()).unwrap_err();
    assert!(
        matches!(error, NonlinearIntegrationError::InvalidInput { detail }
        if detail == "input force must equal the ledger-assembled force bit for bit")
    );
}
