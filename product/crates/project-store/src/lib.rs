//! Keep a project in one file: the model, its history, recorded solves, runs of rule packs
//! and records of exchange.
//! A model file from before the project file still opens.
mod atomic_save;
mod changed_file;
#[cfg(feature = "compare-translations")]
pub mod comparison;
mod digests;
mod entries;
mod format;
mod library_input;
mod memory;
mod model_document_file;
mod model_document_save;
mod model_document_shape;
mod model_document_version;
mod project_open;
mod project_save;
pub mod references;
mod results_read;
mod results_write;
mod runs;
mod runs_read;
mod solves;
mod states;

pub use atomic_save::{AtomicSaveError, Durability, Stage};
pub use entries::{
    Axes, Binding, Comparison, Entry, EntryHead, Export, Import, ImportedValue, Item, Loss, Match,
    Source,
};
pub use format::{FORMAT_VERSION, NAME_BYTES};
pub use library_input::{LibraryInput, LibraryOrigin};
pub use memory::{Lease, Memory};
pub use model_document_file::{Opened, open};
pub use model_document_save::{Saved, save};
pub use model_document_shape::FileError;
pub use model_document_version::FileIdentity;
pub use project_open::{OpenedProject, Project, ProjectError, ProjectFile, ProjectSnapshot};
pub use project_save::SavedProject;
pub use results_read::{Need, SolveTable};
pub use runs::{
    Entered, Evaluation, Outcome, Place, Reason, Recorded, RowRead, Run, RunCase, RunRule,
    RunWarning,
};
pub use runs_read::{RunHead, RunPage, Standing};
pub use solves::{Annotation, CaseEnd, CaseOutcome, NewSolve, SolveHead, Solver, StateHead};

pub(crate) use project_open::Store;
