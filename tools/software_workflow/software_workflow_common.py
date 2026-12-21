from __future__ import annotations

from contextlib import contextmanager
import hashlib
import json
import os
import signal
import subprocess
import time
from fnmatch import fnmatchcase
from pathlib import Path
from typing import Any


SCHEMA = "chirality-software-workflow/v1"


@contextmanager
def handle_stops():
    """Let both local entry points wind down their private process groups on a terminal or supervisor stop."""
    stopping = False

    def interrupt(signum, frame):
        nonlocal stopping
        if not stopping:
            stopping = True
            raise KeyboardInterrupt

    signals = (signal.SIGINT, signal.SIGTERM, signal.SIGQUIT)
    if signal.getsignal(signal.SIGHUP) != signal.SIG_IGN:
        signals += (signal.SIGHUP,)
    previous = {sig: signal.signal(sig, interrupt) for sig in signals}
    try:
        yield
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)


def stop_group(process: subprocess.Popen, timeout_seconds: float) -> tuple[bool, int | None]:
    """Terminate the new session launched by a local check, including pipe holders."""
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        process.wait(timeout=timeout_seconds)
    except subprocess.TimeoutExpired:
        pass
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    except PermissionError:
        if process.returncode is None:
            raise
        # Why: macOS can deny the last signal while group members are exiting.
        for _ in range(20):
            time.sleep(0.025)
            try:
                os.killpg(process.pid, 0)
            except ProcessLookupError:
                break
            except PermissionError:
                continue
        else:
            raise
    return True, process.wait(timeout=timeout_seconds)


def load_profile(path: Path) -> tuple[Path, dict[str, Any]]:
    profile_path = path.resolve()
    data = json.loads(profile_path.read_text(encoding="utf-8"))
    if data.get("schema") != SCHEMA:
        raise ValueError(f"unsupported profile schema: {data.get('schema')!r}")
    project_root = (profile_path.parent / data.get("project_root", ".")).resolve()
    if not project_root.is_dir():
        raise ValueError(f"project_root does not exist: {project_root}")
    return project_root, data


def contained_path(root: Path, relative: str) -> Path:
    candidate = (root / relative).resolve()
    candidate.relative_to(root.resolve())
    return candidate


def matches(path: str, patterns: list[str]) -> bool:
    return any(fnmatchcase(path, pattern) for pattern in patterns)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()
