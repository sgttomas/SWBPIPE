//! Notice when another program has changed the project file, or is still changing it.
use std::{
    fs::{self, File},
    io,
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    sync::Arc,
};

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

    pub(crate) fn at(path: &Path) -> io::Result<Option<Self>> {
        match fs::metadata(path) {
            Ok(metadata) => Ok(Some(Self::of(&metadata))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

// Why: The file is held open, so a move cannot hide that another program wrote to it.
#[derive(Debug)]
pub(crate) struct Origin {
    pub(crate) path: PathBuf,
    pub(crate) watch: Arc<Watch>,
}

// Why: The SQLite file and its store must check the same descriptor even if the path changes.
#[derive(Debug)]
pub(crate) struct Watch {
    file: File,
    seen: Seen,
    head: Head,
}

// Why: SQLite counts its changes to a file here, whatever time the file is given afterwards.
type Head = [u8; 100];

fn head(file: &File) -> io::Result<Head> {
    let mut head = [0; 100];
    let mut read = 0;
    while read < head.len() {
        match file.read_at(&mut head[read..], read as u64)? {
            0 => break,
            count => read += count,
        }
    }
    Ok(head)
}

impl Watch {
    pub(crate) fn rewritten(&self) -> io::Result<bool> {
        Ok(Seen::of(&self.file.metadata()?) != self.seen || head(&self.file)? != self.head)
    }
}

impl Origin {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let seen = Seen::of(&file.metadata()?);
        let head = head(&file)?;
        Ok(Self {
            path: path.to_owned(),
            watch: Arc::new(Watch { file, seen, head }),
        })
    }

    pub(crate) fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            path: self.path.clone(),
            watch: Arc::new(Watch {
                file: self.watch.file.try_clone()?,
                seen: self.watch.seen.clone(),
                head: self.watch.head,
            }),
        })
    }

    pub(crate) fn rewritten(&self) -> io::Result<bool> {
        self.watch.rewritten()
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.watch.seen.bytes
    }

    pub(crate) fn in_place(&self) -> io::Result<bool> {
        Ok(Seen::at(&self.path)?.as_ref() == Some(&self.watch.seen) && !self.rewritten()?)
    }

    pub(crate) fn same_file(&self, chosen: Option<&Seen>) -> bool {
        chosen.is_some_and(|chosen| chosen.file == self.watch.seen.file)
    }

    pub(crate) fn may_replace(&self, chosen: Option<&Seen>) -> io::Result<bool> {
        let Some(chosen) = chosen else {
            return Ok(true);
        };
        // Why: Two spellings of one name, or two names of one file, lead to the same file.
        let there = Seen::at(&self.path)?.is_some_and(|there| there.file == chosen.file);
        let ours = there || chosen.file == self.watch.seen.file;
        Ok(!ours || (*chosen == self.watch.seen && !self.rewritten()?))
    }
}

// Why: SQLite applies one of these to whatever file has the name beside it.
fn unfinished(path: &Path) -> io::Result<Option<PathBuf>> {
    // Why: SQLite looks beside the file a link leads to, not beside the link.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let places = [path, &target].map(|place| ["-journal", "-wal"].map(|ending| (place, ending)));
    for (place, ending) in places.into_iter().flatten() {
        let mut name = place.as_os_str().to_owned();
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
