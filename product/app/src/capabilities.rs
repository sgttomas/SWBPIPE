//! Every model edit comes from the editor's own catalogue. The other capabilities live beside this crate.
use crate::resources::{self, Files};
use open_pipe_stress_operation_applier::editor::{Action, Arguments, Catalogue, Definition};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_results::reader::Kinds;

pub(crate) static OPERATIONS: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/operations.json"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Window,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Argument {
    Text,
    Integer,
    Number,
    Object,
    Array,
    Flag,
    Path,
}

impl Argument {
    fn admits(self, value: &Value) -> bool {
        match self {
            Self::Text | Self::Path => value.as_str().is_some_and(|v| !v.trim().is_empty()),
            Self::Number => value.is_number(),
            Self::Integer => value.is_u64(),
            Self::Object => value.is_object(),
            Self::Array => value.is_array(),
            Self::Flag => value.is_boolean(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handler {
    Catalogue,
    Model,
    Pack,
    Record,
    CanonicalValue,
    DisplayNumbers,
    ConvertQuantities,
    DeriveShearModulus,
    CheckDocument,
    PreviewConditionSource,
    SessionRead,
    ReleaseSource,
    ChooseOpen,
    ChooseSave,
    ReplaceDocument,
    PersistDocument,
    Batch,
    Preview,
    Weight,
    Solve,
    Status,
    Result,
    ResultPage,
    ResultArray,
    SolvedRecord,
    DiscardPreview,
    History,
    Undo,
    Redo,
    UndoChange,
    RedoChange,
    UndoRequest,
    Stop,
    Read,
    OpenFile,
    ImportFile,
    SaveFile,
    ExportFile,
    PrintFile,
    DeleteFile,
    Provider,
    Key,
}

impl Handler {
    pub(crate) fn document(self) -> bool {
        matches!(self, Self::ReplaceDocument | Self::PersistDocument)
    }

    pub(crate) fn chooser(self) -> bool {
        matches!(self, Self::ChooseOpen | Self::ChooseSave) || self.document()
    }

    fn personal(self) -> bool {
        match self {
            Self::OpenFile
            | Self::ImportFile
            | Self::SaveFile
            | Self::ExportFile
            | Self::PrintFile
            | Self::DeleteFile
            | Self::Provider
            | Self::Key
            | Self::ReleaseSource
            | Self::Stop => true,
            _ => self.chooser(),
        }
    }
    pub(crate) fn extension(self) -> bool {
        self == Self::Read
            || (self.personal() && !matches!(self, Self::Stop | Self::ReleaseSource) && !self.chooser())
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub name: String,
    pub description: String,
    pub layers: Vec<Layer>,
    pub handler: Handler,
    pub arguments: BTreeMap<String, Argument>,
}

impl Service {
    fn validate(&self) -> Result<(), String> {
        if !identifier(&self.name) || self.description.trim().is_empty() {
            return Err("A capability needs a name and description".into());
        }
        let layers: BTreeSet<_> = self.layers.iter().copied().collect();
        if !layers.contains(&Layer::Window)
            || layers.len() != self.layers.len()
            || layers.contains(&Layer::Assistant) == self.handler.personal()
        {
            return Err(format!("Invalid layers for {}", self.name));
        }
        if (self.handler.document() || self.handler == Handler::ChooseOpen) && !self.arguments.is_empty() {
            return Err(format!("A document choice takes no arguments: {}", self.name));
        }
        for (key, kind) in &self.arguments {
            if !identifier(key)
                || [
                    "model",
                    "document",
                    "pack",
                    "author",
                    "approval",
                    "acceptance",
                ]
                .contains(&key.as_str())
            {
                return Err(format!("Invalid argument {}.{key}", self.name));
            }
            if (!self.handler.personal()
                || self.handler.chooser()
                || self.handler == Handler::ReleaseSource)
                && (*kind == Argument::Path || key == "path" || key.ends_with("_path"))
            {
                return Err(format!("{} cannot name a file", self.name));
            }
        }
        Ok(())
    }

    pub(crate) fn check(&self, args: &Value) -> Result<(), String> {
        let args = args.as_object().ok_or("Use named arguments")?;
        if args.len() != self.arguments.len() {
            return Err(format!("Wrong arguments for {}", self.name));
        }
        for (name, kind) in &self.arguments {
            if !args.get(name).is_some_and(|v| kind.admits(v)) {
                return Err(format!("Missing or invalid {}.{name}", self.name));
            }
        }
        Ok(())
    }
}

fn identifier(text: &str) -> bool {
    text.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:-".contains(c))
}

pub(crate) enum Capability<'a> {
    Operation(&'a Definition),
    Service(&'a Service),
}

#[derive(Serialize)]
struct OperationInfo<'a> {
    name: &'a str,
    description: &'a str,
    layers: [Layer; 2],
    operation: &'a Action,
    example: &'a Arguments,
}

impl Capability<'_> {
    pub(crate) fn pack(&self) -> bool {
        match self {
            Self::Operation(Definition {
                effect: Action::Other { .. },
                ..
            }) => true,
            _ => false,
        }
    }
    pub(crate) fn description(&self) -> Value {
        match self {
            Self::Operation(op) => crate::wire::value(OperationInfo {
                name: &op.name,
                description: &op.description,
                layers: [Layer::Window, Layer::Assistant],
                operation: &op.effect,
                example: &op.example,
            }),
            Self::Service(service) => serde_json::to_value(service).unwrap(),
        }
    }
}

#[derive(Debug)]
pub struct Capabilities {
    pub(crate) operations: Catalogue,
    services: BTreeMap<String, Service>,
    pub(crate) kinds: Arc<Kinds>,
    pub(crate) implementations: crate::services::Implementations,
}

impl Capabilities {
    pub fn discover(operations: &Path, services: &Path, kinds: &Path) -> Result<Self, String> {
        let operations = Catalogue::discover(operations)?;
        Self::combine(
            operations,
            resources::read(services)?,
            Arc::new(Kinds::discover(kinds)?),
        )
    }

    /// The installed catalogue is fixed at build time, even after an incremental removal.
    pub fn installed() -> Result<Self, String> {
        Self::from_context(&crate::context())
    }

    pub(crate) fn from_context(context: &tauri::Context<tauri::Wry>) -> Result<Self, String> {
        let assets = context.assets();
        // Why: The iterator may hold compressed bytes. Only get() returns the original asset.
        Self::from_assets(assets.iter().map(|(key, _)| key), |key| {
            assets.get(&key.into())
        })
    }

    pub(crate) fn from_assets<'a>(
        keys: impl IntoIterator<Item = std::borrow::Cow<'a, str>>,
        get: impl Fn(&str) -> Option<std::borrow::Cow<'a, [u8]>>,
    ) -> Result<Self, String> {
        const KINDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/kinds.json"));
        let commands: Files = serde_json::from_slice(OPERATIONS).unwrap();
        let declarations: Files = serde_json::from_slice(KINDS).unwrap();
        let mut extra = Files::new();
        for key in keys {
            if !key.ends_with(".json") {
                continue;
            }
            let bytes = get(&key).ok_or("Unavailable application declaration")?;
            let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            extra.insert(Path::new(key.as_ref()).to_owned(), text.to_owned());
        }
        Self::from_bundle([commands, extra], declarations.into_values().collect())
    }

    pub(crate) fn from_bundle(
        [operations, services]: [Files; 2],
        declarations: Vec<String>,
    ) -> Result<Self, String> {
        Self::combine(
            Catalogue::from_resources(operations)?,
            services,
            Arc::new(Kinds::from_resources(declarations)?),
        )
    }

    fn combine(operations: Catalogue, services: Files, kinds: Arc<Kinds>) -> Result<Self, String> {
        let mut map = BTreeMap::new();
        for raw in services.into_values() {
            let spec: Service =
                serde_json::from_str(Canonical::parse(&raw)?.text()).map_err(|e| e.to_string())?;
            spec.validate()?;
            let name = spec.name.clone();
            if operations.operation(&name).is_ok() || map.insert(name.clone(), spec).is_some() {
                return Err(format!("Duplicate capability {name}"));
            }
        }
        if map.is_empty() {
            return Err("No capabilities supplied".into());
        }
        Ok(Self {
            operations,
            implementations: crate::services::bind(&map)?,
            services: map,
            kinds,
        })
    }

    pub fn descriptions(&self, layer: Layer) -> BTreeMap<String, Value> {
        let mut entries = BTreeMap::new();
        for op in self.operations.operations() {
            entries.insert(op.name.clone(), Capability::Operation(op).description());
        }
        for service in self.services.values().filter(|s| s.layers.contains(&layer)) {
            entries.insert(
                service.name.clone(),
                Capability::Service(service).description(),
            );
        }
        entries
    }

    pub(crate) fn bindings(&self) -> impl Iterator<Item = &Service> {
        self.services.values().filter(|s| s.handler.extension())
    }

    pub(crate) fn resolve(&self, layer: Layer, name: &str) -> Result<Capability<'_>, String> {
        if let Ok(op) = self.operations.operation(name) {
            return Ok(Capability::Operation(op));
        }
        self.services
            .get(name)
            .filter(|s| s.layers.contains(&layer))
            .map(Capability::Service)
            .ok_or_else(|| format!("Unknown or unavailable capability {name}"))
    }
}

#[test]
fn release_is_personal_and_cannot_be_bound_as_a_path_or_host_extension() {
    let mut service = Service {
        name: "release_trial".into(),
        layers: vec![Layer::Window],
        handler: Handler::ReleaseSource,
        arguments: BTreeMap::from([("instance".into(), Argument::Text)]),
        description: "Release a trial source".into(),
    };
    service.validate().unwrap();
    assert!(!service.handler.extension());
    assert!(!service.handler.chooser());
    service.layers.push(Layer::Assistant);
    assert!(service.validate().is_err());
    service.layers.pop();
    service.arguments.insert("instance".into(), Argument::Path);
    assert!(service.validate().is_err());
}

#[test]
fn document_bindings_require_a_person_and_accept_no_path_or_content_from_the_page() {
    for handler in [Handler::ReplaceDocument, Handler::PersistDocument, Handler::ChooseOpen] {
        assert!(!handler.extension());
        let mut service = Service {
            name: "document_trial".to_owned(),
            layers: vec![Layer::Window],
            handler,
            arguments: BTreeMap::new(),
            description: "Try a document".into(),
        };
        service.validate().unwrap();
        for layers in [vec![], vec![Layer::Assistant], vec![Layer::Window, Layer::Assistant]] {
            service.layers = layers;
            assert!(service.validate().is_err());
        }
        service.layers = vec![Layer::Window];
        for (key, kind) in [("path", Argument::Path), ("body", Argument::Text)] {
            service.arguments = BTreeMap::from([(key.to_owned(), kind)]);
            assert!(service.validate().is_err());
        }
    }
}
