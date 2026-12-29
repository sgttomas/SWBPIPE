//! Definitions are data supplied by the application when it opens the editor.
use super::expansion::Binding;
use open_pipe_stress_canonical_json::model::{
    definition::{RecordType, MODEL},
    Datum, Quantity,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub type Values = BTreeMap<String, Datum>;
pub type RunFields = BTreeMap<String, serde_json::Value>;

/// A declaration can keep an existing call shape when it adds other record kinds.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum RecordKinds {
    Fixed(String),
    Choice(Vec<String>),
    WithDefault {
        default: String,
        alternatives: Vec<String>,
    },
}

impl RecordKinds {
    fn check(&self) -> Result<(), String> {
        let (default, names) = match self {
            Self::Fixed(name) => (None, std::slice::from_ref(name)),
            Self::Choice(names) => (None, names.as_slice()),
            Self::WithDefault {
                default,
                alternatives,
            } => (Some(default), alternatives.as_slice()),
        };
        let mut seen = BTreeSet::new();
        for name in names.iter().chain(default) {
            model_kind(name)?;
            if name == "project" {
                return Err("The open project cannot be created or deleted".into());
            }
            if !seen.insert(name) {
                return Err(format!("Repeated record kind {name}"));
            }
        }
        if names.is_empty() {
            return Err("Supply a record kind".into());
        }
        Ok(())
    }

    fn selected<'a>(&'a self, selection: Option<&'a str>) -> Result<&'a str, String> {
        match (self, selection) {
            (Self::Fixed(kind), None) => Ok(kind),
            (Self::WithDefault { default, .. }, None) => Ok(default),
            (
                Self::WithDefault {
                    default,
                    alternatives,
                },
                Some(name),
            ) if name == default || alternatives.iter().any(|k| k == name) => Ok(name),
            (Self::Choice(kinds), Some(name)) if kinds.iter().any(|k| k == name) => Ok(name),
            _ => Err("Record kind does not match the declaration".into()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Enter {
        record: String,
        fields: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        require_change: Option<bool>,
    },
    Create {
        record: RecordKinds,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fields: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unanswered: Option<String>,
    },
    Delete {
        record: RecordKinds,
    },
    Assign {
        record: RecordKinds,
    },
    ClearFields {
        record: String,
        fields: Vec<String>,
    },
    Modify {
        records: BTreeMap<String, Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_record: Option<String>,
    },
    Reconnect {},
    Corner {},
    Split {},
    Transform {},
    SelectRecord {},
    Offer {},
    Carry {},
    AssignSection {},
    DetachSection {},
    Setting {},
    ClearSetting {},
    DisplayUnit {},
    BareWeight {},
    Note {},
    RemoveNote {},
    Confirm {},
    Expand {
        fields: Vec<String>,
    },
    Other {
        fields: Vec<String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Arguments {
    Enter {
        target: String,
        values: Values,
    },
    Create {
        target: String,
        position: usize,
        values: Values,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unanswered: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        carried: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        case: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record: Option<String>,
    },
    Delete {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        case: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cases: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record: Option<String>,
    },
    Modify {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        record: Option<String>,
        values: Values,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remove: Option<Vec<String>>,
    },
    Reconnect {
        target: String,
        connection: super::routing::Connection,
    },
    Corner {
        target: String,
        corner: super::routing::Corner,
    },
    Split {
        target: String,
        split: super::split::Split,
    },
    Transform {
        target: String,
        run: super::transform::Run,
    },
    // Why: A classic transform has the same outer keys and must be decoded first.
    Expand {
        target: String,
        run: RunFields,
    },
    SelectRecord {
        target: String,
        provider: String,
        entry: String,
    },
    AssignSection {
        target: String,
        section: String,
    },
    DetachSection {
        target: String,
        section: String,
        copy: String,
        position: usize,
    },
    Weight {
        target: String,
        basis: String,
        gravity: Quantity,
    },
    Note {
        target: String,
        field: String,
        note: String,
    },
    Select {
        target: String,
        field: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub name: String,
    pub description: String,
    pub effect: Action,
    pub example: Arguments,
}

#[derive(Clone, Copy)]
pub(super) enum ModelEdit<'a> {
    Create(
        &'a str,
        usize,
        &'a Values,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a [String]>,
    ),
    Delete(&'a str, &'a [String]),
    Enter(&'a str, &'a Values, bool),
    Set(&'a str, &'a Values),
    Clear(&'a str, &'a str),
    ClearFields(&'a str, &'a [String]),
    Modify(&'a str, &'a Values, &'a [String]),
    Reconnect(&'a super::routing::Connection),
    Corner(&'a super::routing::Corner, f64),
    Split(&'a super::split::Split),
    Transform(&'a super::transform::Run, super::transform::Motion<'a>),
    Section(&'a str, Option<(&'a str, usize)>),
    Weight(&'a str, &'a str, &'a Quantity),
    Note(&'a str, Option<&'a str>),
    Confirm(&'a str),
}

pub(super) enum Edit<'a> {
    Model(ModelEdit<'a>),
    Selected(super::sources::Selection<'a>),
    Expand(&'a RunFields),
    Other(&'a Values),
}

impl Arguments {
    pub(super) fn target(&self) -> &str {
        match self {
            Self::Enter { target, .. }
            | Self::Create { target, .. }
            | Self::Delete { target, .. }
            | Self::Modify { target, .. }
            | Self::Reconnect { target, .. }
            | Self::Corner { target, .. }
            | Self::Split { target, .. }
            | Self::Transform { target, .. }
            | Self::Expand { target, .. }
            | Self::SelectRecord { target, .. }
            | Self::AssignSection { target, .. }
            | Self::DetachSection { target, .. }
            | Self::Weight { target, .. }
            | Self::Note { target, .. }
            | Self::Select { target, .. } => target,
        }
    }
}

fn model_kind(name: &str) -> Result<&'static RecordType, String> {
    MODEL
        .records
        .get(name)
        .ok_or_else(|| format!("Unknown record kind {name}"))
}

pub(super) fn identified(text: &str) -> bool {
    !text.is_empty() && text.trim() == text
}

pub(super) fn is_load(kind: &str) -> bool {
    let loads = &MODEL.types[&MODEL.records["case"].fields["loads"]];
    loads.of.iter().any(|allowed| allowed == kind)
}

fn association(kind: &str, case: Option<&str>) -> bool {
    match case {
        Some(id) => is_load(kind) && identified(id),
        None => !is_load(kind),
    }
}

fn released<'a>(
    kind: &str,
    case: Option<&'a String>,
    cases: Option<&'a [String]>,
) -> Option<&'a [String]> {
    let named = match (case, cases) {
        (None, None) => return Some(&[]),
        (Some(one), None) => std::slice::from_ref(one),
        (None, Some(all)) if is_load(kind) => all,
        _ => return None,
    };
    let unique: BTreeSet<_> = named.iter().collect();
    let valid = is_load(kind) && named.iter().all(|id| identified(id));
    (valid && unique.len() == named.len()).then_some(named)
}

fn direct_field(field: &str) -> Result<(), String> {
    match field {
        "imported_weight" | "section_weight" | "conversion_gravity" | "conversion_basis"
        | "bare_basis" => Err(format!(
            "{field} requires the actual weight source or an explicit selection"
        )),
        _ => Ok(()),
    }
}

fn check_fields(record: &str, fields: &[String]) -> Result<(), String> {
    let kind = model_kind(record)?;
    let mut unique = BTreeSet::new();
    for field in fields {
        direct_field(field)?;
        if !kind.fields.contains_key(field) || !unique.insert(field) {
            return Err(format!("Unknown or repeated field {field} on {record}"));
        }
    }
    if fields.is_empty() {
        return Err(format!("No fields on {record}"));
    }
    Ok(())
}

fn modification<'a>(
    records: &'a BTreeMap<String, Vec<String>>,
    record: &'a str,
    values: &'a Values,
    remove: &'a [String],
) -> Result<Edit<'a>, String> {
    let allowed = records
        .get(record)
        .ok_or_else(|| format!("Cannot edit a {record} with this operation"))?;
    let mut touched = BTreeSet::new();
    for key in values.keys().chain(remove) {
        if !allowed.contains(key) || !touched.insert(key) {
            return Err(format!("Unknown or repeated edit to {record}.{key}"));
        }
    }
    if touched.is_empty() {
        return Err("Give at least one field to change".into());
    }
    Ok(Edit::Model(ModelEdit::Modify(record, values, remove)))
}

impl Definition {
    fn check(&self) -> Result<(), String> {
        if !crate::is_valid_schema_id(&self.name) || self.description.trim().is_empty() {
            return Err("Each operation needs a name and a description".into());
        }
        let fields = match &self.effect {
            Action::Enter { record, fields, .. } | Action::ClearFields { record, fields } => {
                check_fields(record, fields)?;
                None
            }
            Action::Modify {
                records,
                default_record,
            } => {
                if let Some(default) = default_record {
                    if !records.contains_key(default) {
                        return Err(format!("Undeclared default record {default}"));
                    }
                }
                for (kind, fields) in records {
                    check_fields(kind, fields)?;
                }
                None
            }
            Action::Create {
                record,
                fields: Some(fields),
                unanswered,
            } => {
                record.check()?;
                let RecordKinds::Fixed(kind) = record else {
                    return Err("A creation field list requires one record kind".into());
                };
                check_fields(kind, fields)?;
                if let Some(field) = unanswered {
                    if !fields.contains(field) || !super::inputs::offers_behaviour(kind, field) {
                        return Err(format!("No creation offer for {kind}.{field}"));
                    }
                }
                None
            }
            Action::Create {
                unanswered: Some(_),
                ..
            } => {
                return Err("A creation offer requires a field list".into());
            }
            Action::Create { record, .. }
            | Action::Delete { record }
            | Action::Assign { record } => {
                record.check()?;
                None
            }
            Action::Expand { fields } | Action::Other { fields } => Some(fields),
            _ => None,
        };
        if let Some(fields) = fields {
            let unique: BTreeSet<_> = fields.iter().collect();
            if fields.len() != unique.len() || fields.iter().any(|field| field.trim().is_empty()) {
                return Err(format!("Invalid field list for {}", self.name));
            }
        }
        if let Edit::Model(
            ModelEdit::Enter(record, values, _)
            | ModelEdit::Set(record, values)
            | ModelEdit::Modify(record, values, _)
            | ModelEdit::Create(record, _, values, ..),
        ) = self.resolve(&self.example)?
        {
            if values.is_empty() {
                return Err(format!("Give example fields for {record}"));
            }
            let kind = &MODEL.records[record];
            for (key, example) in values {
                if !kind
                    .fields
                    .get(key)
                    .is_some_and(|domain| MODEL.types[domain].accepts_literal(example))
                {
                    return Err(format!("Invalid example for {record}.{key}"));
                }
            }
        }
        Ok(())
    }

    pub(super) fn resolve<'a>(&'a self, args: &'a Arguments) -> Result<Edit<'a>, String> {
        if !identified(args.target()) {
            return Err("An operation needs an unpadded target identity".into());
        }
        let allowed = |fields: &[String], values: &Values| {
            !values.is_empty() && values.keys().all(|key| fields.contains(key))
        };
        match (&self.effect, args) {
            (
                Action::Create { record, .. } | Action::Assign { record },
                Arguments::Create {
                    position,
                    values,
                    unanswered,
                    carried,
                    case,
                    record: choice,
                    ..
                },
            ) => {
                let kind = record.selected(choice.as_deref())?;
                if let Some(field) = unanswered {
                    if !matches!(&self.effect, Action::Create { unanswered: Some(key), .. } if key == field)
                        || values.contains_key(field)
                    {
                        return Err(format!("Cannot leave {kind}.{field} unanswered"));
                    }
                }
                if !association(kind, case.as_deref()) {
                    return Err(format!("Arguments do not match {}", self.name));
                }
                if let Action::Create {
                    fields: Some(fields),
                    ..
                } = &self.effect
                {
                    for key in values.keys().chain(carried.iter().flatten()) {
                        if !fields.contains(key) {
                            return Err(format!("Cannot create {kind} with {key}"));
                        }
                    }
                }
                for key in values.keys() {
                    direct_field(key)?;
                }
                if let Some(fields) = carried {
                    let mut unique = BTreeSet::new();
                    for field in fields {
                        if !super::sources::can_carry(kind, field) {
                            return Err(format!("{kind}.{field} is not a carried column"));
                        }
                        if values.contains_key(field) || !unique.insert(field) {
                            return Err(format!("A row cannot set {field} twice"));
                        }
                    }
                }
                Ok(Edit::Model(ModelEdit::Create(
                    kind,
                    *position,
                    values,
                    case.as_deref(),
                    unanswered.as_deref(),
                    carried.as_deref(),
                )))
            }
            (
                Action::Delete { record } | Action::Assign { record },
                Arguments::Delete {
                    case,
                    cases,
                    record: choice,
                    ..
                },
            ) => {
                let kind = record.selected(choice.as_deref())?;
                let cases = released(kind, case.as_ref(), cases.as_deref())
                    .ok_or_else(|| format!("Arguments do not match {}", self.name))?;
                Ok(Edit::Model(ModelEdit::Delete(kind, cases)))
            }
            (
                Action::Modify {
                    records,
                    default_record: Some(default),
                },
                Arguments::Enter { values, .. },
            ) => modification(records, default, values, &[]),
            (
                Action::Modify {
                    records,
                    default_record,
                },
                Arguments::Modify {
                    record,
                    values,
                    remove,
                    ..
                },
            ) => modification(
                records,
                record
                    .as_deref()
                    .or(default_record.as_deref())
                    .ok_or_else(|| format!("{} requires a record kind", self.name))?,
                values,
                remove.as_deref().unwrap_or_default(),
            ),
            (Action::Reconnect {}, Arguments::Reconnect { connection, .. }) => {
                connection.check()?;
                Ok(Edit::Model(ModelEdit::Reconnect(connection)))
            }
            (Action::Corner {}, Arguments::Corner { corner, target }) => {
                let radius = corner.check(target)?;
                Ok(Edit::Model(ModelEdit::Corner(corner, radius)))
            }
            (Action::Split {}, Arguments::Split { split, target }) => {
                split.check(target)?;
                Ok(Edit::Model(ModelEdit::Split(split)))
            }
            (Action::Transform {}, Arguments::Transform { run, target }) => {
                let motion = run.check(target)?;
                Ok(Edit::Model(ModelEdit::Transform(run, motion)))
            }
            (
                Action::SelectRecord {},
                Arguments::SelectRecord {
                    provider, entry, ..
                },
            ) if identified(provider) && identified(entry) => Ok(Edit::Selected(
                super::sources::Selection::Provided(provider, entry),
            )),
            (Action::Offer {}, Arguments::Select { field, .. }) if identified(field) => {
                Ok(Edit::Selected(super::sources::Selection::Offer(field)))
            }
            (Action::Carry {}, Arguments::Select { field, .. }) if identified(field) => {
                Ok(Edit::Selected(super::sources::Selection::Above(field)))
            }
            (Action::AssignSection {}, Arguments::AssignSection { section, .. })
                if identified(section) =>
            {
                Ok(Edit::Model(ModelEdit::Section(section, None)))
            }
            (
                Action::DetachSection {},
                Arguments::DetachSection {
                    section,
                    copy,
                    position,
                    ..
                },
            ) if identified(section) && identified(copy) => Ok(Edit::Model(ModelEdit::Section(
                section,
                Some((copy, *position)),
            ))),
            (Action::Setting {}, Arguments::Enter { values, .. }) => Ok(Edit::Model(
                ModelEdit::Set(super::choices::setting(values)?, values),
            )),
            (Action::ClearFields { record, fields }, Arguments::Select { field, .. })
                if fields.contains(field) =>
            {
                Ok(Edit::Model(ModelEdit::Clear(record, field)))
            }
            (
                Action::ClearFields { record, fields },
                Arguments::Delete {
                    case: None,
                    cases: None,
                    record: None,
                    ..
                },
            ) => Ok(Edit::Model(ModelEdit::ClearFields(record, fields))),
            (Action::ClearSetting {}, Arguments::Select { field, .. }) => Ok(Edit::Model(
                ModelEdit::Clear(super::choices::owner(field)?, field),
            )),
            (Action::DisplayUnit {}, Arguments::Enter { values, .. }) => {
                super::choices::display_unit(values)?;
                Ok(Edit::Model(ModelEdit::Set("project", values)))
            }
            (Action::BareWeight {}, Arguments::Weight { basis, gravity, .. }) => {
                let field = super::choices::weight_field(basis, gravity)?;
                Ok(Edit::Model(ModelEdit::Weight(field, basis, gravity)))
            }
            (
                Action::Enter {
                    record,
                    fields,
                    require_change,
                },
                Arguments::Enter { values, .. },
            ) if allowed(fields, values) => Ok(Edit::Model(ModelEdit::Enter(
                record,
                values,
                require_change.unwrap_or(false),
            ))),
            (Action::Expand { fields }, Arguments::Expand { run, .. })
                if !run.is_empty() && run.keys().all(|key| fields.contains(key)) =>
            {
                super::expansion::check_range(run)?;
                Ok(Edit::Expand(run))
            }
            (Action::Other { fields }, Arguments::Enter { values, .. })
                if allowed(fields, values) =>
            {
                Ok(Edit::Other(values))
            }
            (Action::Note {}, Arguments::Note { field, note, .. })
                if !field.trim().is_empty() && !note.trim().is_empty() =>
            {
                Ok(Edit::Model(ModelEdit::Note(field, Some(note))))
            }
            (Action::RemoveNote {}, Arguments::Select { field, .. })
                if !field.trim().is_empty() =>
            {
                Ok(Edit::Model(ModelEdit::Note(field, None)))
            }
            (Action::Confirm {}, Arguments::Select { field, .. }) if !field.trim().is_empty() => {
                Ok(Edit::Model(ModelEdit::Confirm(field)))
            }
            _ => Err(format!("Arguments do not match {}", self.name)),
        }
    }
}

#[derive(Debug)]
pub(super) struct Registered {
    pub definition: Definition,
    pub expand: Option<super::Expander>,
}

/// A deterministic set of declarations, independent of resource enumeration order.
#[derive(Debug)]
pub struct Catalogue(BTreeMap<String, Registered>);

impl Catalogue {
    /// Read only application resources. Operation calls cannot select this directory.
    pub fn discover(directory: &Path) -> Result<Self, String> {
        let resources = std::fs::read_dir(directory).map_err(|e| e.to_string())?;
        Self::from_files(resources.map(|item| item.map(|entry| entry.path())))
    }

    fn from_files(
        files: impl IntoIterator<Item = std::io::Result<PathBuf>>,
    ) -> Result<Self, String> {
        let mut supplied = Vec::new();
        for resource in files {
            let path = resource.map_err(|e| e.to_string())?;
            if path.file_name() == Some(std::ffi::OsStr::new(".DS_Store")) {
                continue;
            }
            if !path
                .symlink_metadata()
                .map_err(|e| e.to_string())?
                .is_file()
                || path.extension().and_then(|s| s.to_str()) != Some("json")
            {
                return Err(format!("Unexpected operation resource {}", path.display()));
            }
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            supplied.push((path, text));
        }
        Self::from_resources(supplied)
    }

    /// Parse the exact declaration text bundled by a host application.
    pub fn from_resources(
        resources: impl IntoIterator<Item = (PathBuf, String)>,
    ) -> Result<Self, String> {
        let modules = inventory::iter::<Binding<'static>>.into_iter().copied();
        let catalogue = Self::from_modules(resources, modules)?;
        let names = catalogue
            .operations()
            .filter(|op| matches!(op.effect, Action::Expand { .. }))
            .map(|op| op.name.as_str());
        super::expansion::check_stamp(
            names,
            include_str!("../../generated/expansion/modules.sha256"),
        )?;
        Ok(catalogue)
    }

    pub(super) fn from_modules<'a>(
        resources: impl IntoIterator<Item = (PathBuf, String)>,
        modules: impl IntoIterator<Item = Binding<'a>>,
    ) -> Result<Self, String> {
        let mut bindings = BTreeMap::new();
        for module in modules {
            let name = module.module.rsplit("::").next().unwrap();
            if bindings.insert(name, module).is_some() {
                return Err(format!("Duplicate expansion for {name}"));
            }
        }
        let mut definitions = BTreeMap::new();
        for (path, text) in resources {
            let definition: Definition = super::parse(&text)?;
            definition.check()?;
            let name = &definition.name;
            if definitions.contains_key(name) {
                return Err(format!("Duplicate operation in {}", path.display()));
            }
            let expand = if matches!(definition.effect, Action::Expand { .. }) {
                let binding = bindings
                    .remove(name.as_str())
                    .ok_or_else(|| format!("Missing expansion for {name}"))?;
                if path.file_name().and_then(|s| s.to_str()) != Some(&format!("{name}.json"))
                    || binding.declaration != text
                {
                    return Err(format!("Incompatible expansion declaration for {name}"));
                }
                Some(binding.resolve)
            } else {
                None
            };
            definitions.insert(name.clone(), Registered { definition, expand });
        }
        if definitions.is_empty() {
            return Err("No operation declarations".into());
        }
        if let Some(name) = bindings.keys().next() {
            return Err(format!("No expansion declaration for {name}"));
        }
        Ok(Self(definitions))
    }

    pub(super) fn registered(&self, name: &str) -> Result<&Registered, String> {
        self.0
            .get(name)
            .ok_or_else(|| format!("Unknown operation {name}"))
    }

    /// Applications and history checks receive the same definitions and examples.
    pub fn operations(&self) -> impl Iterator<Item = &Definition> {
        self.0.values().map(|op| &op.definition)
    }

    pub fn operation(&self, name: &str) -> Result<&Definition, String> {
        Ok(&self.registered(name)?.definition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_refuses_an_unreadable_directory_entry_or_a_disappeared_resource() {
        let good = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("declarations/rename_line.json");
        let broken = std::io::Error::other("directory changed");
        assert_eq!(
            Catalogue::from_files([Ok(good.clone()), Err(broken)]).unwrap_err(),
            "directory changed"
        );
        assert!(Catalogue::from_files([Ok(good.join("absent.json"))]).is_err());
    }
}
