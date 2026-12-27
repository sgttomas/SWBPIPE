"""Run one Instruments recording and account for its raw trace on macOS."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import ctypes
import os
from pathlib import Path
import signal
import stat
import subprocess
import tempfile
from threading import Event
import time


TRACE = ["xcrun", "xctrace", "record", "--no-prompt", "--template", "File Activity",
         "--instrument", "System Call Trace"]


def user_temp():
    path = subprocess.check_output(["getconf", "DARWIN_USER_TEMP_DIR"], text=True).strip()
    if not os.path.isabs(path):
        raise ValueError("Missing macOS user temporary directory")
    return Path(path).resolve(strict=True)


def recordings(folder):
    with os.scandir(folder) as entries:
        return {folder / entry.name for entry in entries
                if entry.name.startswith("instruments") and entry.name.endswith(".ktrace")
                and entry.is_file(follow_symlinks=False)}


def holders(path, group=0):
    # Why: libproc.h and sys/proc_info.h let us restrict the lookup to the recorder's process group.
    proc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
    pids = (ctypes.c_int * 64)()
    all_pids, group_only, exclude_event_only = 1, 2, 2
    size = proc.proc_listpidspath(group_only if group else all_pids, group, os.fsencode(path),
                                  exclude_event_only, pids, ctypes.sizeof(pids))
    if size < 0:
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), path)
    return pids[:size // ctypes.sizeof(ctypes.c_int)]


def remove_recording(path, original):
    # Why: The service can still hold the file briefly after the recorder has finished importing it.
    deadline = time.monotonic() + 5
    try:
        while holders(path):
            if time.monotonic() > deadline:
                raise ValueError(f"Raw recording still in use: {path}")
            time.sleep(0.05)
        current = path.lstat()
        if not os.path.samestat(current, original) or current.st_nlink != 1:
            raise ValueError(f"Raw recording replaced or linked: {path}")
        path.unlink()
        if path.exists():
            raise ValueError(f"Raw recording path still present: {path}")
    except FileNotFoundError:
        return


def follow(pid, folder, before, finished):
    # Why: DTServiceHub ignores TMPDIR, so only the recorder's own open proves which new file is ours.
    candidates = set()
    scan = 0
    while not finished.is_set():
        if time.monotonic() >= scan:
            candidates = recordings(folder) - before
            scan = time.monotonic() + 0.5
        for path in candidates:
            try:
                if pid not in holders(path, pid):
                    continue
                fd = os.open(path, os.O_EVTONLY | os.O_NOFOLLOW)
            except FileNotFoundError:
                continue
            try:
                original = os.fstat(fd)
                if (not stat.S_ISREG(original.st_mode) or original.st_uid != os.geteuid()
                        or pid not in holders(path, pid)):
                    continue
                finished.wait()
                remove_recording(path, original)
                return
            except FileNotFoundError:
                continue
            finally:
                os.close(fd)
        finished.wait(0.02)
    unknown = recordings(folder) - before
    if unknown:
        raise ValueError(f"Could not attribute a raw recording. Left untouched: {sorted(unknown)}")


@contextmanager
def recording_stops():
    # Why: Let handle_stops count the first stop immediately, but unwind only when the recorder can be cleaned up.
    handlers = {}
    pending = False
    running = False

    def stop(signum, frame):
        nonlocal pending
        try:
            handlers[signum](signum, frame)
        except KeyboardInterrupt:
            if running:
                raise
            pending = True

    @contextmanager
    def trial():
        nonlocal running
        try:
            running = True
            if pending:
                raise KeyboardInterrupt
            yield
        finally:
            running = False

    try:
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGQUIT, signal.SIGHUP):
            handler = signal.getsignal(sig)
            if callable(handler):
                handlers[sig] = handler
                signal.signal(sig, stop)
        yield trial
    finally:
        for sig, handler in handlers.items():
            signal.signal(sig, handler)
    # Why: A failed trial or cleanup already stops the check and may name a recording left behind.
    if pending:
        raise KeyboardInterrupt


@contextmanager
def record(trace, args, **options):
    folder = user_temp()
    before = recordings(folder)
    with (tempfile.TemporaryDirectory(dir=trace.parent) as scratch, ThreadPoolExecutor(1) as pool,
          recording_stops() as trial):
        finished = Event()
        cleanup = None
        with subprocess.Popen([*TRACE, "--output", trace, *args], start_new_session=True,
                              env=dict(os.environ, TMPDIR=scratch + "/"), **options) as process:
            try:
                cleanup = pool.submit(follow, process.pid, folder, before, finished)
                with trial():
                    yield process
            finally:
                try:
                    if process.poll() is None:
                        # Why: Ctrl-C lets Instruments finish the import, including on a failed trial.
                        process.send_signal(signal.SIGINT)
                        try:
                            process.wait(timeout=30)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait()
                            raise
                finally:
                    finished.set()
                    if cleanup is not None:
                        cleanup.result()
