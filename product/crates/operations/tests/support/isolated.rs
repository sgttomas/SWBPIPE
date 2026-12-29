//! Supply the linked expansion pairs alongside an otherwise isolated test catalogue.
use std::{fs, path::PathBuf};

pub fn expansions() -> impl Iterator<Item = (PathBuf, String)> {
    let directory = if std::env::var_os("SWBPIPE_EXPECTED_OPERATIONS").is_some() {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("declarations")
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("declarations")
    };
    fs::read_dir(directory).unwrap().filter_map(|file| {
        let file = file.unwrap();
        if file.file_name() == ".DS_Store" {
            return None;
        }
        let raw = fs::read_to_string(file.path()).unwrap();
        let spec: serde_json::Value = serde_json::from_str(&raw).unwrap();
        (spec["effect"]["action"] == "expand").then(|| (file.file_name().into(), raw))
    })
}
