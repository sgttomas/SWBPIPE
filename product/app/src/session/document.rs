//! The session holds one open document. Only the comparison binary can open
//! a translated solver model that has no editable record representation.
use super::*;
use std::borrow::Cow;

// Why: Reading typed records can lose which optional fields were present on the wire.
#[cfg(test)]
pub(super) struct Translation {
    request: Arc<Value>,
    state: String,
}

#[derive(Clone)]
pub(super) enum Held<T> {
    Records(T),
    #[cfg(test)]
    Translated(Arc<Translation>),
    #[cfg(test)]
    Archived(String),
}

impl<T> Held<T> {
    pub(super) fn records(&self) -> Result<&T, String> {
        match self {
            Self::Records(document) => Ok(document),
            #[cfg(test)]
            Self::Translated(_) => Err("The translated model has no editable records".into()),
            #[cfg(test)]
            Self::Archived(_) => Err("An archived result has no editable records".into()),
        }
    }

    pub(super) fn records_mut(&mut self) -> Result<&mut T, String> {
        match self {
            Self::Records(document) => Ok(document),
            #[cfg(test)]
            Self::Translated(_) => Err("The translated model has no editable records".into()),
            #[cfg(test)]
            Self::Archived(_) => Err("An archived result has no editable records".into()),
        }
    }
}

impl<D: Document> Held<History<'_, D>> {
    pub(super) fn projection(&self) -> Result<(Cow<'_, Value>, String), String> {
        match self {
            Self::Records(editor) => {
                let model = editor.model();
                Ok((Cow::Owned(model.straight_static_input()?), model.state_id()))
            }
            #[cfg(test)]
            Self::Translated(input) => Ok((Cow::Borrowed(&input.request), input.state.clone())),
            #[cfg(test)]
            Self::Archived(_) => Err("An archived result cannot start a solve".into()),
        }
    }

    pub(super) fn snapshot(&self) -> Arc<Held<Model>> {
        Arc::new(match self {
            Self::Records(editor) => Held::Records(editor.model().clone()),
            #[cfg(test)]
            Self::Translated(input) => Held::Translated(Arc::clone(input)),
            #[cfg(test)]
            Self::Archived(state) => Held::Archived(state.clone()),
        })
    }
}

impl Held<Model> {
    pub(super) fn label_source(&self) -> Option<&Model> {
        match self {
            Self::Records(model) => Some(model),
            // Why: Only the comparison binary can read a result with no editable records.
            #[cfg(test)]
            Self::Translated(_) | Self::Archived(_) => None,
        }
    }

    pub(super) fn state_id(&self) -> String {
        match self {
            Self::Records(model) => model.state_id(),
            #[cfg(test)]
            Self::Translated(input) => input.state.clone(),
            #[cfg(test)]
            Self::Archived(state) => state.clone(),
        }
    }
}

#[cfg(test)]
struct ComparisonFolder(std::path::PathBuf);

#[cfg(test)]
impl ComparisonFolder {
    fn create() -> Result<Self, String> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
        let name = format!("swbpipe-reopen-{:032x}", u128::from_be_bytes(bytes));
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
        Ok(Self(folder))
    }
}

#[cfg(test)]
impl Drop for ComparisonFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("model.json"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[cfg(test)]
impl<'a> Session<'a, ()> {
    pub(crate) fn reopened_translation(
        list: &'a Capabilities,
        input: &Value,
        revision: u64,
        jobs: SolveJobRegistry,
    ) -> Result<(Self, swbpipe_project_store::FileIdentity), String> {
        use swbpipe_model_records::binary64::engineering::Canonical;
        use swbpipe_project_store::{Durability, comparison};
        let expected = Canonical::parse(&input.to_string())?;
        let folder = ComparisonFolder::create()?;
        let path = folder.0.join("model.json");
        let saved = comparison::save(&path, input).map_err(|e| e.to_string())?;
        assert!(!saved.replaced);
        assert_eq!(saved.durability, Durability::Synced);
        let (file, reopened) = comparison::open(&path).map_err(|e| e.to_string())?;
        assert_eq!(file, saved.file);
        assert_eq!(file.bytes, expected.text().len());
        assert_eq!(file.sha256, expected.sha256());
        assert_eq!(file.state, file.sha256);
        assert_eq!(file.schema_version, input["model"]["schema_version"]);
        assert_eq!(Canonical::parse(&reopened.to_string())?, expected);
        let session = Self::translated(list, Arc::new(reopened), revision, jobs)?;
        assert!(session.state().solved.is_empty());
        assert!(session.0.events.lock().unwrap().sources.is_empty());
        Ok((session, file))
    }

    pub(crate) fn translated(
        list: &'a Capabilities,
        input: Arc<Value>,
        revision: u64,
        jobs: SolveJobRegistry,
    ) -> Result<Self, String> {
        use swbpipe_case_solving::LinearStaticPreviewRequest;
        use swbpipe_model_records::binary64::engineering::Canonical;

        if revision == 0 {
            return Err("A translated model requires a positive revision".into());
        }
        // Why: Serde alone can accept a positional record where the public solver requires an object.
        LinearStaticPreviewRequest::solve_input_checks_value(input.as_ref().clone())?;
        let state = Canonical::parse(&input.to_string())?.sha256();
        let model = Translation {
            request: input,
            state,
        };
        let state = Open::new(Held::Translated(Arc::new(model)), revision);
        Self::resume(Checkpoint::initial(list, state), jobs, Bindings::new())
    }
}
