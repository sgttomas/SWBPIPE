//! Watch what SQLite itself reads and holds, without asking the store.
use rusqlite::ffi;
use std::{
    cell::RefCell,
    ffi::{CStr, c_char, c_int, c_uint, c_void},
    sync::Once,
};

/// One value of a row that SQLite returned from the results or from a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub class: c_int,
    pub bits: u64,
}

pub const REAL: c_int = ffi::SQLITE_FLOAT;
pub const NULL: c_int = ffi::SQLITE_NULL;

thread_local! {
    static CELLS: RefCell<Vec<Cell>> = const { RefCell::new(Vec::new()) };
    static OPENED: RefCell<Vec<*mut ffi::sqlite3>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn row(
    _: c_uint,
    _: *mut c_void,
    statement: *mut c_void,
    _: *mut c_void,
) -> c_int {
    let statement: *mut ffi::sqlite3_stmt = statement.cast();
    // SAFETY: SQLite passes the live statement whose row it has just formed.
    unsafe {
        let sql = ffi::sqlite3_sql(statement);
        // Why: SQLite's own statements have no text.
        if sql.is_null() {
            return 0;
        }
        let sql = CStr::from_ptr(sql).to_string_lossy();
        let kept = [".result ", ".evaluation", ".entered"];
        if !kept.iter().any(|table| sql.contains(table)) || !sql.starts_with("SELECT") {
            return 0;
        }
        for i in 0..ffi::sqlite3_column_count(statement) {
            if CStr::from_ptr(ffi::sqlite3_column_name(statement, i)).to_bytes() != b"value" {
                continue;
            }
            CELLS.with_borrow_mut(|cells| {
                cells.push(Cell {
                    class: ffi::sqlite3_column_type(statement, i),
                    bits: ffi::sqlite3_column_double(statement, i).to_bits(),
                });
            });
        }
    }
    0
}

unsafe extern "C" fn opened(
    link: *mut ffi::sqlite3,
    _: *mut *mut c_char,
    _: *const ffi::sqlite3_api_routines,
) -> c_int {
    OPENED.with_borrow_mut(|links| links.push(link));
    // SAFETY: The callback keeps no pointer beyond its own call.
    unsafe {
        ffi::sqlite3_trace_v2(
            link,
            ffi::SQLITE_TRACE_ROW as c_uint,
            Some(row),
            std::ptr::null_mut(),
        )
    }
}

/// Watch every connection this process opens from now on.
pub fn watch() {
    static ONCE: Once = Once::new();
    // SAFETY: The hook has the entry point signature SQLite documents and lives for the process.
    ONCE.call_once(|| unsafe {
        assert_eq!(ffi::sqlite3_auto_extension(Some(opened)), ffi::SQLITE_OK);
    });
}

/// Take the result cells read on this thread since the last call.
pub fn cells() -> Vec<Cell> {
    CELLS.take()
}

/// Pages SQLite fetched from files for the connections opened on this thread, then forget them.
pub fn pages_fetched(live: usize) -> u64 {
    let links = OPENED.take();
    let mut total = 0;
    for link in links.into_iter().take(live) {
        let (mut now, mut most) = (0, 0);
        // SAFETY: The caller still holds the first connections it opened.
        let answer = unsafe {
            ffi::sqlite3_db_status(
                link,
                ffi::SQLITE_DBSTATUS_CACHE_MISS,
                &mut now,
                &mut most,
                0,
            )
        };
        assert_eq!(answer, ffi::SQLITE_OK);
        total += now as u64;
    }
    total
}

pub fn forget_connections() {
    OPENED.take();
}

/// Bytes SQLite holds now, and the most it held since the last call.
pub fn sqlite_bytes() -> (u64, u64) {
    // SAFETY: Both calls only read SQLite's own counters.
    unsafe {
        let most = ffi::sqlite3_memory_highwater(1);
        (ffi::sqlite3_memory_used() as u64, most as u64)
    }
}
