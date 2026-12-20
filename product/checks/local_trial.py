"""Keep a local verification invocation and its children inside one disposable workspace."""
from contextlib import suppress
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time


def stop(child):
    with suppress(ProcessLookupError):
        os.killpg(child.pid, signal.SIGTERM)
    with suppress(subprocess.TimeoutExpired):
        child.wait(timeout=3)
    with suppress(ProcessLookupError):
        os.killpg(child.pid, signal.SIGKILL)
    child.wait()


def run(command, root, scratch, log):
    env = dict(os.environ, TMPDIR=str(scratch), TEMP=str(scratch), TMP=str(scratch),
               NODE_COMPILE_CACHE=str(scratch / "node"), CARGO_TARGET_DIR=str(scratch / "target"),
               PYTHONDONTWRITEBYTECODE="1", PYTHONUNBUFFERED="1")
    for name in ("GH_TOKEN", "GITHUB_TOKEN", "GITHUB_OUTPUT", "GITHUB_STEP_SUMMARY", "PYTHONPATH",
                 "GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR"):
        env.pop(name, None)
    child = subprocess.Popen(command, cwd=root, env=env, start_new_session=True, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True, errors="replace")
    try:
        with child.stdout:
            for line in child.stdout:
                print(line, end="", flush=True)
                if log:
                    log.write(line)
        return child.wait()
    except BaseException:
        stop(child)
        raise


def trial(root, cache, output, rows, argv):
    if output and output.resolve().is_relative_to(root):
        raise ValueError("Choose a new log outside the checkout.")
    for prior in cache.glob("trial-*/owner"):
        print("Concurrent or interrupted trial. Check before reclaiming:", prior.parent)
    start = time.monotonic()
    log = None
    if output:
        log = open(output, "x", encoding="utf-8", opener=lambda path, flags: os.open(path, flags, 0o600))

    def interrupt(signum, frame):
        raise KeyboardInterrupt

    previous = signal.signal(signal.SIGTERM, interrupt)
    try:
        with tempfile.TemporaryDirectory(prefix="trial-", dir=cache) as name:
            scratch = Path(name)
            (scratch / "owner").write_text(f"{os.getpid()}\n")
            (scratch / "history.json").write_text(json.dumps(rows))
            print("Temporary workspace:", scratch, flush=True)
            return run([sys.executable, "-B", "-m", "product.checks.local_trial", *argv], root, scratch, log)
    except KeyboardInterrupt:
        print("Local verification interrupted. No result.", file=sys.stderr)
        return 130
    finally:
        signal.signal(signal.SIGTERM, previous)
        if log:
            log.close()
        print(f"Local elapsed: {time.monotonic()-start:.1f}s", flush=True)


if __name__ == "__main__":
    from .local import ROOT, examine, options

    directory = Path(os.environ["TMPDIR"])
    try:
        examine(ROOT, options(sys.argv[1:]), directory, json.loads((directory / "history.json").read_bytes()))
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
