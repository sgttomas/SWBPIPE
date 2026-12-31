//! Stable local headless runner CLI (DEC-065 / D-33 O-A).
//!
//! This binary is intentionally narrow: one foreground local process, JSON
//! request input from stdin or a caller-named file, structured JSON on stdout,
//! optional explicit file output, and no network/daemon/telemetry/hidden
//! filesystem mutation surface.
//!
//! Holds no `unsafe` code: the reach scan requires `#![forbid(unsafe_code)]`
//! at this root (DEL-08-01 Design `report-user-release.md` §2.8; code review
//! r9 at #1682).
#![forbid(unsafe_code)]

use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

use open_pipe_stress_headless_runner::{
    benchmark_binding::{self, SuiteRunReport},
    run_preview_model_value_without_export_document, validate_request, validate_result,
    Diagnostic, JobStateKind, Reference, RunnerOperation, RunnerRequest, RunnerResult,
    RunnerValidation,
};
use open_pipe_stress_product_physics::{
    LinearStaticPreviewRequest, MechanicsEnvelope, PreviewSolverMode,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const ARTIFACT: &str = "openpipestress.headless_runner_cli_output";
const SCHEMA_VERSION: &str = "1.0.0";
const POLICY_REF: &str = "DEC-065";

#[derive(Debug)]
struct CliArgs {
    verb: String,
    input_path: Option<String>,
    output_path: Option<String>,
    solver_mode: PreviewSolverMode,
}

#[derive(Debug, Deserialize)]
struct CliInput {
    request: RunnerRequest,
    #[serde(default)]
    solve: Option<SolveInput>,
    #[serde(default)]
    rule_check_aggregate: Option<String>,
    #[serde(default)]
    benchmark: Option<SuitePayload>,
    #[serde(default)]
    regression: Option<SuitePayload>,
}

#[derive(Debug, Deserialize)]
struct SolveInput {
    preview_model: Value,
}

/// Verb-named downstream payload beside `request`, following the settled
/// TP-RUNNER-015 `solve` wrapper precedent: a suite selector plus an optional
/// suite-local `fixture_id` case list (omitted or empty selects the named
/// suite's full `fixture_inventory()` case set).
#[derive(Debug, Deserialize)]
struct SuitePayload {
    suite: String,
    #[serde(default)]
    cases: Vec<String>,
}

#[derive(Debug, Serialize)]
struct CliPolicy {
    policy_ref: &'static str,
    binary: &'static str,
    stdout_default: bool,
    explicit_output_path_only: bool,
    local_foreground_process: bool,
    network_allowed: bool,
    telemetry_allowed: bool,
    daemon_allowed: bool,
    hidden_filesystem_mutation_allowed: bool,
    direct_sql_access_allowed: bool,
}

#[derive(Debug, Serialize)]
struct CliOutput {
    artifact: &'static str,
    schema_version: &'static str,
    deliverable_id: &'static str,
    package_id: &'static str,
    command: String,
    operation: Option<RunnerOperation>,
    policy: CliPolicy,
    request_validation: Option<RunnerValidation>,
    result_validation: Option<RunnerValidation>,
    runner_result: Option<RunnerResult>,
    mechanics_envelope: Option<MechanicsEnvelope>,
    suite_run: Option<SuiteRunReport>,
    diagnostics: Vec<Diagnostic>,
}

fn main() -> ExitCode {
    let argv = std::env::args().skip(1);
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
    };

    let input = match read_input(args.input_path.as_deref()) {
        Ok(input) => input,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };

    let (code, output) = execute_json_with_mode(&args.verb, &input, args.solver_mode);
    let reply = serde_json::to_value(output).expect("CLI output must serialize as JSON");
    // The reply is streamed, never held whole: the bytes are those of
    // `to_string_pretty` and a final newline. A failed standard output ends the
    // process as `println!` did, before any output file is opened.
    if let Err(error) = write_reply(io::stdout().lock(), &reply) {
        panic!("failed printing to stdout: {error}");
    }

    if let Some(output_path) = args.output_path.as_deref() {
        if let Err(error) = write_reply_file(output_path, &reply) {
            eprintln!("openpipestress-runner: cannot write {output_path}: {error}");
            return ExitCode::from(2);
        }
    }

    ExitCode::from(code)
}

/// The buffer between the serializer and the stream it writes to.
const REPLY_BUFFER_BYTES: usize = 1 << 20;

// Why: Dropping a buffered writer after an error can retry a failed write.
fn write_reply(stream: impl Write, reply: &Value) -> io::Result<()> {
    let mut writer = BufWriter::with_capacity(REPLY_BUFFER_BYTES, stream);
    let written = serde_json::to_writer_pretty(&mut writer, reply)
        .map_err(io::Error::from)
        .and_then(|()| writer.write_all(b"\n"))
        .and_then(|()| writer.flush());
    if written.is_err() {
        let _unwritten = writer.into_parts();
    }
    written
}

/// `--output`: created or truncated at the caller's path exactly as
/// `std::fs::write` did (no other file is made, AC-003), then the reply is
/// streamed into it. If a write fails part way, what was written stays, as it
/// did with `std::fs::write`: the failure is reported and the status is 2.
/// Nothing is truncated afterwards, because the path can name a file the
/// runner did not create and must not empty (a descriptor, or standard output
/// itself already holding the complete reply).
fn write_reply_file(output_path: &str, reply: &Value) -> io::Result<()> {
    let file = std::fs::File::create(output_path)?;
    write_reply(&file, reply)
}

fn parse_args<I>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let Some(verb) = iter.next() else {
        return Err("openpipestress-runner: missing command".to_string());
    };
    if verb == "--help" || verb == "-h" {
        return Err(usage().to_string());
    }

    let mut input_path = None;
    let mut output_path = None;
    let mut solver_mode = None;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--input" => {
                let Some(value) = iter.next() else {
                    return Err("openpipestress-runner: --input requires a path or -".to_string());
                };
                input_path = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err("openpipestress-runner: --output requires a path".to_string());
                };
                output_path = Some(value);
            }
            "--solver-mode" => {
                if verb != "solve" || solver_mode.is_some() {
                    return Err(
                        "openpipestress-runner: --solver-mode is accepted once for solve only"
                            .into(),
                    );
                }
                let value = iter.next().ok_or("openpipestress-runner: --solver-mode requires sparse_interactive or dense_scrutiny")?;
                solver_mode = Some(PreviewSolverMode::from_wire(&value).ok_or_else(|| {
                    format!("openpipestress-runner: unsupported solver mode {value}")
                })?);
            }
            _ => return Err(format!("openpipestress-runner: unsupported argument {arg}")),
        }
    }

    Ok(CliArgs {
        verb,
        input_path,
        output_path,
        solver_mode: solver_mode.unwrap_or(PreviewSolverMode::SparseInteractive),
    })
}

fn usage() -> String {
    "usage: openpipestress-runner <solve|validate-input|run-benchmark|run-regression> [--input <request.json>|-] [--output <result.json>] [solve only: --solver-mode <sparse_interactive|dense_scrutiny>]".to_string()
}

fn read_input(input_path: Option<&str>) -> Result<String, String> {
    match input_path {
        Some("-") | None => {
            let mut input = String::new();
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| format!("openpipestress-runner: cannot read stdin: {error}"))?;
            Ok(input)
        }
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| format!("openpipestress-runner: cannot read {path}: {error}")),
    }
}

#[cfg(test)]
fn execute_json(verb: &str, raw_input: &str) -> (u8, CliOutput) {
    execute_json_with_mode(verb, raw_input, PreviewSolverMode::SparseInteractive)
}

fn execute_json_with_mode(
    verb: &str,
    raw_input: &str,
    solver_mode: PreviewSolverMode,
) -> (u8, CliOutput) {
    let Some(operation) = operation_for_verb(verb) else {
        return (
            2,
            base_output(
                verb,
                None,
                None,
                None,
                None,
                vec![blocking(
                    "HEADLESS_RUNNER_CLI_UNSUPPORTED_COMMAND",
                    "cli_command",
                    verb,
                    "CLI command must be one of solve, validate-input, run-benchmark, or run-regression",
                )],
            ),
        );
    };

    let input: CliInput = match serde_json::from_str(raw_input) {
        Ok(input) => input,
        Err(error) => {
            return (
                2,
                base_output(
                    verb,
                    Some(operation),
                    None,
                    None,
                    None,
                    vec![blocking(
                        "HEADLESS_RUNNER_CLI_INPUT_JSON_INVALID",
                        "cli_input",
                        "stdin-or-file",
                        // A data error names its kind and position only; its own text
                        // can quote the offending value (Codex review round 3 of #1639).
                        if error.is_data() {
                            format!(
                                "input must be a JSON object with request metadata: {} at line {} column {}",
                                ["unknown variant", "unknown field", "missing field", "invalid type",
                                 "invalid value", "invalid length", "duplicate field"]
                                    .into_iter()
                                    .find(|kind| error.to_string().starts_with(kind))
                                    .unwrap_or("invalid input"),
                                error.line(),
                                error.column()
                            )
                        } else {
                            format!("input must be a JSON object with request metadata: {error}")
                        },
                    )],
                ),
            );
        }
    };

    let request_validation = validate_request(&input.request);
    let mut diagnostics = Vec::new();
    if input.request.operation != operation {
        diagnostics.push(blocking(
            "HEADLESS_RUNNER_CLI_OPERATION_MISMATCH",
            "runner_request",
            &input.request.request_id,
            format!(
                "CLI verb {verb} must match request operation {}",
                operation_token(operation)
            ),
        ));
    }

    match operation {
        RunnerOperation::ValidateInput => {
            let has_blocking =
                request_validation.has_blocking_diagnostics() || has_blocking(&diagnostics);
            (
                if has_blocking { 1 } else { 0 },
                base_output(
                    verb,
                    Some(operation),
                    Some(request_validation),
                    None,
                    None,
                    diagnostics,
                ),
            )
        }
        RunnerOperation::Solve => {
            execute_solve(verb, input, request_validation, diagnostics, solver_mode)
        }
        RunnerOperation::RunBenchmark => execute_suite_verb(
            verb,
            RunnerOperation::RunBenchmark,
            input.benchmark,
            request_validation,
            diagnostics,
        ),
        RunnerOperation::RunRegression => execute_suite_verb(
            verb,
            RunnerOperation::RunRegression,
            input.regression,
            request_validation,
            diagnostics,
        ),
        RunnerOperation::Tbd => unreachable!("TBD is not mapped from a stable CLI verb"),
    }
}

fn execute_suite_verb(
    verb: &str,
    operation: RunnerOperation,
    payload: Option<SuitePayload>,
    request_validation: RunnerValidation,
    mut diagnostics: Vec<Diagnostic>,
) -> (u8, CliOutput) {
    let (payload_field, missing_code) = match operation {
        RunnerOperation::RunBenchmark => ("benchmark", "HEADLESS_RUNNER_BENCHMARK_PAYLOAD_MISSING"),
        RunnerOperation::RunRegression => {
            ("regression", "HEADLESS_RUNNER_REGRESSION_PAYLOAD_MISSING")
        }
        _ => unreachable!("execute_suite_verb only binds run-benchmark and run-regression"),
    };

    let Some(payload) = payload else {
        diagnostics.push(blocking(
            missing_code,
            "runner_operation",
            operation_token(operation),
            format!(
                "{verb} command requires {payload_field}.suite (with optional \
                 {payload_field}.cases fixture_id list) in the schema-first \
                 input JSON"
            ),
        ));
        return (
            1,
            base_output(
                verb,
                Some(operation),
                Some(request_validation),
                None,
                None,
                diagnostics,
            ),
        );
    };

    if request_validation.has_blocking_diagnostics() || has_blocking(&diagnostics) {
        return (
            1,
            base_output(
                verb,
                Some(operation),
                Some(request_validation),
                None,
                None,
                diagnostics,
            ),
        );
    }

    let outcome = match operation {
        RunnerOperation::RunBenchmark => {
            benchmark_binding::run_benchmark_cases(&payload.suite, &payload.cases)
        }
        RunnerOperation::RunRegression => {
            benchmark_binding::run_regression_cases(&payload.suite, &payload.cases)
        }
        _ => unreachable!("execute_suite_verb only binds run-benchmark and run-regression"),
    };
    diagnostics.extend(outcome.diagnostics);

    let exit_code = if has_blocking(&diagnostics) { 1 } else { 0 };
    let mut output = base_output(
        verb,
        Some(operation),
        Some(request_validation),
        None,
        None,
        diagnostics,
    );
    output.suite_run = outcome.report;
    (exit_code, output)
}

fn execute_solve(
    verb: &str,
    input: CliInput,
    request_validation: RunnerValidation,
    mut diagnostics: Vec<Diagnostic>,
    solver_mode: PreviewSolverMode,
) -> (u8, CliOutput) {
    let Some(solve) = input.solve else {
        diagnostics.push(blocking(
            "HEADLESS_RUNNER_SOLVE_PAYLOAD_MISSING",
            "runner_request",
            &input.request.request_id,
            "solve command requires solve.preview_model in the schema-first input JSON",
        ));
        return (
            1,
            base_output(
                verb,
                Some(RunnerOperation::Solve),
                Some(request_validation),
                None,
                None,
                diagnostics,
            ),
        );
    };

    if request_validation.has_blocking_diagnostics() || has_blocking(&diagnostics) {
        return (
            1,
            base_output(
                verb,
                Some(RunnerOperation::Solve),
                Some(request_validation),
                None,
                None,
                diagnostics,
            ),
        );
    }

    let exact_solve_payload = solve.preview_model;
    let _preview_request: LinearStaticPreviewRequest =
        match serde_json::from_value(exact_solve_payload.clone()) {
            Ok(preview_request) => preview_request,
            Err(error) => {
                let error = error.to_string();
                let mut message =
                    format!("solve.preview_model must be a LinearStaticPreviewRequest: {error}");
                // Why: Serde names the unknown key but omits its record. Keep the first
                // parse error and add the same record names the admission check gives.
                if error.starts_with("unknown field `") {
                    let refusal = LinearStaticPreviewRequest::pre_formation_checks_value(exact_solve_payload)
                        .err()
                        .filter(|reason| reason.starts_with("UNKNOWN_MODEL_FIELD: "));
                    if let Some(reason) = refusal {
                        message.push_str(". ");
                        message.push_str(&reason);
                    }
                }
                diagnostics.push(blocking(
                    "HEADLESS_RUNNER_SOLVE_PAYLOAD_INVALID",
                    "runner_request",
                    &input.request.request_id,
                    message,
                ));
                return (
                    1,
                    base_output(
                        verb,
                        Some(RunnerOperation::Solve),
                        Some(request_validation),
                        None,
                        None,
                        diagnostics,
                    ),
                );
            }
        };

    let preview = match run_preview_model_value_without_export_document(
        input.request,
        exact_solve_payload,
        solver_mode,
        input.rule_check_aggregate.as_deref(),
    ) {
        Ok(preview) => preview,
        Err(message) => {
            diagnostics.push(blocking(
                "HEADLESS_RUNNER_SOLVE_EXECUTION_FAILED",
                "solver_mode",
                solver_mode.as_str(),
                message,
            ));
            return (
                1,
                base_output(
                    verb,
                    Some(RunnerOperation::Solve),
                    Some(request_validation),
                    None,
                    None,
                    diagnostics,
                ),
            );
        }
    };
    let result_validation = validate_result(&preview.runner_result);
    let clean = preview.runner_result.job.state == JobStateKind::Completed
        && preview.runner_result.diagnostics.is_empty()
        && !result_validation.has_blocking_diagnostics();
    let exit_code = if clean { 0 } else { 1 };

    (
        exit_code,
        base_output(
            verb,
            Some(RunnerOperation::Solve),
            Some(request_validation),
            Some(result_validation),
            Some(preview),
            diagnostics,
        ),
    )
}

fn base_output(
    verb: &str,
    operation: Option<RunnerOperation>,
    request_validation: Option<RunnerValidation>,
    result_validation: Option<RunnerValidation>,
    preview: Option<open_pipe_stress_headless_runner::PreviewRunnerOutput>,
    diagnostics: Vec<Diagnostic>,
) -> CliOutput {
    let (runner_result, mechanics_envelope) = match preview {
        Some(preview) => (Some(preview.runner_result), preview.mechanics_envelope),
        None => (None, None),
    };

    CliOutput {
        artifact: ARTIFACT,
        schema_version: SCHEMA_VERSION,
        deliverable_id: "DEL-10-05",
        package_id: "PKG-10",
        command: verb.to_string(),
        operation,
        policy: CliPolicy {
            policy_ref: POLICY_REF,
            binary: "openpipestress-runner",
            stdout_default: true,
            explicit_output_path_only: true,
            local_foreground_process: true,
            network_allowed: false,
            telemetry_allowed: false,
            daemon_allowed: false,
            hidden_filesystem_mutation_allowed: false,
            direct_sql_access_allowed: false,
        },
        request_validation,
        result_validation,
        runner_result,
        mechanics_envelope,
        suite_run: None,
        diagnostics,
    }
}

fn operation_for_verb(verb: &str) -> Option<RunnerOperation> {
    match verb {
        "solve" => Some(RunnerOperation::Solve),
        "validate-input" => Some(RunnerOperation::ValidateInput),
        "run-benchmark" => Some(RunnerOperation::RunBenchmark),
        "run-regression" => Some(RunnerOperation::RunRegression),
        _ => None,
    }
}

fn operation_token(operation: RunnerOperation) -> &'static str {
    match operation {
        RunnerOperation::Solve => "solve",
        RunnerOperation::ValidateInput => "validate_input",
        RunnerOperation::RunBenchmark => "run_benchmark",
        RunnerOperation::RunRegression => "run_regression",
        RunnerOperation::Tbd => "TBD",
    }
}

fn blocking(
    code: impl Into<String>,
    ref_type: impl Into<String>,
    ref_id: impl Into<String>,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic::runner_blocking(code, Reference::new(ref_type, ref_id), message)
}

fn has_blocking(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|diagnostic| {
        diagnostic.severity == open_pipe_stress_headless_runner::DiagnosticSeverity::Blocking
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_pipe_stress_headless_runner::{
        PrivacyContext, ProfessionalBoundary, Provenance, RedistributionStatus, TbdDecisions,
    };
    use serde_json::json;

    fn request(operation: RunnerOperation) -> RunnerRequest {
        RunnerRequest {
            request_id: format!("request-{}", operation_token(operation).replace('_', "-")),
            operation,
            operation_ref: Reference::new("api_operation", operation_token(operation)),
            project_ref: Reference::new("project", "invented-project"),
            model_ref: Reference::new("model", "invented-model"),
            unit_system_ref: Reference::new("unit_system", "invented-si"),
            load_basis_refs: vec![Reference::new("load_case", "LC1")],
            input_manifest_ref: Reference::new("audit_manifest", "manifest-1"),
            requested_outputs: vec![
                "result_envelope".to_string(),
                "audit_manifest".to_string(),
                "diagnostics".to_string(),
            ],
            privacy: PrivacyContext::local_first_public_metadata(),
            provenance: Provenance {
                source_name: "invented final CLI fixture".to_string(),
                source_location: "core/runner/headless/src/bin/openpipestress-runner.rs"
                    .to_string(),
                source_license: "project invented".to_string(),
                contributor: "OpenPipeStress".to_string(),
                contributor_certification: "invented non-engineering example".to_string(),
                redistribution_status: RedistributionStatus::InventedNonEngineeringExample,
                review_status: "accepted".to_string(),
            },
            professional_boundary: ProfessionalBoundary::project_default(),
            tbd_decisions: TbdDecisions::d33_local_cli_policy(),
        }
    }

    fn solve_input() -> String {
        let preview_model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/invented_preview_model.json"
        ))
        .expect("invented preview fixture must parse");
        json!({
            "request": request(RunnerOperation::Solve),
            "solve": {
                "preview_model": {
                    "model": preview_model,
                    "materials": []
                }
            }
        })
        .to_string()
    }

    #[test]
    fn solver_mode_cli_is_closed_solve_only_and_defaults_to_sparse() {
        let parse = |args: &[&str]| parse_args(args.iter().map(|arg| arg.to_string()));
        assert_eq!(
            parse(&["solve"]).unwrap().solver_mode,
            PreviewSolverMode::SparseInteractive
        );
        for mode in ["sparse_interactive", "dense_scrutiny"] {
            assert_eq!(
                parse(&["solve", "--solver-mode", mode])
                    .unwrap()
                    .solver_mode
                    .as_str(),
                mode
            );
        }
        for args in [
            vec!["solve", "--solver-mode"],
            vec!["solve", "--solver-mode", "dense"],
            vec!["solve", "--solver-mode", ""],
            vec![
                "solve",
                "--solver-mode",
                "dense_scrutiny",
                "--solver-mode",
                "sparse_interactive",
            ],
            vec!["validate-input", "--solver-mode", "sparse_interactive"],
            vec!["run-benchmark", "--solver-mode", "dense_scrutiny"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn explicit_cli_modes_execute_and_bind_actual_source_invocations() {
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            // B4/D1 (b): source blocks remain only on the exact route's composites
            // (B7b: the current pressure-source-1 request, 0.9.0/v3).
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/product_preview/pressure_source/physics_source/n05.request.json");
            let payload: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let raw = json!({"request":request(RunnerOperation::Solve),"solve":{"preview_model":payload},"rule_check_aggregate":"USER_RULE_CHECKED"}).to_string();
            let args = parse_args([
                "solve".to_string(),
                "--solver-mode".to_string(),
                mode.as_str().to_string(),
            ])
            .unwrap();
            let (code, output) = execute_json_with_mode(&args.verb, &raw, args.solver_mode);
            assert_eq!(code, 0, "{output:#?}");
            let source = serde_json::to_value(output.mechanics_envelope.as_ref().unwrap()).unwrap();
            let invocation = json!({"request":payload,"solver_mode":mode.as_str()});
            assert!(open_pipe_stress_result_export::physics_source::validate(
                &source,
                Some(&invocation)
            )
            .unwrap());
            assert_eq!(
                source["source_block_recovery"]["body"]["invocation"]["value"],
                open_pipe_stress_result_export::source_blocks::domain_hash(
                    "source_blocks_invocation_v1",
                    &invocation
                )
                .unwrap()
            );
            assert_eq!(source["status"]["rule_check"], "RULE_INPUTS_INCOMPLETE");
            assert!(output
                .runner_result
                .as_ref()
                .unwrap()
                .analysis_status
                .contains(&open_pipe_stress_headless_runner::AnalysisStatus::UserRuleChecked));
            if mode == PreviewSolverMode::SparseInteractive {
                let (default_code, default_output) = execute_json("solve", &raw);
                assert_eq!(default_code, code);
                assert_eq!(
                    serde_json::to_value(default_output).unwrap(),
                    serde_json::to_value(&output).unwrap()
                );
            }
            if let Ok(dir) = std::env::var("HEADLESS_SOURCE_BLOCK_OUTPUT_DIR") {
                let dir = std::path::Path::new(&dir);
                std::fs::create_dir_all(dir).unwrap();
                std::fs::write(
                    dir.join(format!("cli-n05-{}.input.json", mode.as_str())),
                    &raw,
                )
                .unwrap();
                std::fs::write(
                    dir.join(format!("cli-n05-{}.output.json", mode.as_str())),
                    serde_json::to_vec_pretty(&output).unwrap(),
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn original_legacy_nonzero_pressure_fixture_is_not_a_current_cli_solve() {
        let (code, output) = execute_json("solve", &solve_input());
        assert_eq!(code, 1);
        let raw = output.mechanics_envelope.unwrap();
        assert_eq!(raw.status.mechanics, "MODEL_INCOMPLETE");
        assert!(raw.results.is_empty());
    }

    /// U3 (D-2 A1): a model declaring the retired 1.0.0/legacy_pressure_v1 contract
    /// is refused by a CLI solve in both modes, with PRESSURE_MODEL_REAUTHOR_REQUIRED.
    #[test]
    fn retired_legacy_pressure_label_is_refused_by_a_cli_solve() {
        let mut preview_model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/pressure_source/physics_source/n05.request.json"
        ))
        .expect("exact fixture must parse");
        preview_model["model"]["pressure_contract"] =
            json!({"version": "1.0.0", "mode": "legacy_pressure_v1"});
        for case in preview_model["model"]["load_cases"].as_array_mut().unwrap() {
            case.as_object_mut().unwrap().remove("pressure_regions");
        }
        let input = json!({
            "request": request(RunnerOperation::Solve),
            "solve": {"preview_model": preview_model}
        })
        .to_string();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let (code, output) = execute_json_with_mode("solve", &input, mode);
            assert_eq!(code, 1, "{mode:?}");
            let raw = output.mechanics_envelope.unwrap();
            assert_eq!(raw.status.mechanics, "MODEL_INCOMPLETE");
            assert!(raw.results.is_empty());
            assert!(raw.diagnostics.iter().any(|d| d.code == "PRESSURE_MODEL_REAUTHOR_REQUIRED"
                && d.affected_refs == ["pressure_contract"]));
        }
    }

    /// U3 (D-2 A1; RV127 N-6): a zero-valued legacy pressure primitive in a 0.1.0
    /// document is refused by a CLI solve in both modes.
    #[test]
    fn zero_legacy_pressure_primitive_is_refused_by_a_cli_solve() {
        let mut model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/numerical_sensitive_torsion_model.json"
        ))
        .expect("pressure-free fixture must parse");
        model["load_cases"][0]["primitive_loads"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": "load:zero-pressure", "category": "pressure",
                "target": {"type": "element", "pipe": "pipe"}, "direction": "global_x",
                "dimension": "pressure", "magnitude": {"value": 0.0, "unit": "Pa"},
                "provenance": "retired_legacy_zero_pressure"}));
        let input = json!({
            "request": request(RunnerOperation::Solve),
            "solve": {"preview_model": {"model": model, "materials": []}}
        })
        .to_string();
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let (code, output) = execute_json_with_mode("solve", &input, mode);
            assert_eq!(code, 1, "{mode:?}");
            let raw = output.mechanics_envelope.unwrap();
            assert_eq!(raw.status.mechanics, "MODEL_INCOMPLETE");
            assert!(raw.results.is_empty());
            assert!(raw.diagnostics.iter().any(|d| d.code == "PRESSURE_MODEL_REAUTHOR_REQUIRED"
                && d.affected_refs == ["case", "load:zero-pressure"]));
        }
    }

    #[test]
    fn stable_verbs_map_to_runner_operations() {
        assert_eq!(operation_for_verb("solve"), Some(RunnerOperation::Solve));
        assert_eq!(
            operation_for_verb("validate-input"),
            Some(RunnerOperation::ValidateInput)
        );
        assert_eq!(
            operation_for_verb("run-benchmark"),
            Some(RunnerOperation::RunBenchmark)
        );
        assert_eq!(
            operation_for_verb("run-regression"),
            Some(RunnerOperation::RunRegression)
        );
        assert_eq!(operation_for_verb("preview"), None);
    }

    #[test]
    fn validate_input_accepts_d33_policy_request() {
        let raw = json!({ "request": request(RunnerOperation::ValidateInput) }).to_string();
        let (code, output) = execute_json("validate-input", &raw);
        assert_eq!(code, 0);
        assert!(output
            .request_validation
            .expect("validation should be present")
            .diagnostics
            .is_empty());
        assert!(output.diagnostics.is_empty());
    }

    #[test]
    fn solve_runs_invented_preview_model_with_stdout_json_contract() {
        // The former shared preview fixture contains legacy nonzero pressure;
        // this stdout-contract purpose uses an actual supported current model.
        let mut input: Value = serde_json::from_str(&solve_input()).unwrap();
        input["solve"]["preview_model"]["model"] = serde_json::from_str(include_str!(
            "../../../../fixtures/model_operations/precision_connected_ui_model.json"
        ))
        .unwrap();
        let (code, output) = execute_json("solve", &input.to_string());
        assert_eq!(code, 0, "{output:#?}");
        assert_eq!(output.command, "solve");
        assert_eq!(output.operation, Some(RunnerOperation::Solve));
        assert_eq!(output.policy.policy_ref, "DEC-065");
        assert!(output.runner_result.is_some());
        assert!(output.mechanics_envelope.is_some());
        assert!(output.diagnostics.is_empty());
    }

    #[test]
    fn the_streamed_reply_is_the_pretty_string_and_a_newline_on_a_stream_and_a_file() {
        let mut input: Value = serde_json::from_str(&solve_input()).unwrap();
        input["solve"]["preview_model"]["model"] = serde_json::from_str(include_str!(
            "../../../../fixtures/model_operations/precision_connected_ui_model.json"
        ))
        .unwrap();
        let (_, output) = execute_json("solve", &input.to_string());
        let reply = serde_json::to_value(&output).unwrap();
        let expected = format!("{}\n", serde_json::to_string_pretty(&reply).unwrap());
        let mut streamed = Vec::new();
        write_reply(&mut streamed, &reply).unwrap();
        assert_eq!(streamed, expected.as_bytes());
        let path = std::env::temp_dir().join(format!("openpipestress-runner-reply-{}.json", std::process::id()));
        std::fs::write(&path, "a longer previous file that the reply must replace whole\n".repeat(100_000)).unwrap();
        write_reply_file(path.to_str().unwrap(), &reply).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), expected.as_bytes());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn solve_blocks_missing_payload_without_running_solver() {
        let raw = json!({ "request": request(RunnerOperation::Solve) }).to_string();
        let (code, output) = execute_json("solve", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_SOLVE_PAYLOAD_MISSING"));
        assert!(output.runner_result.is_none());
    }

    #[test]
    fn run_benchmark_blocks_missing_payload_without_executing_cases() {
        let raw = json!({ "request": request(RunnerOperation::RunBenchmark) }).to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_BENCHMARK_PAYLOAD_MISSING"));
        assert!(output.suite_run.is_none());
    }

    #[test]
    fn run_regression_blocks_missing_payload_without_executing_cases() {
        let raw = json!({ "request": request(RunnerOperation::RunRegression) }).to_string();
        let (code, output) = execute_json("run-regression", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_REGRESSION_PAYLOAD_MISSING"));
        assert!(output.suite_run.is_none());
    }

    #[test]
    fn run_benchmark_executes_named_mechanics_case_and_matches_recorded_values() {
        let raw = json!({
            "request": request(RunnerOperation::RunBenchmark),
            "benchmark": {
                "suite": "mechanics",
                "cases": ["MECH-TP-PHYS-004-LOAD-TO-RESULTANT"]
            }
        })
        .to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        assert_eq!(code, 0, "{output:#?}");
        let report = output.suite_run.expect("suite run report present");
        assert_eq!(report.suite, "mechanics");
        assert_eq!(report.requested_case_count, 1);
        assert_eq!(report.executed_and_matched, 1);
        assert!(!report.whole_suite_default_applied);
        let case = &report.cases[0];
        assert_eq!(case.fixture_id, "MECH-TP-PHYS-004-LOAD-TO-RESULTANT");
        assert_eq!(case.encoded_predicate_result, Some(true));
        assert!(case
            .values
            .iter()
            .all(|value| value.within_recorded_basis == Some(true) && value.observed.is_some()));
        assert!(output.diagnostics.is_empty());
    }

    #[test]
    fn run_benchmark_whole_suite_default_reports_every_case_without_silent_skips() {
        let raw = json!({
            "request": request(RunnerOperation::RunBenchmark),
            "benchmark": { "suite": "stress" }
        })
        .to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        // Fail-closed cases (no reusable public observed-value surface) make
        // the whole-suite default exit blocking, never silently partial.
        assert_eq!(code, 1);
        let report = output.suite_run.expect("suite run report present");
        assert!(report.whole_suite_default_applied);
        // W-20 adds the pressure family, which fails closed here (its
        // comparison is the suite's own relative check; see benchmark_binding).
        assert_eq!(report.requested_case_count, 15);
        assert_eq!(report.cases.len(), 15);
        assert_eq!(report.executed_and_matched, 11);
        assert_eq!(report.executed_and_mismatched, 0);
        assert_eq!(report.blocked, 4);
        assert_eq!(
            report.executed_and_matched + report.executed_and_mismatched + report.blocked,
            report.requested_case_count
        );
        assert!(output.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "HEADLESS_RUNNER_BENCHMARK_CASE_COMPARISON_BASIS_NOT_REUSABLE"
        }));
    }

    #[test]
    fn run_benchmark_multi_case_stress_run_matches_recorded_values() {
        let raw = json!({
            "request": request(RunnerOperation::RunBenchmark),
            "benchmark": {
                "suite": "stress",
                "cases": [
                    "STRESS-AXIAL-NORMAL-ORIGINAL",
                    "STRESS-RANGE-MECHANICS-ORIGINAL",
                    "STRESS-TP-PMM-P3-MILLTOL-EFFECTIVE-WALL-STRESS"
                ]
            }
        })
        .to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        assert_eq!(code, 0, "{output:#?}");
        let report = output.suite_run.expect("suite run report present");
        assert_eq!(report.requested_case_count, 3);
        assert_eq!(report.executed_and_matched, 3);
        assert!(output.diagnostics.is_empty());
    }

    #[test]
    fn run_benchmark_unknown_case_blocks_with_structured_diagnostic() {
        let raw = json!({
            "request": request(RunnerOperation::RunBenchmark),
            "benchmark": {
                "suite": "mechanics",
                "cases": ["MECH-DOES-NOT-EXIST"]
            }
        })
        .to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_BENCHMARK_CASE_UNKNOWN"));
        let report = output.suite_run.expect("suite run report present");
        assert_eq!(report.blocked, 1);
        assert_eq!(report.cases[0].fixture_id, "MECH-DOES-NOT-EXIST");
    }

    #[test]
    fn run_benchmark_rejects_unsupported_suite_names() {
        let raw = json!({
            "request": request(RunnerOperation::RunBenchmark),
            "benchmark": { "suite": "nonlinear" }
        })
        .to_string();
        let (code, output) = execute_json("run-benchmark", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_BENCHMARK_SUITE_UNSUPPORTED"));
        assert!(output.suite_run.is_none());
    }

    #[test]
    fn run_regression_executes_full_nonlinear_inventory_and_matches() {
        let raw = json!({
            "request": request(RunnerOperation::RunRegression),
            "regression": { "suite": "nonlinear" }
        })
        .to_string();
        let (code, output) = execute_json("run-regression", &raw);
        assert_eq!(code, 0, "{output:#?}");
        let report = output.suite_run.expect("suite run report present");
        assert_eq!(report.suite, "nonlinear");
        assert!(report.whole_suite_default_applied);
        assert_eq!(report.requested_case_count, 5);
        assert_eq!(report.executed_and_matched, 5);
        assert!(report.cases.iter().all(|case| {
            case.encoded_predicate_result == Some(true) && case.regression_detail.is_some()
        }));
        assert!(output.diagnostics.is_empty());
    }

    #[test]
    fn run_regression_named_case_reports_recorded_and_observed_outcome() {
        let raw = json!({
            "request": request(RunnerOperation::RunRegression),
            "regression": {
                "suite": "nonlinear",
                "cases": ["NL-NONCONVERGENCE-LIMIT-ORIGINAL"]
            }
        })
        .to_string();
        let (code, output) = execute_json("run-regression", &raw);
        assert_eq!(code, 0, "{output:#?}");
        let report = output.suite_run.expect("suite run report present");
        assert_eq!(report.executed_and_matched, 1);
        let detail = report.cases[0]
            .regression_detail
            .as_ref()
            .expect("regression detail present");
        assert_eq!(detail.observed_converged, Some(false));
        assert_eq!(detail.recorded_converged, false);
        assert!(!detail.observed_diagnostic_codes.is_empty());
    }

    #[test]
    fn run_regression_rejects_benchmark_suites() {
        let raw = json!({
            "request": request(RunnerOperation::RunRegression),
            "regression": { "suite": "mechanics" }
        })
        .to_string();
        let (code, output) = execute_json("run-regression", &raw);
        assert_eq!(code, 1);
        assert!(output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "HEADLESS_RUNNER_REGRESSION_SUITE_UNSUPPORTED"));
    }
}
