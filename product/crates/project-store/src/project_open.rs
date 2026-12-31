//! Open a project without reading its results or copying the file.
use crate::{
    FileError,
    changed_file::{self, Origin},
    digests::Stream,
    format,
    memory::{self, Lease, Memory, Weight},
    model_document_file,
    model_document_shape::FileModel,
    results_read::Piece,
};
use rusqlite::{Connection, OptionalExtension, ToSql};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap, HashSet},
    fmt, fs,
    io::{self, Read},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use swbpipe_model_records::{document_validator::DocumentDiagnostic, model::Model};

#[derive(Debug)]
pub enum ProjectError {
    Read(io::Error),
    File(FileError),
    Invalid(Vec<DocumentDiagnostic>),
    /// The file is a database, but not a SWBPIPE project.
    Foreign,
    Empty,
    /// The file starts like neither a project nor a model.
    Unknown,
    Newer {
        found: i32,
    },
    Damaged(String),
    /// Another program changed the file at the chosen place.
    Changed,
    /// Another program wrote over the file the project is read from.
    Rewritten,
    Memory {
        what: String,
        bytes: u64,
        reason: String,
    },
    /// The history keeps what it has recorded.
    Fixed(String),
    /// The model a solve used is not the model of the state it names.
    Mismatch {
        solved: String,
        state: String,
    },
    Refused(String),
    Database(rusqlite::Error),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(reason) if reason.kind() == io::ErrorKind::StorageFull => write!(
                out,
                "The disk is full. Free some space or choose another disk."
            ),
            Self::Read(reason) => write!(out, "Could not use the project file. {reason}"),
            Self::File(reason) => reason.fmt(out),
            Self::Invalid(findings) => {
                for issue in findings {
                    writeln!(out, "{} {} {}", issue.code, issue.path, issue.message)?;
                }
                Ok(())
            }
            Self::Foreign => write!(out, "This file is not a SWBPIPE project."),
            Self::Empty => write!(out, "This file is empty."),
            Self::Unknown => write!(
                out,
                "SWBPIPE does not recognise this file. It is not a project or a model, or its \
                 beginning is damaged."
            ),
            Self::Newer { found } => write!(
                out,
                "A newer SWBPIPE wrote this project (format {found}). This one reads format {}. \
                 Open it with the newer version.",
                format::FORMAT_VERSION
            ),
            Self::Damaged(reason) => write!(out, "The project file is damaged. {reason}"),
            Self::Changed => write!(
                out,
                "Another program changed this file after SWBPIPE last read or saved it. Save \
                 under another name to keep both."
            ),
            Self::Rewritten => write!(
                out,
                "Another program wrote over the open project file, so its history can no longer \
                 be trusted. Restore and reopen the original file. To keep only the model, use \
                 Save model at a new location, then Open model and Save project. That new project \
                 will have no earlier history."
            ),
            Self::Memory {
                what,
                bytes,
                reason,
            } => write!(
                out,
                "There is not enough memory for {what}. It needs {bytes} bytes. {reason}"
            ),
            Self::Fixed(what) => write!(out, "{what} is already recorded and cannot change."),
            Self::Mismatch { solved, state } => write!(
                out,
                "The solve used model {solved}, not the model of state {state}. It was not \
                 recorded."
            ),
            Self::Refused(reason) => write!(out, "{reason}"),
            Self::Database(reason) => write!(out, "The project store failed. {reason}"),
        }
    }
}
impl std::error::Error for ProjectError {}

impl ProjectError {
    pub(crate) fn of_solve(self, name: &str) -> Self {
        match self {
            Self::Damaged(reason) if !reason.starts_with(&format!("Solve {name}: ")) => {
                Self::Damaged(format!("Solve {name}: {reason}"))
            }
            other => other,
        }
    }
}

impl From<rusqlite::Error> for ProjectError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::{
            DatabaseBusy, DatabaseCorrupt, DatabaseLocked, DiskFull, NotADatabase,
        };
        match &error {
            rusqlite::Error::SqliteFailure(failure, _) if failure.code == DatabaseCorrupt => {
                // Why: The library's own words can carry the internal address of the file.
                Self::Damaged("Part of it cannot be read.".into())
            }
            // Why: Only a file that starts as a database gets this far.
            rusqlite::Error::SqliteFailure(failure, _) if failure.code == NotADatabase => {
                Self::Damaged("Its description of itself cannot be read.".into())
            }
            rusqlite::Error::SqliteFailure(failure, _)
                if [DatabaseBusy, DatabaseLocked].contains(&failure.code) =>
            {
                Self::Refused(
                    "Another program is using this project file. Close the file there, then try again."
                        .into(),
                )
            }
            rusqlite::Error::SqliteFailure(failure, _) if failure.code == DiskFull => {
                Self::Read(io::ErrorKind::StorageFull.into())
            }
            rusqlite::Error::SqliteFailure(_, Some(message)) if message == format::FIXED => {
                Self::Fixed("This record".into())
            }
            // Why: Every lookup that may find nothing says so. The rest follow a stored reference.
            rusqlite::Error::QueryReturnedNoRows => {
                Self::Damaged("It names a record it does not hold.".into())
            }
            _ => Self::Database(error),
        }
    }
}

/// The file as the person knows it. Only a save has read every byte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProjectFile {
    pub name: String,
    pub bytes: u64,
    pub sha256: Option<String>,
    pub state: String,
    pub schema_version: String,
}

impl ProjectFile {
    pub(crate) fn describe(
        path: &Path,
        bytes: u64,
        sha256: Option<String>,
        model: &impl FileModel,
    ) -> Self {
        Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            bytes,
            sha256,
            state: model.state_id(),
            schema_version: model.schema_version().to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Base {
    pub(crate) database: &'static str,
    pub(crate) last: BTreeMap<&'static str, i64>,
    pub(crate) missing: Vec<String>,
}

// Why: The order is that of the columns of the total.
pub(crate) const COUNTED: [&str; 4] = ["save", "state", "solve", "entry"];

pub(crate) fn total_digest(total: &[i64; 4]) -> String {
    let mut stream = Stream::default();
    total.iter().for_each(|count| stream.whole(*count));
    stream.finish()
}

pub(crate) const NUMBERED: [&str; 8] = [
    "state", "save", "label", "shape", "layout", "block", "solve", "entry",
];

// Why: Additions stay in memory. A temporary file would leave results outside the project.
#[derive(Debug)]
pub(crate) struct Store {
    pub(crate) link: Connection,
    pub(crate) base: Option<Base>,
    pub(crate) held: Vec<Box<dyn Lease>>,
    pub(crate) near: Cell<Option<Piece>>,
    // Why: A model file has an origin but no history, so it has no base.
    pub(crate) origin: Option<Origin>,
    pub(crate) checked: RefCell<HashSet<i64>>,
    pub(crate) checked_runs: RefCell<HashSet<i64>>,
}

impl Store {
    fn empty() -> Result<Self, ProjectError> {
        Ok(Self {
            link: format::workspace()?,
            base: None,
            held: Vec::new(),
            near: Cell::new(None),
            origin: None,
            checked: RefCell::default(),
            checked_runs: RefCell::default(),
        })
    }

    // Why: The store numbers records from 1 without a gap, so a lost one shows in a list.
    pub(crate) fn complete(
        &self,
        database: &str,
        table: &str,
        rows: u64,
    ) -> Result<(), ProjectError> {
        let last = self.last(table) as u64;
        if database == "main" || rows == last {
            return Ok(());
        }
        Err(ProjectError::Damaged(format!(
            "It has {rows} of its {last} {table} records."
        )))
    }

    // Why: Unsaved work stays in memory until the person saves.
    pub(crate) fn keep(&mut self, lease: Box<dyn Lease>, before: u64) -> Result<(), ProjectError> {
        let added = self.added_bytes()?.saturating_sub(before);
        self.retain(lease, added);
        Ok(())
    }

    pub(crate) fn shrink(mut lease: Box<dyn Lease>, added: u64) -> Option<Box<dyn Lease>> {
        lease.shrink_to(added);
        (added > 0).then_some(lease)
    }

    pub(crate) fn retain(&mut self, lease: Box<dyn Lease>, added: u64) {
        self.held.extend(Self::shrink(lease, added));
    }

    pub(crate) fn databases(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.base
            .as_ref()
            .map(|base| base.database)
            .into_iter()
            .chain(["main"])
    }

    pub(crate) fn last(&self, table: &str) -> i64 {
        self.base
            .as_ref()
            .and_then(|base| base.last.get(table).copied())
            .unwrap_or(0)
    }

    pub(crate) fn holder(&self, table: &str, id: i64) -> &'static str {
        match &self.base {
            Some(base) if id <= self.last(table) => base.database,
            _ => "main",
        }
    }

    pub(crate) fn next(&self, table: &str) -> Result<i64, ProjectError> {
        let added: Option<i64> = self
            .link
            .prepare_cached(&format!("SELECT max(id) FROM main.{table}"))?
            .query_row([], |row| row.get(0))?;
        Ok(added.unwrap_or_else(|| self.last(table)) + 1)
    }

    // Why: A block its index lost would be stored twice, and a save would make that permanent.
    pub(crate) fn check_blocks(&self) -> Result<(), ProjectError> {
        let Some(base) = &self.base else {
            return Ok(());
        };
        let lost = self
            .link
            .prepare_cached(&format!(
                "SELECT 1 FROM {0}.block b NOT INDEXED WHERE NOT EXISTS
                 (SELECT 1 FROM {0}.block i WHERE i.digest = b.digest AND +i.id = b.id)",
                base.database
            ))?
            .exists([])?;
        match lost {
            true => Err(misled("block")),
            false => Ok(()),
        }
    }

    // Why: A unique column is searched through an index, a copy that can be damaged by itself.
    pub(crate) fn find(
        &self,
        table: &str,
        column: &str,
        value: &str,
    ) -> Result<Option<(&'static str, i64)>, ProjectError> {
        for database in self.databases() {
            let row = |sql: String, values: &[&dyn ToSql]| {
                let mut found = self.link.prepare_cached(&sql)?;
                found.query_row(values, |row| row.get(0)).optional()
            };
            let from = format!("FROM {database}.{table}");
            let id = row(format!("SELECT id {from} WHERE {column} = ?1"), &[&value])?;
            let sound = match id {
                Some(id) => {
                    let sql = format!("SELECT {column} = ?1 {from} NOT INDEXED WHERE id = ?2");
                    row(sql, &[&value, &id])? == Some(1)
                }
                // Why: Recording looks for many blocks, so it confirms their whole index once.
                None if table == "block" => true,
                None => {
                    let sql = format!("SELECT id {from} NOT INDEXED WHERE {column} = ?1");
                    row(sql, &[&value])?.is_none()
                }
            };
            if !sound {
                return Err(misled(table));
            }
            if let Some(id) = id {
                return Ok(Some((database, id)));
            }
        }
        Ok(None)
    }

    pub(crate) fn added_bytes(&self) -> Result<u64, ProjectError> {
        Ok(self.workspace_bytes(0)?.0)
    }

    // Why: The retained bytes and the new payload share the workspace's page size.
    pub(crate) fn workspace_bytes(&self, payload: u64) -> Result<(u64, u64), ProjectError> {
        let read = |name: &str| {
            self.link
                .pragma_query_value(Some("main"), name, |row| row.get::<_, u64>(0))
        };
        // Why: The allocator rounds a page up by 1 KiB. SQLite's own list of pages takes the rest.
        const BESIDE: u64 = 1280;
        let size = read("page_size")?;
        let held = read("page_count")? * (size + BESIDE);
        // Why: Each overflow page needs a four-byte link and a five-byte pointer-map entry for incremental vacuum.
        let pages = payload.div_ceil(size - 4);
        let maps = pages.div_ceil(size / 5);
        Ok((held, (pages + maps).saturating_mul(size + BESIDE)))
    }

    pub(crate) fn attached<M: FileModel>(
        path: &Path,
        memory: &dyn Memory,
        fixed: Box<dyn Lease>,
    ) -> Result<(Self, M, u64), ProjectError> {
        changed_file::settled(path).map_err(ProjectError::Read)?;
        plain(path)?;
        let origin = Origin::open(path).map_err(ProjectError::Read)?;
        let opened = Self::attached_to(origin, memory)?;
        drop(fixed);
        opened.0.trusted()?;
        Ok(opened)
    }

    pub(crate) fn attached_to<M: FileModel>(
        origin: Origin,
        memory: &dyn Memory,
    ) -> Result<(Self, M, u64), ProjectError> {
        let path = origin.path.clone();
        let mut store = Self::empty()?;
        format::attach(&store.link, &path, "saved", false)?;
        // Why: SQLite opens the file by its name, so the name must still lead to the file we watch.
        unmoved(&origin)?;
        store.origin = Some(origin);
        let base = store.examine("saved")?;
        store.base = Some(base);
        let state = store.open_state()?;
        let (model, held) = store.model_row(state, memory)?;
        drop(held);
        let bytes = store.origin.as_ref().map_or(0, Origin::bytes);
        store.trusted()?;
        Ok((store, model, bytes))
    }

    pub(crate) fn examine(&self, database: &'static str) -> Result<Base, ProjectError> {
        format::recognise(&self.link, database)?;
        let expected = Connection::open_in_memory()?;
        format::create(&expected, "main")?;
        format::seal(&expected, "main")?;
        let objects = |link: &Connection, database: &str| {
            link.prepare(&format!(
                "SELECT name, sql FROM {database}.sqlite_schema WHERE sql IS NOT NULL"
            ))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<HashMap<String, String>>>()
        };
        let found = objects(&self.link, database)?;
        // Why: A later version may add a table. This one keeps it on every save without reading it.
        for (name, sql) in objects(&expected, "main")? {
            if found.get(&name) != Some(&sql) {
                return Err(ProjectError::Damaged(format!(
                    "Its {name} table or rule is not the one this format has."
                )));
            }
        }
        let total = self.total(database)?;
        let (mut last, mut missing) = (BTreeMap::new(), Vec::new());
        for table in NUMBERED {
            // Why: A count would read more of the file as the history grows.
            let top = self.link.query_row(
                &format!("SELECT ifnull(max(id), 0) FROM {database}.{table}"),
                [],
                |row| row.get(0),
            )?;
            // Why: The numbers alone cannot show that the last record of a kind is gone.
            let made = COUNTED.iter().position(|counted| *counted == table);
            let made = made.map_or(top, |at| total[at]);
            if made < top {
                return Err(ProjectError::Damaged(format!(
                    "It holds {table} {top}, which is not among the records it counts."
                )));
            }
            if made > top && table == "save" {
                return Err(ProjectError::Damaged(
                    "Its last save is missing, so it cannot tell which model was open.".into(),
                ));
            }
            if made > top {
                missing.push(format!(
                    "The last {table} records of this project are missing."
                ));
            }
            last.insert(table, made);
        }
        Ok(Base {
            database,
            last,
            missing,
        })
    }

    fn total(&self, database: &str) -> Result<[i64; 4], ProjectError> {
        self.link
            .query_row(
                &format!("SELECT save, state, solve, entry, digest FROM {database}.total"),
                [],
                |row| {
                    let total = [row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?];
                    Ok((total, row.get::<_, String>(4)?))
                },
            )
            .optional()?
            .filter(|(total, digest)| total_digest(total) == *digest)
            .map(|(total, _)| total)
            .ok_or_else(|| {
                ProjectError::Damaged("Its count of records is not the one made.".into())
            })
    }

    pub(crate) fn trusted(&self) -> Result<(), ProjectError> {
        // Why: A model file is read whole, so only a project depends on the file it came from.
        match &self.origin {
            Some(origin) if self.base.is_some() => {
                match origin.rewritten().map_err(ProjectError::Read)? {
                    true => Err(ProjectError::Rewritten),
                    false => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }
}

/// An open project. Copies share it, so a reader can outlive a save.
#[derive(Clone, Debug)]
pub struct Project {
    pub(crate) store: Arc<Mutex<Store>>,
}

/// A private copy of unsaved work, with a separate read-only attachment to the same saved file.
#[derive(Debug)]
pub struct ProjectSnapshot {
    store: Store,
    bytes: u64,
}

impl ProjectSnapshot {
    /// Admit the retained pages to the new session before releasing the original grant.
    pub fn resume(mut self, memory: &dyn Memory) -> Result<Project, ProjectError> {
        self.store.trusted()?;
        let lease = self
            .store
            .grant(memory, "resuming the project", self.bytes)?;
        self.store.held.clear();
        self.store.trusted()?;
        self.store.retain(lease, self.bytes);
        self.store.trusted()?;
        Ok(Project::over(self.store))
    }
}

#[derive(Debug)]
pub struct OpenedProject {
    pub project: Project,
    pub model: Model,
    pub file: ProjectFile,
    /// What the project once held and no longer does, in words for the person.
    pub missing: Vec<String>,
    /// The file's declared solve total. Reading history checks for missing records.
    pub solves: u64,
}

const DATABASE: &[u8; 16] = b"SQLite format 3\0";

fn plain(path: &Path) -> Result<(), ProjectError> {
    let mut header = [0; 20];
    let mut file = fs::File::open(path).map_err(ProjectError::Read)?;
    file.read_exact(&mut header)
        .map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof => ProjectError::Damaged("It ends too soon.".into()),
            _ => ProjectError::Read(error),
        })?;
    if !header[18..].iter().all(|mode| [1, 2].contains(mode)) {
        return Err(ProjectError::Damaged(
            "Its description of itself cannot be read.".into(),
        ));
    }
    // Why: Merely opening a file in write-ahead mode makes SQLite create two others beside it.
    if header[18..] != [1, 1] {
        return Err(ProjectError::Refused(
            "Another program changed how this file is kept. Restore its journal mode to DELETE."
                .into(),
        ));
    }
    Ok(())
}

fn misled(table: &str) -> ProjectError {
    ProjectError::Damaged(format!(
        "Its index of {table} records does not lead to the right one."
    ))
}

fn unmoved(origin: &Origin) -> Result<(), ProjectError> {
    match origin.in_place().map_err(ProjectError::Read)? {
        true => Ok(()),
        false => Err(ProjectError::Refused(
            "Another program changed this file while it was being opened. Open it again.".into(),
        )),
    }
}

fn weigh(path: &Path) -> Result<Option<Weight>, ProjectError> {
    let mut file = fs::File::open(path).map_err(ProjectError::Read)?;
    let mut buffer = vec![0; 64 * 1024];
    let mut weight = Weight::default();
    let (mut start, mut blank) = (true, true);
    loop {
        let count = file.read(&mut buffer).map_err(ProjectError::Read)?;
        if count == 0 {
            return match (start, blank) {
                (true, _) => Err(ProjectError::Empty),
                (false, true) => Err(ProjectError::Unknown),
                (false, false) => Ok(Some(weight)),
            };
        }
        if start && buffer[..count].starts_with(DATABASE) {
            return Ok(None);
        }
        // Why: Every model is one JSON object. The model reader allows any blank space before it.
        if blank && let Some(first) = buffer[..count].trim_ascii_start().first() {
            if *first != b'{' {
                return Err(ProjectError::Unknown);
            }
            blank = false;
        }
        start = false;
        weight.add(&buffer[..count]);
    }
}

impl Project {
    fn over(store: Store) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    /// A project the person has not saved yet.
    pub fn new() -> Result<Self, ProjectError> {
        Store::empty().map(Self::over)
    }

    /// Copy only unsaved pages. No checkpoint bytes are written to disk.
    pub fn checkpoint(&self, memory: &dyn Memory) -> Result<ProjectSnapshot, ProjectError> {
        let source = self.ready()?;
        let bytes = source.added_bytes()?;
        let lease = source.grant(
            memory,
            "copying the project",
            bytes.saturating_add(memory::FIXED),
        )?;
        let mut store = Store::empty()?;
        rusqlite::backup::Backup::new(&source.link, &mut store.link)?.run_to_completion(
            1024,
            std::time::Duration::ZERO,
            None,
        )?;
        if let Some(origin) = &source.origin {
            let origin = origin.try_clone().map_err(ProjectError::Read)?;
            if let Some(base) = &source.base {
                // Why: Reopening the path later could attach a replacement with different solves.
                unmoved(&origin)?;
                changed_file::settled(&origin.path).map_err(ProjectError::Read)?;
                format::attach(&store.link, &origin.path, base.database, false)?;
                unmoved(&origin)?;
                store.base = Some(base.clone());
            }
            store.origin = Some(origin);
        }
        store.retain(lease, bytes);
        store.trusted()?;
        Ok(ProjectSnapshot { store, bytes })
    }

    // Why: Whatever reads or adds to the history first asks whether the file is still ours.
    pub(crate) fn ready(&self) -> Result<MutexGuard<'_, Store>, ProjectError> {
        let store = self.lock();
        store.trusted()?;
        Ok(store)
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Open a project, or a model file from before projects as one with no history.
    pub fn open(path: &Path, memory: &dyn Memory) -> Result<OpenedProject, ProjectError> {
        if let Some(weight) = weigh(path)? {
            let _held = memory::take(memory, "opening the model", weight.price())?;
            return Self::from_model_file(Origin::open(path).map_err(ProjectError::Read)?);
        }
        let (project, model, file, missing) = Self::open_database(path, memory)?;
        // Why: examine already checked the declared totals under the opening grant.
        let solves = u64::try_from(project.lock().last("solve"))
            .map_err(|_| ProjectError::Damaged("The solve count is negative.".into()))?;
        Ok(OpenedProject {
            project,
            model,
            file,
            missing,
            solves,
        })
    }

    pub(crate) fn open_database<M: FileModel>(
        path: &Path,
        memory: &dyn Memory,
    ) -> Result<(Self, M, ProjectFile, Vec<String>), ProjectError> {
        let fixed = memory::take(memory, "opening the project", memory::FIXED)?;
        let (store, model, bytes) = Store::attached(path, memory, fixed)?;
        let missing = store
            .base
            .as_ref()
            .map_or_else(Vec::new, |base| base.missing.clone());
        let file = ProjectFile::describe(path, bytes, None, &model);
        Ok((Self::over(store), model, file, missing))
    }

    pub(crate) fn from_model_file(origin: Origin) -> Result<OpenedProject, ProjectError> {
        let opened = model_document_file::open(&origin.path).map_err(ProjectError::File)?;
        unmoved(&origin)?;
        let file = ProjectFile {
            name: opened.file.name,
            bytes: opened.file.bytes as u64,
            sha256: Some(opened.file.sha256),
            state: opened.file.state,
            schema_version: opened.file.schema_version,
        };
        let mut store = Store::empty()?;
        store.origin = Some(origin);
        Ok(OpenedProject {
            project: Self::over(store),
            model: opened.model,
            file,
            missing: Vec::new(),
            solves: 0,
        })
    }

    pub fn record_state(&self, model: &Model, memory: &dyn Memory) -> Result<String, ProjectError> {
        self.ready()?.record_state(model, memory)
    }

    /// Read the model a state holds.
    pub fn model(&self, state: &str, memory: &dyn Memory) -> Result<Model, ProjectError> {
        self.ready()?.model(state, memory).map(|(model, _)| model)
    }

    /// Keep the model's grant until the caller has finished reading the state.
    pub fn with_model<T>(
        &self,
        state: &str,
        memory: &dyn Memory,
        read: impl FnOnce(&Model) -> T,
    ) -> Result<T, ProjectError> {
        let leased = self.ready()?.model(state, memory)?;
        Ok(read(&leased.0))
    }
}
