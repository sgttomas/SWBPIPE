"""Export committed inputs for the native and window readers."""
from itertools import batched

from . import changeset


NATIVE_DATA = ("fixtures/", "schemas/", "validation/references/", "validation/evidence/")


def native_input(name):
    # Why: Retained tests inspect Rust callers across the repository as well as reading data.
    return (name.endswith(".rs") or name.startswith(NATIVE_DATA)
            or name == "docs/THIRD_PARTY_NOTICES.md")


def export(root, revision, directory, paths=("product",), *, native_inputs=False):
    """Stage committed inputs at repository-relative paths for the selected tests."""
    if native_inputs:
        if tuple(paths) != ("product",):
            raise ValueError("native inputs require the full product")
        paths = ()
    entries = []
    tree = changeset.git(root, "ls-tree", "--full-tree", "-rz", revision, "--", *paths)
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        header, name = entry.decode("utf-8").split("\t", 1)
        mode, kind, oid = header.split()
        # Why: A directory link or gitlink can conceal Rust callers even when its own name has no suffix.
        if kind != "blob" or mode not in {"100644", "100755"}:
            raise ValueError(f"non-regular workspace entry {name}")
        if not name.startswith("product/"):
            if not native_inputs or name == "product":
                raise ValueError(f"unexpected export path {name}")
            if not native_input(name):
                continue
        file = directory / name
        if ".." in file.parts or not file.is_relative_to(directory):
            raise ValueError("unexpected export path")
        entries.append((file, oid, mode))
    for batch in batched(entries, 64):
        blobs = changeset._blobs(root, {oid for _, oid, _ in batch})
        for file, oid, mode in batch:
            file.parent.mkdir(exist_ok=True, parents=True)
            with file.open("xb") as stream:
                stream.write(blobs[oid])
            if mode == "100755":
                file.chmod(0o755)
    return directory / "product"
