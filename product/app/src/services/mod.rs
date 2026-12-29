//! Compiled additions to the native session. A module and its declaration have the same stem.
use crate::{Argument, Handler, Layer, Service, close_guard::Loss, command_ingress::Request};
use crate::memory_pool::Lease;
use serde_json::Value;
use std::{
    any::{Any, TypeId},
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};
use swbpipe_model_records::model::Model;

automod::dir!("src/services");
inventory::collect!(Registration);

#[derive(Default)]
pub(crate) struct State(HashMap<TypeId, Box<dyn Any + Send>>);

impl State {
    pub(crate) fn get<T: Default + Send + 'static>(&mut self) -> &mut T {
        self.0
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::<T>::default())
            .downcast_mut::<T>()
            .expect("state is indexed by its own type")
    }
}

pub(crate) type SourceRead<'a> = dyn FnMut(&Model, &crate::SolveBytes) -> Answer + 'a;

pub(crate) struct Context<'a> {
    pub layer: Layer,
    pub model: &'a Model,
    pub revision: u64,
    pub catalogue: &'a crate::Capabilities,
    pub pack: &'a dyn Fn() -> Value,
    pub pack_revision: u64,
    pub result: &'a dyn Fn(&str, u64) -> Result<std::sync::Arc<crate::SolveBytes>, String>,
    pub source: &'a dyn Fn(&str, u64, &mut SourceRead<'_>) -> Answer,
    pub state: &'a mut State,
}

pub(crate) struct ProjectRead<'a> {
    pub project: Option<&'a swbpipe_project_store::Project>,
    pub memory: &'a dyn swbpipe_project_store::Memory,
    pub catalogue: &'a crate::Capabilities,
    pub revision: u64,
}

impl<'a> ProjectRead<'a> {
    pub(crate) fn recorded(
        &self,
        args: &Value,
    ) -> Result<
        (&'a swbpipe_project_store::Project, swbpipe_project_store::SolveTable, swbpipe_results::reader::Identity),
        String,
    > {
        let project = self
            .project
            .ok_or("No solve is recorded in this project.")?;
        let solve = args["solve"].as_str().ok_or("Name a solve.")?;
        let table = project.table(solve).map_err(|e| e.to_string())?;
        let identity = table
            .recorded_identity(self.memory)
            .map_err(|e| e.to_string())?;
        if args["revision"] != identity.revision || args["state"] != identity.state {
            return Err("The solve does not belong to this state and revision.".into());
        }
        Ok((project, table, identity))
    }
}

pub(crate) type Answer = Result<Value, String>;
pub(crate) type Choice = Result<Option<PathBuf>, String>;
pub(crate) type Save = Box<dyn FnOnce(&dyn Fn() -> Choice) -> Answer + Send>;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Dialog {
    pub title: &'static str,
    pub file: &'static str,
    pub filter: &'static str,
    pub extension: &'static str,
    pub unavailable: &'static str,
}

pub(crate) struct Snapshot {
    pub model: Model,
}

pub(crate) type Receipt = serde_json::Map<String, Value>;

pub(crate) struct Opened {
    pub project: swbpipe_project_store::Project,
    pub snapshot: Snapshot,
    pub receipt: Receipt,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SourceDialog {
    pub title: &'static str,
    pub filter: &'static str,
    pub extension: &'static str,
    pub warning: &'static str,
    pub act: &'static str,
    pub unavailable: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Prompt {
    Save(Dialog),
    Open { dialog: SourceDialog, loss: Loss },
}

pub(crate) type Picker<'a> = dyn Fn(Prompt) -> Choice + 'a;

#[derive(Debug, Clone, Copy)]
pub(crate) enum DocumentFile {
    Replace(SourceDialog, fn(&Path, &dyn swbpipe_project_store::Memory) -> Result<Opened, String>),
    SaveProject(Dialog, fn(&Path, &swbpipe_project_store::Project, &Model, &dyn swbpipe_project_store::Memory) -> Result<Receipt, String>),
    Persist(Dialog, fn(&Path, &swbpipe_project_store::Project, &Snapshot) -> Result<Receipt, String>),
}

pub(crate) struct Retention {
    pub reply: Lease,
    pub publish: Box<dyn FnOnce(&mut State) -> Answer>,
}

#[derive(Debug)]
pub(crate) enum Implementation {
    Document(DocumentFile),
    ReadProject(fn(ProjectRead<'_>, &Request) -> Answer),
    Read(fn(Context<'_>, &Request) -> Answer),
    ReadGranted(fn(Context<'_>, &Request, &mut Lease) -> Answer),
    Release(fn(Context<'_>, &Request) -> Answer),
    Retain(SourceDialog, fn(&Path, Lease) -> Result<Retention, String>),
    ChooseOpen(SourceDialog, fn(&Path, &mut crate::memory_pool::Lease) -> Answer),
    ChooseSave(Dialog, fn(Context<'_>, &Request) -> Result<Save, String>),
}

#[derive(Debug)]
pub(crate) struct Registration {
    pub module: &'static str,
    pub implementation: Implementation,
    pub integers: &'static [&'static [&'static str]],
}

impl Registration {
    fn name(&self) -> &'static str {
        self.module.rsplit("::").next().unwrap()
    }

    fn handler(&self) -> Handler {
        match self.implementation {
            Implementation::Document(DocumentFile::Replace(..)) => Handler::ReplaceDocument,
            Implementation::Document(DocumentFile::Persist(..) | DocumentFile::SaveProject(..)) => Handler::PersistDocument,
            Implementation::Read(_) | Implementation::ReadGranted(_) | Implementation::ReadProject(_) => Handler::SessionRead,
            Implementation::Release(_) => Handler::ReleaseSource,
            Implementation::ChooseOpen(..) | Implementation::Retain(..) => Handler::ChooseOpen,
            Implementation::ChooseSave(..) => Handler::ChooseSave,
        }
    }
}

pub(crate) type Implementations = BTreeMap<&'static str, &'static Registration>;

pub(crate) fn bind(services: &BTreeMap<String, Service>) -> Result<Implementations, String> {
    bind_modules(services, inventory::iter::<Registration>)
}

fn bind_modules(
    services: &BTreeMap<String, Service>,
    modules: impl IntoIterator<Item = &'static Registration>,
) -> Result<Implementations, String> {
    let mut found = BTreeMap::new();
    for entry in modules {
        let name = entry.name();
        let Some(service) = services.get(name).filter(|s| s.handler == entry.handler()) else {
            return Err(format!(
                "Missing or incompatible service declaration for {name}"
            ));
        };
        for path in entry.integers {
            if path.len() < 2
                || path.iter().any(|key| key.is_empty())
                || !matches!(
                    service.arguments.get(path[0]),
                    Some(Argument::Object | Argument::Array)
                )
            {
                return Err(format!("Invalid nested integer path for {name}"));
            }
        }
        if found.insert(name, entry).is_some() {
            return Err(format!("Duplicate service implementation for {name}"));
        }
    }
    for service in services.values() {
        if (matches!(service.handler, Handler::SessionRead | Handler::ReleaseSource) || service.handler.chooser())
            && !found.contains_key(service.name.as_str())
        {
            return Err(format!(
                "Missing service implementation for {}",
                service.name
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    static READ: Registration = Registration {
        module: "test::reading",
        implementation: Implementation::Read(|_, _| {
            panic!("registration must not call the handler")
        }),
        integers: &[],
    };

    fn declarations(handler: Handler) -> BTreeMap<String, Service> {
        let layers = if handler.chooser() || handler == Handler::ReleaseSource {
            vec![Layer::Window]
        } else {
            vec![Layer::Window, Layer::Assistant]
        };
        let service = Service {
            name: "reading".to_owned(),
            description: "Service registration trial".to_owned(),
            layers,
            handler,
            arguments: BTreeMap::from([("options".to_owned(), Argument::Object)]),
        };
        BTreeMap::from([(service.name.clone(), service)])
    }

    #[test]
    fn a_declared_read_or_pathless_save_requires_an_implementation() {
        for handler in [
            Handler::SessionRead,
            Handler::ReleaseSource,
            Handler::ChooseOpen,
            Handler::ChooseSave,
            Handler::PersistDocument,
            Handler::ReplaceDocument,
        ] {
            assert_eq!(
                bind_modules(&declarations(handler), []).unwrap_err(),
                "Missing service implementation for reading"
            );
        }
    }

    #[test]
    fn an_implementation_binds_exactly_once_and_only_to_its_declared_authority() {
        let read = declarations(Handler::SessionRead);
        assert_eq!(bind_modules(&read, [&READ]).unwrap().len(), 1);
        assert_eq!(
            bind_modules(&read, [&READ, &READ]).unwrap_err(),
            "Duplicate service implementation for reading"
        );
        for conflict in [BTreeMap::new(), declarations(Handler::ChooseSave)] {
            assert_eq!(
                bind_modules(&conflict, [&READ]).unwrap_err(),
                "Missing or incompatible service declaration for reading"
            );
        }
    }

    #[test]
    fn nested_integer_bindings_must_belong_to_a_declared_container() {
        static ROOT: Registration = Registration {
            module: "test::reading",
            implementation: Implementation::Read(|_, _| unreachable!()),
            integers: &[&["options"]],
        };
        static ABSENT: Registration = Registration {
            module: "test::reading",
            implementation: Implementation::Read(|_, _| unreachable!()),
            integers: &[&["missing", "ordinal"]],
        };
        static CHILD: Registration = Registration {
            module: "test::reading",
            implementation: Implementation::Read(|_, _| unreachable!()),
            integers: &[&["options", "ordinal"]],
        };
        let mut scalar = declarations(Handler::SessionRead);
        scalar
            .get_mut("reading")
            .unwrap()
            .arguments
            .insert("options".into(), Argument::Number);
        assert_eq!(
            bind_modules(&scalar, [&CHILD]).unwrap_err(),
            "Invalid nested integer path for reading"
        );
        assert!(bind_modules(&declarations(Handler::SessionRead), [&CHILD]).is_ok());
        for module in [&ROOT, &ABSENT] {
            assert_eq!(
                bind_modules(&declarations(Handler::SessionRead), [module]).unwrap_err(),
                "Invalid nested integer path for reading"
            );
        }
    }
}
