//! Watch the open file at each read of the saved SQLite attachment.
//! SQLite keeps the named VFS for the process. Only the synchronous ATTACH hands off a watch.
//! The file then owns it independently of the opening thread. Store serializes connection use.
use crate::{
    ProjectError,
    changed_file::{Origin, Watch},
};
use rusqlite::ffi::{self, sqlite3_file as File, sqlite3_vfs as Vfs};
use std::{
    cell::Cell,
    ffi::{CStr, c_char, c_int, c_void},
    ptr,
    sync::{Arc, OnceLock},
};

#[cfg(test)]
mod tests;

const NAME: &CStr = c"swbpipe-saved-v1";

thread_local! {
    static OPENING: Cell<Option<Arc<Watch>>> = const { Cell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

struct Pending;
impl Drop for Pending {
    fn drop(&mut self) {
        OPENING.take();
        BUSY.set(false);
    }
}

pub(super) fn attach(
    origin: &Origin,
    execute: impl FnOnce(&str) -> Result<(), ProjectError>,
) -> Result<(), ProjectError> {
    static REGISTERED: OnceLock<Option<usize>> = OnceLock::new();
    let unavailable = || ProjectError::Refused("Cannot watch the saved project file.".into());
    let address = REGISTERED.get_or_init(register).ok_or_else(unavailable)?;
    // SAFETY: The static name is nul terminated. Compare addresses only, never dereference a replacement.
    let current = unsafe { ffi::sqlite3_vfs_find(NAME.as_ptr()) };
    if current.addr() != address || BUSY.replace(true) {
        return Err(unavailable());
    }
    // Why: Refuse nesting until ATTACH finishes, including after xOpen has taken its watch.
    let _pending = Pending;
    OPENING.set(Some(Arc::clone(&origin.watch)));
    let result = execute(NAME.to_str().map_err(|_| unavailable())?);
    if origin.rewritten().map_err(ProjectError::Read)? {
        return Err(ProjectError::Rewritten);
    }
    result?;
    if OPENING.take().is_some() {
        return Err(unavailable());
    }
    Ok(())
}

// SAFETY: pAppData always points to SQLite's built-in VFS. Pass it its own receiver.
macro_rules! delegate {
    ($method:ident, $($arg:ident: $ty:ty),*) => {{
        unsafe extern "C" fn pass(vfs: *mut Vfs, $($arg: $ty),*) -> c_int {
            unsafe {
                let native = (*vfs).pAppData.cast::<Vfs>();
                match (*native).$method {
                    Some(call) => call(native, $($arg),*),
                    None => ffi::SQLITE_IOERR,
                }
            }
        }
        Some(pass)
    }};
}

fn register() -> Option<usize> {
    // SAFETY: Bundled SQLite keeps unix in sqlite3_os_init's static aVfs array, independent of default changes.
    unsafe {
        let parent = ffi::sqlite3_vfs_find(c"unix".as_ptr());
        if parent.is_null() || !ffi::sqlite3_vfs_find(NAME.as_ptr()).is_null() {
            return None;
        }
        let size = (*parent)
            .szOsFile
            .checked_add(size_of::<Saved>() as c_int)?;
        // SAFETY: The registration outlives every pager. Only SQLite mutates pNext under its registry mutex.
        let vfs = Box::into_raw(Box::new(Vfs {
            iVersion: 1,
            szOsFile: size,
            mxPathname: (*parent).mxPathname,
            zName: NAME.as_ptr(),
            pAppData: parent.cast(),
            xOpen: Some(open),
            xDelete: Some(no_delete),
            xAccess: delegate!(xAccess, name: *const c_char, flags: c_int, out: *mut c_int),
            xFullPathname: delegate!(xFullPathname, name: *const c_char, len: c_int, out: *mut c_char),
            xRandomness: delegate!(xRandomness, len: c_int, out: *mut c_char),
            xSleep: delegate!(xSleep, us: c_int),
            xCurrentTime: delegate!(xCurrentTime, time: *mut f64),
            xGetLastError: delegate!(xGetLastError, len: c_int, out: *mut c_char),
            pNext: ptr::null_mut(),
            xDlOpen: None,
            xDlError: None,
            xDlSym: None,
            xDlClose: None,
            xCurrentTimeInt64: None,
            xSetSystemCall: None,
            xGetSystemCall: None,
            xNextSystemCall: None,
        }));
        if ffi::sqlite3_vfs_register(vfs, 0) != ffi::SQLITE_OK {
            drop(Box::from_raw(vfs));
            return None;
        }
        Some(vfs.addr())
    }
}

unsafe extern "C" fn no_delete(_: *mut Vfs, _: *const c_char, _: c_int) -> c_int {
    ffi::SQLITE_READONLY
}

#[repr(C)]
struct Saved {
    base: File,
    watch: Arc<Watch>,
}

// SAFETY: SQLite rounds its pager file offset to eight bytes. Preserve that alignment for unixFile.
const _: () = assert!(align_of::<Saved>() <= 8 && size_of::<Saved>().is_multiple_of(8));

// SAFETY: szOsFile includes the header and the complete native file. Neither is moved until xClose.
unsafe fn inner(file: *mut File) -> *mut File {
    unsafe { file.cast::<Saved>().add(1).cast() }
}

unsafe extern "C" fn open(
    vfs: *mut Vfs,
    path: *const c_char,
    file: *mut File,
    flags: c_int,
    out: *mut c_int,
) -> c_int {
    // SAFETY: Publish methods only after both layers own a fully initialized file.
    unsafe {
        (*file).pMethods = ptr::null();
        if flags & ffi::SQLITE_OPEN_MAIN_DB == 0
            || flags & ffi::SQLITE_OPEN_READONLY == 0
            || flags & (ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE) != 0
            || !file.cast::<Saved>().is_aligned()
        {
            return ffi::SQLITE_CANTOPEN;
        }
        let Some(watch) = OPENING.try_with(Cell::take).ok().flatten() else {
            return ffi::SQLITE_CANTOPEN;
        };
        let parent = (*vfs).pAppData.cast::<Vfs>();
        let Some(call) = (*parent).xOpen else {
            return ffi::SQLITE_CANTOPEN;
        };
        let real = inner(file);
        (*real).pMethods = ptr::null();
        let rc = call(parent, path, real, flags, out);
        if rc != ffi::SQLITE_OK {
            // Why: Even a failed native xOpen can require close. The outer methods are still null.
            if !(*real).pMethods.is_null()
                && let Some(close) = (*(*real).pMethods).xClose
            {
                close(real);
            }
            return rc;
        }
        file.cast::<Saved>().write(Saved {
            base: File { pMethods: &IO },
            watch,
        });
        ffi::SQLITE_OK
    }
}

// SAFETY: Every method receives the header written by open. Delegate to the intact native object.
macro_rules! forward {
    ($method:ident $(, $arg:ident: $ty:ty)*) => {{
        unsafe extern "C" fn pass(file: *mut File, $($arg: $ty),*) -> c_int {
            unsafe {
                let real = inner(file);
                match (*(*real).pMethods).$method {
                    Some(call) => call(real, $($arg),*),
                    None => ffi::SQLITE_IOERR,
                }
            }
        }
        Some(pass)
    }};
}

unsafe extern "C" fn close(file: *mut File) -> c_int {
    // SAFETY: Exactly one close follows a successful open, even if ATTACH later fails.
    unsafe {
        let real = inner(file);
        let rc = (*(*real).pMethods)
            .xClose
            .map_or(ffi::SQLITE_IOERR, |call| call(real));
        ptr::drop_in_place(file.cast::<Saved>());
        rc
    }
}

unsafe extern "C" fn read(file: *mut File, out: *mut c_void, n: c_int, at: i64) -> c_int {
    // SAFETY: The header and native file stay live until close. The origin shares the original descriptor.
    unsafe {
        let watch = &(*file.cast::<Saved>()).watch;
        if !matches!(watch.rewritten(), Ok(false)) {
            return ffi::SQLITE_IOERR_READ;
        }
        let real = inner(file);
        let Some(call) = (*(*real).pMethods).xRead else {
            return ffi::SQLITE_IOERR_READ;
        };
        let rc = call(real, out, n, at);
        #[cfg(test)]
        tests::forwarded(rc, n);
        if !matches!(watch.rewritten(), Ok(false)) {
            return ffi::SQLITE_IOERR_READ;
        }
        rc
    }
}

// Why: Only rollback-journal projects are admitted. Version one exposes no mapping or WAL calls.
static IO: ffi::sqlite3_io_methods = ffi::sqlite3_io_methods {
    iVersion: 1,
    xClose: Some(close),
    xRead: Some(read),
    xWrite: forward!(xWrite, data: *const c_void, len: c_int, at: i64),
    xTruncate: forward!(xTruncate, len: i64),
    xSync: forward!(xSync, flags: c_int),
    xFileSize: forward!(xFileSize, size: *mut i64),
    xLock: forward!(xLock, lock: c_int),
    xUnlock: forward!(xUnlock, lock: c_int),
    xCheckReservedLock: forward!(xCheckReservedLock, answer: *mut c_int),
    xFileControl: forward!(xFileControl, op: c_int, arg: *mut c_void),
    xSectorSize: forward!(xSectorSize),
    xDeviceCharacteristics: forward!(xDeviceCharacteristics),
    xShmMap: None,
    xShmLock: None,
    xShmBarrier: None,
    xShmUnmap: None,
    xFetch: None,
    xUnfetch: None,
};
