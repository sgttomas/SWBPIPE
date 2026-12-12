"""DEL-02-02 VER-011. Recover membership from Git, then check the moved files."""

import csv
from functools import lru_cache
from hashlib import sha256
from pathlib import Path
import subprocess

if __package__:
    from . import annular, portions
else:
    import annular, portions


BASE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
REVISION_1 = "0bbf60c0f3f6c54594e0bd75a69adbe36d4728b2"
REVISION_1_ROOT = Path(
    "execution/_Coordination/AgentRuns/HELP-HUMAN-PIPING-20260918-UI-IMPLEMENTATION/"
    "instances/CONTINUATION_2026-09-24/NUMERICAL_INTEGRITY_T3/REFERENCES"
)
REFS = Path("validation/references")
T3 = REFS / "t3_r1/REFERENCES"
ARCHIVE = T3 / "_run_records/SHA256SUMS.revision1"
LARGE = Path("validation/benchmarks/numerical_robustness/cases/large_models.sha256")
ANNULAR = REFS / "annular_bend_elasticity/generators/annular_reference.py"


def _git(project, *args):
    return subprocess.check_output(["git", *args], cwd=project)


@lru_cache(maxsize=128)
def _blob(project, revision, path):
    return _git(project, "cat-file", "blob", f"{revision}:{path.as_posix()}")


def inventory(project: Path) -> dict[Path, bytes]:
    """All carried checksum files, including the historical and model digest lists."""
    registers = project / "execution/_Decomposition"
    with (registers / "ReferenceClassification.csv").open(encoding="utf-8", newline="") as stream:
        roots = [r["Location"] for r in csv.DictReader(stream) if r["CON02"].startswith("carries")]
    with (registers / "EarlierVersionAccount.csv").open(encoding="utf-8", newline="") as stream:
        locations = {r["PartID"]: r["LocationAtA47e75ffc9"] for r in csv.DictReader(stream)}
    roots.extend((locations["P-14b"], locations["P-64"].split("; ")[1], locations["P-65"].split(", ")[2]))
    files = _git(project, "ls-tree", "-r", "--name-only", BASE, "--", *roots).decode().splitlines()
    manifests = {}
    for name in files:
        path = Path(name)
        if "observations" in path.parts:
            continue
        if path.name.startswith("SHA256SUMS") or path.suffix == ".sha256":
            manifests[path] = _blob(project, BASE, path)
    for required in (ARCHIVE, ARCHIVE.with_name("SHA256SUMS"), LARGE):
        if required not in manifests:
            raise ValueError(f"missing checksum source at {BASE}: {required}")
    return manifests


def _root(path):
    # Both T3 revisions spell names from REFERENCES, one level above the manifest.
    return T3 if path.parent == ARCHIVE.parent else path.parent


def entries(path: Path, data: bytes):
    for line in data.decode().splitlines():
        digest, name = line.split("  ")
        yield _root(path) / name, digest


def _read(reference, path):
    target = reference / path
    if target.is_symlink() or not target.is_file():
        raise ValueError(f"missing regular file: {path}")
    return target.read_bytes()


def _check_archive(project, reference, data):
    if _read(reference, ARCHIVE) != data:
        raise ValueError(f"changed archive: {ARCHIVE}")
    original = REVISION_1_ROOT / "_run_records/SHA256SUMS"
    if data != _blob(project, REVISION_1, original):
        raise ValueError(f"wrong revision for {ARCHIVE}")
    for target, expected in entries(ARCHIVE, data):
        source = REVISION_1_ROOT / target.relative_to(T3)
        if sha256(_blob(project, REVISION_1, source)).hexdigest() != expected:
            raise ValueError(f"{ARCHIVE}: revision 1 digest differs for {target}")


def _changes(project, reference, adapted=None):
    manifests = inventory(project)
    _check_archive(project, reference, manifests.pop(ARCHIVE))
    # The 12 generated model identities have no file paths. VER-015 checks
    # both of their hashes. This list is itself a current SHA256SUMS target.
    if _read(reference, LARGE) != manifests.pop(LARGE):
        raise ValueError(f"changed model digest list: {LARGE}")
    pending = {}
    for path, data in manifests.items():
        current = _read(reference, path)
        rows = []
        for target, old in entries(path, data):
            if portions.excluded(target.as_posix()):
                continue
            contents = _read(reference, target)
            digest = sha256(contents).hexdigest()
            if digest != old:
                if adapted is not None and target not in adapted:
                    raise ValueError(f"{path}: undeclared adaptation of {target}")
                # VER-002 checks the move of the annular generator's inputs.
                if contents != annular.adapt(target.as_posix(), portions.adapt(target.as_posix(), _blob(project, BASE, target))):
                    raise ValueError(f"{path}: source digest differs for {target}")
            rows.append(f"{digest}  {target.relative_to(_root(path)).as_posix()}\n")
        expected = "".join(rows).encode()
        if current != expected:
            pending[path] = expected
    return pending


def verify(project: Path, reference: Path | None = None) -> None:
    """Verify complete active manifests and frozen digests without writing."""
    reference = reference or project / "product/reference"
    for path, expected in _changes(project, reference).items():
        lines = _read(reference, path).splitlines()
        differing = next((row for row in expected.splitlines() if row not in lines), None)
        if differing:
            raise ValueError(f"{path}: missing or wrong digest for {differing.decode().split('  ')[1]}")
        raise ValueError(f"{path}: unexpected or reordered digest rows")


def update(project: Path, reference: Path, adapted: set[Path]) -> list[Path]:
    """Refresh active digests only for explicitly named move adaptations."""
    changes = _changes(project, reference, set(map(Path, adapted)))
    for path, data in changes.items():
        (reference / path).write_bytes(data)
    return list(changes)
