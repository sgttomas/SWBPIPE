//! Save the open project's file and everything added since as one new file.
use crate::{
    AtomicSaveError, Durability, FileError, Project, ProjectError, ProjectFile, Store,
    atomic_save::{self, AtomicSaveIo, SystemAtomicSaveIo},
    changed_file::{self, Seen},
    format,
    memory::{self, Memory},
    model_document_shape::FileModel,
    project_open::{COUNTED, total_digest},
    states,
};
use rusqlite::{Connection, OpenFlags, backup::Backup};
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

// Why: The hash is of the bytes on disk, not of the bytes the save meant to write.
fn hash(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    let mut bytes = 0;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok((format!("{:x}", digest.finalize()), bytes));
        }
        digest.update(&buffer[..count]);
        bytes += count as u64;
    }
}

struct Request<'a, M> {
    destination: &'a Path,
    model: &'a M,
    state: i64,
    found: Option<Seen>,
    memory: &'a dyn Memory,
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
        Backup::new_with_names(&self.link, base.database, &mut copy, "main")?.run_to_completion(
            PAGES_AT_ONCE,
            Duration::ZERO,
            None,
        )?;
        copy.close().map_err(|(_, error)| error)?;
        Ok(())
    }

    // Why: The sealed destination checks each new record with a trigger. SQLite stages
    // an INSERT ... SELECT in memory for those checks. Feed it one row at a time.
    fn append(&self, table: &str, insert: &str) -> Result<(), ProjectError> {
        let mut read = self.link.prepare(&format!("SELECT * FROM main.{table}"))?;
        let columns = read.column_count();
        let marks = vec!["?"; columns].join(",");
        let mut write = self
            .link
            .prepare(&format!("{insert} INTO {TARGET}.{table} VALUES ({marks})"))?;
        let mut rows = read.query([])?;
        while let Some(row) = rows.next()? {
            for i in 0..columns {
                write.raw_bind_parameter(i + 1, row.get_ref(i)?)?;
            }
            write.raw_execute()?;
            write.clear_bindings();
        }
        Ok(())
    }

    // Why: octet_length reads the sizes from the record header. Other fields are
    // numbers, fixed digests, timestamps or names limited by the format.
    fn copy_bytes(&self) -> Result<u64, ProjectError> {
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
            ("annotation", "name tags notes"),
        ] {
            let width = fields
                .split_whitespace()
                .map(|name| format!("ifnull(octet_length({name}),0)"))
                .collect::<Vec<_>>()
                .join("+");
            let sql = format!("SELECT ifnull(max({width}),0) FROM main.{table}");
            widest = widest.max(self.link.query_row(&sql, [], |row| row.get(0))?);
        }
        // Source columns, bound values, the trigger and the encoded row.
        Ok(widest.saturating_mul(4))
    }

    fn add_new(&self, state: i64) -> Result<(), ProjectError> {
        let fresh = self.base.is_none();
        let act = self.link.unchecked_transaction()?;
        if fresh {
            format::create(&self.link, TARGET)?;
        }
        for table in format::TABLES.into_iter().chain(["annotation"]) {
            let insert = if table == "annotation" {
                "INSERT OR REPLACE"
            } else {
                "INSERT"
            };
            if fresh {
                self.link.execute(
                    &format!("{insert} INTO {TARGET}.{table} SELECT * FROM main.{table}"),
                    [],
                )?;
            } else {
                self.append(table, insert)?;
            }
        }
        let id = self.link.query_row(
            &format!("SELECT ifnull(max(id), 0) + 1 FROM {TARGET}.save"),
            [],
            |row| row.get(0),
        )?;
        let recorded = states::now()?;
        let digest = states::save_digest(id, &self.state_hash(state)?, &recorded);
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
        act.commit()?;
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
        changed_file::settled(destination).map_err(ProjectError::Read)?;
        let _held = memory::take(memory, "saving the project", 2 * memory::FIXED)?;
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
        let copy = if self.base.is_some() {
            Some(memory::take(
                memory,
                "copying the new project records",
                self.copy_bytes()?,
            )?)
        } else {
            None
        };
        let fill = |_: &mut _, _: &mut File, temporary: &Path| {
            let _copy = copy;
            self.fill(temporary, state).map_err(failed)
        };
        let reopen = |temporary: &Path| {
            let (reopened, held, _) = Store::attached::<M>(temporary, memory).map_err(failed)?;
            if held.stored() != model.stored() {
                return Err(io::Error::other("The new file holds another model."));
            }
            let (sha256, bytes) = hash(temporary)?;
            self.trusted().map_err(failed)?;
            changed_file::settled(destination)?;
            // Why: The rename follows at once, so only the file recognised at the start is replaced.
            if Seen::at(destination)? != *found {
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
            &mut SystemAtomicSaveIo,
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
