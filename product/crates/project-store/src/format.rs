//! The project file is one SQLite database. Its tables and rules are the whole format.
use crate::ProjectError;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use swbpipe_model_records::document_validator::is_file_name;

pub(crate) const APPLICATION: i32 = 0x5357_4250;
/// Raised only when an earlier SWBPIPE could no longer read or save the file safely.
pub const FORMAT_VERSION: i32 = 1;
// Why: The page cache stays this small whatever the size of the project.
pub(crate) const CACHE_BYTES: u64 = 2 * 1024 * 1024;

/// The longest name of a solve or a record, in bytes. What a person types is a label.
pub const NAME_BYTES: usize = 1024;

// Why: A record must be copied after the ones it names.
pub(crate) const TABLES: [&str; 17] = [
    "state",
    "label",
    "shape",
    "layout",
    "block",
    "piece",
    "slot",
    "part",
    "solve",
    "result",
    "span",
    "entry",
    "imported",
    "reason",
    "entered",
    "evaluation",
    "detail",
];

// Why: A result has no declared type. A REAL column would store -0.0 as 0.0.
// Why: SQLite copies whole records to search a table without row ids, so those with long texts have them.
// Why: An index that lost a label would hide it, so labels stay without one and are priced for the copy.
const SCHEMA: &str = "
CREATE TABLE $.state(
  id INTEGER PRIMARY KEY, hash TEXT NOT NULL UNIQUE, recorded TEXT NOT NULL,
  bytes INTEGER NOT NULL, weight INTEGER NOT NULL, model BLOB NOT NULL, digest TEXT NOT NULL);
CREATE TABLE $.save(
  id INTEGER PRIMARY KEY, state INTEGER NOT NULL REFERENCES state(id), recorded TEXT NOT NULL,
  digest TEXT NOT NULL);
CREATE TABLE $.label(id INTEGER PRIMARY KEY, hash INTEGER NOT NULL, text TEXT NOT NULL);
CREATE INDEX $.label_hash ON label(hash);
CREATE TABLE $.shape(
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL, unit TEXT NOT NULL, basis TEXT, component TEXT,
  axes TEXT, station TEXT, method TEXT, sign TEXT);
CREATE TABLE $.layout(
  id INTEGER PRIMARY KEY, digest TEXT NOT NULL UNIQUE, rows INTEGER NOT NULL,
  longest INTEGER NOT NULL, keys INTEGER NOT NULL, links INTEGER NOT NULL);
CREATE TABLE $.block(
  id INTEGER PRIMARY KEY, digest TEXT NOT NULL UNIQUE, rows INTEGER NOT NULL);
CREATE TABLE $.piece(
  layout INTEGER NOT NULL REFERENCES layout(id), first INTEGER NOT NULL,
  block INTEGER NOT NULL REFERENCES block(id), PRIMARY KEY(layout, first)) WITHOUT ROWID;
CREATE TABLE $.slot(
  block INTEGER NOT NULL REFERENCES block(id), place INTEGER NOT NULL,
  head INTEGER NOT NULL REFERENCES label(id), tail INTEGER NOT NULL REFERENCES label(id),
  entity INTEGER NOT NULL REFERENCES label(id), basis INTEGER REFERENCES label(id),
  shape INTEGER NOT NULL REFERENCES shape(id), parts INTEGER NOT NULL,
  PRIMARY KEY(block, place)) WITHOUT ROWID;
CREATE INDEX $.slot_basis ON slot(block, basis, shape);
CREATE TABLE $.part(
  block INTEGER NOT NULL REFERENCES block(id), place INTEGER NOT NULL, number INTEGER NOT NULL,
  text INTEGER NOT NULL REFERENCES label(id), role INTEGER REFERENCES label(id),
  scale CHECK(scale IS NULL OR (typeof(scale) = 'real' AND scale #)),
  PRIMARY KEY(block, place, number)) WITHOUT ROWID;
CREATE TABLE $.solve(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE CHECK(octet_length(name) <= @),
  state INTEGER NOT NULL REFERENCES state(id),
  layout INTEGER NOT NULL REFERENCES layout(id), digest TEXT NOT NULL, head TEXT NOT NULL,
  bytes INTEGER NOT NULL, context BLOB NOT NULL);
CREATE TABLE $.result(
  solve INTEGER NOT NULL REFERENCES solve(id), ordinal INTEGER NOT NULL,
  value CHECK(value IS NULL OR (typeof(value) = 'real' AND value #)),
  PRIMARY KEY(solve, ordinal)) WITHOUT ROWID;
CREATE TABLE $.span(
  solve INTEGER NOT NULL REFERENCES solve(id), ordinal INTEGER NOT NULL, place INTEGER NOT NULL,
  end_m NOT NULL CHECK(typeof(end_m) = 'real' AND end_m #),
  first NOT NULL CHECK(typeof(first) = 'real' AND first #),
  middle NOT NULL CHECK(typeof(middle) = 'real' AND middle #),
  last NOT NULL CHECK(typeof(last) = 'real' AND last #),
  PRIMARY KEY(solve, ordinal, place)) WITHOUT ROWID;
CREATE TABLE $.entry(
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK(octet_length(kind) <= @),
  name TEXT NOT NULL UNIQUE CHECK(octet_length(name) <= @),
  state INTEGER REFERENCES state(id), solve INTEGER REFERENCES solve(id),
  recorded TEXT NOT NULL, digest TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE $.imported(
  entry INTEGER NOT NULL REFERENCES entry(id), ordinal INTEGER NOT NULL,
  value NOT NULL CHECK(typeof(value) = 'real' AND value #),
  unit TEXT NOT NULL, quantity TEXT NOT NULL, component TEXT NOT NULL, axes TEXT NOT NULL,
  load_case TEXT NOT NULL, item TEXT NOT NULL, place TEXT, PRIMARY KEY(entry, ordinal));
CREATE TABLE $.reason(
  entry INTEGER NOT NULL REFERENCES entry(id), number INTEGER NOT NULL, code TEXT NOT NULL,
  subject TEXT NOT NULL, message TEXT NOT NULL, PRIMARY KEY(entry, number));
CREATE TABLE $.entered(
  entry INTEGER NOT NULL REFERENCES entry(id), number INTEGER NOT NULL, input TEXT NOT NULL,
  value NOT NULL CHECK(typeof(value) = 'real' AND value #), unit TEXT NOT NULL,
  PRIMARY KEY(entry, number));
CREATE TABLE $.evaluation(
  entry INTEGER NOT NULL REFERENCES entry(id), ordinal INTEGER NOT NULL, rule INTEGER NOT NULL,
  load_case INTEGER, exceeds INTEGER,
  value CHECK(value IS NULL OR (typeof(value) = 'real' AND value #)),
  value_unit INTEGER REFERENCES label(id),
  bound CHECK(bound IS NULL OR (typeof(bound) = 'real' AND bound #)),
  bound_unit INTEGER REFERENCES label(id),
  value_in_bound_unit CHECK(value_in_bound_unit IS NULL
    OR (typeof(value_in_bound_unit) = 'real' AND value_in_bound_unit #)),
  ratio CHECK(ratio IS NULL OR (typeof(ratio) = 'real' AND ratio #)),
  no_ratio INTEGER REFERENCES label(id), inputs_converted INTEGER NOT NULL,
  PRIMARY KEY(entry, ordinal)) WITHOUT ROWID;
CREATE TABLE $.detail(
  entry INTEGER NOT NULL REFERENCES entry(id), ordinal INTEGER NOT NULL, part INTEGER NOT NULL,
  number INTEGER NOT NULL, name INTEGER REFERENCES label(id), at INTEGER,
  PRIMARY KEY(entry, ordinal, part, number)) WITHOUT ROWID;
CREATE TABLE $.annotation(
  target TEXT PRIMARY KEY, name TEXT NOT NULL, tags TEXT NOT NULL, notes TEXT NOT NULL,
  digest TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE $.total(
  one INTEGER PRIMARY KEY CHECK(one = 1), save INTEGER NOT NULL, state INTEGER NOT NULL,
  solve INTEGER NOT NULL, entry INTEGER NOT NULL, digest TEXT NOT NULL);
";

pub(crate) const FIXED: &str = "PROJECT-HISTORY-FIXED";

const HISTORY: [(&str, &[&str]); 18] = [
    ("state", &["id", "hash"]),
    ("save", &["id"]),
    ("label", &["id"]),
    ("shape", &["id"]),
    ("layout", &["id", "digest"]),
    ("block", &["id", "digest"]),
    ("piece", &["layout, first"]),
    ("slot", &["block, place"]),
    ("part", &["block, place, number"]),
    ("solve", &["id", "name"]),
    ("result", &["solve, ordinal"]),
    ("span", &["solve, ordinal, place"]),
    ("entry", &["id", "name"]),
    ("imported", &["entry, ordinal", "rowid"]),
    ("reason", &["entry, number", "rowid"]),
    ("entered", &["entry, number", "rowid"]),
    ("evaluation", &["entry, ordinal"]),
    ("detail", &["entry, ordinal, part, number"]),
];

fn rules() -> String {
    let mut sql = String::new();
    for (table, keys) in HISTORY {
        let same = keys
            .iter()
            .map(|key| {
                let new = key
                    .split(", ")
                    .map(|part| format!("NEW.{part}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({key}) = ({new})")
            })
            .collect::<Vec<_>>()
            .join(" OR ");
        for act in ["UPDATE", "DELETE"] {
            sql += &format!(
                "CREATE TRIGGER $.{table}_{act} BEFORE {act} ON {table}
                 BEGIN SELECT RAISE(ABORT, '{FIXED}'); END;\n"
            );
        }
        // Why: REPLACE removes the old row without running its delete rule.
        sql += &format!(
            "CREATE TRIGGER $.{table}_REPLACE BEFORE INSERT ON {table}
             WHEN EXISTS (SELECT 1 FROM {table} WHERE {same})
             BEGIN SELECT RAISE(ABORT, '{FIXED}'); END;\n"
        );
    }
    sql
}

// Why: Work not yet saved can still be taken back, so its tables have no rules.
pub(crate) fn create(connection: &Connection, database: &str) -> rusqlite::Result<()> {
    // Why: SQLite can hold an infinity as a number. A result never is one.
    let finite = "BETWEEN -1.7976931348623157e308 AND 1.7976931348623157e308";
    let schema = SCHEMA
        .replace('$', database)
        .replace('#', finite)
        .replace('@', &NAME_BYTES.to_string());
    connection.execute_batch(&schema)
}

// Why: The file holds no longer name, so a longer one need not be copied to look for it.
pub(crate) fn nameable(name: &str) -> bool {
    name.len() <= NAME_BYTES
}

pub(crate) fn check_name(name: &str) -> Result<(), ProjectError> {
    if nameable(name) {
        return Ok(());
    }
    Err(ProjectError::Refused(format!(
        "The name {} has {} bytes. The name of a solve or a record can have {NAME_BYTES}.",
        shown(name),
        name.len()
    )))
}

// Why: A project can be sent to others, and a folder often names a person.
pub(crate) fn check_file(name: &str) -> Result<(), ProjectError> {
    match is_file_name(name) {
        true => Ok(()),
        false => Err(ProjectError::Refused(
            "A record names a file without its folder.".into(),
        )),
    }
}

pub(crate) fn shown(name: &str) -> String {
    match name.char_indices().nth(60) {
        Some((end, _)) => format!("{}…", &name[..end]),
        None => name.to_owned(),
    }
}

pub(crate) fn seal(connection: &Connection, database: &str) -> rusqlite::Result<()> {
    connection.execute_batch(&rules().replace('$', database))?;
    connection.pragma_update(Some(database), "application_id", APPLICATION)?;
    connection.pragma_update(Some(database), "user_version", FORMAT_VERSION)
}

fn bound(connection: &Connection, database: &str) -> rusqlite::Result<()> {
    let kibibytes = -i64::try_from(CACHE_BYTES / 1024).unwrap();
    connection.pragma_update(Some(database), "cache_size", kibibytes)
}

pub(crate) fn workspace() -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_in_memory_with_flags(flags)?;
    // Why: Without this a record taken back would leave its pages in memory.
    connection.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
    // Why: A sort or an index that spilled to a file would leave results outside the project.
    connection.pragma_update(None, "temp_store", "MEMORY")?;
    // Why: An addition names records in the attached file, which a key here cannot reach.
    connection.pragma_update(None, "foreign_keys", false)?;
    create(&connection, "main")?;
    Ok(connection)
}

fn uri(path: &Path, mode: &str) -> Result<String, ProjectError> {
    let absolute = std::path::absolute(path).map_err(ProjectError::Read)?;
    let text = absolute
        .to_str()
        .ok_or_else(|| ProjectError::Refused("The file name needs Unicode text.".into()))?;
    let mut name = String::from("file:");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/._-".contains(&byte) {
            name.push(byte as char);
        } else {
            name += &format!("%{byte:02X}");
        }
    }
    Ok(name + "?mode=" + mode)
}

pub(crate) fn attach_saved(
    connection: &Connection,
    origin: &crate::changed_file::Origin,
    database: &str,
) -> Result<(), ProjectError> {
    let mut name = uri(&origin.path, "ro")?;
    crate::saved_vfs::attach(origin, |vfs| {
        name.push_str("&cache=private&vfs=");
        name.push_str(vfs);
        connection.execute(&format!("ATTACH ?1 AS {database}"), [name])?;
        Ok(())
    })?;
    bound(connection, database)?;
    Ok(())
}

pub(crate) fn attach(
    connection: &Connection,
    path: &Path,
    database: &str,
    writable: bool,
) -> Result<(), ProjectError> {
    let name = uri(path, if writable { "rw" } else { "ro" })?;
    connection.execute(&format!("ATTACH ?1 AS {database}"), [name])?;
    bound(connection, database)?;
    if writable {
        // Why: The file is private until the save syncs it. A journal would be a second file.
        connection.pragma_update(Some(database), "journal_mode", "MEMORY")?;
        connection.pragma_update(Some(database), "synchronous", "OFF")?;
    }
    Ok(())
}

pub(crate) fn recognise(connection: &Connection, database: &str) -> Result<(), ProjectError> {
    let read = |name: &str| {
        connection.pragma_query_value(Some(database), name, |row| row.get::<_, i32>(0))
    };
    if read("application_id")? != APPLICATION {
        return Err(ProjectError::Foreign);
    }
    let found = read("user_version")?;
    if found > FORMAT_VERSION {
        return Err(ProjectError::Newer { found });
    }
    if found != FORMAT_VERSION {
        return Err(ProjectError::Damaged(format!(
            "The file states format version {found}."
        )));
    }
    Ok(())
}
