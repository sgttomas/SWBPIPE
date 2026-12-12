"""Exercise a disposable client's signed input, save, reopen and readback."""
from pathlib import Path
import subprocess
import sys
import tempfile
from uuid import uuid4

from . import verdict


CLIENT = r'''
import json
from pathlib import Path
import sys

head, invocation, point, force = sys.argv[1:]
saved = Path("line.json")
saved.write_text(json.dumps({"invocation": invocation, "point": point, "force_y": int(force)}), encoding="utf-8")
line = json.loads(saved.read_bytes())
reading = f"{line['point']} Y: {line['force_y']:+d} N"
Path("observation.txt").write_bytes(f"{head}\n{line['invocation']}\n{reading}\n".encode())
'''
PASS = """print('{"passed":1,"failed":0,"skipped":0}')"""


def _require(condition: bool, reason: str):
    if not condition:
        raise ValueError(reason)


def _run(folder: Path, head: str, invocation: str, command: list[str], expected: bytes):
    artifact = folder / "observation.txt"
    _require(not artifact.exists() and not artifact.is_symlink(), "reused observation")
    verdict.run(command, folder, "external")
    _require(artifact.is_file() and not artifact.is_symlink(), "missing observation")
    data = artifact.read_bytes()
    _require(bool(data), "empty observation")
    revision, _, payload = data.partition(b"\n")
    observed, _, reading = payload.partition(b"\n")
    _require(revision == head.encode(), "wrong revision")
    _require(observed == invocation.encode(), "wrong invocation")
    _require(reading == expected, "wrong reading")


def drill(root: Path) -> int:
    head = subprocess.check_output(
        ["git", "rev-parse", "--verify", "HEAD^{commit}"], cwd=root, text=True
    ).strip()
    stale = ("1" if head.startswith("0") else "0") + head[1:]
    negative = b"Tip Y: -12 N\n"
    positive = b"Tip Y: +12 N\n"
    invalid = "invalid or unsuccessful JSON test result"
    cases = (
        (None, CLIENT + PASS, head, "-12", negative),
        (None, CLIENT + PASS, head, "12", positive),
        ("exit status 7", CLIENT + PASS + "\nraise SystemExit(7)", head, "-12", negative),
        ("expected terminal unittest OK on stderr or passing JSON on stdout", CLIENT, head, "-12", negative),
        (invalid, CLIENT + PASS.replace('"passed":1', '"passed":0'), head, "-12", negative),
        (invalid, CLIENT + PASS.replace('"failed":0', '"failed":1'), head, "-12", negative),
        (invalid, CLIENT + PASS.replace('"skipped":0', '"skipped":1'), head, "-12", negative),
        ("missing observation", PASS, head, "-12", negative),
        ("empty observation", CLIENT + 'Path("observation.txt").write_bytes(b"")\n' + PASS, head, "-12", negative),
        ("wrong revision", CLIENT + PASS, stale, "-12", negative),
        ("wrong reading", CLIENT.replace("int(force)", "abs(int(force))") + PASS, head, "-12", negative),
        ("reused observation", PASS, head, "-12", negative),
        ("wrong invocation", PASS, head, "-12", negative),
    )
    previous = None
    for reason, script, revision, force, expected in cases:
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            invocation = uuid4().hex
            if reason == "reused observation":
                (folder / "observation.txt").write_bytes(f"{head}\n{invocation}\n".encode() + expected)
            if reason == "wrong invocation":
                if previous is None:
                    raise ValueError("missing prior readback")
                script = f'from pathlib import Path\nPath("observation.txt").write_bytes({previous!r})\n' + PASS
            (folder / "client.py").write_text(script, encoding="utf-8")
            command = [sys.executable, "-I", "-B", "-S", "client.py", revision, invocation, "Tip", force]
            try:
                _run(folder, head, invocation, command, expected)
            except (OSError, ValueError) as error:
                if reason is None or str(error).partition("\n")[0].rpartition(": ")[2] != reason:
                    raise ValueError(f"Expected {reason or 'success'} from fixture client, got {error}") from error
            else:
                if reason is not None:
                    raise ValueError(f"Fixture client accepted {reason}")
                if expected == negative:
                    previous = (folder / "observation.txt").read_bytes()
    return len(cases)
