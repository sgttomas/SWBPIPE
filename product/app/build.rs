use std::{collections::BTreeMap, env, fs, path::PathBuf};

const CARGO_OUTPUT: &str = "OUT_DIR";
const ASSETS: [(&str, &str); 2] = [
    ("operations/declarations", "operations.json"),
    ("results/kinds", "kinds.json"),
];

fn main() {
    // Why: Neither half of a new service has a compiler input entry until discovery runs again.
    println!("cargo:rerun-if-changed=src/services");
    println!("cargo:rerun-if-changed=services");
    let output = PathBuf::from(env::var_os(CARGO_OUTPUT).unwrap());
    let crates = PathBuf::from("../crates");
    for (folder, asset) in ASSETS {
        let directory = crates.join(folder);
        let directory = directory.to_str().unwrap();
        // Why: Cargo must notice additions and removals as well as changes to the existing files.
        println!("cargo:rerun-if-changed={directory}");
        let mut texts = BTreeMap::new();
        for item in glob::glob(&format!("{directory}/*.json")).unwrap() {
            let path = item.unwrap();
            assert!(path.symlink_metadata().unwrap().is_file());
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            texts.insert(name, fs::read_to_string(path).unwrap());
        }
        fs::write(output.join(asset), serde_json::to_vec(&texts).unwrap()).unwrap();
    }
    tauri_build::build()
}
