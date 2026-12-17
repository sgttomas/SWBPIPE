"""Read IF-06 responses from the application after a real grant, handshake and child exit."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from dataclasses import dataclass
from functools import partial
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
from threading import Thread

from product.reference.archive import encode, identity, inventory
from . import replay
from .expected import live, physics
from .expected.__main__ import FAMILIES, run
from .expected.population import freeze, require
from .expected.runtime import Build


@dataclass(frozen=True)
class Executables:
    desktop: Path
    host: Path
    typed: Path


def check_programs(programs, target, used):
    """The desktop and its two test binaries must belong to this release build alone."""
    release = target.resolve() / "release"
    for path in (programs.desktop, programs.host, programs.typed):
        require(path.is_file(), f"missing worker executable {path}")
        require(path.resolve().is_relative_to(release), f"worker executable outside {release}: {path}")
        info = path.stat()
        identity = info.st_dev, info.st_ino
        require(identity not in used, f"shared worker executable {path}")
        used.add(identity)


def compile_app(root, target):
    """Keep the runner's release libraries separate from the desktop and its test binaries."""
    target.mkdir()
    common = ["--release", "--locked", "--target-dir", target, "-p", "swbpipe-app"]
    cwd = root / "product"
    subprocess.run(["cargo", "build", *common, "--bin", "swbpipe-app"], cwd=cwd, check=True)
    output = subprocess.check_output(
        ["cargo", "test", *common, "-p", "swbpipe-solve-process", "--lib", "--no-run", "--message-format=json"],
        cwd=cwd,
    )
    binaries = {}
    for entry in map(json.loads, output.splitlines()):
        if entry.get("executable") and entry["profile"]["test"]:
            name = entry["target"]["name"]
            require(name not in binaries, f"ambiguous test executable for {name}")
            binaries[name] = Path(entry["executable"])
    desktop = target / "release/swbpipe-app"
    require(desktop.is_file() and set(binaries) == {"swbpipe_app", "swbpipe_solve_process"},
            "missing native application or comparison entry")
    return Executables(desktop, binaries["swbpipe_app"], binaries["swbpipe_solve_process"])


class Host:
    def __init__(self, programs, typed):
        env = dict(os.environ, SWBPIPE_COMPARE_EXECUTABLE=str(programs.typed if typed else programs.desktop))
        env.pop("SWBPIPE_COMPARE_TYPED", None)
        if typed:
            env["SWBPIPE_COMPARE_TYPED"] = "1"
        self.proc = subprocess.Popen(
            [programs.host, "--exact", "native_replay_tests::translated_request_comparison",
             "--test-threads=1", "--nocapture", "--quiet"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env,
        )
        self.replies = Queue()
        self.revision = 0
        self.observed = set()
        self.reader = Thread(target=self.receive, daemon=True)
        self.reader.start()

    def receive(self):
        try:
            for line in self.proc.stdout:
                _, marker, reply = line.partition(b"SWBPIPE_OBSERVATION ")
                if marker:
                    self.replies.put(reply.rstrip())
        finally:
            self.replies.put(None)

    def solve(self, raw, mode):
        self.revision += 1
        token = str(self.revision).encode()
        message = b"[" + token + b"," + encode(mode) + b"," + raw + b"]\n"
        self.proc.stdin.write(message)
        self.proc.stdin.flush()
        answer = self.replies.get(timeout=620)
        require(answer and answer.startswith(token + b" "), f"no worker answer for revision {self.revision}")
        self.observed.add((identity(json.loads(raw)), mode))
        return answer.partition(b" ")[2]

    def close(self):
        try:
            self.proc.stdin.close()
            code = self.proc.wait(timeout=30)
            self.reader.join(timeout=5)
            require(code == 0 and self.revision and self.replies.get(timeout=5) is None,
                    "missing, failed or extra native comparison")
        finally:
            if self.proc.poll() is None:
                self.proc.kill()
                self.proc.wait()
            self.proc.stdout.close()


class Workers:
    def __init__(self, programs, stack):
        self.available = Queue()
        self.regular = []
        for _ in range(2):
            host = Host(programs, False)
            stack.callback(host.close)
            self.regular.append(host)
            self.available.put(host)
        self.typed = Host(programs, True)
        stack.callback(self.typed.close)
        self.direct = stack.enter_context(ThreadPoolExecutor(max_workers=len(self.regular)))

    def solve(self, raw, mode):
        host = self.available.get()
        try:
            return host.solve(raw, mode)
        finally:
            self.available.put(host)

    def pair(self, raw, mode, direct, *, typed=False):
        """Join the independent direct observation even if the native call fails."""
        reference = self.direct.submit(direct)
        try:
            handler = self.typed if typed else self
            observed = handler.solve(raw, mode)
        finally:
            expected = reference.result()
        return observed, expected


def envelope(request, mode, raw, direct):
    answer = json.loads(raw)[1]["Ok"]
    replay.same(encode(answer), encode(direct), f"worker response for {identity(request)} in {mode}")
    return answer


@dataclass(frozen=True)
class Recorded(replay.Build):
    workers: Workers

    def command(self, verb, body, *options):
        if verb != "solve":
            return super().command(verb, body, *options)
        require(not options, "unexpected recorded solve mode")
        request = body["solve"]["preview_model"]
        mode = "sparse_interactive"
        observed, (code, reply) = self.workers.pair(encode(request), mode, partial(super().command, verb, body))
        reply["mechanics_envelope"] = envelope(request, mode, observed, reply["mechanics_envelope"])
        return code, reply


@dataclass(frozen=True)
class Native(Build):
    workers: Workers

    def invoke(self, command, *args, data=None, timeout=600):
        invoke = partial(super().invoke, command, *args, data=data, timeout=timeout)
        if command not in {"value", "typed"}:
            return invoke()
        require(data and len(args) <= 1, f"unexpected {command} input")
        mode = args[0] if args else "sparse_interactive"
        observed, direct = self.workers.pair(data, mode, invoke, typed=command == "typed")
        replay.same(observed, direct, f"worker and {command} entry for {identity(json.loads(data))} in {mode}")
        return observed

    def runner_solve(self, request, mode, metadata):
        invoke = partial(super().runner_solve, request, mode, metadata)
        observed, direct = self.workers.pair(encode(request), mode, invoke)
        return envelope(request, mode, observed, direct)


def check_entries(rows, regular, typed):
    """One input can be used by multiple suites and in both solver modes."""
    for row in rows:
        key = row["id"]
        if row.get("group"):
            require((key, "sparse_interactive") in regular, f"missing standard worker request {key}")
        if row.get("reason") == "dense only":
            require((key, "dense_scrutiny") in regular, f"missing dense worker request {key}")
        if row.get("reason") == "runner refusal":
            require((key, "sparse_interactive") in typed, f"missing typed worker request {key}")
        if physics.NAME in row["packages"]:
            for mode in physics.PROFILE.values():
                require((key, mode) in typed, f"missing typed physics request {key} in {mode}")


def observe(tool, programs, prepared=None):
    os.chdir(tool.root)
    with ExitStack() as stack:
        workers = Workers(programs, stack)
        recorded = replay.recorded(Recorded(tool.root, tool.bin, False, workers), live.present_metadata(), jobs=2)
        report = run(freeze(), (Native(tool.root, tool.bin, False, workers),), FAMILIES, prepared=prepared)
        regular = set.union(*(host.observed for host in workers.regular))
        check_entries(inventory(), regular, workers.typed.observed)
        print("Distinct application worker inputs by mode", len(regular),
              "typed", len(workers.typed.observed), flush=True)
        return report, recorded
