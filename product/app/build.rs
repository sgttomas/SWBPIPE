use std::{collections::BTreeMap, env, fs, path::PathBuf};

const CARGO_OUTPUT: &str = "OUT_DIR";
const ASSET: &str = "operations.json";

fn main() {
    // Why: Neither half of a new service has a compiler input entry until discovery runs again.
    println!("cargo:rerun-if-changed=src/services");
    println!("cargo:rerun-if-changed=services");
    // Why: Cargo must notice additions and removals as well as changes to the existing files.
    println!("cargo:rerun-if-changed=../crates/operations/declarations");
    let mut operations = BTreeMap::new();
    for item in glob::glob("../crates/operations/declarations/*.json").unwrap() {
        let path = item.unwrap();
        assert!(path.symlink_metadata().unwrap().is_file());
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        operations.insert(name, fs::read_to_string(path).unwrap());
    }
    let output = PathBuf::from(env::var_os(CARGO_OUTPUT).unwrap()).join(ASSET);
    fs::write(output, serde_json::to_vec(&operations).unwrap()).unwrap();
    tauri_build::build()
}
