"""Read IF-06 responses from the application after a real grant, handshake and child exit."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass, field
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
from queue import Empty, Queue
import shutil
import subprocess
import sys
from tempfile import TemporaryFile
from threading import Thread

from product.checks import structure
from product.reference.archive import encode, identity, inventory
from . import replay
from .expected import live, physics
from .expected.__main__ import FAMILIES, run
from .expected.population import freeze, require
from .expected.runtime import Build
from .product_source import ProductBuild, binary_digest


# Why: This bound request has several pages, signed zeros and both nonlinear support states.
PROJECT_CONTROL = "54bc1f91e3c59f9e7f61f151d5c9ddf6dc565180e153f4a49efc96f692a61527"


@dataclass(frozen=True)
class Executables:
    desktop: Path
    host: Path
    typed: Path
    built: tuple = field(init=False)

    def __post_init__(self):
        object.__setattr__(self, "built", tuple(
            (p, binary_digest(p)) for p in (self.desktop, self.host, self.typed)
        ))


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
    def __init__(self, programs, typed, *, stderr=None):
        self.started = programs.built
        self.check_started()
        env = dict(os.environ, SWBPIPE_COMPARE_EXECUTABLE=str(programs.typed if typed else programs.desktop))
        env["SWBPIPE_COMPARE_REFERENCE"] = str(programs.typed)
        env.pop("SWBPIPE_COMPARE_TYPED", None)
        if typed:
            env["SWBPIPE_COMPARE_TYPED"] = "1"
        self.proc = subprocess.Popen(
            [programs.host, "--exact", "native_replay_tests::translated_request_comparison",
             "--test-threads=1", "--nocapture", "--quiet"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr, env=env,
        )
        self.replies = Queue()
        self.revision = 0
        self.awaiting_reply = False
        self.observed = set()
        self.typed = typed
        self.project = False
        self.s6 = Counter()
        self.routes = Counter()
        self.reader = Thread(target=self.receive, daemon=True)
        self.reader.start()

    def check_started(self):
        for path, digest in self.started:
            require(binary_digest(path) == digest, f"changed worker binary {path}")

    def receive(self):
        try:
            for line in self.proc.stdout:
                _, marker, reply = line.partition(b"SWBPIPE_OBSERVATION ")
                if marker:
                    # Why: A trailing tab still declares a route, even if its result bytes are missing.
                    self.replies.put(reply.rstrip(b"\r\n"))
        finally:
            self.replies.put(None)

    def solve(self, raw, mode, *, s6=False):
        require(not self.awaiting_reply, f"worker stopped at revision {self.revision}")
        # Why: The host starts one of them again for each solve.
        self.check_started()
        self.revision += 1
        token = str(self.revision).encode()
        message = b"[" + token + b"," + encode(mode) + b"," + raw + b"]\n"
        key = identity(json.loads(raw))
        if self.project or s6:
            require(not self.typed and mode == "sparse_interactive" and not (self.project and s6),
                    "unexpected project entry")
            expected = b"s6-value" if s6 else b"project-check" if key == PROJECT_CONTROL else b"project"
            message = expected + b"\t" + message
        self.awaiting_reply = True
        self.proc.stdin.write(message)
        self.proc.stdin.flush()
        try:
            answer = self.replies.get(timeout=620)
        except Empty as error:
            raise ValueError(f"worker timed out at revision {self.revision}") from error
        self.awaiting_reply = answer is None
        require(answer and answer.startswith(token + b" "), f"no worker answer for revision {self.revision} in {mode}")
        reply = answer.partition(b" ")[2]
        route, separator, payload = reply.partition(b"\t")
        if self.project or s6:
            require(separator and route == expected and payload.strip(), "missing project readback")
            if s6:
                self.s6[key, sha256(payload).hexdigest()] += 1
            else:
                self.routes["project"] += 1
            reply = payload
        elif separator:
            require(route in ((b"typed",) if self.typed else (b"session", b"reopened", b"refusal")) and payload.strip(),
                    f"invalid worker route at revision {self.revision}")
            self.routes[route.decode("ascii")] += 1
            reply = payload
        else:
            # Why: The base before native session replay had no route tag.
            self.routes["legacy"] += 1
        self.observed.add((key, mode))
        return reply

    def close(self):
        try:
            try:
                self.proc.stdin.close()
            except BrokenPipeError:
                # Why: A buffered write can fail again on close. Wait for the child's actual status.
                self.awaiting_reply = True
            code = self.proc.wait(timeout=30)
            self.reader.join(timeout=5)
            require(code == 0, f"exit status {code}")
            require(self.revision and not self.awaiting_reply, "missing native comparison")
            require(self.replies.get(timeout=5) is None, "extra native comparison")
        finally:
            if self.proc.poll() is None:
                self.proc.kill()
                self.proc.wait()
            self.proc.stdout.close()


def forward(diagnostics):
    if diagnostics.seek(0, os.SEEK_END):
        diagnostics.seek(0)
        if hasattr(sys.stderr, "buffer"):
            shutil.copyfileobj(diagnostics, sys.stderr.buffer)
        else:
            for line in diagnostics:
                sys.stderr.write(line.decode(errors="backslashreplace"))
        sys.stderr.flush()


def finish_host(host, label, diagnostics, exc_type, failure, traceback):
    """Keep a failed observation primary when several hosts fail during cleanup."""
    try:
        host.close()
    except Exception as error:
        diagnostics.seek(max(0, diagnostics.seek(0, os.SEEK_END) - 512))
        tail = diagnostics.read().decode(errors="replace").strip()
        message = f"{label} at revision {host.revision}: {type(error).__name__}: {error} {tail}".rstrip()
        if failure is None:
            failure = ValueError(message)
            raise failure from error
        failure.add_note(message)
    finally:
        try:
            forward(diagnostics)
        except Exception as error:
            if failure is None:
                raise
            failure.add_note(f"{label} stderr forwarding failed: {error}")


class Workers:
    def __init__(self, programs, stack, side="worker"):
        def start(label, typed):
            diagnostics = stack.enter_context(TemporaryFile())
            host = Host(programs, typed, stderr=diagnostics)
            stack.push(partial(finish_host, host, f"{side} {label}", diagnostics))
            return host

        self.available = Queue()
        self.regular = []
        for slot in range(2):
            host = start(f"ordinary {slot + 1}", False)
            self.regular.append(host)
            self.available.put(host)
        self.typed = start("typed", True)
        self.direct = stack.enter_context(ThreadPoolExecutor(max_workers=len(self.regular)))

    def solve(self, raw, mode, *, s6=False):
        host = self.available.get()
        try:
            return host.solve(raw, mode, s6=True) if s6 else host.solve(raw, mode)
        finally:
            self.available.put(host)

    def pair(self, raw, mode, direct, *, typed=False, s6=False):
        """Join the independent direct observation even if the native call fails."""
        reference = self.direct.submit(direct)
        try:
            handler = self.typed if typed else self
            observed = handler.solve(raw, mode, s6=True) if s6 else handler.solve(raw, mode)
        except BaseException as failure:
            try:
                reference.result()
            except Exception as error:
                detail = str(error).encode(errors="replace")[:256].decode(errors="ignore")
                failure.add_note(f"Direct comparison also failed: {type(error).__name__}: {detail}")
            raise
        return observed, reference.result()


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
    s6: frozenset = frozenset()

    def invoke(self, command, *args, data=None, timeout=600):
        invoke = partial(super().invoke, command, *args, data=data, timeout=timeout)
        if command not in {"value", "typed"}:
            return invoke()
        require(data and len(args) <= 1, f"unexpected {command} input")
        mode = args[0] if args else "sparse_interactive"
        key = identity(json.loads(data))
        if command == "value" and mode == "sparse_interactive" and key in self.s6:
            observed, direct = self.workers.pair(data, mode, invoke, s6=True)
        else:
            observed, direct = self.workers.pair(data, mode, invoke, typed=command == "typed")
        replay.same(observed, direct, f"worker and {command} entry for {key} in {mode}")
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


def project_population(hosts, count, expected):
    observed = set.union(*(host.observed for host in hosts))
    require(PROJECT_CONTROL in expected, "missing bound project control")
    require(sum(host.routes["project"] for host in hosts) == count == len(observed)
            and observed == {(key, "sparse_interactive") for key in expected},
            "missing or unexpected bound project request")


def session_report(side, recorded, bound, total, *, reopens, projects=False):
    """Count routes at the end of the bound replay, before including supplemental probes."""
    count = recorded["requests"]
    if projects:
        require(reopens and count > 0 and bound == {"project": count} and total["project"] == count,
                f"{side}: missing project route evidence")
        require(set(total) <= {"project", "reopened", "refusal", "typed"}, "unexpected supplemental route")
        text = (f"The {side} application saved and reopened each input, then recorded all {count:,} solves "
                f"({recorded['cases']:,} load cases) and read their rows from reopened projects. "
                f"Additional calls included {total['reopened']:,} reopened inputs, "
                f"{total['refusal']:,} direct input refusals and {total['typed']:,} at the typed entry.")
        announce(text)
        return
    if side == "base" and not reopens and bound == {"legacy": count}:
        require(set(total) == {"legacy"}, "mixed earlier and session worker responses")
        return
    route = "reopened" if reopens else "session"
    require(count > 0 and bound == {route: count}, f"{side}: recorded solves outside the required {route} route: {bound}")
    require(set(total) <= {route, "refusal", "typed"} and total[route] >= count,
            f"{side}: missing application route evidence")
    method = "after saving and reopening each input" if reopens else "without a file round trip"
    text = (f"The {side} application ran all {count:,} recorded requests ({recorded['cases']:,} cases) in native "
            f"sessions {method}. No recorded request used the direct route. Additional calls included "
            f"{total[route] - count:,} in sessions {method}, {total['refusal']:,} direct input refusals and "
            f"{total['typed']:,} at the typed entry.")
    announce(text)


def announce(text):
    print(text, flush=True)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a") as out:
            print(text, end="\n\n", file=out)


def recorded_sessions(tool, workers):
    """Keep the bound solve population separate from all supplemental calls."""
    # Why: Only an earlier base may lack the project observer and reopen just the input.
    projects = tool.root.name != "base" or (tool.root / "product/app/src/native_replay_tests/project.rs").is_file()
    for host in workers.regular:
        host.project = projects
    build = ProductBuild(Recorded(tool.root, tool.bin, False, workers))
    recorded = replay.recorded(build, live.present_metadata(), jobs=2)
    bound = sum((host.routes for host in workers.regular), Counter())
    if projects:
        project_population(workers.regular, recorded["requests"], replay.bound_ids(inventory()))
        for host in workers.regular:
            host.project = False
    return recorded, bound, projects


@contextmanager
def independent_sessions(tool, workers, inputs):
    # Why: A bound replay of the same request cannot stand in for the independent value call.
    s6 = frozenset(r["id"] for r in inputs["requests"]
                   if tool.root.name != "base" and r.get("group") and "rt_a3_s6" in r["packages"])
    if tool.root.name != "base":
        require(len(s6) == inputs["affiliations"].get("rt_a3_s6", 0), "missing S6 project inputs")
    yield Native(tool.root, tool.bin, False, workers, s6, revision=tool.revision)
    if s6:
        receipts = sum((host.s6 for host in workers.regular), Counter())
        require(len(s6) == 64 and s6 <= live.observed.keys()
                and receipts == Counter((key, live.observed[key]) for key in s6),
                "missing, repeated or changed S6 project value reply")
        announce(f"The {tool.root.name} application answered the {len(s6)} S6 value calls from reopened projects. "
                 "The fitting comparison reports their values and states.")


def observe(tool, programs, prepared=None):
    os.chdir(tool.root)
    with ExitStack() as stack:
        workers = Workers(programs, stack, tool.root.name)
        recorded, bound, projects = recorded_sessions(tool, workers)
        inputs = freeze()
        # Why: Both recorded hosts can serve independent inputs. Their direct calls have a separate pool.
        with independent_sessions(tool, workers, inputs) as native:
            with ThreadPoolExecutor(max_workers=len(workers.regular)) as requests:
                report = run(inputs, (native,), FAMILIES, prepared=prepared, reader_pool=requests)
        regular = set.union(*(host.observed for host in workers.regular))
        check_entries(inventory(), regular, workers.typed.observed)
        print("Distinct application worker inputs by mode", len(regular),
              "typed", len(workers.typed.observed), flush=True)
        total = sum((host.routes for host in workers.regular), workers.typed.routes)
    # Why: Bind each side to its own exported project structure, independently of what its worker claims.
    parts, _ = structure.read(tool.root)
    session_report(tool.root.name, recorded, bound, total, reopens=not parts["MOD-14"].planned, projects=projects)
    return report, recorded
