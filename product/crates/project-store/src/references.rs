//! Inspect the sources of a stored model or run without opening a file or changing history.
//! The chooser supplies the identity from the same reader that supplied the original
//! digest. Library origins identify the selected record and the exact file bytes.
//! A draft's working digest belongs to the evaluation. Only the saved file's
//! digest and leaf name identify the file it was opened from.
use crate::{ProjectError, Source, Store, runs::KIND};
use sha2::{Digest, Sha256};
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
        Some(text) if text.trim().is_empty() || text.contains('\0') => Err(ProjectError::Refused(
            "Give the rule pack a version or leave the version out.".into(),
        )),
        Some(text) => Ok(text),
    }
}

impl Source {
    /// The recorded label, independent of the name. None means unlabelled.
    /// Older records cannot distinguish an omitted label from an explicit
    /// empty one. Nonempty text is preserved verbatim, including malformed
    /// labels. Use [stored_pack_version] to validate it before display.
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

fn damaged() -> ProjectError {
    ProjectError::Damaged("The recorded run list cannot be verified.".into())
}

// Why: Filtering before checking the entry seal can hide a run whose solve or state changed.
fn association(
    store: &Store,
    database: &str,
    row: &rusqlite::Row<'_>,
    buffer: &mut [u8],
) -> Result<Option<(i64, i64)>, ProjectError> {
    let id = row.get(0)?;
    let kind = row.get::<_, Option<String>>(1)?.ok_or_else(damaged)?;
    let body = store.link.blob_open(database, "entry", "body", id, true)?;
    if kind != KIND {
        // Why: Replacing both kind and body can hide a run, but only a run can own an evaluation.
        if store
            .link
            .prepare_cached(&format!(
                "SELECT 1 FROM {database}.evaluation WHERE entry = ?1 LIMIT 1"
            ))?
            .exists([id])?
        {
            return Err(damaged());
        }
        // Why: Even a run with no evaluations retains its body prefix if the entry kind changes.
        let mut prefix = [0; 7];
        if body.read_at(&mut prefix, 0)? == prefix.len() && &prefix == br#"{"run":"# {
            return Err(damaged());
        }
        return Ok(None);
    }
    let name = row.get::<_, Option<String>>(2)?.ok_or_else(damaged)?;
    let state = row.get::<_, Option<i64>>(3)?.ok_or_else(damaged)?;
    let solve = row.get::<_, Option<i64>>(4)?.ok_or_else(damaged)?;
    let recorded = row.get::<_, Option<String>>(5)?.ok_or_else(damaged)?;
    let kept = row.get::<_, Option<String>>(6)?.ok_or_else(damaged)?;
    let size: usize = row.get(7)?;
    if size != body.len() || size == 0 {
        return Err(damaged());
    }
    let state_db = store.holder("state", state);
    let hash: String = store
        .link
        .prepare_cached(&format!(
            "SELECT hash FROM {state_db}.state WHERE id = ?1 AND octet_length(hash) = 64"
        ))?
        .query_row([state], |r| r.get(0))?;
    let solve_db = store.holder("solve", solve);
    let solved: String = store
        .link
        .prepare_cached(&format!(
            "SELECT name FROM {solve_db}.solve WHERE id = ?1 AND state = ?2
             AND octet_length(name) <= ?3"
        ))?
        .query_row([solve, state, crate::NAME_BYTES as i64], |r| r.get(0))?;
    let mut seal = Sha256::new();
    for text in [&kind, &name, &hash, &solved, &recorded] {
        seal.update([1]);
        seal.update((text.len() as u64).to_le_bytes());
        seal.update(text.as_bytes());
    }
    seal.update([1]);
    seal.update((size as u64).to_le_bytes());
    for at in (0..size).step_by(buffer.len()) {
        let take = buffer.len().min(size - at);
        body.read_at_exact(&mut buffer[..take], at)?;
        seal.update(&buffer[..take]);
    }
    if format!("{:x}", seal.finalize()) != kept {
        return Err(damaged());
    }
    Ok(Some((solve, state)))
}

impl crate::Project {
    /// Locate one page of run names without materializing other runs.
    /// These names are for lookup only. Check each run with [Self::with_run]
    /// before reporting any source or outcome.
    pub fn run_names(
        &self,
        solve: &str,
        mut offset: usize,
        limit: usize,
        memory: &dyn crate::Memory,
    ) -> Result<(Vec<String>, bool), ProjectError> {
        const CHUNK: usize = 32 * 1024;
        let store = self.ready()?;
        let price = (limit as u64)
            .saturating_mul((crate::NAME_BYTES + 64) as u64)
            .saturating_add(crate::memory::FIXED + CHUNK as u64);
        let _held = crate::memory::take(memory, "run names", price)?;
        let wanted = store.solve_row(solve)?;
        let mut buffer = vec![0; CHUNK];
        let mut names = Vec::new();
        let mut more = false;
        let mut last = 0;
        for database in store.databases() {
            let mut query = store.link.prepare_cached(&format!(
                "SELECT id, CASE WHEN octet_length(kind) <= ?1 THEN kind END,
                    CASE WHEN octet_length(name) = 64 THEN name END,
                    CASE WHEN typeof(state) = 'integer' THEN state END,
                    CASE WHEN typeof(solve) = 'integer' THEN solve END,
                    CASE WHEN octet_length(recorded) <= 64 THEN recorded END,
                    CASE WHEN octet_length(digest) = 64 THEN digest END, octet_length(body)
                 FROM {database}.entry NOT INDEXED ORDER BY id"
            ))?;
            let mut rows = query.query([crate::NAME_BYTES])?;
            let mut count = 0;
            while let Some(row) = rows.next()? {
                count += 1;
                last += 1;
                if row.get::<_, i64>(0)? != last {
                    return Err(damaged());
                }
                if association(&store, database, row, &mut buffer)? != Some(wanted) {
                    continue;
                }
                if offset > 0 {
                    offset -= 1;
                } else if names.len() == limit {
                    more = true;
                } else {
                    names.push(row.get(2)?);
                }
            }
            store.complete(database, "entry", count)?;
        }
        Ok((names, more))
    }
}
