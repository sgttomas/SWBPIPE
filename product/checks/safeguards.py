"""Check committed publication inputs with the same verdict before push and on the host."""
from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
from difflib import SequenceMatcher
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

from tools.validation import validate_run_record_leaks as leaks
from . import safeguards_git as history
from . import safeguards_wording as wording


MANIFEST = Path(__file__).with_name("protected_content_linter") / "Cargo.toml"
CARGO = ("cargo", "+1.97.1")
_PRIVATE = re.compile(
    r"""\b(?:(?:classification|visibility|privacy|redistribution[_ -]status|data[_ -]class)["']?\s*[:=]\s*["']?"""
    r"""(?:private(?:[_ -]only)?|confidential|restricted|proprietary)|"""
    r"""(?:origin|provenance|source)["']?\s*[:=]\s*["']?(?:owner|customer|client|user)[_ -]"""
    r"""(?:supplied|provided|private|confidential|original|actual|production)|"""
    r"""(?:owner|customer|client)[_ -](?:private|confidential)|"""
    r"""(?:private|confidential)[_ -](?:customer|client|owner)[_ -](?:input|data|model|project))\b""",
    re.IGNORECASE,
)
_LINT_KINDS = {"protected-standards", "private-data", "compliance"}


@dataclass(frozen=True, order=True)
class Finding:
    commit: str
    location: str
    line: int
    kind: str


class Incomplete(Exception):
    def __init__(self, location: str):
        self.location = location


def build_linter(directory: Path) -> Path:
    subprocess.run([*CARGO, "build", "--locked", "--offline", "--manifest-path", MANIFEST,
                    "--target-dir", directory, "--bin", "protected_content_lint_cli"],
                   capture_output=True, check=True)
    return directory / "debug" / "protected_content_lint_cli"


def lint(binary: Path, inputs: dict[str, str]) -> dict[str, set[tuple[int, str]]]:
    frames = bytearray()
    for text in inputs.values():
        data = text.encode()
        frames.extend(len(data).to_bytes(8))
        frames.extend(data)
    result = subprocess.run([binary, "--repository"], input=frames, capture_output=True, check=True)
    rows = iter(result.stdout.splitlines())
    checked = {}
    for index, (name, text) in enumerate(inputs.items()):
        found = set()
        for row in rows:
            if row == f"{index} checked".encode():
                checked[name] = found
                break
            fields = row.decode("ascii").split()
            if len(fields) != 3 or fields[0] != str(index) or fields[2] not in _LINT_KINDS:
                raise Incomplete(name)
            line = int(fields[1])
            if not 1 <= line <= text.count("\n") + 1:
                raise Incomplete(name)
            found.add((line, fields[2]))
        else:
            raise Incomplete(name)
    if next(rows, None) is not None:
        raise ValueError
    return checked


def _text(data: bytes) -> str:
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16", errors="replace")
    if data and b"\0" in data:
        if data[1::2].count(0) > len(data) // 4:
            return data.decode("utf-16-le", errors="replace")
        if data[::2].count(0) > len(data) // 4:
            return data.decode("utf-16-be", errors="replace")
    return data.decode("utf-8-sig", errors="replace")


def _content(binary: Path, text: str, location: str, known=None) -> set[tuple[int, str]]:
    found = lint(binary, {location: text})[location] if known is None else set(known)
    found.update(wording.findings(text))
    found.update((text.count("\n", 0, m.start()) + 1, "private-data") for m in _PRIVATE.finditer(text))
    return found


def _introduced(binary: Path, entry: history.Entry, location: str, checked):
    if entry.moved:
        return
    text = _text(entry.payload)
    found = _content(binary, text, location, checked.get(text))
    if not found or entry.old is None:
        yield from found
        return
    old = _text(entry.old)
    before = old.removesuffix("\n").split("\n")
    after = text.removesuffix("\n").split("\n")
    previous = _content(binary, old, location)
    if previous:
        for start, dest, count in SequenceMatcher(None, before, after).get_matching_blocks():
            retained = {(line - start + dest, kind) for line, kind in previous if start < line <= start + count}
            if retained & found:
                common = _content(binary, "\n".join(after[dest:dest + count]), location)
                found -= retained & {(line + dest, kind) for line, kind in common}
    yield from found


def _safe_path(path: str) -> str:
    return "<redacted path>" if leaks.sensitive_path(path) or _PRIVATE.search(path) else path


def _unchanged_product(base: str, head: str) -> bool:
    try:
        before, after = (leaks.git("ls-tree", "-z", revision, "--", "product") for revision in (base, head))
    except (OSError, subprocess.CalledProcessError):
        return False
    return before == after and re.fullmatch(rb"040000 tree (?:[0-9a-f]{40}|[0-9a-f]{64})\tproduct\0", before) is not None


def inspect(binary: Path, base: str, head: str, private: set[str], *, event: str = "local") -> dict:
    findings = set()
    commits = files = 0
    with history.Blobs() as blobs:
        population = history.shipped(head, blobs)
        unchanged = event in {"pull_request", "merge_group", "push"} and _unchanged_product(base, head)
        inputs = {}
        for path, oid in population.items():
            # Why: A matching tree does not establish that every required blob is available locally.
            payload = blobs.read(oid)
            if not unchanged:
                inputs[path] = _text(payload)
        examined = lint(binary, inputs) if inputs else {}
        checked = {}
        for path, text in inputs.items():
            if path not in examined:
                raise Incomplete(path)
            checked[text] = examined[path]
        for entry in history.introduced(base, head, blobs):
            location = "commit message"
            hits = set()
            if entry.path is None:
                commits += 1
            else:
                files += 1
                location = _safe_path(entry.path)
                if leaks.sensitive_path(entry.path):
                    hits.add((1, "credential-path"))
                if container := leaks.credential_container(entry.path):
                    hits.add((1, "credential-" + container))
                if _PRIVATE.search(entry.path) or (private and hashlib.sha256(entry.payload).hexdigest() in private):
                    hits.add((1, "private-data"))
            for line, name in leaks.credential_hits(entry.payload):
                hits.add((line, "credential-" + name))
            hits.update(_introduced(binary, entry, location, checked))
            if entry.path and (location == "<redacted path>" or any(kind == "private-data" for _, kind in hits)):
                location = f"redacted file {files}"
            findings.update(Finding(entry.commit, location, line, kind) for line, kind in hits)
    return {"base": base, "head": head, "commits": commits, "versions": files,
            "product_inputs": len(inputs), "unchanged_product_inputs": len(population) - len(inputs),
            "findings": [asdict(f) for f in sorted(findings)]}


def _inventory(lines) -> set[str]:
    digests = {line.strip().lower() for line in lines}
    if not digests or any(not re.fullmatch(r"[0-9a-f]{64}", d) for d in digests):
        raise ValueError
    return digests


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    parser.add_argument("--private-digests", action="store_true", help="Read local SHA-256 values from stdin")
    args = parser.parse_args()
    try:
        base, head = history.revisions(args.event, args.base, args.head)
        if args.private_digests and args.event != "local":
            raise ValueError
        private = _inventory(sys.stdin) if args.private_digests else set()
        with TemporaryDirectory() as directory:
            report = inspect(build_linter(Path(directory)), base, head, private, event=args.event)
    except Incomplete as exc:
        print(json.dumps({"error": "incomplete protected content check", "location": _safe_path(exc.location)}))
        return 2
    except (ValueError, IndexError, KeyError, TypeError, OSError, subprocess.CalledProcessError):
        print(json.dumps({"error": "publication check unavailable"}))
        return 2
    print(json.dumps(report, sort_keys=True))
    return int(bool(report["findings"]))


if __name__ == "__main__":
    sys.exit(main())
