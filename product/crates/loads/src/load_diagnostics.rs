use crate::{FindingCode as LoadFindingCode, LoadFinding, PrimitiveLoadError};
use open_pipe_stress_frame_kernel::open_pipe_stress_solver_diagnostics::{
    DiagnosticSeverity, DiagnosticSource, SolverDiagnostic, SolverDiagnosticCode,
};

pub fn diagnostic_from_primitive_load_error(error: &PrimitiveLoadError) -> SolverDiagnostic {
    SolverDiagnostic::new(
        SolverDiagnosticCode::InvalidNumericInput,
        DiagnosticSeverity::Blocking,
        DiagnosticSource::ModelValidation,
        error.to_string(),
    )
}

pub fn diagnostic_from_primitive_load_finding(finding: &LoadFinding) -> SolverDiagnostic {
    SolverDiagnostic::new(
        load_finding_diagnostic_code(finding.code),
        DiagnosticSeverity::Blocking,
        DiagnosticSource::ModelValidation,
        finding.message.clone(),
    )
    .with_affected_ref(load_finding_affected_ref(finding))
}

fn load_finding_diagnostic_code(code: LoadFindingCode) -> SolverDiagnosticCode {
    match code {
        LoadFindingCode::MissingLoadMagnitude
        | LoadFindingCode::InvalidLoadDimension
        | LoadFindingCode::InvalidLoadDirection
        | LoadFindingCode::InvalidElementSpan
        | LoadFindingCode::InvalidElementProperties
        | LoadFindingCode::InvalidPhysicalProperty
        | LoadFindingCode::NonFiniteLoadMagnitude
        | LoadFindingCode::NonFiniteAxialEffect
        | LoadFindingCode::InvalidGenerationInput => SolverDiagnosticCode::InvalidNumericInput,
        LoadFindingCode::MissingLoadId
        | LoadFindingCode::MissingLoadTarget
        | LoadFindingCode::NodeOutOfRange
        | LoadFindingCode::ElementOutOfRange
        | LoadFindingCode::MissingElementSpan
        | LoadFindingCode::MissingElementProperties
        | LoadFindingCode::MissingPhysicalProperty
        | LoadFindingCode::InvalidElementConnectivity
        | LoadFindingCode::UnsupportedTargetForCategory
        | LoadFindingCode::MissingGenerationInput => SolverDiagnosticCode::InvalidModelTopology,
    }
}

fn load_finding_affected_ref(finding: &LoadFinding) -> String {
    if finding.code == LoadFindingCode::MissingLoadId || finding.load_id.trim().is_empty() {
        "load:<missing-id>".to_string()
    } else {
        finding.load_id.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_primitive_load_finding_to_blocking_model_validation_diagnostic() {
        let finding = LoadFinding {
            code: LoadFindingCode::MissingLoadMagnitude,
            load_id: "weight-1".to_string(),
            message: "primitive load requires an explicit magnitude".to_string(),
        };

        let diagnostic = diagnostic_from_primitive_load_finding(&finding);

        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidNumericInput);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.source, DiagnosticSource::ModelValidation);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("weight-1"));
    }

    #[test]
    fn maps_missing_load_id_to_topology_diagnostic_with_stable_reference() {
        let finding = LoadFinding {
            code: LoadFindingCode::MissingLoadId,
            load_id: String::new(),
            message: "primitive load requires a stable load ID".to_string(),
        };

        let diagnostic = diagnostic_from_primitive_load_finding(&finding);

        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidModelTopology);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.source, DiagnosticSource::ModelValidation);
        assert_eq!(
            diagnostic.affected_ref.as_deref(),
            Some("load:<missing-id>")
        );
        assert_eq!(diagnostic.analysis_boundary_class(), "SOLVE_BLOCKING");
    }

    #[test]
    fn maps_axial_effect_missing_property_findings_to_topology_diagnostics() {
        let finding = LoadFinding {
            code: LoadFindingCode::MissingPhysicalProperty,
            load_id: "thermal-axial".to_string(),
            message: "thermal_expansion_coefficient is required".to_string(),
        };

        let diagnostic = diagnostic_from_primitive_load_finding(&finding);

        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidModelTopology);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.source, DiagnosticSource::ModelValidation);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("thermal-axial"));
    }

    #[test]
    fn maps_axial_effect_invalid_property_findings_to_numeric_diagnostics() {
        let finding = LoadFinding {
            code: LoadFindingCode::NonFiniteAxialEffect,
            load_id: "thermal-overflow".to_string(),
            message: "computed axial force must be finite".to_string(),
        };

        let diagnostic = diagnostic_from_primitive_load_finding(&finding);

        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidNumericInput);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.source, DiagnosticSource::ModelValidation);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("thermal-overflow"));
    }
}
