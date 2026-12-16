"""Supply the retained result hash test with its original walk, using candidate blobs."""
from __future__ import annotations

from contextlib import contextmanager
from dataclasses import dataclass
from hashlib import sha256
from itertools import batched
from pathlib import Path, PurePosixPath
import tomllib

from . import changeset, departures, lineage, structure


VARIABLE = "T4_S6_HASH_CORPUS_ROOT"
ROOTS = ("fixtures", "core")


def _inputs(tree):
    for position, root in enumerate(ROOTS):
        for name in tree:
            if not name.startswith(root + "/") or not name.endswith((".json", ".jsonl")):
                continue
            parts = PurePosixPath(name).parts[1:]
            if any(p.startswith(".") or p in {"target", "node_modules", "dist"} for p in parts[:-1]):
                continue
            # Why: The retained walk sorts each directory but visits fixtures before core.
            yield name, Path(f"{position}-{root}", *parts)


def _locations(rows, parts):
    roots = {
        "core/runner/headless/": "product/runner",
        "core/product_physics/": "product/" + parts["MOD-07"].path,
        "core/reporting/result_export/": "product/" + parts["MOD-04"].path,
        "core/loads/stress_recovery/": "product/" + parts["MOD-06"].path,
    }
    for (name, _), row in rows.items():
        if name == "D-5" and row.state == "live" and row.unit:
            roots["core/loads/self_weight_wasm/"] = row.unit
    return roots


def _candidates(name, locations):
    yield name
    yield "product/reference/" + name
    for old, new in locations.items():
        if name.startswith(old):
            yield new + "/" + name.removeprefix(old)


def affected(root, parts, rows, changes):
    """Include removed and newly ambiguous locations, even if the file is absent at the head."""
    locations = _locations(rows, parts)
    prefixes = ("core/", "fixtures/", "product/reference/", *(path + "/" for path in locations.values()))
    if not any(path.startswith(prefixes) and path.endswith((".json", ".jsonl")) for path in changes):
        return False
    original = lineage._tree(root, lineage.BASELINE)
    return any(path in changes for name, _ in _inputs(original) for path in _candidates(name, locations))


def _plan(original, current, locations):
    plan = {}
    for name, relative in _inputs(original):
        candidates = _candidates(name, locations)
        existing = [p for p in candidates if p in current]
        if len(existing) != 1:
            raise ValueError(f"missing or ambiguous historical hash input {name}")
        entry = current[existing[0]]
        if entry != original[name] or entry[0] not in {"100644", "100755"}:
            raise ValueError(f"changed historical hash input {name}")
        plan[relative] = entry[1]
    if not plan:
        raise ValueError("empty historical hash corpus")
    return plan


@dataclass
class Corpus:
    folder: Path
    package: str
    digests: dict[Path, bytes]

    def verify(self):
        if self.folder.is_symlink() or not self.folder.is_dir():
            raise ValueError("missing or linked hash corpus")
        directories = {parent for name in self.digests for parent in name.parents}
        seen = set()
        pending = [self.folder]
        while pending:
            for path in pending.pop().iterdir():
                relative = path.relative_to(self.folder)
                if path.is_symlink():
                    raise ValueError(f"linked hash input {relative}")
                if path.is_dir():
                    if relative not in directories:
                        raise ValueError(f"unexpected hash input directory {relative}")
                    pending.append(path)
                elif (not path.is_file() or relative not in self.digests
                      or sha256(path.read_bytes()).digest() != self.digests[relative]):
                    raise ValueError(f"unexpected or modified hash input {relative}")
                else:
                    seen.add(relative)
        if missing := self.digests.keys() - seen:
            raise ValueError(f"missing hash input {min(missing)}")


def prepare(root, head, units, scratch):
    """Only the built results unit consumes this corpus, when selected."""
    head = changeset.commit(root, head)
    record = structure.source(root, head)
    parts, _ = structure.parse(record)
    results = parts["MOD-04"]
    if results.planned or results.path not in units:
        return None
    changeset.git(root, "merge-base", "--is-ancestor", lineage.BASELINE, head)
    current = lineage._tree(root, head)
    unit = "product/" + results.path
    test = unit + "/tests/hash_corpus.rs"
    if test not in current or current[test][0] not in {"100644", "100755"}:
        raise ValueError(f"missing result hash test {test}")
    manifest_path = unit + "/Cargo.toml"
    if manifest_path not in current or current[manifest_path][0] not in {"100644", "100755"}:
        raise ValueError(f"missing or non-regular result manifest {manifest_path}")
    manifest = changeset.git(root, "cat-file", "blob", current[manifest_path][1])
    package = tomllib.loads(manifest.decode())["package"]["name"]
    plan = _plan(lineage._tree(root, lineage.BASELINE), current, _locations(departures.parse(record), parts))
    folder = scratch.resolve() / "hash-corpus"
    folder.mkdir()
    corpus = Corpus(folder, package, {})
    for group in batched(plan.items(), 32):
        data = changeset._blobs(root, {oid for _, oid in group})
        for relative, oid in group:
            path = folder / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as output:
                output.write(data[oid])
            corpus.digests[relative] = sha256(data[oid]).digest()
    return corpus


@contextmanager
def bind(env, command, corpus):
    env.pop(VARIABLE, None)
    if corpus is None or command[:5] != ["cargo", "test", "--locked", "-p", corpus.package]:
        yield
        return
    corpus.verify()
    env[VARIABLE] = str(corpus.folder)
    try:
        yield
    except Exception as failure:
        try:
            corpus.verify()
        except (OSError, ValueError) as drift:
            raise ValueError(f"{failure}\n{drift}") from failure
        raise
    else:
        corpus.verify()
