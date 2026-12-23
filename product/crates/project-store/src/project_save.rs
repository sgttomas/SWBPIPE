//! Save the open project's file and everything added since as one new file.
use crate::{
    AtomicSaveError, Durability, FileError, Project, ProjectError, ProjectFile, Store,
    atomic_save::{self, AtomicSaveIo, SystemAtomicSaveIo},
    changed_file::{self, Now, Seen},
    format,
    memory::{self, Memory},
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

struct Request<'a> {
    destination: &'a Path,
    model: &'a Model,
    state: i64,
    doubtful: bool,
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

    fn add_new(&self, state: i64) -> Result<(), ProjectError> {
        let fresh = self.base.is_none();
        let act = self.link.unchecked_transaction()?;
        if fresh {
            format::create(&self.link, TARGET)?;
        }
        for table in format::TABLES {
            self.link.execute(
                &format!("INSERT INTO {TARGET}.{table} SELECT * FROM main.{table}"),
                [],
            )?;
        }
        self.link.execute(
            &format!("INSERT OR REPLACE INTO {TARGET}.annotation SELECT * FROM main.annotation"),
            [],
        )?;
        self.link.execute(
            &format!(
                "INSERT INTO {TARGET}.save
                 SELECT ifnull(max(id), 0) + 1, ?1, ?2 FROM {TARGET}.save"
            ),
            rusqlite::params![state, states::now()?],
        )?;
        if fresh {
            format::seal(&self.link, TARGET)?;
        }
        act.commit()?;
        for table in ["save", "solve", "piece", "entry"] {
            let mut check = self
                .link
                .prepare(&format!("PRAGMA {TARGET}.foreign_key_check({table})"))?;
            if check.exists([])? {
                return Err(ProjectError::Damaged(format!(
                    "A {table} names a record the project does not have."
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

    fn doubtful(&self, destination: &Path) -> Result<bool, ProjectError> {
        let Some(base) = &self.base else {
            return Ok(false);
        };
        changed_file::may_replace(destination, &base.path, &base.seen)?;
        let now = changed_file::compare(&base.path, &base.seen).map_err(ProjectError::Read)?;
        Ok(now == Now::Rewritten)
    }

    fn forget_state(&mut self, id: i64) -> Result<(), ProjectError> {
        self.link
            .execute("DELETE FROM main.state WHERE id = ?1", [id])?;
        self.held.pop();
        Ok(())
    }

    fn save(
        &mut self,
        destination: &Path,
        model: &Model,
        memory: &dyn Memory,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        let doubtful = self.doubtful(destination)?;
        changed_file::settled(destination).map_err(ProjectError::Read)?;
        let _held = memory::take(memory, "saving the project", 2 * memory::FIXED)?;
        let fresh = self.state_row(&model.state_id())?.is_none();
        let hash_of_state = self.record_state(model, memory)?;
        let state = self.state_known(&hash_of_state)?;
        let request = Request {
            destination,
            model,
            state,
            doubtful,
            memory,
        };
        let outcome = self.replace(&request, operations, log);
        if outcome.is_err() && fresh {
            // Why: A state only this save would have recorded was never saved.
            self.forget_state(state)?;
        }
        outcome
    }

    fn replace(
        &mut self,
        request: &Request<'_>,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        let Request {
            destination,
            model,
            state,
            doubtful,
            memory,
        } = *request;
        let fill =
            |_: &mut _, _: &mut File, temporary: &Path| self.fill(temporary, state).map_err(failed);
        let reopen = |temporary: &Path| {
            let (reopened, held, _) = Store::attached(temporary, memory).map_err(failed)?;
            if held.stored() != model.stored() {
                return Err(io::Error::other("The new file holds another model."));
            }
            if doubtful {
                reopened.verify_all(memory).map_err(failed)?;
            }
            let (sha256, bytes) = hash(temporary)?;
            // Why: Another program may have changed the place while the new file was written.
            if self.doubtful(destination).map_err(failed)? && !doubtful {
                return Err(failed(ProjectError::Changed));
            }
            changed_file::settled(destination)?;
            Ok((reopened, sha256, bytes))
        };
        let (replaced, durability, (mut reopened, sha256, bytes)) =
            atomic_save::place(destination, operations, fill, reopen, log).map_err(reason)?;
        if let Some(base) = &mut reopened.base {
            base.path = destination.to_owned();
            // Why: If the new file has already been replaced, what is attached is still whole.
            if let Ok(seen) = Seen::at(destination)
                && seen.same_file(&base.seen)
            {
                base.seen = seen;
            }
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
        model: &Model,
        memory: &dyn Memory,
        operations: &mut impl AtomicSaveIo,
        log: &mut impl Write,
    ) -> Result<SavedProject, ProjectError> {
        self.lock()
            .save(destination, model, memory, operations, log)
    }
}
