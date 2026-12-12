// Linked against the same unmodified crate as openpipestress-runner.
// headless_preview_runner takes a model and always sets materials to [].
use open_pipe_stress_product_physics::{
    run_linear_static_preview_with_mode, LinearStaticPreviewRequest, PreviewSolverMode,
};
#[allow(dead_code)]
mod number;

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = PreviewSolverMode::from_wire(&args.next().unwrap()).unwrap();
    let request: LinearStaticPreviewRequest = if let Some(bits) = args.next() {
        let wire = serde_json::from_reader(std::io::stdin()).unwrap();
        let r: LinearStaticPreviewRequest = number::read(wire).unwrap();
        // Independently check the actual f64 supplied to the solver.
        let value = match args.next().unwrap().as_str() {
            "seismic_component_weight" => r.model.load_cases[1].equivalent_static.as_ref()
                .unwrap().seismic.as_ref().unwrap().g_factor_y.as_ref().unwrap().value,
            "w16_exact_combinations" => r.model.combinations[0].terms[1].factor,
            "w16_imposed_motion" => r.model.load_cases[0].primitive_loads[0].magnitude.value,
            _ => panic!("unknown typed-only input"),
        };
        assert_eq!(format!("{:016x}", value.to_bits()), bits);
        assert!(!value.is_finite());
        r
    } else {
        serde_json::from_reader(std::io::stdin()).unwrap()
    };
    let out = run_linear_static_preview_with_mode(request, mode);
    serde_json::to_writer(std::io::stdout(), &out).unwrap();
}
