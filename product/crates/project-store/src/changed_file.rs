//! Notice when another program has changed the project file, or is still changing it.
use crate::ProjectError;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// What the file system says of a file when SWBPIPE last read or wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    file: (u64, u64),
    bytes: u64,
    modified: (i64, i64),
}

impl Seen {
    #[cfg(unix)]
    pub(crate) fn of(metadata: &fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self {
            file: (metadata.dev(), metadata.ino()),
            bytes: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        }
    }

    pub(crate) fn at(path: &Path) -> io::Result<Self> {
        fs::metadata(path).map(|metadata| Self::of(&metadata))
    }

    pub(crate) fn same_file(&self, other: &Self) -> bool {
        self.file == other.file
    }
}

/// How the file at its place compares with the one SWBPIPE knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Now {
    Unchanged,
    /// The same file holds other bytes. What SWBPIPE has open may be damaged.
    Rewritten,
    /// Another file has taken the place. The one SWBPIPE has open is whole.
    Replaced,
    Absent,
}

pub(crate) fn compare(path: &Path, seen: &Seen) -> io::Result<Now> {
    Ok(match Seen::at(path) {
        Ok(found) if found == *seen => Now::Unchanged,
        Ok(found) if found.same_file(seen) => Now::Rewritten,
        Ok(_) => Now::Replaced,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Now::Absent,
        Err(error) => return Err(error),
    })
}

/// SQLite would apply one of these to whatever file has the name beside it.
fn unfinished(path: &Path) -> io::Result<Option<PathBuf>> {
    for ending in ["-journal", "-wal"] {
        let mut name = path.as_os_str().to_owned();
        name.push(ending);
        let beside = PathBuf::from(name);
        match fs::symlink_metadata(&beside) {
            Ok(found) if found.is_file() && found.len() == 0 => {}
            Ok(_) => return Ok(Some(beside)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

/// Refuse a name that another program's unfinished change would be applied to.
pub(crate) fn settled(path: &Path) -> io::Result<()> {
    match unfinished(path)? {
        None => Ok(()),
        Some(beside) => Err(io::Error::other(format!(
            "Another program left an unfinished change in {} beside this file. Close that \
             program, or choose another name.",
            beside.file_name().unwrap_or_default().to_string_lossy()
        ))),
    }
}

/// The person chose this name knowing the file as SWBPIPE last saw it.
pub(crate) fn may_replace(path: &Path, known: &Path, seen: &Seen) -> Result<(), ProjectError> {
    let same_place = match (fs::canonicalize(path), fs::canonicalize(known)) {
        (Ok(chosen), Ok(known)) => chosen == known,
        _ => path == known,
    };
    let chosen = Seen::at(path).ok();
    let same = same_place || chosen.as_ref().is_some_and(|found| found.same_file(seen));
    if same && chosen.is_some_and(|found| found != *seen) {
        return Err(ProjectError::Changed);
    }
    Ok(())
}
