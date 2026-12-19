"""Exercise the readers' committed export against Git and untracked files."""
from pathlib import Path
import subprocess

import pytest

from product.checks import changeset, structure
from product.checks.assurance_run import export
from product.checks.test_lineage import save, write


SEED = "17a512f77c61319cc9ba611a4dcde509c9678da4"


def seed(root, trial):
    paths = ["product/Cargo.toml", "product/Cargo.lock", "product/package.json", "product/package-lock.json",
             "product/tsconfig.json", "product/app", "product/window", "product/crates", "product/checks/window.mjs"]
    record = trial / structure.RECORD
    record.parent.mkdir()
    record.write_text(structure.source(root, SEED), encoding="utf-8")
    export(root, SEED, trial, paths)
    (trial / "product/crates/units/src/lib.rs").write_text("")
    (trial / "product/window/tables/index.ts").write_text("export {};\n")
    subprocess.run(["git", "init", "-q"], cwd=trial, check=True)
    return save(trial)


def test_export_ignores_replacement_objects_and_local_git_overrides(tmp_path, monkeypatch):
    trial = tmp_path / "repo"
    trial.mkdir()
    paths = ["product/crates/units/src/lib.rs", "product/window/tables/index.ts"]
    original = seed(Path(__file__).resolve().parents[2], trial)
    for path in paths:
        write(trial, path, path.encode())
    changed = save(trial)

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=trial).decode().strip()

    for path in paths:
        git("replace", git("rev-parse", f"{changed}:{path}"), git("rev-parse", f"{original}:{path}"))
        assert git("show", f"{changed}:{path}") != (trial / path).read_text().strip()
    monkeypatch.setenv("GIT_DIR", str(tmp_path / "absent"))
    monkeypatch.setenv("GIT_GRAFT_FILE", str(tmp_path / "unused"))
    export(trial, changed, tmp_path / "copy")
    for path in paths:
        assert (tmp_path / "copy" / path).read_bytes() == (trial / path).read_bytes()


@pytest.mark.parametrize("name", ["fixtures", "fixtures/ref.json", "schemas/link", "validation", "validation/references/input",
                                  "validation/evidence/fixture.json", "apps/desktop/lib.rs"])
def test_native_input_link_cannot_reach_checkout(tmp_path, name):
    repo = tmp_path / "repo"
    repo.mkdir()
    seed(Path(__file__).resolve().parents[2], repo)
    link = repo / name
    link.parent.mkdir(parents=True, exist_ok=True)
    link.symlink_to(repo / "product/Cargo.toml")
    head = save(repo)
    with pytest.raises(ValueError, match="non-regular workspace entry"):
        export(repo, head, tmp_path / "build", native_inputs=True)
    assert not (tmp_path / "build" / name).exists()
    export(repo, head, tmp_path / "product-only")
    assert not (tmp_path / "product-only" / name).exists()


def test_native_export_batches_exact_blobs_and_keeps_product_only_exports_narrow(tmp_path, monkeypatch):
    repo = tmp_path / "repo"
    repo.mkdir()
    seed(Path(__file__).resolve().parents[2], repo)
    files = {f"fixtures/data/{i}.json": bytes([i, 0, 255]) for i in range(130)}
    files["validation/references/check.sh"] = b"exit 1\n"
    files["docs/THIRD_PARTY_NOTICES.md"] = b"packaged notices\n"
    for name, data in files.items():
        file = repo / name
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_bytes(data)
    (repo / "validation/references/check.sh").chmod(0o755)
    (repo / "fixtures-copy").mkdir()
    (repo / "fixtures-copy/unrelated.json").write_text("unrelated")
    (repo / "docs/THIRD_PARTY_NOTICES.md.tmp").write_text("draft")
    head = save(repo)
    (repo / "docs/THIRD_PARTY_NOTICES.md").write_text("uncommitted")

    def oid(name):
        return subprocess.check_output(["git", "rev-parse", f"{head}:{name}"], cwd=repo, text=True).strip()

    subprocess.run(["git", "replace", oid("fixtures/data/0.json"), oid("fixtures/data/1.json")],
                   cwd=repo, check=True)
    monkeypatch.setenv("GIT_DIR", str(tmp_path / "missing"))
    original = changeset._blobs
    sizes = []

    def observe(root, ids):
        sizes.append(len(ids))
        return original(root, ids)

    monkeypatch.setattr(changeset, "_blobs", observe)
    stage = tmp_path / "build"
    export(repo, head, stage, native_inputs=True)
    assert len(sizes) >= 3 and max(sizes) <= 64
    assert all((stage / name).read_bytes() == data for name, data in files.items())
    assert (stage / "validation/references/check.sh").stat().st_mode & 0o111
    assert not (stage / "fixtures-copy").exists()
    assert not (stage / "docs/THIRD_PARTY_NOTICES.md.tmp").exists()
    browser = tmp_path / "browser"
    export(repo, head, browser)
    assert not (browser / "docs").exists()
    with pytest.raises(ValueError, match="unexpected export path"):
        export(repo, head, tmp_path / "subset", ["fixtures"])
    with pytest.raises(ValueError, match="full product"):
        export(repo, head, tmp_path / "subset", ["product/crates"], native_inputs=True)


@pytest.mark.parametrize("name, mode", [
    ("apps/desktop", "120000"), ("core/sub", "160000"), ("apps/sub", "160000"),
    ("product", "120000"), ("product", "160000"), ("product", "100644"),
])
def test_native_walk_rejects_opaque_entries_before_filtering(tmp_path, name, mode):
    repo = tmp_path / "repo"
    repo.mkdir()
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    (repo / "anchor").write_text("destination")
    initial = save(repo)
    if mode == "160000":
        subprocess.run(["git", "update-index", "--add", "--cacheinfo", mode, initial, name],
                       cwd=repo, check=True)
        subprocess.run(["git", "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
                        "-c", "commit.gpgsign=false", "commit", "-qm", "submodule"], cwd=repo, check=True)
        head = "HEAD"
    else:
        target = repo / name
        target.parent.mkdir(exist_ok=True)
        if mode == "120000":
            target.symlink_to("destination", target_is_directory=True)
        else:
            target.write_text("regular file")
        head = save(repo)
    stage = tmp_path / "stage"
    with pytest.raises(ValueError, match=f"(non-regular workspace entry|unexpected export path) {name}"):
        export(repo, head, stage, native_inputs=True)
    assert not stage.exists()


def test_native_walk_ignores_unrelated_regular_file_at_data_parent(tmp_path):
    repo = tmp_path / "repo"
    repo.mkdir()
    seed(Path(__file__).resolve().parents[2], repo)
    (repo / "validation").write_text("unrelated")
    head = save(repo)
    for dest, paths in [("tuple", ("product",)), ("list", ["product"])]:
        stage = tmp_path / dest
        export(repo, head, stage, paths, native_inputs=True)
        assert (stage / "product/Cargo.toml").is_file()
        assert not (stage / "validation").exists()
