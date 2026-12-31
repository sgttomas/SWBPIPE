//! Check the model using the open path before the first filesystem change.
use crate::{
    Durability, FileError, FileIdentity, Project, ProjectError,
    atomic_save::{self, AtomicSaveIo, Pinned},
    changed_file::{self, Origin, Seen},
    model_document_shape::{self, FileModel},
};
use serde::Serialize;
use std::{io, path::Path};
use swbpipe_model_records::model::Model;

#[derive(Debug, Serialize)]
pub struct Saved {
    pub file: FileIdentity,
    pub replaced: bool,
    pub durability: Durability,
}

/// Write only the model held by the native session. The caller chooses the destination.
pub fn save(destination: &Path, model: &Model) -> Result<Saved, FileError> {
    save_input(destination, model)
}

pub(crate) fn save_input<M: FileModel>(destination: &Path, model: &M) -> Result<Saved, FileError> {
    save_bytes::<M>(
        destination,
        model.stored().as_bytes(),
        &mut Pinned::default(),
        &mut io::stderr(),
    )
}

fn checked<M: FileModel>(destination: &Path, bytes: &[u8]) -> Result<FileIdentity, FileError> {
    let reopened = model_document_shape::read::<M>(bytes)?;
    Ok(FileIdentity::describe(destination, &reopened, bytes))
}

pub(crate) fn save_bytes<M: FileModel>(
    destination: &Path,
    bytes: &[u8],
    operations: &mut impl AtomicSaveIo,
    log: &mut impl io::Write,
) -> Result<Saved, FileError> {
    let file = checked::<M>(destination, bytes)?;
    let (replaced, durability) =
        atomic_save::write(destination, bytes, operations, log).map_err(FileError::Write)?;
    Ok(Saved {
        file,
        replaced,
        durability,
    })
}

impl Project {
    /// Save only the model without replacing the project that holds its history.
    pub fn save_model(&self, destination: &Path, model: &Model) -> Result<Saved, ProjectError> {
        self.save_model_with(destination, model, &mut Pinned::default())
    }

    pub(crate) fn save_model_with(
        &self,
        destination: &Path,
        model: &Model,
        operations: &mut impl AtomicSaveIo,
    ) -> Result<Saved, ProjectError> {
        let found = Seen::at(destination).map_err(ProjectError::Read)?;
        let mut store = self.lock();
        let mut remember = store.origin.is_none();
        if let Some(origin) = &store.origin {
            let same = origin.same_file(found.as_ref());
            if same && store.base.is_some() {
                return Err(ProjectError::Refused(
                    "A model file would erase the open project's history. Use Save As and choose a new name."
                        .into(),
                ));
            }
            if !origin
                .may_replace(found.as_ref())
                .map_err(ProjectError::Read)?
            {
                return Err(ProjectError::Changed);
            }
            remember = same;
        }
        atomic_save::require_new(found.is_some())?;
        changed_file::settled(destination).map_err(ProjectError::Read)?;
        let bytes = model.stored().as_bytes();
        let file = checked::<Model>(destination, bytes).map_err(ProjectError::File)?;
        let confirm = |temp: &Path, prior: Option<&std::fs::Metadata>| {
            let next = remember.then(|| Origin::open(temp)).transpose()?;
            changed_file::settled(destination)?;
            if prior.map(Seen::of) != found || Seen::at(destination)? != found {
                return Err(io::Error::other(ProjectError::Changed));
            }
            Ok(next)
        };
        let (replaced, durability, next) = atomic_save::place(
            destination,
            operations,
            atomic_save::write_bytes(bytes),
            confirm,
            &mut io::stderr(),
        )
        .map_err(|error| ProjectError::File(FileError::Write(error)))?;
        if let Some(mut origin) = next {
            origin.path = destination.to_owned();
            store.origin = Some(origin);
        }
        Ok(Saved {
            file,
            replaced,
            durability,
        })
    }
}
