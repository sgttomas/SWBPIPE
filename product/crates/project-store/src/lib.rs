//! Read a model through the records validator and save its canonical bytes atomically.
mod atomic_save;
#[cfg(feature = "compare-translations")]
pub mod comparison;
mod model_document_file;
mod model_document_save;
mod model_document_shape;
mod model_document_version;

pub use atomic_save::{AtomicSaveError, Durability, Stage};
pub use model_document_file::{Opened, open};
pub use model_document_save::{Saved, save};
pub use model_document_shape::FileError;
pub use model_document_version::FileIdentity;
