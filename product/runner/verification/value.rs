use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, LinearStaticPreviewRequest, PreviewSolverMode,
};

fn main() {
    let mode = std::env::args()
        .nth(1)
        .map_or(PreviewSolverMode::SparseInteractive, |name| {
            PreviewSolverMode::from_wire(&name).unwrap()
        });
    let request: serde_json::Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let check = LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
        .map(|report| (report.before_formation, report.load_generation));
    let solve = run_linear_static_preview_value_with_mode(request, mode);
    serde_json::to_writer(std::io::stdout(), &(check, solve)).unwrap();
}
