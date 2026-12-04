//! What V-K's checkout guard keeps (T3 D1 §4.10; plan §10.6), from the deleted `feature_guard.rs`: CI's
//! cargo command passes no features, and no V-K source names a path under the execution tree, which the
//! CI checkout omits. The guard's checks of `frame_kernel`'s `mutation-controls` feature and V-K's
//! `seeded-faults` left with those features and the retained kernel method (R-1).
use piping_numerical_robustness::cases::crate_dir;
use std::path::PathBuf;

fn piping_root() -> PathBuf {
    crate_dir().join("../../..").canonicalize().unwrap()
}

#[test]
fn ci_passes_no_cargo_features() {
    let text =
        std::fs::read_to_string(piping_root().join("tools/release/check_release_readiness.py"))
            .unwrap();
    assert!(text.contains("\"--offline\""));
    assert!(!text.contains("--features") && !text.contains("--all-features"));
}

#[test]
fn no_vr_source_names_the_execution_tree() {
    let needle = format!("{}/", ["execu", "tion"].concat());
    for dir in ["src", "tests", "examples"] {
        let base = crate_dir().join(dir);
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for e in entries {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                assert!(!text.contains(&needle), "{}", p.display());
            }
        }
    }
}
