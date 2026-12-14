use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, LinearStaticPreviewRequest, PreviewSolverMode,
};
use std::io::{self, BufRead, Write};

mod number;

fn line(value: impl serde::Serialize) {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value).unwrap();
    writeln!(out).unwrap();
}

fn main() {
    for input in io::stdin().lock().lines() {
        let (entry, mode, request): (String, String, serde_json::Value) =
            serde_json::from_str(&input.unwrap()).unwrap();
        let mode = PreviewSolverMode::from_wire(&mode).unwrap();
        if entry == "raw" {
            let typed: LinearStaticPreviewRequest = number::read(request).unwrap();
            line(
                open_pipe_stress_product_physics::run_linear_static_preview_with_mode(typed, mode),
            );
            continue;
        }
        #[cfg(observe)]
        if entry == "typed" {
            use open_pipe_stress_product_physics::run_linear_static_preview_with_mode;
            let typed: LinearStaticPreviewRequest = number::read(request).unwrap();
            let checks = LinearStaticPreviewRequest::after_parse(typed.clone())
                .map(|c| (c.before_formation, c.load_generation));
            line(checks);
            line(run_linear_static_preview_with_mode(typed, mode));
            line(open_pipe_stress_product_physics::take_stages());
            continue;
        }
        let checks = LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
            .map(|c| (c.before_formation, c.load_generation));
        line(checks);
        if entry == "check" {
            continue;
        }
        if entry == "full" {
            line(run_linear_static_preview_value_with_mode(request, mode));
            continue;
        }
        assert_eq!(entry, "value");
        let result = run_linear_static_preview_value_with_mode(request, mode);
        line(result.map(|e| (e.status.mechanics, e.results.len(), e.diagnostics)));
        #[cfg(observe)]
        line(open_pipe_stress_product_physics::take_stages());
    }
}
