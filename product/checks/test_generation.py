"""Exercise generator comparison on invented declarations, examples and outputs."""
import subprocess
import sys
import tempfile

import pytest

from product.checks.generation import compare


OUTPUT = "product/reference/models/generated"
SCRIPT = "product/make fragments.py"
ARGV = (sys.executable, SCRIPT, "{output}")
GENERATOR = """
from pathlib import Path
import sys

out = Path(sys.argv[1])
specs = Path("product/specs")
for example in specs.glob("*.example"):
    if not example.with_suffix(".spec").exists():
        raise SystemExit(f"Orphaned example {example}")
for folder in out.iterdir():
    if not (specs / (folder.name + ".spec")).exists():
        (folder / "schema").unlink()
        (folder / "client").unlink()
        folder.rmdir()
for spec in specs.glob("*.spec"):
    example = spec.with_suffix(".example")
    folder = out / spec.stem
    folder.mkdir(exist_ok=True)
    (folder / "schema").write_bytes(spec.read_bytes())
    (folder / "client").write_bytes(spec.read_bytes() + example.read_bytes())
"""


def add(root, name):
    specs = root / "product/specs"
    (specs / f"{name}.spec").write_bytes(name.encode())
    (specs / f"{name}.example").write_bytes(b"\x00\xff\r\n")


def generate(root):
    subprocess.run([*ARGV[:-1], OUTPUT], check=True, cwd=root)


@pytest.fixture
def repo(tmp_path):
    (tmp_path / "product/specs").mkdir(parents=True)
    (tmp_path / OUTPUT).mkdir(parents=True)
    (tmp_path / SCRIPT).write_text(GENERATOR)
    add(tmp_path, "first")
    generate(tmp_path)
    return tmp_path


def snapshot(root):
    def content(path):
        if path.is_symlink():
            return path.readlink()
        return path.read_bytes() if path.is_file() else None

    return {path.relative_to(root): content(path) for path in root.rglob("*")
            if ".git" not in path.relative_to(root).parts}


def check(root, *failures, argv=ARGV):
    before = snapshot(root)
    try:
        if failures:
            with pytest.raises(ValueError) as raised:
                compare(root, argv, OUTPUT)
            for name in failures:
                assert name in str(raised.value)
        else:
            compare(root, argv, OUTPUT)
    finally:
        assert snapshot(root) == before


def test_output_generator_and_input_edits_then_regeneration(repo):
    check(repo)
    client = f"{OUTPUT}/first/client"
    schema = f"{OUTPUT}/first/schema"
    (repo / client).write_bytes(b"first\x00\xff\n")
    check(repo, client)
    generate(repo)
    check(repo)
    (repo / SCRIPT).write_text(GENERATOR.replace("spec.read_bytes()", "b'v2' + spec.read_bytes()"))
    check(repo, client, schema)
    generate(repo)
    check(repo)
    (repo / "product/specs/first.example").write_bytes(b"new")
    check(repo, client)
    generate(repo)
    check(repo)


@pytest.mark.parametrize("removed", ["first", "second [2]"])
def test_clean_and_incremental_membership(repo, removed):
    add(repo, "second [2]")
    check(repo, f"{OUTPUT}/second [2]/client", f"{OUTPUT}/second [2]/schema")
    generate(repo)
    check(repo)
    (repo / f"product/specs/{removed}.spec").unlink()
    check(repo, f"{OUTPUT}/{removed}/client", "exit status 1")  # Unpaired example still present.
    (repo / f"product/specs/{removed}.example").unlink()
    check(repo, f"Extra generated file {OUTPUT}/{removed}/client", f"{OUTPUT}/{removed}/schema")
    generate(repo)
    check(repo)


def test_unavailable_generator_and_silent_noop_name_each_affected_file(repo):
    held = [f"{OUTPUT}/first/client", f"{OUTPUT}/first/schema"]
    check(repo, *held, argv=("./unavailable", "{output}"))
    (repo / SCRIPT).write_text("")
    check(repo, *held)
    for path in held:
        (repo / path).unlink()
    check(repo, OUTPUT, "no files")


def test_prior_build_cannot_supply_outputs_missing_from_git(repo):
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "add", SCRIPT, "product/specs"], cwd=repo, check=True)
    check(repo, "Git and checkout", f"{OUTPUT}/first/schema", f"{OUTPUT}/first/client")
    subprocess.run(["git", "add", OUTPUT], cwd=repo, check=True)
    check(repo)
    (repo / OUTPUT / "first/client").unlink()
    check(repo, "Git and checkout", f"{OUTPUT}/first/client")


def test_scratch_stays_outside_checkout(repo, monkeypatch):
    monkeypatch.setattr(tempfile, "tempdir", str(repo / "product"))
    check(repo, OUTPUT, "outside the checkout")


@pytest.mark.parametrize("exit_code", [0, 7])
def test_only_copied_inputs_and_results_can_be_modified(repo, exit_code):
    (repo / "product/result").write_bytes(b"recorded")
    (repo / SCRIPT).write_text(GENERATOR + f"""
import os
assert Path.cwd().samefile(os.environ["PWD"])
assert out.is_absolute() and not Path("{OUTPUT}").exists()
assert not Path("product/untracked").exists()
Path("product/specs/first.spec").unlink()
Path("product/result").write_bytes(b"replaced")
Path("{OUTPUT}").mkdir(parents=True)
Path("{OUTPUT}/mutated").write_bytes(b"new")
raise SystemExit({exit_code})
""")
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "add", "product"], cwd=repo, check=True)
    (repo / "product/untracked").touch()
    failures = [f"{OUTPUT}/first/schema", "exit status 7"] if exit_code else []
    check(repo, *failures)


@pytest.mark.parametrize("link", ["product/specs", "product/reference", OUTPUT, f"{OUTPUT}/first/client"])
def test_refuse_symlinks_in_inputs_or_committed_tree(repo, link):
    path = repo / link
    saved = path.rename(repo / "original")
    path.symlink_to(saved)
    check(repo, link, "symbolic link")


def test_refuse_symlinks_written_by_generator(repo):
    (repo / SCRIPT).write_text(GENERATOR + """
client = out / "first/client"
client.rename("saved")
client.symlink_to(Path("saved").resolve())
""")
    check(repo, "first/client", "symbolic link")


@pytest.mark.parametrize("argv", [(), ("unused",), ("unused", "{output}", "{output}")])
def test_require_one_output_argument(repo, argv):
    check(repo, OUTPUT, "{output}", argv=argv)


def test_reject_invocations_outside_disposable_copy(repo):
    for script in (str(repo / SCRIPT), "../make fragments.py", f"--script={repo / SCRIPT}"):
        check(repo, "repository-relative", argv=(sys.executable, script, "{output}"))


@pytest.mark.parametrize("output", ["/absolute", "product/../other", "product"])
def test_require_a_product_subdirectory(repo, output):
    with pytest.raises(ValueError, match="Invalid generated directory"):
        compare(repo, ARGV, output)


@pytest.mark.parametrize("tracked", [False, True])
def test_the_native_generator_only_sees_declared_schema_and_fixture_inputs(repo, tracked):
    paths = ["fixtures/read/kind.json", "schemas/result.yaml", "fixtures/private.json",
             "docs/THIRD_PARTY_NOTICES.md", "docs/other.md", "unrelated/spec.json"]
    for name in paths:
        file = repo / name
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_text(name)
    script = """
for name in ["fixtures/read/kind.json", "schemas/result.yaml", "docs/THIRD_PARTY_NOTICES.md"]:
    if Path(name).read_text() != name:
        raise ValueError("wrong input " + name)
for path in ["fixtures/private.json", "docs/other.md", "unrelated/spec.json", "product/reference/models/generated/first/client"]:
    if Path(path).exists():
        raise ValueError("unexpected input " + path)
"""
    (repo / SCRIPT).write_text(GENERATOR + script)
    if tracked:
        subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
        subprocess.run(["git", "add", "."], cwd=repo, check=True)
    inputs = ("fixtures/read/*.json", "schemas/result.yaml", "docs/THIRD_PARTY_NOTICES.md")
    compare(repo, ARGV, OUTPUT, inputs=inputs)
    with pytest.raises(ValueError, match="Cannot verify"):
        compare(repo, ARGV, OUTPUT)
    changed = repo / paths[0]
    changed.write_text("different value")
    with pytest.raises(ValueError, match="Cannot verify"):
        compare(repo, ARGV, OUTPUT, inputs=inputs)
    changed.unlink()
    changed.symlink_to(repo / paths[-1])
    with pytest.raises(ValueError, match="link"):
        compare(repo, ARGV, OUTPUT, inputs=inputs)
