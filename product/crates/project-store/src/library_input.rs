//! The source of a named input as it was supplied to a run.
use crate::{Run, Source};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use swbpipe_model_records::{document_validator::is_file_name, model::Quantity};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryInput {
    pub input_id: String,
    pub value: Quantity,
    pub source: Source,
    /// Earlier runs identify the file but do not say which field was used.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub origin: Option<LibraryOrigin>,
}

/// The record and field selected from the saved file, with the field's own source note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryOrigin {
    pub record: String,
    pub field: String,
    pub note: String,
    /// The axis supplied with a hanger spring rate.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub dof: Option<String>,
}

// Why: Only absence means unknown. Accepting null would lose a member on reserialization.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn identifier(text: &str) -> bool {
    !text.is_empty() && text == text.trim() && !text.contains('\0')
}

impl LibraryOrigin {
    // The caller checks the selection against the opened snapshot. Check what the file alone can tell.
    fn matches(&self, source: &Source) -> bool {
        let Source::Saved {
            name,
            file,
            version,
            content_sha256,
        } = source
        else {
            return false;
        };
        name == &self.record
            && identifier(&self.record)
            && is_file_name(file)
            && !file.contains('\0')
            && !version.trim().is_empty()
            && !version.contains('\0')
            && content_sha256.len() == 64
            && content_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && self.field.starts_with(|c: char| c.is_ascii_lowercase())
            && self
                .field
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && !self.note.trim().is_empty()
            && match self.field.as_str() {
                "spring_stiffness" => matches!(self.dof.as_deref(), Some("UX" | "UY" | "UZ")),
                _ => self.dof.is_none(),
            }
    }
}

pub(crate) struct LibraryBindings<'a>(HashMap<&'a str, &'a Quantity>);

impl Run {
    pub(crate) fn library_bindings(&self) -> Result<LibraryBindings<'_>, String> {
        let mut bindings = HashMap::new();
        // Why: Older runs can have draft sources or ambiguous inputs. Never infer a field for them.
        if self.library.iter().any(|input| input.origin.is_some()) {
            for input in &self.library {
                if !identifier(&input.input_id)
                    || !input
                        .origin
                        .as_ref()
                        .is_some_and(|origin| origin.matches(&input.source))
                    || input.value.unit.trim().is_empty()
                    || input.value.unit.contains('\0')
                    || bindings
                        .insert(input.input_id.as_str(), &input.value)
                        .is_some()
                {
                    return Err("Invalid library provenance in a recorded run.".into());
                }
            }
        }
        Ok(LibraryBindings(bindings))
    }
}

impl LibraryBindings<'_> {
    pub(crate) fn agrees(&self, id: &str, value: f64, unit: &str) -> bool {
        self.0
            .get(id)
            .is_none_or(|q| q.unit == unit && q.value.to_bits() == value.to_bits())
    }
}
