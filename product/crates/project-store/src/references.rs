//! Inspect the sources of a stored model or run without opening a file or changing history.
//! The chooser supplies the identity from the same reader that supplied the original
//! digest. Library origins identify the selected record and the exact file bytes.
//! A draft's working digest belongs to the evaluation. Only the saved file's
//! digest and leaf name identify the file it was opened from.
use crate::{ProjectError, Source};
use swbpipe_model_records::model::{Attribution, Model, Origin, Record};

/// A choice concerns one recorded source. A selected library record comes from
/// the checked library, and a selected run source must be a saved file.
#[derive(Clone, Copy, Debug)]
pub enum Choice<T> {
    Missing,
    Cancelled,
    Selected(T),
}

/// What to ask the person for. None means no recorded version label is available.
/// The draft's label need not be the original file's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    pub file: &'a str,
    pub version: Option<&'a str>,
    pub content_sha256: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status<'a> {
    Missing(Request<'a>),
    Cancelled,
    Different,
    Exact,
}

impl<'a> Request<'a> {
    fn check<T: Copy>(self, choice: Choice<T>, matches: impl FnOnce(T) -> bool) -> Status<'a> {
        match choice {
            Choice::Missing => Status::Missing(self),
            Choice::Cancelled => Status::Cancelled,
            Choice::Selected(candidate) if matches(candidate) => Status::Exact,
            Choice::Selected(_) => Status::Different,
        }
    }
}

/// One application, including the record itself when no field is named.
#[derive(Debug)]
pub struct LibraryUse<'a> {
    pub record: &'a Record,
    pub field: Option<&'a str>,
    pub source: &'a Attribution,
    request: Request<'a>,
}

/// Inspect a state with [`crate::Project::with_model`] or the model just opened.
/// Equal labels on different fields do not combine their sources.
pub fn library_uses(model: &Model) -> impl Iterator<Item = LibraryUse<'_>> {
    let data = model.records();
    std::iter::once(&data.project)
        .chain(&data.records)
        .flat_map(|record| {
            let whole = LibraryUse::from_source(record, None, &record.source);
            let fields = record.fields.iter().filter_map(move |(name, field)| {
                let entry = field.entered.as_ref()?;
                LibraryUse::from_source(record, Some(name), &entry.source)
            });
            whole.into_iter().chain(fields)
        })
}

impl<'a> LibraryUse<'a> {
    fn from_source(
        record: &'a Record,
        field: Option<&'a str>,
        source: &'a Attribution,
    ) -> Option<Self> {
        let Origin::Library {
            file,
            version,
            content_sha256,
            ..
        } = &source.origin
        else {
            return None;
        };
        Some(Self {
            record,
            field,
            source,
            request: Request {
                file,
                version: Some(version),
                content_sha256,
            },
        })
    }

    /// Match the file name, version, content and selected record together.
    pub fn check(&self, choice: Choice<&Origin>) -> Status<'a> {
        self.request
            .check(choice, |found| found == &self.source.origin)
    }
}

/// A file match for a draft identifies only the file it was opened from.
/// A never-saved draft has no file to request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCheck<'a> {
    Saved(Status<'a>),
    Draft { opened_from: Option<Status<'a>> },
}

/// Map the optional version of a checked IF-13 saved pack or draft into a
/// source record. A raw IF-12 evaluation cannot establish this label.
/// Only absence may use the empty string. Keep explicit labels verbatim.
pub fn stored_pack_version(label: Option<&str>) -> Result<&str, ProjectError> {
    match label {
        None => Ok(""),
        Some(text) if text.trim().is_empty() => Err(ProjectError::Refused(
            "Give the rule pack a version or leave the version out.".into(),
        )),
        Some(text) => Ok(text),
    }
}

impl Source {
    /// The recorded label, independent of the name. None means unlabelled.
    /// Older records cannot distinguish an omitted label from an explicit
    /// empty one. This says nothing about which the original document used.
    pub fn version_label(&self) -> Option<&str> {
        let (Self::Saved { version, .. } | Self::Draft { version, .. }) = self;
        (!version.is_empty()).then_some(version.as_str())
    }

    /// Check a run's pack or one of its library inputs. Keep showing the recorded
    /// source, including the draft's own name, version and digest, in every case.
    pub fn check_file(&self, choice: Choice<&Source>) -> SourceCheck<'_> {
        match self {
            Self::Saved {
                file,
                content_sha256,
                ..
            } => {
                let request = Request {
                    file,
                    version: self.version_label(),
                    content_sha256,
                };
                SourceCheck::Saved(request.check(choice, |found| self == found))
            }
            Self::Draft { opened_from, .. } => SourceCheck::Draft {
                opened_from: opened_from.as_ref().map(|(original, digest)| {
                    let request = Request {
                        file: original,
                        version: None,
                        content_sha256: digest,
                    };
                    request.check(choice, |found| {
                        matches!(found, Self::Saved { file, content_sha256, .. }
                            if file == original && content_sha256 == digest)
                    })
                }),
            },
        }
    }
}
