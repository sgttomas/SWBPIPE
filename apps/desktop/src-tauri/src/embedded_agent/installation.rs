//! Bind the chooser's exact path and the supplier observation shown in Settings
//! to a Start. An update in place (including a retargeted symlink) requires a
//! new observation. A later observation never changes the running session.
use super::supplier::{self, Identity, SelectedSupplier, Standing};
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
    /// Start keeps the admitted file handle through exec. A settings read
    /// releases it as soon as the observation has been presented.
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
}
impl Shown {
    pub fn new(observation: Observed, ticket: String) -> Self {
        Self { observation, ticket }
    }
    pub fn same_observation(&self, observation: &Observed) -> bool {
        self.observation == *observation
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
    fn only_the_inspected_path_bytes_and_standing_keep_the_displayed_ticket() {
        let path = "/chosen/codex";
        let shown = Shown::new(observed(path, 'a', Standing::Unchecked), "prior".into());
        assert_eq!(serde_json::to_value(shown.view()).unwrap()["state"], "unchecked");
        assert!(shown.selection("forged").is_none());
        assert!(shown.selection("prior").is_some());
        assert!(shown.same_observation(&observed(path, 'a', Standing::Unchecked)));
        assert!(!shown.same_observation(&observed(path, 'b', Standing::Unchecked)));
        assert!(!shown.same_observation(&observed("/another/codex", 'a', Standing::Unchecked)));
        assert!(!shown.same_observation(&observed(path, 'a', Standing::Checked)));
        let blocked = Shown::new(observed(path, 'a', Standing::KnownBad), "blocked".into());
        let blocked_view = serde_json::to_value(blocked.view()).unwrap();
        assert_eq!(blocked_view["state"], "known_bad");
        assert!(blocked_view.get("identity").is_none());
        assert!(blocked.selection("blocked").is_none());
    }
}
