//! Save the open project's file and everything added since as one new file.
use crate::{
    AtomicSaveError, Durability, FileError, Project, ProjectError, ProjectFile, Store,
    atomic_save::{self, AtomicSaveIo, Pinned},
    changed_file::{self, Seen},
    format,
    memory::{self, Memory},
    model_document_shape::FileModel,
    project_open::{COUNTED, total_digest},
    states,
};
use rusqlite::{
    Connection, OpenFlags,
    backup::{Backup, StepResult},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};
use swbpipe_model_records::model::Model;

const TARGET: &str = "target";
const PAGES_AT_ONCE: i32 = 1024;
const BATCH_BYTES: usize = 256 * 1024;

#[derive(Debug, Serialize)]
pub struct SavedProject {
    pub file: ProjectFile,
    pub replaced: bool,
    pub durability: Durability,
}

fn failed(error: impl Into<ProjectError>) -> io::Error {
    io::Error::other(error.into())
}

// Why: The writer's own error also reports a temporary file it could not remove.
fn reason(mut error: AtomicSaveError) -> ProjectError {
    if error.cleanup.is_none() {
        match error.cause.downcast::<ProjectError>() {
            Ok(own) => return own,
            // Why: A disk can be too full even to begin the new file.
            Err(cause) if cause.kind() == io::ErrorKind::StorageFull => {
                return ProjectError::Read(cause);
            }
            Err(cause) => error.cause = cause,
        }
    }
    ProjectError::File(FileError::Write(error))
}

// Why: The receipt must cover exactly the file length observed when the stage reopened.
fn hash(mut file: impl Read, mut remaining: u64) -> io::Result<String> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    while remaining > 0 {
        let count = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..count])?;
        digest.update(&buffer[..count]);
        remaining -= count as u64;
    }
    if file.read(&mut buffer[..1])? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The staged project grew after it was checked. Use Save As and choose a new name.",
        ));
    }
    Ok(format!("{:x}", digest.finalize()))
}

struct Request<'a, M> {
    destination: &'a Path,
    model: &'a M,
    state: i64,
    found: Option<Seen>,
    memory: &'a dyn Memory,
}

// Why: SQLite can read another batch after a retry or even finish a step with a changed source.
fn copy_pages(
    backup: &Backup<'_, '_>,
    mut check: impl FnMut() -> Result<(), ProjectError>,
) -> Result<(), ProjectError> {
    loop {
        check()?;
        let result = backup.step(PAGES_AT_ONCE);
        check()?;
        if result? == StepResult::Done {
            return Ok(());
        }
        std::thread::sleep(Duration::ZERO);
    }
}

impl Store {
    // Why: A page copy keeps every earlier record, and kinds a later version added, as written.
    fn copy_base(&self, temporary: &Path) -> Result<(), ProjectError> {
        let Some(base) = &self.base else {
            return Ok(());
        };
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut copy = Connection::open_with_flags(temporary, flags)?;
        copy.pragma_update(None, "journal_mode", "MEMORY")?;
        copy.pragma_update(None, "synchronous", "OFF")?;
        self.trusted()?;
        let backup = Backup::new_with_names(&self.link, base.database, &mut copy, "main")?;
        copy_pages(&backup, || self.trusted())?;
        drop(backup);
        copy.close().map_err(|(_, error)| error)?;
        self.trusted()
    }

    // Why: INSERT SELECT into a table with triggers can stage all rows in memory.
    fn append(&self, table: &str, insert: &str, batch: usize) -> Result<(), ProjectError> {
        let mut read = self.link.prepare(&format!("SELECT * FROM main.{table}"))?;
        let columns = read.column_count();
        let marks = vec!["?"; columns].join(",");
        let mut write = self
            .link
            .prepare(&format!("{insert} INTO {TARGET}.{table} VALUES ({marks})"))?;
        let mut rows = read.query([])?;
        loop {
            let act = self.link.unchecked_transaction()?;
            let mut bytes = 0;
            for _ in 0..batch {
                let Some(row) = rows.next()? else {
                    act.commit()?;
                    return Ok(());
                };
                for i in 0..columns {
                    let value = row.get_ref(i)?;
                    if let Ok(data) = value.as_bytes() {
                        bytes += data.len();
                    }
                    write.raw_bind_parameter(i + 1, value)?;
                }
                write.raw_execute()?;
                write.clear_bindings();
                // Why: Reusing free overflow pages also puts their old contents in the journal.
                if bytes >= BATCH_BYTES {
                    break;
                }
            }
            act.commit()?;
        }
    }

    // Why: octet_length gets the widths from record headers without reading the overflow text.
    fn copy_bytes(&self) -> Result<u64, ProjectError> {
        let labels = |database: &str| {
            let sql = format!(
                "SELECT ifnull(max(octet_length(target) + octet_length(name) +
                        octet_length(tags) + octet_length(notes)), 0) FROM {database}.annotation"
            );
            self.link.query_row(&sql, [], |row| row.get::<_, u64>(0))
        };
        let notes = labels("main")?;
        let Some(base) = &self.base else {
            // Why: A new WITHOUT ROWID index can hold both an incoming record and one being compared.
            return Ok(memory::text(notes));
        };
        // Why: A label search can copy an entire old label, and replacement can journal its pages.
        let old = if notes == 0 {
            0
        } else {
            labels(base.database)?
        };
        let mut widest = 0u64;
        for (table, fields) in [
            ("state", "model"),
            ("label", "text"),
            (
                "shape",
                "kind unit basis component axes station method sign",
            ),
            ("solve", "head context"),
            ("entry", "body"),
            (
                "imported",
                "unit quantity component axes load_case item place",
            ),
            ("reason", "code subject message"),
            ("entered", "input unit"),
        ] {
            let width = fields
                .split_whitespace()
                .map(|name| format!("ifnull(octet_length({name}),0)"))
                .collect::<Vec<_>>()
                .join("+");
            let sql = format!("SELECT ifnull(max({width}),0) FROM main.{table}");
            widest = widest.max(self.link.query_row(&sql, [], |row| row.get(0))?);
        }
        // Why: Allow for source, bindings, trigger, encoded record and reused pages in the private journal.
        let rows = widest.saturating_mul(5);
        let labels = notes
            .saturating_mul(4)
            .saturating_add(old.max(notes).saturating_mul(2));
        Ok(rows.max(labels))
    }

    fn add_new(&self, state: i64) -> Result<(), ProjectError> {
        let fresh = self.base.is_none();
        if !fresh {
            // Why: A partially filled temporary copy must not open as a project after an interrupted batch.
            self.link.pragma_update(Some(TARGET), "application_id", 0)?;
            // Why: Bound journalled index pages even when every new label hits a different leaf.
            let page: usize = self
                .link
                .pragma_query_value(Some(TARGET), "page_size", |r| r.get(0))?;
            let batch = (BATCH_BYTES / page).clamp(1, 64);
            for table in format::TABLES {
                self.append(table, "INSERT", batch)?;
            }
            // Why: Even one small replacement can release an old label's entire chain of overflow pages.
            self.append("annotation", "INSERT OR REPLACE", 1)?;
        }
        let act = self.link.unchecked_transaction()?;
        if fresh {
            format::create(&self.link, TARGET)?;
            for table in format::TABLES.into_iter().chain(["annotation"]) {
                self.link.execute(
                    &format!("INSERT INTO {TARGET}.{table} SELECT * FROM main.{table}"),
                    [],
                )?;
            }
        }
        let id = self.link.query_row(
            &format!("SELECT ifnull(max(id), 0) + 1 FROM {TARGET}.save"),
            [],
            |row| row.get(0),
        )?;
        let recorded = states::now()?;
        // Why: The save still looks up a saved state's hash on the original after filling the copy.
        self.trusted()?;
        let hash = self.state_hash(state);
        self.trusted()?;
        let digest = states::save_digest(id, &hash?, &recorded);
        self.link.execute(
            &format!("INSERT INTO {TARGET}.save VALUES (?1, ?2, ?3, ?4)"),
            rusqlite::params![id, state, recorded, digest],
        )?;
        let mut total = [id, 0, 0, 0];
        for (at, table) in COUNTED.iter().enumerate().skip(1) {
            total[at] = self.next(table)? - 1;
        }
        self.link.execute(
            &format!("INSERT OR REPLACE INTO {TARGET}.total VALUES (1, ?1, ?2, ?3, ?4, ?5)"),
            rusqlite::params![total[0], total[1], total[2], total[3], total_digest(&total)],
        )?;
        if fresh {
            format::seal(&self.link, TARGET)?;
        }
        // Why: A loss from before this save is said on opening. It must not keep new work from the file.
        for table in ["save", "solve", "piece", "entry"] {
            let mut check = self
                .link
                .prepare(&format!("PRAGMA {TARGET}.foreign_key_check({table})"))?;
            let known = self.last(table);
            let mut broken = check.query_map([], |row| row.get::<_, Option<i64>>(1))?;
            if broken.any(|row| !matches!(row, Ok(Some(id)) if id <= known)) {
                return Err(ProjectError::Damaged(format!(
                    "A new {table} record names one the project does not have."
                )));
            }
        }
        act.commit()?;
        if !fresh {
            self.link
                .pragma_update(Some(TARGET), "application_id", format::APPLICATION)?;
        }
        Ok(())
    }

    fn fill(&self, temporary: &Path, state: i64) -> Result<(), ProjectError> {
        self.copy_base(temporary)?;
        format::attach(&self.link, temporary, TARGET, true)?;
        let added = self.add_new(state);
        self.link.flush_prepared_statement_cache();
        let detached = self.link.execute(&format!("DETACH {TARGET}"), []);
        added?;
        detached?;
        Ok(())
    }

    fn forget_state(&mut self, id: i64, held: usize) -> Result<(), ProjectError> {
        self.link
            .execute("DELETE FROM main.state WHERE id = ?1", [id])?;
        self.link.execute_batch("PRAGMA main.incremental_vacuum")?;
        self.held.truncate(held);
        Ok(())
    }

    fn save(
        &mut self,
        destination: &Path,
        model: &impl FileModel,
        memory: &dyn Memory,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        self.trusted()?;
        let found = Seen::at(destination).map_err(ProjectError::Read)?;
        if let Some(origin) = &self.origin
            && !origin
                .may_replace(found.as_ref())
                .map_err(ProjectError::Read)?
        {
            return Err(ProjectError::Changed);
        }
        atomic_save::require_new(found.is_some())?;
        // Why: Memory admission can yield to the caller before any temporary file exists.
        operations.pin(destination).map_err(ProjectError::Read)?;
        changed_file::settled(destination).map_err(ProjectError::Read)?;
        let _held = self.grant(memory, "saving the project", 2 * memory::FIXED)?;
        let fresh = self.state_row(&model.state_id())?.is_none();
        let held = self.held.len();
        let hash_of_state = self.record_state(model, memory)?;
        let state = self.state_known(&hash_of_state)?;
        let request = Request {
            destination,
            model,
            state,
            found,
            memory,
        };
        let outcome = self.replace(&request, operations, log);
        if outcome.is_err() && fresh {
            // Why: A state only this save would have recorded was never saved.
            self.forget_state(state, held)?;
        }
        outcome
    }

    fn replace<M: FileModel>(
        &mut self,
        request: &Request<'_, M>,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        let Request {
            destination,
            model,
            state,
            ref found,
            memory,
        } = *request;
        let bytes = self.copy_bytes()?;
        let copy = if bytes == 0 {
            None
        } else {
            Some(self.grant(memory, "copying the new project records", bytes)?)
        };
        let fill = |_: &mut _, _: &mut File, temporary: &Path| {
            let _copy = copy;
            self.fill(temporary, state).map_err(failed)
        };
        let reopen = |temporary: &Path, prior: Option<&std::fs::Metadata>| {
            // Why: The copy lease has been returned. Keep watching the original while checking the copy.
            self.trusted().map_err(failed)?;
            let fixed = self
                .grant(memory, "opening the project", memory::FIXED)
                .map_err(failed)?;
            let checked = Store::attached::<M>(temporary, memory, fixed);
            self.trusted().map_err(failed)?;
            let (reopened, held, bytes) = checked.map_err(failed)?;
            if held.stored() != model.stored() {
                return Err(io::Error::other("The new file holds another model."));
            }
            let sha256 = hash(File::open(temporary)?, bytes)?;
            self.trusted().map_err(failed)?;
            changed_file::settled(destination)?;
            // Why: The permission check and the last look must both agree with the original choice.
            if prior.map(Seen::of) != *found || Seen::at(destination)? != *found {
                return Err(failed(ProjectError::Changed));
            }
            Ok((reopened, sha256, bytes))
        };
        let (replaced, durability, (mut reopened, sha256, bytes)) =
            atomic_save::place(destination, operations, fill, reopen, log).map_err(reason)?;
        if let Some(origin) = &mut reopened.origin {
            origin.path = destination.to_owned();
        }
        *self = reopened;
        Ok(SavedProject {
            file: ProjectFile::describe(destination, bytes, Some(sha256), model),
            replaced,
            durability,
        })
    }
}

impl Project {
    /// Save the model and the whole history at the place the person chose.
    pub fn save(
        &self,
        destination: &Path,
        model: &Model,
        memory: &dyn Memory,
    ) -> Result<SavedProject, ProjectError> {
        self.save_input(destination, model, memory)
    }

    pub(crate) fn save_input(
        &self,
        destination: &Path,
        model: &impl FileModel,
        memory: &dyn Memory,
    ) -> Result<SavedProject, ProjectError> {
        self.save_with(
            destination,
            model,
            memory,
            &mut Pinned::default(),
            &mut io::stderr(),
        )
    }

    pub(crate) fn save_with(
        &self,
        destination: &Path,
        model: &impl FileModel,
        memory: &dyn Memory,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        self.lock()
            .save(destination, model, memory, operations, log)
    }
}

#[test]
fn a_rewrite_stops_the_copy_on_either_side_of_each_step() {
    let source = Connection::open_in_memory().unwrap();
    source
        .execute_batch("PRAGMA page_size=4096; CREATE TABLE rows(data BLOB);")
        .unwrap();
    source
        .execute(
            "INSERT INTO rows VALUES (zeroblob(?1))",
            [4096 * PAGES_AT_ONCE],
        )
        .unwrap();
    let pages: i32 = source
        .pragma_query_value(None, "page_count", |r| r.get(0))
        .unwrap();
    let left = pages - PAGES_AT_ONCE;
    assert!((1..PAGES_AT_ONCE).contains(&left));
    let expected = [(0, 0), (pages, left), (pages, left), (pages, 0)];
    for stop in 1..=expected.len() + 1 {
        let mut target = Connection::open_in_memory().unwrap();
        let backup = Backup::new(&source, &mut target).unwrap();
        let mut observed = Vec::new();
        let result = copy_pages(&backup, || {
            let progress = backup.progress();
            observed.push((progress.pagecount, progress.remaining));
            if observed.len() == stop {
                return Err(ProjectError::Rewritten);
            }
            Ok(())
        });
        assert_eq!(observed, expected[..stop.min(expected.len())]);
        if stop <= expected.len() {
            assert!(matches!(result, Err(ProjectError::Rewritten)));
        } else {
            result.unwrap();
        }
    }
}

#[test]
fn project_receipt_requires_every_reopened_byte_and_no_more() {
    // Why: A successful read can reach EOF without reporting an I/O error.
    let input = vec![0x5a; 256 * 1024 + 17];
    let expected = input.len() as u64;
    assert_eq!(
        hash(input.as_slice(), expected).unwrap(),
        format!("{:x}", Sha256::digest(&input))
    );
    let short = hash(&input[..input.len() - 1], expected);
    let extra = hash(input.as_slice(), expected - 1);
    assert!(
        short.is_err() && extra.is_err(),
        "short read {short:?}, extra byte {extra:?}"
    );
}
