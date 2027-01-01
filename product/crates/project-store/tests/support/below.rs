//! Watch what SQLite itself reads and holds, without asking the store.
use rusqlite::ffi;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::RefCell,
    ffi::{CStr, c_char, c_int, c_uint, c_void},
    ptr,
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

struct AfterRow {
    sql: &'static str,
    left: usize,
    act: Box<dyn FnOnce()>,
}

/// Run once while SQLite is returning the specified row. The action must not panic or call SQLite.
pub fn after_row(sql: &'static str, nth: usize, act: impl FnOnce() + 'static) {
    assert!(nth > 0);
    AFTER.replace(Some(AfterRow {
        sql,
        left: nth,
        act: Box::new(act),
    }));
}

thread_local! {
    static AFTER: RefCell<Option<AfterRow>> = const { RefCell::new(None) };
    static SAVED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static CELLS: RefCell<Vec<Cell>> = const { RefCell::new(Vec::new()) };
    static OPENED: RefCell<Vec<*mut ffi::sqlite3>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn row(
    event: c_uint,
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
        if let Some(count) = SAVED.get()
            && sql.starts_with("SELECT")
            && sql.contains("saved.")
        {
            SAVED.set(Some(count + 1));
        }
        if event != ffi::SQLITE_TRACE_ROW as c_uint {
            return 0;
        }
        AFTER.with_borrow_mut(|after| {
            if let Some(trigger) = after
                && sql.contains(trigger.sql)
            {
                trigger.left -= 1;
                if trigger.left == 0 {
                    (after.take().unwrap().act)();
                }
            }
        });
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
    let mask = if SAVED.get().is_some() {
        ffi::SQLITE_TRACE_ROW | ffi::SQLITE_TRACE_STMT
    } else {
        ffi::SQLITE_TRACE_ROW
    };
    // SAFETY: The callback keeps no pointer beyond its own call.
    unsafe { ffi::sqlite3_trace_v2(link, mask as c_uint, Some(row), std::ptr::null_mut()) }
}

/// Watch just this connection without installing a process-wide extension.
pub fn watch_rows(connection: &rusqlite::Connection) {
    // SAFETY: SQLite owns the statement during row and keeps no pointer to Rust data.
    let rc = unsafe {
        ffi::sqlite3_trace_v2(
            connection.handle(),
            ffi::SQLITE_TRACE_ROW as c_uint,
            Some(row),
            ptr::null_mut(),
        )
    };
    assert_eq!(rc, ffi::SQLITE_OK);
}

/// Watch every connection this process opens from now on.
pub fn watch() {
    static ONCE: Once = Once::new();
    // SAFETY: The hook has the entry point signature SQLite documents and lives for the process.
    ONCE.call_once(|| unsafe {
        assert_eq!(ffi::sqlite3_auto_extension(Some(opened)), ffi::SQLITE_OK);
    });
}

/// Count statements and rows from the saved attachment on this thread, including metadata.
/// Call before opening the watched connection and again to take the count.
pub fn saved_reads() -> usize {
    SAVED.replace(Some(0)).unwrap_or_default()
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

// Why: The size SQLite asked for lies before each block, which keeps its alignment.
const HEAD: usize = 16;

fn layout(bytes: usize) -> Layout {
    Layout::from_size_align(bytes + HEAD, HEAD).unwrap()
}

// SAFETY: The caller passes a pointer that `request` or `resize` gave and that is not given back.
unsafe fn block(at: *mut c_void) -> (*mut u8, usize) {
    // SAFETY: The head lies before the bytes that SQLite uses.
    unsafe {
        let start = at.cast::<u8>().sub(HEAD);
        (start, start.cast::<usize>().read())
    }
}

// SAFETY: The caller passes null or a block of `layout(bytes)`.
unsafe fn headed(start: *mut u8, bytes: usize) -> *mut c_void {
    if start.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: The block begins with the head and is aligned for it.
    unsafe {
        start.cast::<usize>().write(bytes);
        start.add(HEAD).cast()
    }
}

unsafe extern "C" fn request(bytes: c_int) -> *mut c_void {
    let bytes = usize::try_from(bytes).unwrap();
    // SAFETY: The layout is never empty.
    let result = unsafe { headed(System.alloc(layout(bytes)), bytes) };
    if !result.is_null() {
        live_change(bytes, 0);
    }
    result
}

unsafe extern "C" fn give_back(at: *mut c_void) {
    // SAFETY: SQLite gives back only what `request` or `resize` gave it.
    unsafe {
        let (start, bytes) = block(at);
        System.dealloc(start, layout(bytes));
        live_change(0, bytes);
    }
}

unsafe extern "C" fn resize(at: *mut c_void, bytes: c_int) -> *mut c_void {
    let bytes = usize::try_from(bytes).unwrap();
    // SAFETY: As for `give_back`, and the layout is never empty.
    unsafe {
        let (start, before) = block(at);
        let result = headed(System.realloc(start, layout(before), bytes + HEAD), bytes);
        if !result.is_null() {
            live_change(bytes, before);
        }
        result
    }
}

unsafe extern "C" fn size(at: *mut c_void) -> c_int {
    // SAFETY: As for `give_back`.
    unsafe { block(at).1.try_into().unwrap() }
}

unsafe extern "C" fn whole_words(bytes: c_int) -> c_int {
    (bytes + 7) & !7
}

unsafe extern "C" fn started(_: *mut c_void) -> c_int {
    ffi::SQLITE_OK
}

unsafe extern "C" fn stopped(_: *mut c_void) {}

/// Count what SQLite asks for, and not what the system says a block holds. On macOS the system may
/// answer with a larger block that was freed before. Call this before anything else uses SQLite.
pub fn count_requests() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let methods = ffi::sqlite3_mem_methods {
            xMalloc: Some(request),
            xFree: Some(give_back),
            xRealloc: Some(resize),
            xSize: Some(size),
            xRoundup: Some(whole_words),
            xInit: Some(started),
            xShutdown: Some(stopped),
            pAppData: ptr::null_mut(),
        };
        // SAFETY: SQLite copies the methods, and refuses them once it is in use.
        let answer = unsafe { ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &raw const methods) };
        assert_eq!(answer, ffi::SQLITE_OK);
    });
}

thread_local! {
    static LIVE: std::cell::Cell<Option<(i64, i64)>> = const { std::cell::Cell::new(None) };
}

/// Track the simultaneous change in requests, excluding allocations the caller already held.
pub fn live_change(added: usize, removed: usize) {
    if let Some((current, peak)) = LIVE.get() {
        let current = current + added as i64 - removed as i64;
        LIVE.set(Some((current, peak.max(current))));
    }
}

pub fn live_peak<T>(act: impl FnOnce() -> T) -> (T, u64) {
    assert!(LIVE.replace(Some((0, 0))).is_none());
    let result = act();
    (result, LIVE.take().unwrap().1 as u64)
}
