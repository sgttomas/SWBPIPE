use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode, PreviewSolverMode,
};
use serde_json::{json, Value};

pub fn companion(mut request: Value, torsion: bool) -> Value {
    for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
        for envelope in [
            run_linear_static_preview_value_with_mode(request.clone(), mode).unwrap(),
            run_linear_static_preview_with_mode(serde_json::from_value(request.clone()).unwrap(), mode),
        ] {
            assert_eq!(envelope.status.mechanics, "MODEL_INCOMPLETE");
            assert!(envelope.results.is_empty());
            assert!(envelope.diagnostics.iter().any(|d| d.severity == "blocking"
                && d.code == "EXACT_PRESSURE_MATERIAL_INVALID"), "{:?}", envelope.diagnostics);
        }
    }
    for material in request["model"]["materials"].as_array_mut().unwrap() {
        let pair = if material.get("temperature_points").is_some() {
            &mut material["temperature_points"][0]
        } else {
            material
        };
        if torsion {
            pair["elastic_modulus"]["value"] = json!(2.5 * pair["shear_modulus"]["value"].as_f64().unwrap());
        } else {
            // Why: the bending case keeps EI. G/E = 2^52 still gives a distinguishable ratio above -1.
            pair["shear_modulus"]["value"] = json!(2.0_f64.powi(52) * pair["elastic_modulus"]["value"].as_f64().unwrap());
        }
    }
    request
}
