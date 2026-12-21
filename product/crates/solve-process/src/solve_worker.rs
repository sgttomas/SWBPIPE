//! Solve a single revision in the application's child process. The parent
//! admits the grant and input first. The child acknowledges the revision after
//! reading the request and waits for the application to release that solve.
//! Growth and result frames stay private to this module. The result carries
//! the revision the child read and its measured lifetime peak.

use crate::grant::{Grant, ResampleStop, ResidencyProbe, ResourceRefusal};
use crate::worker_alloc::{
    decode_frame, encode_frame, resident_envelope, FRAME_BYTES, TAG_CAP_EXCEEDED, TAG_DENIED, TAG_ERROR,
    TAG_GRANTED, TAG_GROW, TAG_REFUSED, TAG_RESULT,
};
use swbpipe_case_solving::PreviewSolverMode;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

pub(crate) use crate::worker_alloc::{WORKER_CAP_EXIT, WORKER_PROTOCOL_EXIT};

/// The argument that starts this executable as a solve worker (checked by
/// `main` before any Tauri or AppKit initialization).
pub const WORKER_FLAG: &str = "--swbpipe-solve-worker";

/// The worker's non-heap footprint allowance: binary image dirty pages, dyld,
/// thread stacks, allocator metadata and freed blocks the allocator keeps.
/// Measured by `process_reserve_covers_a_real_workers_measured_footprint`
/// (idle and post-solve `phys_footprint` of this crate's binary in worker
/// mode) and on the release app binary; a footprint beyond it is not
/// assumed away but reserved (growth exchanges and polling) or refused.
pub const PROCESS_RESERVE_BYTES: u64 = 64 << 20;
/// Grants are whole MiB.
pub const GRANT_GRANULE_BYTES: u64 = 1 << 20;
/// The longest error frame the parent reads; longer messages are truncated by the child.
pub(crate) const MAX_ERROR_FRAME_BYTES: u64 = 64 * 1024;

const REQUEST_TAG: [u8; 4] = *b"SWRQ";
const REQUEST_BYTES: usize = 4 + 6 * 8;

/// The worker's starting grant for an ingress lease bound (the raw body's
/// envelope plus its materialization bound): reserve + bound, rounded up to
/// whole MiB. `None` on overflow.
pub fn initial_grant(reserve: u64, ingress_bound: u64) -> Option<u64> {
    reserve.checked_add(ingress_bound)?.checked_next_multiple_of(GRANT_GRANULE_BYTES)
}


const READY: [u8; 4] = *b"RDY!";
const START: [u8; 4] = *b"STRT";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerTask {
    Solve(PreviewSolverMode),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    task: WorkerTask,
    initial_grant: u64,
    max_grant: u64,
    reserve: u64,
    raw_len: u64,
    revision: u64,
}

fn task_code(task: WorkerTask) -> u64 {
    match task {
        WorkerTask::Solve(PreviewSolverMode::SparseInteractive) => 0,
        WorkerTask::Solve(PreviewSolverMode::DenseScrutiny) => 1,
    }
}

fn encode_request(request: &Request) -> [u8; REQUEST_BYTES] {
    let mut bytes = [0u8; REQUEST_BYTES];
    bytes[..4].copy_from_slice(&REQUEST_TAG);
    let fields = [task_code(request.task), request.initial_grant, request.max_grant, request.reserve, request.raw_len, request.revision];
    for (index, field) in fields.iter().enumerate() {
        bytes[4 + index * 8..12 + index * 8].copy_from_slice(&field.to_le_bytes());
    }
    bytes
}

fn decode_request(bytes: &[u8; REQUEST_BYTES]) -> Option<Request> {
    if bytes[..4] != REQUEST_TAG {
        return None;
    }
    let field = |index: usize| u64::from_le_bytes(bytes[4 + index * 8..12 + index * 8].try_into().unwrap_or([0; 8]));
    let task = match field(0) {
        0 => WorkerTask::Solve(PreviewSolverMode::SparseInteractive),
        1 => WorkerTask::Solve(PreviewSolverMode::DenseScrutiny),
        _ => return None,
    };
    let request = Request { task, initial_grant: field(1), max_grant: field(2), reserve: field(3), raw_len: field(4), revision: field(5) };
    (request.reserve <= request.initial_grant && request.initial_grant <= request.max_grant).then_some(request)
}

// ---------------------------------------------------------------------------
// Child side
// ---------------------------------------------------------------------------

/// The worker process's entry: reads one request from the control channel,
/// solves it under the capped allocator and writes one terminal frame.
/// Returns the process exit code. A cap refusal never returns: it exits with
/// [`WORKER_CAP_EXIT`] from inside the allocator.
pub fn run_solve_worker(publish: crate::Publish) -> i32 {
    #[cfg(unix)]
    {
        // SIGHUP keeps its default action (terminate) even if the app was
        // started with it ignored (an ignored disposition survives exec): the
        // orphaned-group SIGHUP must end a worker whose app died while it was
        // stopped. Nothing in the worker handles or ignores SIGHUP.
        // SAFETY: setting a default disposition has no preconditions.
        unsafe {
            libc::signal(libc::SIGHUP, libc::SIG_DFL);
        }
        let parent = spawning_parent();
        let (in_fd, out_fd) = channel_fds();
        let Some((control_in, control_out)) = take_channel(in_fd, out_fd) else {
            return WORKER_PROTOCOL_EXIT;
        };
        close_inherited_fds(&[control_in, control_out]);
        // Before the allocator counts anything; the watchdog allocates nothing.
        if !start_parent_watchdog(parent) {
            return WORKER_PROTOCOL_EXIT;
        }
        crate::worker_alloc::enable(control_in, control_out);
        let mut header = [0u8; REQUEST_BYTES];
        if !crate::worker_alloc::read_request(&mut header) {
            return WORKER_PROTOCOL_EXIT;
        }
        let Some(request) = decode_request(&header) else {
            return WORKER_PROTOCOL_EXIT;
        };
        // A request whose own buffer cannot fit the budget is refused before it is read.
        let needed = resident_envelope(request.raw_len).saturating_add(request.reserve);
        if needed > request.max_grant {
            crate::worker_alloc::refuse_need_above_budget(needed, request.max_grant);
        }
        let (Ok(raw_len), Ok(limit)) = (usize::try_from(request.raw_len), usize::try_from(request.max_grant)) else {
            return WORKER_PROTOCOL_EXIT;
        };
        let mut raw = vec![0u8; raw_len];
        if !crate::worker_alloc::read_request(&mut raw) {
            return WORKER_PROTOCOL_EXIT;
        }
        let mut start: [u8; FRAME_BYTES] = Default::default();
        if !crate::worker_alloc::send_frame(READY, 0, 0, request.revision, &[])
            || !crate::worker_alloc::read_request(&mut start)
            || decode_frame(&start) != (START, 0, 0, request.revision)
        {
            return WORKER_PROTOCOL_EXIT;
        }
        crate::worker_alloc::arm(request.initial_grant, request.max_grant, request.reserve);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            workload(raw, request.task, publish, limit)
        }));
        let sent = match outcome {
            Ok(Ok(result)) => send_result(request.revision, &result),
            Ok(Err(error)) => send_error(&error),
            Err(payload) => send_error(&format!("PREVIEW-SOLVE-PANICKED: {}", panic_message(payload.as_ref()))),
        };
        if sent {
            0
        } else {
            WORKER_PROTOCOL_EXIT
        }
    }
    #[cfg(not(unix))]
    {
        WORKER_PROTOCOL_EXIT
    }
}

pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_string())
}


fn send_result(revision:u64, result: &[u8]) -> bool {
    crate::worker_alloc::send_frame(
        TAG_RESULT,
        result.len() as u64,
        crate::worker_alloc::lifetime_max_footprint(),
        revision,
        result,
    )
}

fn send_error(message: &str) -> bool {
    let mut end = message.len().min(MAX_ERROR_FRAME_BYTES as usize);
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    let body = &message.as_bytes()[..end];
    crate::worker_alloc::send_frame(TAG_ERROR, body.len() as u64, 0, 0, body)
}

/// The environment variable in which the parent passes its pid to the worker.
pub(crate) const PARENT_PID_ENV: &str = "SWBPIPE_SOLVE_WORKER_PARENT_PID";

/// The pid of the process that spawned this worker: the one it passed
/// ([`PARENT_PID_ENV`]), or the current parent if none was passed. A worker
/// whose spawner is no longer its parent (it died before this check) exits.
#[cfg(unix)]
fn spawning_parent() -> libc::pid_t {
    // SAFETY: getppid has no preconditions.
    let current = unsafe { libc::getppid() };
    let passed = std::env::var(PARENT_PID_ENV).ok().and_then(|pid| pid.parse::<libc::pid_t>().ok());
    if passed.is_some_and(|passed| passed != current) {
        // SAFETY: _exit ends the process at once; nothing needs unwinding yet.
        unsafe { libc::_exit(WORKER_PROTOCOL_EXIT) }
    }
    current
}

/// The parent the watchdog watches.
#[cfg(unix)]
static WATCHED_PARENT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
/// The watchdog's kqueue (-1 when it polls instead).
#[cfg(unix)]
pub(crate) static WATCHDOG_KQUEUE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// The watchdog thread's stack (its touched pages count in the footprint).
#[cfg(unix)]
const WATCHDOG_STACK_BYTES: usize = 64 * 1024;
/// How often the fallback watchdog compares the parent pid.
#[cfg(unix)]
const WATCHDOG_POLL_MICROS: libc::useconds_t = 100_000;

/// Starts the parent-death watchdog: one raw thread (no Rust allocation,
/// nothing counted) that `_exit`s the worker once `parent` has exited, so a
/// running worker never outlives the app that started it. On macOS it waits
/// on a kqueue `EVFILT_PROC`/`NOTE_EXIT` registration for the parent (woken
/// at once); where that is unavailable it compares `getppid()` with `parent`
/// every 100 ms. A parent already gone at registration ends the worker here.
/// A stopped worker's threads are stopped too: the orphaned-group SIGHUP
/// covers that case. False if no thread could be started.
#[cfg(unix)]
fn start_parent_watchdog(parent: libc::pid_t) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    WATCHED_PARENT.store(parent, SeqCst);
    #[cfg(target_os = "macos")]
    // SAFETY: plain kqueue/kevent calls on a kqueue this process owns; the
    // changelist is one initialized kevent and no events are read here.
    unsafe {
        let kq = libc::kqueue();
        if kq >= 0 {
            libc::fcntl(kq, libc::F_SETFD, libc::FD_CLOEXEC);
            let change = libc::kevent {
                ident: parent as libc::uintptr_t,
                filter: libc::EVFILT_PROC,
                flags: libc::EV_ADD | libc::EV_ONESHOT,
                fflags: libc::NOTE_EXIT,
                data: 0,
                udata: std::ptr::null_mut(),
            };
            if libc::kevent(kq, &change, 1, std::ptr::null_mut(), 0, std::ptr::null()) == 0 {
                WATCHDOG_KQUEUE.store(kq, SeqCst);
            } else {
                let gone = std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
                libc::close(kq);
                if gone {
                    libc::_exit(WORKER_PROTOCOL_EXIT);
                }
            }
        }
    }
    // Registered after the parent may already have died: check once more.
    // SAFETY: getppid has no preconditions.
    if unsafe { libc::getppid() } != parent {
        // SAFETY: as above.
        unsafe { libc::_exit(WORKER_PROTOCOL_EXIT) }
    }
    // SAFETY: an initialized attribute object, a valid entry point that never
    // returns, and an out-parameter for the thread.
    unsafe {
        let mut attr = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
        if libc::pthread_attr_init(attr.as_mut_ptr()) != 0 {
            return false;
        }
        libc::pthread_attr_setstacksize(attr.as_mut_ptr(), WATCHDOG_STACK_BYTES.max(libc::PTHREAD_STACK_MIN));
        let mut thread = std::mem::MaybeUninit::<libc::pthread_t>::uninit();
        let started = libc::pthread_create(thread.as_mut_ptr(), attr.as_ptr(), parent_watchdog, std::ptr::null_mut()) == 0;
        libc::pthread_attr_destroy(attr.as_mut_ptr());
        if started {
            libc::pthread_detach(thread.assume_init());
        }
        started
    }
}

/// The watchdog thread: allocation-free, it ends the process with `_exit`
/// (no unwinding, no destructors) once the parent has exited.
#[cfg(unix)]
extern "C" fn parent_watchdog(_: *mut libc::c_void) -> *mut libc::c_void {
    use std::sync::atomic::Ordering::SeqCst;
    let parent = WATCHED_PARENT.load(SeqCst);
    #[cfg(target_os = "macos")]
    {
        let kq = WATCHDOG_KQUEUE.load(SeqCst);
        if kq >= 0 {
            loop {
                // SAFETY: a zeroed kevent is a valid out-parameter for one event.
                let mut event: libc::kevent = unsafe { std::mem::zeroed() };
                let n = unsafe { libc::kevent(kq, std::ptr::null(), 0, &mut event, 1, std::ptr::null()) };
                if n > 0 {
                    // SAFETY: _exit has no preconditions.
                    unsafe { libc::_exit(WORKER_PROTOCOL_EXIT) }
                }
                if n < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                    break;
                }
            }
        }
    }
    loop {
        // SAFETY: getppid and usleep have no preconditions.
        unsafe {
            if libc::getppid() != parent {
                libc::_exit(WORKER_PROTOCOL_EXIT);
            }
            libc::usleep(WATCHDOG_POLL_MICROS);
        }
    }
}

/// The control channel's fds as inherited: stdin and stdout (a test worker
/// started under libtest receives its output channel on another fd).
#[cfg(unix)]
fn channel_fds() -> (i32, i32) {
    #[cfg(test)]
    if let Some(fd) = std::env::var(tests::OUT_FD_ENV).ok().and_then(|v| v.parse().ok()) {
        return (0, fd);
    }
    (0, 1)
}

/// Moves the channel to private close-on-exec fds and points stdin/stdout at
/// /dev/null, so a stray print can never write into the channel.
#[cfg(unix)]
fn take_channel(in_fd: i32, out_fd: i32) -> Option<(i32, i32)> {
    // SAFETY: plain fd syscalls on fds this process owns; the path is NUL-terminated.
    unsafe {
        let control_in = libc::fcntl(in_fd, libc::F_DUPFD_CLOEXEC, 3);
        let control_out = libc::fcntl(out_fd, libc::F_DUPFD_CLOEXEC, 3);
        if control_in < 0 || control_out < 0 {
            return None;
        }
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
        if null < 0 || libc::dup2(null, 0) < 0 || libc::dup2(null, 1) < 0 {
            return None;
        }
        libc::close(null);
        for fd in [in_fd, out_fd] {
            if fd > 2 {
                libc::close(fd);
            }
        }
        Some((control_in, control_out))
    }
}

/// The highest fd number [`close_inherited_fds`] closes (exclusive), when the
/// soft RLIMIT_NOFILE is larger or unlimited.
#[cfg(unix)]
const MAX_FD_SCAN: libc::rlim_t = 65_536;

/// Closes every fd other than 0-2 and `keep`, before the request is read: a
/// worker holds no descriptor it was not given (another worker's pipe end, a
/// file the app had open). macOS has no closefrom, so every fd below the soft
/// RLIMIT_NOFILE (at most [`MAX_FD_SCAN`]) is closed; EBADF is ignored.
#[cfg(unix)]
fn close_inherited_fds(keep: &[i32]) {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: `limit` is a valid out-parameter.
    let soft = if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == 0 {
        limit.rlim_cur.min(MAX_FD_SCAN)
    } else {
        MAX_FD_SCAN
    };
    for fd in 3..i32::try_from(soft).unwrap_or(i32::MAX) {
        if !keep.contains(&fd) {
            // SAFETY: closing an fd this process may hold; nothing else uses it yet.
            unsafe {
                libc::close(fd);
            }
        }
    }
}


fn workload(raw: Vec<u8>, task: WorkerTask, publish: crate::Publish, limit: usize) -> Result<Vec<u8>, String> {
    let WorkerTask::Solve(mode) = task;
    #[cfg(test)]
    if let Ok(workload) = std::env::var(tests::WORKLOAD_ENV) {
        return tests::trial(&workload, &raw, mode).map(String::into_bytes);
    }
    let request: serde_json::Value = serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
    drop(raw);
    match swbpipe_case_solving::run_linear_static_preview_value_with_mode(request, mode) {
        Ok(result) => publish(result, limit),
        Err(error) => Err(error),
    }
}

// ---------------------------------------------------------------------------
// Parent side
// ---------------------------------------------------------------------------

/// Builds the worker command; the caller configures its stdio.
pub trait WorkerLauncher: Send + Sync {
    fn command(&self) -> std::io::Result<Command>;
}

/// The only variables the product launcher hands the worker from this
/// process's environment, each only if it is set here: the home and the
/// temporary folder, so that the worker and the system frameworks it loads
/// resolve the same home and temporary folder as the app. A closed list, read
/// in the product only by [`CurrentExeLauncher`]; nothing else passes. With none of them set
/// the worker falls back to the account's own, as it did with none passed. A
/// launch whose environment sets them hands the worker the same values the app
/// has. Where a launch sets one to something other than the account's own, the
/// worker now follows the app there, which is the purpose and differs from
/// before: these are three variables, not a confinement of the worker.
pub(crate) const WORKER_PASSED_ENV: [&str; 3] = ["HOME", "CFFIXED_USER_HOME", "TMPDIR"];

/// The product launcher: this executable with [`WORKER_FLAG`] and a cleared
/// environment, given only the [`WORKER_PASSED_ENV`] variables this process has.
#[derive(Debug, Default)]
pub struct CurrentExeLauncher;

impl WorkerLauncher for CurrentExeLauncher {
    fn command(&self) -> std::io::Result<Command> {
        let mut command = Command::new(std::env::current_exe()?);
        command.arg(WORKER_FLAG).env_clear();
        for name in WORKER_PASSED_ENV {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        Ok(command)
    }
}

/// Spawns are serialized so no worker inherits another worker's pipe ends
/// while they are briefly open in this process (pipe creation and
/// close-on-exec are not atomic on macOS).
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

/// Kill access to a running worker for cancellation and session reset.
#[derive(Debug)]
pub struct WorkerControl {
    pid: i32,
    state: Mutex<ControlState>,
}

#[derive(Debug, Default)]
struct ControlState {
    reaped: bool,
    killed: bool,
    /// SIGSTOP was sent for a poll step's wait and no SIGCONT since.
    stopped: bool,
}

impl WorkerControl {
    /// SIGKILL, only while the worker is unreaped (its pid cannot be reused).
    /// A stopped worker is killed too: SIGKILL ends a stopped process.
    pub fn kill(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.reaped {
            #[cfg(unix)]
            // SAFETY: the pid is our unreaped child (exited or not), so it names no other process.
            unsafe {
                libc::kill(self.pid, libc::SIGKILL);
            }
            state.killed = true;
        }
    }

    fn killed(&self) -> bool {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).killed
    }

    /// SIGSTOP for a poll step's re-sampling wait, only while the worker is
    /// unreaped and not killed (a kill wins: it is never undone). Returns
    /// whether the worker was stopped.
    fn stop(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.reaped || state.killed {
            return false;
        }
        #[cfg(unix)]
        // SAFETY: as for `kill`, the pid is our unreaped child.
        {
            state.stopped = unsafe { libc::kill(self.pid, libc::SIGSTOP) } == 0;
        }
        state.stopped
    }

    /// SIGCONT after [`Self::stop`], only while the worker is unreaped and
    /// not killed (a killed worker is ending; continuing it changes nothing).
    fn resume(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.stopped && !state.reaped && !state.killed {
            #[cfg(unix)]
            // SAFETY: as for `kill`, the pid is our unreaped child.
            unsafe {
                libc::kill(self.pid, libc::SIGCONT);
            }
        }
        state.stopped = false;
    }
}

impl ResidencyProbe for WorkerControl {
    /// Measured under the control lock, so a reaped worker (whose pid could be
    /// reused) is never measured.
    fn realized_bytes(&self) -> Option<u64> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.reaped {
            return None;
        }
        #[cfg(target_os = "macos")]
        {
            crate::worker_alloc::pid_realized_bytes(self.pid)
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }
}

impl WorkerControl {
    pub fn pid(&self) -> i32 {
        self.pid
    }
}

/// A spawned worker. Dropping it unreaped kills and reaps it (also while unwinding).
struct WorkerProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: ChildStdout,
    control: Arc<WorkerControl>,
    status: Option<std::io::Result<ExitStatus>>,
}

impl WorkerProcess {
    /// The launcher's command as the worker is started: its stdio, its own
    /// process group and the parent pid ([`PARENT_PID_ENV`]).
    fn prepared(launcher: &dyn WorkerLauncher) -> std::io::Result<Command> {
        let mut command = launcher.command()?;
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // Its own process group in this session: if this process dies while
        // the worker is stopped (a poll step's wait), the group is orphaned
        // and the kernel sends it SIGHUP and SIGCONT, which end it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        // The worker's parent-death watchdog watches this pid.
        command.env(PARENT_PID_ENV, std::process::id().to_string());
        Ok(command)
    }

    fn spawn(launcher: &dyn WorkerLauncher) -> std::io::Result<Self> {
        let mut command = Self::prepared(launcher)?;
        let mut child = {
            let _serial = SPAWN_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
            command.spawn()?
        };
        let (Some(stdin), Some(stdout), Ok(pid)) = (child.stdin.take(), child.stdout.take(), i32::try_from(child.id())) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::other("worker stdio or pid unavailable"));
        };
        let control = Arc::new(WorkerControl { pid, state: Mutex::default() });
        Ok(Self { child, stdin: Some(stdin), stdout, control, status: None })
    }

    /// Waits for the child to exit without reaping it, marks it reaped under
    /// the control lock (so no kill can race the reap), then reaps it.
    fn reap(&mut self) -> &std::io::Result<ExitStatus> {
        if self.status.is_none() {
            drop(self.stdin.take());
            #[cfg(unix)]
            loop {
                // SAFETY: a zeroed siginfo_t is a valid out-parameter; WNOWAIT leaves the child waitable.
                let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
                let rc = unsafe {
                    libc::waitid(libc::P_PID, self.control.pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT)
                };
                if rc == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                    break;
                }
            }
            let mut state = self.control.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.reaped = true;
            self.status = Some(self.child.wait());
        }
        self.status.as_ref().expect("set above")
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        if self.status.is_none() {
            // Why: Cleanup during unwinding must be independent of the interrupted control callback.
            let _ = self.child.kill();
            self.reap();
        }
    }
}

fn describe(status: &std::io::Result<ExitStatus>) -> String {
    match status {
        Err(error) => format!("its exit status could not be read ({error})"),
        Ok(status) => {
            #[cfg(unix)]
            if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(status) {
                return format!("terminated by signal {signal}");
            }
            match status.code() {
                Some(code) => format!("exit code {code}"),
                None => "exit status unknown".to_string(),
            }
        }
    }
}

fn measured_footprint(pid: i32) -> u64 {
    #[cfg(target_os = "macos")]
    {
        crate::worker_alloc::pid_phys_footprint(pid)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pid;
        0
    }
}

fn measured_lifetime_max_footprint(pid: i32) -> u64 {
    #[cfg(target_os = "macos")]
    {
        crate::worker_alloc::pid_lifetime_max_footprint(pid)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pid;
        0
    }
}

/// How a worker job ended. The worker has been reaped before this is returned.
#[derive(Debug)]
pub enum WorkerOutcome<L> {
    /// Keep the reservation live for as long as the result bytes are retained.
    Completed { result: Vec<u8>, lease: L, revision:u64 },
    Failed(String),
    Refused(ResourceRefusal),
    /// The result's announced length (`RSLT {R}`) was refused by
    /// [`SupervisorHooks::result_limit`]: the worker was killed before a
    /// result lease was admitted or any result byte was read.
    ResultTooLarge { result_bytes: u64, limit_bytes: u64 },
    /// Killed on request (cancellation or session reset).
    Terminated,
}

/// The registry's view of a running worker job.
pub trait SupervisorHooks {
    /// Registers the worker's kill access; false if the job was already
    /// cancelled (the worker is then killed at once).
    fn attach(&mut self, control: Arc<WorkerControl>) -> bool;
    fn cancelled(&self) -> bool;
    fn input_received(&mut self, revision: u64);
    /// The worker's grant grew to `grant_bytes`.
    fn grant_changed(&mut self, grant_bytes: u64);
    /// A measured physical footprint of the worker (reported before any
    /// growth it causes; at the result, its lifetime maximum).
    fn footprint_observed(&mut self, footprint_bytes: u64);
    /// The largest result, in bytes, this job may hand over: an announced
    /// length above it ends the job [`WorkerOutcome::ResultTooLarge`] before
    /// its result lease is admitted or any of its bytes is read. None (the
    /// default): no such bound.
    fn result_limit(&self) -> Option<u64> {
        None
    }
}

/// One worker job's fixed terms.
pub struct WorkerTerms<'a> {
    pub revision: u64,
    pub launcher: &'a dyn WorkerLauncher,
    pub task: WorkerTask,
    pub max_grant: u64,
    pub reserve: u64,
}

fn protocol<L>(message: impl std::fmt::Display) -> WorkerOutcome<L> {
    WorkerOutcome::Failed(format!("SOLVE_WORKER_PROTOCOL: {message}"))
}

/// Reads the channel after the result up to the worker's end of it (EOF, at
/// its exit or kill): None if nothing followed the result, else the
/// violation. The result lease and the grant stay held meanwhile, as they do
/// until the reap.
fn trailing_output(stdout: &mut ChildStdout) -> Option<String> {
    let mut byte = [0u8; 1];
    loop {
        match stdout.read(&mut byte) {
            Ok(0) => return None,
            Ok(_) => return Some(format!("output after the result (byte 0x{:02x})", byte[0])),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Some(format!("the channel after the result failed: {error}")),
        }
    }
}

/// How often the supervisor measures a worker's physical footprint while no
/// frame arrives: the bound on how long memory outside the counted heap can
/// exceed the grant (or the budget) unnoticed.
pub(crate) const FOOTPRINT_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// The lease growth a measured footprint above the lease asks for between
/// exchanges: (preferred, minimal) = (min(budget, max(minimal, 2 * lease)),
/// min(budget, footprint + reserve)). Saturating, so exact for every budget up
/// to u64::MAX.
pub(crate) fn poll_growth(current: u64, footprint: u64, reserve: u64, max_grant: u64) -> (u64, u64) {
    let minimal = max_grant.min(footprint.saturating_add(reserve));
    let preferred = max_grant.min(minimal.max(current.saturating_mul(2)));
    (preferred, minimal)
}

/// The lease growth a `GROW {requested, needed, footprint}` asks for: the
/// lease also covers the footprint plus the reserve (capped at the budget).
/// Returns (preferred, minimal).
pub(crate) fn exchange_growth(requested: u64, needed: u64, footprint: u64, reserve: u64, max_grant: u64) -> (u64, u64) {
    let footprint_need = max_grant.min(footprint.saturating_add(reserve));
    (requested.max(footprint_need), needed.max(footprint_need))
}

/// One growth step: grows the worker's lease to `preferred` (the doubling
/// step) or, if that is refused, to `minimal` (the need), both tried under one
/// pool lock with a fresh headroom verdict per attempt. While the minimal need
/// is refused only with `headroom_insufficient`, the step re-samples within
/// the pool's window ([`Lease::grow_resampling`]); `waiting`, if given, runs
/// once before the first wait ([`Lease::grow_resampling_with`]) and `stop`
/// between attempts. Returns the new lease bytes, the refusal of the minimal
/// need that stands, or the stop.
fn grow_grant(
    grant: &mut impl Grant,
    preferred: u64,
    minimal: u64,
    waiting: Option<&mut dyn FnMut()>,
    stop: &mut dyn FnMut() -> bool,
) -> Result<u64, ResampleStop> {
    if minimal <= grant.bytes() {
        return Ok(grant.bytes());
    }
    let both = [preferred, minimal];
    let targets = if preferred > minimal { &both[..] } else { &both[1..] };
    match waiting {
        None => grant.grow_resampling_with(&mut || targets.to_vec(), &mut || {}, stop),
        Some(waiting) => grant.grow_resampling_with(&mut || targets.to_vec(), waiting, stop),
    }
}

/// Test seam: a test registers an action for a worker's pid, run once just
/// before a poll step stops that worker (to make the child grow between the
/// poll's measurement and the stop). A no-op outside tests.
#[cfg(test)]
pub(crate) static BEFORE_STOP: Mutex<Vec<(i32, Box<dyn FnOnce() + Send>)>> = Mutex::new(Vec::new());

fn before_stop(_pid: i32) {
    #[cfg(test)]
    {
        let action = {
            let mut actions = BEFORE_STOP.lock().unwrap_or_else(PoisonError::into_inner);
            actions.iter().position(|(pid, _)| *pid == _pid).map(|i| actions.remove(i).1)
        };
        if let Some(action) = action {
            action();
        }
    }
}

/// The step's targets in preference order: the doubling step, if above the need, then the need.
fn step_targets((preferred, minimal): (u64, u64)) -> Vec<u64> {
    if preferred > minimal {
        vec![preferred, minimal]
    } else {
        vec![minimal]
    }
}

#[cfg(unix)]
enum Readiness {
    Readable,
    Timeout,
}

/// Waits up to `timeout` for the worker's output (a frame, EOF or an error).
#[cfg(unix)]
fn wait_readable(stdout: &ChildStdout, timeout: std::time::Duration) -> Readiness {
    use std::os::fd::AsRawFd;
    let mut descriptor = libc::pollfd { fd: stdout.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
    // SAFETY: one valid pollfd for the duration of the call.
    let rc = unsafe { libc::poll(&mut descriptor, 1, millis) };
    // Ready, EOF/error (revents) or a failed poll: the read decides.
    if rc == 0 {
        Readiness::Timeout
    } else {
        Readiness::Readable
    }
}

/// Runs one worker under `grant` (already admitted) and serves its frames
/// until it ends. `input` is the raw model bytes and the lease covering this
/// process's copy of them; both are dropped once sent. The worker is reaped
/// before this returns (and while unwinding); the caller releases `grant`
/// afterwards.
///
/// The lease (the pool's grant) can run ahead of the grant the child knows:
/// footprint growth (at a growth exchange or a poll) reserves memory outside
/// the counted heap without raising the child's heap cap.
pub fn supervise<L:Grant>(
    terms: &WorkerTerms<'_>,
    grant: &mut L,
    input: (Vec<u8>, L),
    hooks: &mut dyn SupervisorHooks,
) -> WorkerOutcome<L> {
    let needed = resident_envelope(input.0.len() as u64).saturating_add(terms.reserve);
    if needed > grant.bytes() || grant.bytes() > terms.max_grant {
        return WorkerOutcome::Refused(ResourceRefusal::WorkerCapExceeded {
            cap_bytes: grant.bytes().min(terms.max_grant), requested_bytes: needed.max(grant.bytes()),
        });
    }
    let mut process = match WorkerProcess::spawn(terms.launcher) {
        Ok(process) => process,
        Err(error) => return WorkerOutcome::Failed(format!("PREVIEW-SOLVE-WORKER-START-FAILED: {error}")),
    };
    let control = Arc::clone(&process.control);
    // The pool measures this worker afresh at every admission (0 once reaped).
    grant.set_residency_probe(Some(Arc::clone(&control) as Arc<dyn ResidencyProbe>));
    if !hooks.attach(Arc::clone(&control)) {
        control.kill();
    }
    let (raw, ingress) = input;
    // The grant the child knows (its heap cap is this less the reserve).
    let mut child_grant = grant.bytes();
    let request = Request {
        task: terms.task,
        initial_grant: child_grant,
        max_grant: terms.max_grant,
        reserve: terms.reserve,
        raw_len: raw.len() as u64,
        revision: terms.revision,
    };
    if let Some(stdin) = process.stdin.as_mut() {
        // A failed write means the worker has already ended; its frames and
        // exit status say why.
        let _ = stdin.write_all(&encode_request(&request)).and_then(|()| stdin.write_all(&raw)).and_then(|()| stdin.flush());
    }
    drop(raw);
    drop(ingress);

    let mut verdict: Option<WorkerOutcome<L>> = None;
    let mut refusal: Option<ResourceRefusal> = None;
    let mut completed: Option<(Vec<u8>, L)> = None;
    let mut received = false;
    let mut error: Option<String> = None;
    let mut frame = [0u8; FRAME_BYTES];
    loop {
        let end = |outcome: WorkerOutcome<L>| {
            control.kill();
            Some(outcome)
        };
        #[cfg(unix)]
        if let Readiness::Timeout = wait_readable(&process.stdout, FOOTPRINT_POLL_INTERVAL) {
            // Memory outside the counted heap, between exchanges.
            let footprint = measured_footprint(control.pid);
            if footprint == 0 || refusal.is_some() {
                continue;
            }
            hooks.footprint_observed(footprint);
            let current = grant.bytes();
            if footprint > terms.max_grant {
                verdict = end(WorkerOutcome::Refused(ResourceRefusal::WorkerFootprintExceeded {
                    grant_bytes: current,
                    footprint_bytes: footprint,
                }));
                break;
            }
            if footprint > current {
                // The child is running: if the first attempt is refused only
                // with `headroom_insufficient`, it is stopped for the
                // re-sampling wait and continued once admitted. Its footprint
                // is measured again between attempts (it may have grown
                // before the stop took effect) and every attempt's targets
                // follow the largest footprint measured, so an admitted step
                // covers what the stopped child holds. A frame it wrote
                // before the stop is read after the step resolves.
                let mut stopped = false;
                let mut exceeded = None;
                let observed = std::cell::Cell::new(footprint);
                let need = std::cell::Cell::new(poll_growth(current, footprint, terms.reserve, terms.max_grant).1);
                let grown = grant.grow_resampling_with(
                    &mut || {
                        let targets = poll_growth(current, observed.get(), terms.reserve, terms.max_grant);
                        need.set(targets.1);
                        step_targets(targets)
                    },
                    &mut || {
                        before_stop(control.pid);
                        stopped = control.stop();
                    },
                    &mut || {
                        if control.killed() || hooks.cancelled() {
                            return true;
                        }
                        let now = measured_footprint(control.pid);
                        if now > observed.get() {
                            observed.set(now);
                            hooks.footprint_observed(now);
                        }
                        if now > terms.max_grant {
                            exceeded = Some(now);
                            return true;
                        }
                        false
                    },
                );
                // The need a refusal reports follows the last footprint measured,
                // also one measured after the last attempt (a step whose deadline
                // passed during the wait returns without another attempt).
                let minimal = need.get().max(poll_growth(current, observed.get(), terms.reserve, terms.max_grant).1);
                match grown {
                    Ok(bytes) => {
                        if stopped {
                            control.resume();
                        }
                        if bytes != current {
                            hooks.grant_changed(bytes);
                        }
                    }
                    // A stopped child is killed (SIGKILL ends it) and reaped below.
                    Err(ResampleStop::Refused(cause)) => {
                        verdict = end(WorkerOutcome::Refused(ResourceRefusal::WorkerGrowthRefused {
                            granted_bytes: current,
                            requested_bytes: minimal,
                            cause: Box::new(cause),
                        }));
                        break;
                    }
                    Err(ResampleStop::Cancelled) => {
                        match exceeded {
                            Some(footprint_bytes) => {
                                verdict = end(WorkerOutcome::Refused(ResourceRefusal::WorkerFootprintExceeded {
                                    grant_bytes: current,
                                    footprint_bytes,
                                }));
                            }
                            // Cancellation or session reset: as for a kill while running.
                            None => control.kill(),
                        }
                        break;
                    }
                }
            }
            continue;
        }
        if process.stdout.read_exact(&mut frame).is_err() {
            break;
        }
        match decode_frame(&frame) {
            (READY, 0, 0, revision) if !received && revision == terms.revision => {
                received = true;
                hooks.input_received(revision);
                if hooks.cancelled() {
                    verdict = end(WorkerOutcome::Terminated);
                    break;
                }
                let start = encode_frame(START, 0, 0, revision);
                if process.stdin.as_mut().is_none_or(|pipe| pipe.write_all(&start).is_err()) {
                    verdict = end(protocol("the child closed before solving"));
                    break;
                }
            }
            _ if !received => {
                verdict = end(protocol("the worker did not acknowledge the requested revision"));
                break;
            }
            (TAG_GROW, requested, needed, reported_footprint) => {
                if needed <= child_grant || needed > requested || requested > terms.max_grant {
                    verdict = end(protocol(format_args!(
                        "growth to {needed}..={requested} bytes from {child_grant} is outside the budget of {}",
                        terms.max_grant
                    )));
                    break;
                }
                let current = grant.bytes();
                let footprint = reported_footprint.max(measured_footprint(control.pid));
                hooks.footprint_observed(footprint);
                let reply = if footprint > terms.max_grant {
                    refusal = Some(ResourceRefusal::WorkerFootprintExceeded { grant_bytes: current, footprint_bytes: footprint });
                    encode_frame(TAG_DENIED, 0, 0, 0)
                } else {
                    // The footprint is a need too: the lease also covers it plus the reserve.
                    let (preferred, minimal) = exchange_growth(requested, needed, footprint, terms.reserve, terms.max_grant);
                    // The child is blocked in its allocator until it reads the
                    // reply, so it allocates nothing while the step re-samples.
                    match grow_grant(grant, preferred, minimal, None, &mut || control.killed() || hooks.cancelled()) {
                        Ok(bytes) => {
                            if bytes != current {
                                hooks.grant_changed(bytes);
                            }
                            // The child's heap grows to the doubling step if the
                            // lease covers it, else to its need.
                            child_grant = if bytes >= preferred { requested } else { needed };
                            encode_frame(TAG_GRANTED, child_grant, 0, 0)
                        }
                        Err(ResampleStop::Refused(cause)) => {
                            refusal = Some(ResourceRefusal::WorkerGrowthRefused {
                                granted_bytes: current,
                                requested_bytes: minimal,
                                cause: Box::new(cause),
                            });
                            encode_frame(TAG_DENIED, 0, 0, 0)
                        }
                        // Cancellation or session reset during the wait: as for a kill while running.
                        Err(ResampleStop::Cancelled) => {
                            control.kill();
                            break;
                        }
                    }
                };
                if let Some(stdin) = process.stdin.as_mut() {
                    let _ = stdin.write_all(&reply).and_then(|()| stdin.flush());
                }
            }
            (TAG_CAP_EXCEEDED, needed, _, _) => {
                refusal = Some(ResourceRefusal::WorkerCapExceeded { cap_bytes: terms.max_grant, requested_bytes: needed });
            }
            (TAG_REFUSED, _, _, _) if refusal.is_some() => {}
            (TAG_RESULT, length, reported_peak, revision) => {
                if revision != terms.revision {
                    verdict = end(protocol("the result names another revision"));
                    break;
                }
                let current = grant.bytes();
                if length > current {
                    verdict = end(protocol(format_args!(
                        "a result of {length} bytes exceeds the worker's grant of {current} bytes"
                    )));
                    break;
                }
                // Before anything is released: the worker's real high-water
                // footprint. Above the grant it is recorded (the grant covered
                // less than reality for at most a poll interval); above the
                // budget the solve did not fit and its result is refused.
                let peak = reported_peak.max(measured_lifetime_max_footprint(control.pid));
                hooks.footprint_observed(peak);
                if peak > terms.max_grant {
                    verdict = end(WorkerOutcome::Refused(ResourceRefusal::WorkerFootprintExceeded {
                        grant_bytes: current,
                        footprint_bytes: peak,
                    }));
                    break;
                }
                if hooks.cancelled() {
                    control.kill();
                    break;
                }
                // Refused on the announced length alone: the worker is killed
                // and no lease is admitted and no byte of the result is read.
                if let Some(limit_bytes) = hooks.result_limit().filter(|limit| length > *limit) {
                    verdict = end(WorkerOutcome::ResultTooLarge { result_bytes: length, limit_bytes });
                    break;
                }
                // The result lease is admitted while the grant is still held. It
                // is held as an uncredited (ingress) reservation while the bytes
                // are read, and becomes a Result lease, which interactive
                // admissions count as written, only once they are written.
                let mut lease = match grant.reserve_result(resident_envelope(length), &|| hooks.cancelled()) {
                    Ok(lease) => lease,
                    Err(ResampleStop::Refused(refused)) => {
                        verdict = end(WorkerOutcome::Refused(refused));
                        break;
                    }
                    // As for a cancellation seen just before the admission.
                    Err(ResampleStop::Cancelled) => {
                        control.kill();
                        break;
                    }
                };
                let Ok(length) = usize::try_from(length) else {
                    verdict = end(protocol("result length"));
                    break;
                };
                let mut result = vec![0u8; length];
                if process.stdout.read_exact(&mut result).is_err() {
                    verdict = end(protocol("the result frame was truncated"));
                    break;
                }
                lease.received();
                // Nothing follows the result (§2.4): a byte after it, a frame
                if let Some(trailing) = trailing_output(&mut process.stdout) {
                    verdict = end(protocol(trailing));
                    break;
                }
                completed = Some((result, lease));
                break;
            }
            (TAG_ERROR, length, _, _) => {
                if length > MAX_ERROR_FRAME_BYTES {
                    verdict = end(protocol(format_args!("an error frame of {length} bytes")));
                    break;
                }
                let mut message = vec![0u8; length as usize];
                if process.stdout.read_exact(&mut message).is_err() {
                    verdict = end(protocol("the error frame was truncated"));
                    break;
                }
                error = Some(String::from_utf8_lossy(&message).into_owned());
                break;
            }
            (tag, _, _, _) => {
                verdict = end(protocol(format_args!("unexpected frame {:?}", String::from_utf8_lossy(&tag))));
                break;
            }
        }
    }
    let status = process.reap();
    grant.set_residency_probe(None);
    if let Some(outcome) = verdict {
        return outcome;
    }
    if let Some((result, lease)) = completed {
        return match status {
            Ok(status) if status.success() => WorkerOutcome::Completed { result, lease, revision: terms.revision },
            _ if control.killed() => WorkerOutcome::Terminated,
            other => WorkerOutcome::Failed(format!("SOLVE_WORKER_EXITED: after its result, {}", describe(other))),
        };
    }
    if let Some(message) = error {
        return WorkerOutcome::Failed(message);
    }
    if let Some(refusal) = refusal {
        return WorkerOutcome::Refused(refusal);
    }
    if control.killed() {
        return WorkerOutcome::Terminated;
    }
    match status {
        Ok(status) if status.code() == Some(WORKER_CAP_EXIT) => protocol("a cap exit without a refusal frame"),
        other => WorkerOutcome::Failed(format!("SOLVE_WORKER_EXITED: {}", describe(other))),
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    //! The test-binary self-spawn launcher: the worker is this test binary run
    //! with an exact filter on [`super::tests::worker_child_entry`] and an
    //! environment selecting the workload. libtest's own stdout lines are sent
    //! to /dev/null and the output channel is passed on fd 3.
    use super::tests::{CHILD_ENV, OUT_FD_ENV, WORKLOAD_ENV};
    use super::*;
    use std::os::unix::process::CommandExt;

    pub(crate) const ENTRY: &str = "solve_worker::tests::worker_child_entry";

    #[derive(Debug, Clone)]
    pub(crate) struct TestLauncher {
        pub workload: Option<String>,
        pub env: Vec<(String, String)>,
        /// An extra fd (a copy of /dev/null) the worker inherits, as a leaked descriptor would be.
        pub inherited_fd: Option<i32>,
    }

    impl TestLauncher {
        /// The real ordinary solve.
        pub(crate) fn solve() -> Arc<Self> {
            Arc::new(Self { workload: None, env: Vec::new(), inherited_fd: None })
        }

        pub(crate) fn scripted(workload: impl Into<String>) -> Arc<Self> {
            Arc::new(Self { workload: Some(workload.into()), env: Vec::new(), inherited_fd: None })
        }

        pub(crate) fn with_env(mut self, key: &str, value: impl Into<String>) -> Self {
            self.env.push((key.to_string(), value.into()));
            self
        }
    }

    impl WorkerLauncher for TestLauncher {
        fn command(&self) -> std::io::Result<Command> {
            let mut command = Command::new(std::env::current_exe()?);
            command.args([ENTRY, "--exact", "--test-threads=1", "--quiet"]).env_clear().env(CHILD_ENV, "1").env(OUT_FD_ENV, "3");
            if let Some(workload) = &self.workload {
                command.env(WORKLOAD_ENV, workload);
            }
            for (key, value) in &self.env {
                command.env(key, value);
            }
            let inherited = self.inherited_fd;
            // SAFETY: only dup2 (async-signal-safe, allocation-free) runs after fork;
            // stdio is already in place (stdout = pipe, stderr = /dev/null).
            unsafe {
                command.pre_exec(move || {
                    if libc::dup2(1, 3) < 0 || libc::dup2(2, 1) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if let Some(fd) = inherited {
                        if libc::dup2(2, fd) < 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                    }
                    Ok(())
                });
            }
            Ok(command)
        }
    }
}
// Why: A separate process isolates each launch environment from concurrent tests.
#[cfg(test)]
mod production_worker_env {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::OsString;

    const ENTRY: &str = "solve_worker::production_worker_env::parent_entry";
    /// Marks the parent child; outside the closed list, so it must not reach the worker.
    const PARENT_ENV: &str = "SWBPIPE_TEST_PRODUCTION_WORKER_PARENT";
    /// The names (of the three) the case gave the parent, comma-separated.
    const EXPECT_ENV: &str = "SWBPIPE_TEST_PRODUCTION_WORKER_EXPECT";

    #[test]
    fn the_closed_list_is_exactly_the_home_and_temporary_folder() {
        assert_eq!(WORKER_PASSED_ENV, ["HOME", "CFFIXED_USER_HOME", "TMPDIR"]);
    }

    /// Variables outside the list, set in every case's parent.
    fn outside() -> Vec<(&'static str, &'static str)> {
        let seeded = vec![
            ("AWS_SECRET_ACCESS_KEY", "not-a-secret-test-value"),
            ("SWBPIPE_NATIVE_SMOKE_STRICT_CHOOSER", "1"),
            ("PATH", "/swbpipe-test/bin"),
        ];
        seeded
    }

    fn run_case(passed: &[(&str, &str)]) {
        let expect: Vec<&str> = passed.iter().map(|(name, _)| *name).collect();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([ENTRY, "--exact", "--test-threads=1", "--nocapture"])
            .env_clear()
            .env(PARENT_ENV, "1")
            .env(EXPECT_ENV, expect.join(","))
            .envs(outside())
            .envs(passed.iter().copied())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "parent child failed ({:?}):\n{stdout}\n{stderr}", output.status);
        assert!(stdout.contains("production worker env checked"), "the parent entry did not run:\n{stdout}\n{stderr}");
    }

    #[test]
    fn a_parent_with_all_three_hands_exactly_those_and_its_pid() {
        run_case(&[
            ("HOME", "/swbpipe-test/home"),
            ("CFFIXED_USER_HOME", "/swbpipe-test/fixed-home"),
            ("TMPDIR", "/swbpipe-test/home/tmp/"),
        ]);
    }

    #[test]
    fn a_parent_with_some_hands_only_those_it_has() {
        run_case(&[("HOME", "/swbpipe-test/home"), ("TMPDIR", "/swbpipe-test/home/tmp/")]);
    }

    #[test]
    fn a_parent_with_none_of_the_three_hands_only_its_pid() {
        run_case(&[]);
    }

    /// Run only as a case's parent ([`PARENT_ENV`]); otherwise it returns at once.
    #[test]
    fn parent_entry() {
        if std::env::var_os(PARENT_ENV).is_none() {
            return;
        }
        let expect: Vec<String> =
            std::env::var(EXPECT_ENV).unwrap().split(',').filter(|name| !name.is_empty()).map(str::to_string).collect();
        let mine = |name: &str| std::env::var_os(name).unwrap();
        let wanted: BTreeMap<OsString, OsString> =
            expect.iter().map(|name| (OsString::from(name), mine(name))).collect();

        // The command as the product's spawn prepares it: a cleared environment,
        // exactly the wanted variables and the parent pid.
        let command = WorkerProcess::prepared(&CurrentExeLauncher).unwrap();
        let shown = format!("{command:?}");
        assert!(shown.starts_with("env -i "), "the environment is not cleared: {shown}");
        let set: BTreeMap<OsString, OsString> = command
            .get_envs()
            .map(|(name, value)| (name.to_os_string(), value.expect("nothing is removed, only set").to_os_string()))
            .collect();
        let mut wanted = wanted;
        wanted.insert(PARENT_PID_ENV.into(), std::process::id().to_string().into());
        assert_eq!(set, wanted);
        println!("production worker env checked");
    }
}

#[cfg(test)]
mod tests;
