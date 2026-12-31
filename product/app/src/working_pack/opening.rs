//! Native handoff from the checked file reader. No path or file handle enters history.
use super::{Arc, Value, WorkingPack, cost};
use open_pipe_stress_operation_applier::editor::{History, OpenCost};
use std::sync::Weak;
use swbpipe_rules::pack_file::{FileIdentity, Pack};

/// A decoded file awaiting the person's open. The caller owns file access,
/// authority, revision checks and admission. No document edits are inferred.
pub struct PackOpening {
    document: WorkingPack,
    file: FileIdentity,
}

impl PackOpening {
    /// Reserve this in addition to the reader's retained charge before preparing.
    /// The tree and file identity move from the decoded pack without a copy.
    pub fn preparation_bytes() -> usize {
        cost::shared::<Value>()
    }

    /// Refuse drafts, including drafts edited from a saved pack.
    pub fn prepare(pack: Pack) -> Option<Self> {
        let (content, file) = pack.into_saved()?;
        Some(Self {
            document: WorkingPack {
                content: Some(Arc::new(content)),
                ..WorkingPack::default()
            },
            file,
        })
    }

    /// Reserve this history peak before installation. Separately cover the
    /// request, reply, ordinary edits, other histories and caller's file records.
    pub fn cost(
        &self,
        history: &History<'_, WorkingPack>,
        request: &str,
    ) -> Result<OpenCost, String> {
        history.open_cost(request, &self.document)
    }

    /// Install under the same lock as the final cost and revision checks.
    /// Keep the returned record keyed by step for as long as replay can reach it.
    pub fn install(
        self,
        history: &mut History<'_, WorkingPack>,
        request: &str,
    ) -> Result<OpenedPackFile, String> {
        history.open_other(request, self.document)?;
        let (step, opening) = history
            .last_open_identity()
            .expect("just installed an open");
        Ok(OpenedPackFile {
            step,
            opening,
            file: self.file,
        })
    }
}

/// Caller-owned origin. It identifies the original bytes through edits,
/// without claiming that the current draft is saved or choosing a save target.
pub struct OpenedPackFile {
    step: u64,
    opening: Weak<WorkingPack>,
    file: FileIdentity,
}

impl OpenedPackFile {
    pub fn step(&self) -> u64 {
        self.step
    }

    /// Reject undone, superseded or foreign opens. Step numbers alone can
    /// coincide across histories, including after replacing the model.
    pub fn opened_from(&self, history: &History<'_, WorkingPack>) -> Option<&FileIdentity> {
        let (step, opening) = history.last_open_identity()?;
        (step == self.step && Weak::ptr_eq(&self.opening, &opening)).then_some(&self.file)
    }
}
