//! Keep the original JSON text until the native readers have checked every source token.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Files = BTreeMap<PathBuf, String>;

pub fn read(folder: &Path) -> Result<Files, String> {
    let entries = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
    collect(entries.map(|entry| entry.map(|file| file.path())))
}

pub(crate) fn collect(
    paths: impl IntoIterator<Item = std::io::Result<PathBuf>>,
) -> Result<Files, String> {
    let mut files = Files::new();
    for entry in paths {
        let path = entry.map_err(|e| e.to_string())?;
        if path.file_name().is_some_and(|n| n == ".DS_Store") {
            continue;
        }
        if !path.is_file() || path.is_symlink() || path.extension().is_none_or(|v| v != "json") {
            return Err(format!("Unexpected capability input {}", path.display()));
        }
        files.insert(
            path.clone(),
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?,
        );
    }
    Ok(files)
}
