//! The project file is one SQLite database. Its tables and rules are the whole format.
use crate::ProjectError;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Names a SWBPIPE project in the SQLite header, so another program's database is not taken for one.
pub(crate) const APPLICATION: i32 = 0x5357_4250;
/// Raised only when an earlier SWBPIPE could no longer read or save the file safely.
pub const FORMAT_VERSION: i32 = 1;
/// The most SQLite keeps of one database in memory, whatever the size of the project.
pub(crate) const CACHE_BYTES: u64 = 2 * 1024 * 1024;

/// The tables a save copies, in the order their references need.
pub(crate) const TABLES: [&str; 11] = [
    "state", "label", "shape", "layout", "slot", "part", "solve", "result", "span", "entry",
    "imported",
];

/// A result is declared without a type. A `REAL` column would store -0.0 as 0.0.
const SCHEMA: &str = "
CREATE TABLE $.project(
  id INTEGER PRIMARY KEY CHECK(id = 1), state INTEGER NOT NULL REFERENCES state(id));
CREATE TABLE $.state(
  id INTEGER PRIMARY KEY, hash TEXT NOT NULL UNIQUE, recorded TEXT NOT NULL,
  bytes INTEGER NOT NULL, weight INTEGER NOT NULL, model BLOB NOT NULL);
CREATE TABLE $.label(id INTEGER PRIMARY KEY, hash INTEGER NOT NULL, text TEXT NOT NULL);
CREATE INDEX $.label_hash ON label(hash);
CREATE TABLE $.shape(
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL, unit TEXT NOT NULL, basis TEXT, component TEXT,
  axes TEXT, station TEXT, method TEXT, sign TEXT);
CREATE INDEX $.shape_kind ON shape(kind);
CREATE TABLE $.layout(
  id INTEGER PRIMARY KEY, digest TEXT NOT NULL UNIQUE, rows INTEGER NOT NULL,
  longest INTEGER NOT NULL);
CREATE TABLE $.slot(
  layout INTEGER NOT NULL REFERENCES layout(id), ordinal INTEGER NOT NULL,
  head INTEGER NOT NULL REFERENCES label(id), tail INTEGER NOT NULL REFERENCES label(id),
  entity INTEGER NOT NULL REFERENCES label(id), basis INTEGER REFERENCES label(id),
  shape INTEGER NOT NULL REFERENCES shape(id), parts INTEGER NOT NULL,
  PRIMARY KEY(layout, ordinal)) WITHOUT ROWID;
CREATE INDEX $.slot_basis ON slot(layout, basis, shape);
CREATE TABLE $.part(
  layout INTEGER NOT NULL REFERENCES layout(id), ordinal INTEGER NOT NULL, place INTEGER NOT NULL,
  text INTEGER NOT NULL REFERENCES label(id), role INTEGER REFERENCES label(id), scale,
  PRIMARY KEY(layout, ordinal, place)) WITHOUT ROWID;
CREATE TABLE $.solve(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, state INTEGER NOT NULL REFERENCES state(id),
  layout INTEGER NOT NULL REFERENCES layout(id), digest TEXT NOT NULL, head TEXT NOT NULL,
  bytes INTEGER NOT NULL, context BLOB NOT NULL);
CREATE INDEX $.solve_state ON solve(state);
CREATE TABLE $.result(
  solve INTEGER NOT NULL REFERENCES solve(id), ordinal INTEGER NOT NULL, value,
  PRIMARY KEY(solve, ordinal)) WITHOUT ROWID;
CREATE TABLE $.span(
  solve INTEGER NOT NULL REFERENCES solve(id), ordinal INTEGER NOT NULL, place INTEGER NOT NULL,
  end_m NOT NULL, first NOT NULL, middle NOT NULL, last NOT NULL,
  PRIMARY KEY(solve, ordinal, place)) WITHOUT ROWID;
CREATE TABLE $.entry(
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL UNIQUE,
  state INTEGER REFERENCES state(id), solve INTEGER REFERENCES solve(id),
  recorded TEXT NOT NULL, digest TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE $.imported(
  entry INTEGER NOT NULL REFERENCES entry(id), ordinal INTEGER NOT NULL, value NOT NULL,
  unit TEXT NOT NULL, quantity TEXT NOT NULL, component TEXT NOT NULL, load_case TEXT NOT NULL,
  item TEXT NOT NULL, place TEXT, PRIMARY KEY(entry, ordinal)) WITHOUT ROWID;
CREATE TABLE $.annotation(
  target TEXT PRIMARY KEY, name TEXT NOT NULL, tags TEXT NOT NULL, notes TEXT NOT NULL)
  WITHOUT ROWID;
";

/// SQLite reports these words when a rule in the file refuses a change to its history.
pub(crate) const FIXED: &str = "PROJECT-HISTORY-FIXED";

/// Each table of the history with the columns that identify a record.
const HISTORY: [(&str, &[&str]); 11] = [
    ("state", &["id", "hash"]),
    ("label", &["id"]),
    ("shape", &["id"]),
    ("layout", &["id", "digest"]),
    ("slot", &["layout, ordinal"]),
    ("part", &["layout, ordinal, place"]),
    ("solve", &["id", "name"]),
    ("result", &["solve, ordinal"]),
    ("span", &["solve, ordinal, place"]),
    ("entry", &["id", "name"]),
    ("imported", &["entry, ordinal"]),
];

/// Refuse a change, a removal and a replacement of anything already in the history.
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

/// Create the tables in one attached database. Work not yet saved needs no rules until it is.
pub(crate) fn create(connection: &Connection, database: &str) -> rusqlite::Result<()> {
    connection.execute_batch(&SCHEMA.replace('$', database))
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

/// Hold unsaved additions in memory. A saved project is attached beside them.
pub(crate) fn workspace() -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_in_memory_with_flags(flags)?;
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

/// Attach a file to read, or a new temporary file to fill.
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

/// Check the kind and version before any other table is read.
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
