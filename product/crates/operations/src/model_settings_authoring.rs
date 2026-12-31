//! The project and its cases own separate settings.
use crate::editor::Action;
use open_pipe_stress_canonical_json::model::{definition::MODEL, projection::tool_schema};
use serde_json::Value;
use std::sync::LazyLock;

const SETTING_OWNERS: &[(&str, &str)] = &[
    ("up", "project"),
    ("gravity", "project"),
    ("near_node_distance", "project"),
    ("short_element_length", "project"),
    ("shear_model", "project"),
    ("pressure_treatment", "project"),
    ("moment_reference", "project"),
    ("pressure_elongation", "case"),
];

pub(crate) fn owner(key: &str) -> Result<&'static str, String> {
    SETTING_OWNERS
        .iter()
        .find_map(|&(field, kind)| (field == key).then_some(kind))
        .ok_or_else(|| format!("Unknown setting {key}"))
}

fn setting_fields() -> Value {
    let schema = tool_schema();
    let mut fields = Value::Object(Default::default());
    for &(key, kind) in SETTING_OWNERS {
        let domain = &MODEL.records[kind].fields[key];
        let field = &schema["$defs"][format!("Field_{domain}")];
        // Why: An offered default is a separate alternative to an entered value.
        let entered = field["oneOf"]
            .as_array()
            .and_then(|forms| {
                forms
                    .iter()
                    .find(|f| f["properties"].get("entered").is_some())
            })
            .unwrap_or(field);
        let value = &entered["properties"]["entered"]["properties"]["value"];
        assert!(value.is_object(), "Missing entered schema for {kind}.{key}");
        fields[kind][key] = value.clone();
    }
    fields
}

impl Action {
    /// Structural choices for one-key edits, grouped by the kind of target.
    /// The editor still checks the value and references against the open model.
    pub fn choice_fields(&self) -> Option<&'static Value> {
        static SETTINGS: LazyLock<Value> = LazyLock::new(setting_fields);
        static UNITS: LazyLock<Value> =
            LazyLock::new(crate::project_units_authoring::display_fields);
        match self {
            Self::Setting {} => Some(&SETTINGS),
            Self::DisplayUnit {} => Some(&UNITS),
            _ => None,
        }
    }
}
