//! Bind the chooser's exact path and the supplier observation shown in Settings
//! to a Start. The file identified when its status is shown is held open and is
//! the one Start launches. Any change to it, a same-bytes rewrite or reinstall
//! and a retargeted symlink included, requires a new observation. A later
//! observation never changes the running session.
use super::supplier::{self, Identified, Identity, SelectedSupplier, Standing};
use crate::solve_jobs::SolveJobRegistry;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Observed {
    None,
    Unusable { path: PathBuf, reason: &'static str },
    Selected { path: PathBuf, identity: Identity },
}
impl Observed {
    /// Opens, hashes and version-probes the file at `path`: identification, done
    /// when the installation is shown, never by Start.
    pub fn open(path: Option<PathBuf>, registry: &SolveJobRegistry) -> Result<(Self, Option<SelectedSupplier>), ()> {
        let Some(path) = path else { return Ok((Self::None, None)) };
        let lease = registry
            .acquire_interactive_ingress(supplier::STARTUP_BYTES)
            .map_err(|_| ())?;
        Ok(match SelectedSupplier::open(&path, Arc::new(lease)) {
            Ok(selected) => (
                Self::Selected {
                    path,
                    identity: selected.identity().clone(),
                },
                Some(selected),
            ),
            Err(error) => (
                Self::Unusable {
                    path,
                    reason: error.code(),
                },
                None,
            ),
        })
    }
}

/// Only runnable observations carry a ticket. The webview cannot promote
/// an observation's standing or choose a path by constructing a Start.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum View<'a> {
    None,
    Unusable {
        path: &'a Path,
        reason: &'static str,
    },
    Checked {
        path: &'a Path,
        version: &'a str,
        identity: &'a str,
    },
    KnownBad {
        path: &'a Path,
        version: &'a str,
    },
    Unchecked {
        path: &'a Path,
        version: &'a str,
        identity: &'a str,
    },
}

pub(super) struct Shown {
    observation: Observed,
    ticket: String,
    held: Option<Identified>,
}
impl Shown {
    pub fn new(observation: Observed, ticket: String, held: Option<Identified>) -> Self {
        Self { observation, ticket, held }
    }
    /// The shown installation is the chosen path's, and the file identified for it
    /// is still held and unchanged, so showing it again needs no new identification.
    pub fn still_held(&self, path: Option<&Path>) -> bool {
        matches!(&self.observation, Observed::Selected { path: shown, .. } if Some(shown.as_path()) == path)
            && self.held.as_ref().is_some_and(|held| held.recheck().is_ok())
    }
    /// What Start launches for this ticket: the held file, still the chosen path's
    /// and unchanged. Anything else is an installation that changed.
    pub fn held_for(&self, ticket: &str, path: Option<&Path>) -> Option<(&Path, &Identified)> {
        let shown = self.selection(ticket)?;
        if Some(shown) != path {
            return None;
        }
        let held = self.held.as_ref()?;
        held.recheck().ok()?;
        Some((shown, held))
    }
    pub fn selection(&self, ticket: &str) -> Option<&Path> {
        match &self.observation {
            Observed::Selected { path, identity } if self.ticket == ticket && identity.standing != Standing::KnownBad => {
                Some(path)
            }
            _ => None,
        }
    }
    pub fn view(&self) -> View<'_> {
        match &self.observation {
            Observed::None => View::None,
            Observed::Unusable { path, reason } => View::Unusable { path, reason },
            Observed::Selected {
                path,
                identity: selected,
            } => {
                let (version, identity) = (selected.version.as_str(), self.ticket.as_str());
                match selected.standing {
                    Standing::Checked => View::Checked { path, version, identity },
                    Standing::Unchecked => View::Unchecked { path, version, identity },
                    Standing::KnownBad => View::KnownBad { path, version },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(path: &str, digest: char, standing: Standing) -> Observed {
        Observed::Selected {
            path: path.into(),
            identity: Identity {
                version: "0.171.0".into(),
                target: "aarch64-apple-darwin".into(),
                sha256: digest.to_string().repeat(64),
                standing,
            },
        }
    }

    #[test]
    fn only_a_runnable_ticket_selects_and_a_known_bad_version_never_does() {
        let path = "/chosen/codex";
        let shown = Shown::new(observed(path, 'a', Standing::Unchecked), "prior".into(), None);
        assert_eq!(serde_json::to_value(shown.view()).unwrap()["state"], "unchecked");
        assert!(shown.selection("forged").is_none());
        assert!(shown.selection("prior").is_some());
        // Nothing is held for this observation, so Start has nothing to launch.
        assert!(shown.held_for("prior", Some(Path::new(path))).is_none());
        assert!(!shown.still_held(Some(Path::new(path))));
        let blocked = Shown::new(observed(path, 'a', Standing::KnownBad), "blocked".into(), None);
        let blocked_view = serde_json::to_value(blocked.view()).unwrap();
        assert_eq!(blocked_view["state"], "known_bad");
        assert!(blocked_view.get("identity").is_none());
        assert!(blocked.selection("blocked").is_none());
    }
}
