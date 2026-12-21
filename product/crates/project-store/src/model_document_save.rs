//! Check the model using the open path before the first filesystem change.
use crate::{
    Durability, FileError, FileIdentity,
    atomic_save::{self, AtomicSaveIo, SystemAtomicSaveIo},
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
        &mut SystemAtomicSaveIo,
        &mut io::stderr(),
    )
}

pub(crate) fn save_bytes<M: FileModel>(
    destination: &Path,
    bytes: &[u8],
    operations: &mut impl AtomicSaveIo,
    log: &mut impl io::Write,
) -> Result<Saved, FileError> {
    let reopened = model_document_shape::read::<M>(bytes)?;
    let file = FileIdentity::describe(destination, &reopened, bytes);
    let (replaced, durability) =
        atomic_save::write(destination, bytes, operations, log).map_err(FileError::Write)?;
    Ok(Saved {
        file,
        replaced,
        durability,
    })
}
