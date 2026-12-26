//! A kind of result declared never negative is so in every case and combination solved,
//! where a case is taken away or has a negative factor too.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[path = "common/current_model.rs"]
mod current_model;

const TWO_CASES: &str = include_str!("../../../../fixtures/product_preview/w1_controls/multicase-sparse_interactive.request.json");
const PROV: &str = "invented input; not library, catalog, manufacturer or code-rule data";

fn declared() -> BTreeMap<String, bool> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../results/kinds");
    let read = |path: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap()).unwrap();
    let files = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let files = files.filter(|path| path.extension().is_some_and(|extension| extension == "json"));
    files.map(|path| read(&path)).map(|kind| (kind["kind"].as_str().unwrap().to_string(), kind["negative"] == "never")).collect()
}

fn request() -> Value {
    let mut wire = current_model::reauthor_request(serde_json::from_str(TWO_CASES).unwrap());
    let model = &mut wire["model"];
    let [first, second] = [0, 1].map(|index| model["load_cases"][index]["id"].as_str().unwrap().to_string());
    let terms = json!([{"load_case": first, "factor": 1.0}, {"load_case": second, "factor": -2.0}]);
    let alone = json!([{"load_case": second, "factor": -1.5}]);
    model["combinations"] = json!([
        {"id": "comb:minus", "basis": "mechanics", "terms": terms, "provenance": PROV},
        {"id": "comb:negative", "basis": "mechanics", "terms": alone, "provenance": PROV},
        {"id": "comb:absolute", "basis": "absolute_sum", "terms": terms, "provenance": PROV},
        {"id": "comb:srss", "basis": "srss", "terms": terms, "provenance": PROV},
        {"id": "comb:difference", "basis": "result_state_subtraction", "minuend_id": first, "subtrahend_id": second, "provenance": PROV},
        {"id": "comb:envelope", "basis": "range_envelope", "operand_ids": [first, second], "mode": "max_abs", "provenance": PROV},
    ]);
    wire
}

#[test]
fn a_kind_that_can_never_be_negative_is_not_in_any_combination() {
    let declared = declared();
    let magnitudes = ["displacement_magnitude", "support_reaction_force_magnitude_v2", "support_reaction_moment_magnitude_v2"];
    assert!(magnitudes.iter().all(|kind| declared[*kind]));
    for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
        let solved = serde_json::to_value(run_linear_static_preview_value_with_mode(request(), mode).unwrap()).unwrap();
        assert_eq!(solved["status"]["mechanics"], "MECHANICS_SOLVED");
        let mut above: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut signed_below = BTreeSet::new();
        for row in solved["results"].as_array().unwrap() {
            let (kind, value) = (row["kind"].as_str().unwrap(), row["value"].as_f64().unwrap());
            let on = row["basis_ref"]["ref_id"].as_str().unwrap_or_default();
            if declared.get(kind) == Some(&true) {
                assert!(value >= 0.0, "{mode:?}: {} is {value}", row["id"]);
                if value > 0.0 {
                    above.entry(on).or_default().insert(kind);
                }
            } else if value < 0.0 {
                signed_below.insert(on);
            }
        }
        for on in ["comb:minus", "comb:negative", "comb:absolute", "comb:srss", "comb:difference", "comb:envelope"] {
            for kind in magnitudes {
                assert!(above.get(on).is_some_and(|kinds| kinds.contains(kind)), "{mode:?}: no {kind} above zero on {on}");
            }
        }
        // Why: The signed parts of the same combinations do go below zero, so the test can tell.
        for on in ["comb:minus", "comb:negative", "comb:difference"] {
            assert!(signed_below.contains(on), "{mode:?}: nothing is below zero on {on}");
        }
    }
}
