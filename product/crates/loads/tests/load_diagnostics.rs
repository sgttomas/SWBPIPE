use open_pipe_stress_frame_kernel::open_pipe_stress_solver_diagnostics::{
    DiagnosticSeverity, DiagnosticSource, SolverDiagnostic, SolverDiagnosticCode,
};
use open_pipe_stress_primitive_loads::{
    load_diagnostics::{
        diagnostic_from_primitive_load_error, diagnostic_from_primitive_load_finding,
    },
    FindingCode, LoadFinding, PrimitiveLoadError,
};

#[test]
fn primitive_error_preserves_the_message_without_inventing_a_load() {
    let error = PrimitiveLoadError::NonPositiveInput {
        name: "span",
        value: -1.0,
    };
    assert_eq!(
        diagnostic_from_primitive_load_error(&error),
        SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidNumericInput,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            "span must be positive, got -1",
        )
    );
}

#[test]
fn finding_keeps_the_supplied_id_only_when_present_and_applicable() {
    use FindingCode::*;
    use SolverDiagnosticCode::{InvalidModelTopology, InvalidNumericInput};
    for (code, id, expected, affected) in [
        (
            MissingLoadId,
            "L1",
            InvalidModelTopology,
            "load:<missing-id>",
        ),
        (
            InvalidLoadDirection,
            "  ",
            InvalidNumericInput,
            "load:<missing-id>",
        ),
        (MissingLoadTarget, "L2", InvalidModelTopology, "L2"),
        (InvalidGenerationInput, "L3", InvalidNumericInput, "L3"),
    ] {
        let finding = LoadFinding {
            code,
            load_id: id.to_owned(),
            message: "diagnostic detail".to_owned(),
        };
        assert_eq!(
            diagnostic_from_primitive_load_finding(&finding),
            SolverDiagnostic::new(
                expected,
                DiagnosticSeverity::Blocking,
                DiagnosticSource::ModelValidation,
                &finding.message,
            )
            .with_affected_ref(affected)
        );
    }
}
