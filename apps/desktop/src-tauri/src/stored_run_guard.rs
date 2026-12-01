//! DEL-02-05 REQ-028: a save or a creation never puts nothing where a project
//! stores a result or an analysis-run record, unless its model differs from the
//! stored model and the request names that stored run as one its session held.
//! The rule is the store's: it reads the stored row and the request, inside the
//! writer's own `BEGIN IMMEDIATE` transaction, before the row is written, and
//! applies whether or not the user confirmed a replacement. Every writer of the
//! project row calls it: the create and the plain save
//! (`guarded_write_project_rows`), the plain save that keeps the stored
//! proposal, and every native and restored save, with the run it will write
//! (`native_persistence::stage_save`; a restored run may hold one member
//! `null`, and the model-only save writes both `null`). Outside the rule, and
//! outside the product's own saves: the native-smoke build's stand-in for
//! another writer (`native_smoke_external_save`) and the packaged self-test,
//! which writes only its own disposable store; both use the unguarded
//! `upsert_project`.
//!
//! In order:
//! 1. **A member carried for every member stored**: passes. The rule acts only
//!    when the write would put nothing where the store holds something, column
//!    by column: the stored result text is not JSON `null` and the written
//!    result is `null`, or the stored record text is not `null` and the written
//!    record is `null`.
//! 2. **No stored run** (no row, or both run columns `null`): passes.
//! 3. **The same model** ([`STORED_RUN_NOT_REPLACED`]), at any size, named or
//!    not: the stored `model_json` is byte for byte the text the writer makes of
//!    the request's model (every product writer stores `serde_json` text with
//!    sorted keys), or, where the bytes differ, its parse is the request's model
//!    as values ([`same_value`]: key order is irrelevant, two integers compare
//!    exactly and any other two numbers as binary64, so minus zero is zero and
//!    1 is 1.0). A stored model text that cannot be read counts as the same
//!    model: refused, nothing lost, by a sentence that says it could not be
//!    read to compare.
//! 4. **Another model, named**: the name ([`StoredRunName`], the SHA-256 of the
//!    stored result text and of the stored record text, as a restore reports its
//!    source) is computed from the store in this transaction by streaming both
//!    texts in 16 KiB chunks through SQLite's blob reader, at any size; a match
//!    passes, anything else is [`STORED_RUN_NOT_HELD`].
//! 5. **Another model, no name**: [`STORED_RUN_NOT_HELD`], at any size.
//!
//! Each refusal names what the write lacks: "no result" (the result, with or
//! without the record) or "no analysis-run record" (only the record). The size
//! of a stored run never enters the rule; `STORED-RESULT-TOO-LARGE` is the
//! code of the open that withholds a run too large to display
//! (`load_project_within`), never of a save.
//!
//! The stored revision is never the name: `find_local_project` hands it to any
//! window. What a refusal writes: nothing.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
use sha2::{Digest, Sha256};

use crate::stored_read::{self, ReadMemory, ReadReservation};

/// The code of a save with no result over a stored run of the same model.
pub(crate) const STORED_RUN_NOT_REPLACED: &str = "STORED-RUN-NOT-REPLACED";
/// The code of a save with no result, of another model, over a stored run it does not name.
pub(crate) const STORED_RUN_NOT_HELD: &str = "STORED-RUN-NOT-HELD";

/// A project's stored run by name: the SHA-256 (lowercase hex) of its stored
/// result text and of its stored record text, exactly as a restore reports
/// them (`RestoredSource::result_sha256` and `record_sha256`, hashed in place).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredRunName {
    pub(crate) result_sha256: String,
    pub(crate) record_sha256: String,
}

/// The request's model as the writer stores it: its text when the caller has
/// already made it, otherwise made here only if the byte comparison needs it.
pub(crate) enum RequestModel<'m> {
    Text { value: &'m Value, text: &'m str },
    Value(&'m Value),
}

impl RequestModel<'_> {
    fn value(&self) -> &Value {
        match self {
            RequestModel::Text { value, .. } | RequestModel::Value(value) => value,
        }
    }

    fn length(&self) -> Result<u64, String> {
        match self {
            RequestModel::Text { text, .. } => Ok(text.len() as u64),
            RequestModel::Value(value) => stored_read::serialized_length(value),
        }
    }
}

/// What the stored row holds, by lengths (no stored value is loaded but a
/// 4-byte run text, to tell JSON `null`).
struct StoredRow {
    model_bytes: u64,
    holds_result: bool,
    holds_record: bool,
}

impl StoredRow {
    fn holds_run(&self) -> bool {
        self.holds_result || self.holds_record
    }
}

fn stored_row(connection: &Connection, project_id: &str) -> Result<Option<StoredRow>, String> {
    let row: Option<(Option<i64>, Option<i64>, Option<i64>, Option<String>, Option<String>)> = connection
        .query_row(
            "SELECT octet_length(mechanics_result_json), octet_length(analysis_run_json), octet_length(model_json), \
             CASE WHEN octet_length(mechanics_result_json) = 4 THEN CAST(mechanics_result_json AS TEXT) END, \
             CASE WHEN octet_length(analysis_run_json) = 4 THEN CAST(analysis_run_json AS TEXT) END \
             FROM local_projects WHERE project_id = ?1",
            params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .optional()
        .map_err(|error| stored_read::sql_error(&error))?;
    Ok(row.map(|(result, record, model, small_result, small_record)| {
        let length = |value: Option<i64>| value.and_then(|value| u64::try_from(value).ok()).unwrap_or(0);
        let null = |value: Option<i64>, small: &Option<String>| value.is_none() || small.as_deref() == Some("null");
        StoredRow {
            model_bytes: length(model),
            holds_result: !null(result, &small_result),
            holds_record: !null(record, &small_record),
        }
    }))
}

/// The rule (module docs). `mechanics_result` and `analysis_run` are the
/// request's result and record as they will be written (`null`: none); `held`
/// the run the request names. The model's
/// comparison is made under `memory` (SQLite's copy of the stored model, the
/// request's text when made here, and the stored model's parse).
pub(crate) fn refuse_dropping_stored_run(
    connection: &Connection,
    project_id: &str,
    mechanics_result: &Value,
    analysis_run: &Value,
    model: RequestModel<'_>,
    held: Option<&StoredRunName>,
    memory: &dyn ReadMemory,
) -> Result<(), String> {
    refuse_dropping_stored_run_carrying(connection, project_id, !mechanics_result.is_null(), !analysis_run.is_null(), model, held, memory)
}

/// [`refuse_dropping_stored_run`] for a writer that knows only whether each
/// member it will write is something (a native save's run, which it holds as
/// built or restored values rather than the request's): `carries_result` and
/// `carries_record` are whether the written result and record are other than
/// JSON `null`.
pub(crate) fn refuse_dropping_stored_run_carrying(
    connection: &Connection,
    project_id: &str,
    carries_result: bool,
    carries_record: bool,
    model: RequestModel<'_>,
    held: Option<&StoredRunName>,
    memory: &dyn ReadMemory,
) -> Result<(), String> {
    let Some(stored) = stored_row(connection, project_id)? else {
        return Ok(());
    };
    // 1 and 2: nothing is put where the store holds something, in either column (or it holds no run): nothing to keep.
    if !(stored.holds_result && !carries_result || stored.holds_record && !carries_record) {
        return Ok(());
    }
    // What the save lacks, as the sentences name it: the result (alone or with the record), or only the record.
    let missing = if carries_result { Missing::Record } else { Missing::Result };
    // 3: the same model, or one that cannot be read to compare.
    match same_model(connection, project_id, stored.model_bytes, &model, memory)? {
        Compared::Same => return Err(not_replaced(project_id, missing)),
        Compared::Unreadable => return Err(not_replaced_unreadable(project_id, missing)),
        Compared::Other => {}
    }
    match held {
        // 4: another model, named: the name checked against the store's, at any size.
        Some(name) => match stored_run_name(connection, project_id)? {
            Some(stored_name) if stored_name == *name => Ok(()),
            _ => Err(not_held(project_id, missing)),
        },
        // 5: another model, no name.
        None => Err(not_held(project_id, missing)),
    }
}

/// What a refused save lacks, as its sentence names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Missing {
    /// The request's result is null (with or without its record).
    Result,
    /// The request carries a result, and only its record is null.
    Record,
}

impl Missing {
    fn words(self) -> &'static str {
        match self {
            Missing::Result => "no result",
            Missing::Record => "no analysis-run record",
        }
    }
}

/// The refusal of a save with no result over a stored run of the same model.
pub(crate) fn not_replaced(project_id: &str, missing: Missing) -> String {
    format!(
        "{STORED_RUN_NOT_REPLACED}: Not saved. Project `{}` holds a stored run of this same model, and this save carries {} to put in its place. The stored run is kept unchanged. Run mechanics and save when it has finished; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".",
        stored_read::shown(project_id),
        missing.words()
    )
}

/// The refusal of a save with no result over a stored run whose stored model
/// could not be read to compare (it counts as the same model).
pub(crate) fn not_replaced_unreadable(project_id: &str, missing: Missing) -> String {
    format!(
        "{STORED_RUN_NOT_REPLACED}: Not saved. Project `{}` holds a stored run, and its stored model could not be read to compare with this one; this save carries {} to put in its place. The stored run is kept unchanged. Run mechanics and save when it has finished; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".",
        stored_read::shown(project_id),
        missing.words()
    )
}

/// The refusal of a save with no result, of another model, over a stored run it does not name.
pub(crate) fn not_held(project_id: &str, missing: Missing) -> String {
    format!(
        "{STORED_RUN_NOT_HELD}: Not saved. Project `{}` holds a stored run that is not the run this session holds, and this save carries {} to put in its place. The stored run is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve replaces the stored run when the project is saved; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".",
        stored_read::shown(project_id),
        missing.words()
    )
}

/// The stored model against the request's.
enum Compared {
    /// The same model.
    Same,
    /// The stored model could not be read; it counts as the same model.
    Unreadable,
    /// Another model.
    Other,
}

/// Whether the stored model is the request's (module docs, 1).
fn same_model(connection: &Connection, project_id: &str, stored_bytes: u64, model: &RequestModel<'_>, memory: &dyn ReadMemory) -> Result<Compared, String> {
    let stored_length = i64::try_from(stored_bytes).unwrap_or(i64::MAX);
    if model.length()? == stored_bytes {
        // One statement compares the stored text with the request's bound text: SQLite
        // materializes the stored value and copies the bound text.
        let mut made: Option<(String, ReadReservation)> = None;
        let text = match model {
            RequestModel::Text { text, .. } => *text,
            RequestModel::Value(value) => {
                let lease = memory.reserve("the request's model text, to compare it", stored_read::loaded_text_bytes(stored_bytes))?;
                let text = serde_json::to_string(value).map_err(|error| error.to_string())?;
                &made.insert((text, lease)).0
            }
        };
        let _sqlite = stored_read::reserve_sqlite_value(memory, "the stored model's text, to compare it", stored_length)?;
        let equal: bool = connection
            .query_row("SELECT model_json = ?2 FROM local_projects WHERE project_id = ?1", params![project_id, text], |row| row.get(0))
            .map_err(|error| stored_read::sql_error(&error))?;
        if equal {
            return Ok(Compared::Same);
        }
    }
    // The bytes differ: the stored model's parse, compared as values. It is parsed
    // where SQLite holds it (no copy into the process), under the reservations a
    // stored proposal's read makes (`read_kept_proposal`): SQLite's value and the parse.
    let _sqlite = stored_read::reserve_sqlite_value(memory, "the stored model's text, to compare it", stored_length)?;
    enum Read {
        Parsed(Value, ReadReservation),
        Unreadable,
        Refused(String),
    }
    let read = connection
        .query_row("SELECT model_json FROM local_projects WHERE project_id = ?1", params![project_id], |row| {
            let bytes = match row.get_ref(0)? {
                rusqlite::types::ValueRef::Text(bytes) | rusqlite::types::ValueRef::Blob(bytes) => bytes,
                _ => return Ok(Read::Unreadable),
            };
            let Ok(text) = std::str::from_utf8(bytes) else { return Ok(Read::Unreadable) };
            let Ok(parse) = stored_read::parse_bytes(text) else { return Ok(Read::Unreadable) };
            let lease = match memory.reserve("the stored model, parsed to compare it", parse) {
                Ok(lease) => lease,
                Err(why) => return Ok(Read::Refused(why)),
            };
            Ok(match serde_json::from_str::<Value>(text) {
                Ok(value) => Read::Parsed(value, lease),
                Err(_) => Read::Unreadable,
            })
        })
        .map_err(|error| stored_read::sql_error(&error))?;
    match read {
        Read::Parsed(stored, _lease) => Ok(if same_value(&stored, model.value()) { Compared::Same } else { Compared::Other }),
        // A stored model this app cannot read is taken as the same model: the run is kept.
        Read::Unreadable => Ok(Compared::Unreadable),
        Read::Refused(why) => Err(why),
    }
}

/// Two JSON values as the same model: objects by their members whatever their
/// order, arrays in order, two integers exactly, any other two numbers as
/// binary64 (so `-0.0` is `0` and `1` is `1.0`).
pub(crate) fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => same_number(a, b),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(key, a)| b.get(key).is_some_and(|b| same_value(a, b))),
        _ => false,
    }
}

fn same_number(a: &Number, b: &Number) -> bool {
    let integer = |number: &Number| number.as_i64().map(i128::from).or_else(|| number.as_u64().map(i128::from));
    match (integer(a), integer(b)) {
        (Some(a), Some(b)) => a == b,
        _ => matches!((a.as_f64(), b.as_f64()), (Some(a), Some(b)) if a == b),
    }
}

/// The name of the run the stored row holds, from the store (module docs, 2);
/// none when the row is absent or holds no run. Each text is streamed through
/// SQLite's blob reader in 16 KiB chunks; neither is loaded whole.
pub(crate) fn stored_run_name(connection: &Connection, project_id: &str) -> Result<Option<StoredRunName>, String> {
    let rowid: Option<i64> = connection
        .query_row("SELECT rowid FROM local_projects WHERE project_id = ?1", params![project_id], |row| row.get(0))
        .optional()
        .map_err(|error| stored_read::sql_error(&error))?;
    let Some(rowid) = rowid else { return Ok(None) };
    if !stored_row(connection, project_id)?.is_some_and(|stored| stored.holds_run()) {
        return Ok(None);
    }
    Ok(Some(StoredRunName {
        result_sha256: streamed_sha256(connection, "mechanics_result_json", rowid)?,
        record_sha256: streamed_sha256(connection, "analysis_run_json", rowid)?,
    }))
}

fn streamed_sha256(connection: &Connection, column: &'static str, rowid: i64) -> Result<String, String> {
    use std::io::Read;
    let mut blob = connection.blob_open(rusqlite::DatabaseName::Main, "local_projects", column, rowid, true).map_err(|error| stored_read::sql_error(&error))?;
    let mut hasher = Sha256::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let count = blob.read(&mut chunk).map_err(|error| format!("STORE-SQL-ERROR: {error}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&chunk[..count]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
#[path = "stored_run_guard_tests.rs"]
mod tests;
