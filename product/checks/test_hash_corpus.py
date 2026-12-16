"""Check the retained JSON walk against independent paths, bytes and real Cargo runs."""
from pathlib import Path
import subprocess
import sys

import pytest
import yaml

from product.checks import assurance, hash_corpus, lineage, selection, structure, test_assurance_trials
from product.checks.test_lineage import git, save, write
from tools.ci import crate_check


UNIT = "crates/results"
TEST = "product/crates/results/tests/hash_corpus.rs"
DATA = {
    "fixtures/a.json": b"1",
    "fixtures/a/y.jsonl": b"2\n3\n",
    "core/reporting/result_export/tests/data.json": b"1",
    "core/untouched/old.json": b"\xff",
}
MOVED = "product/crates/results/tests/data.json"


@pytest.fixture
def candidate(tmp_path, monkeypatch):
    repo = tmp_path / "repo"
    repo.mkdir()
    test_assurance_trials.seed(Path(__file__).resolve().parents[2], repo)
    for path, data in DATA.items():
        write(repo, path, data)
    for path in ("core/.hidden/a.json", "fixtures/dist/a.json", "core/a/target/skip.json",
                 "fixtures/node_modules/pkg/input.json", "fixtures/note.txt", "extra/input.json"):
        write(repo, path, b"ignored")
    original = save(repo)
    monkeypatch.setattr(lineage, "BASELINE", original)
    record = repo / structure.RECORD
    record.write_text(record.read_text().replace("`product/crates/results/` | planned",
                                                 "`product/crates/results/` | built"))
    write(repo, TEST, b"""
#[test]
fn reads() {
    let root = std::path::PathBuf::from(std::env::var_os("T4_S6_HASH_CORPUS_ROOT").unwrap());
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().unwrap();
    assert!(!root.canonicalize().unwrap().starts_with(checkout));
    assert_eq!(std::fs::read(root.join("0-fixtures/a.json")).unwrap(), b"1");
    assert_eq!(std::fs::read(root.join("0-fixtures/a/y.jsonl")).unwrap(), [50, 10, 51, 10]);
    assert_eq!(std::fs::read(root.join("1-core/untouched/old.json")).unwrap(), [255]);
    assert_eq!(std::fs::read(root.join("1-core/reporting/result_export/tests/data.json")).unwrap(), b"1");
    assert_eq!(swbpipe_results::amount(), 42);
}
""")
    (repo / "core/reporting/result_export/tests/data.json").rename(repo / MOVED)
    renamed = repo / "product/reference/fixtures/a/y.jsonl"
    renamed.parent.mkdir(parents=True)
    (repo / "fixtures/a/y.jsonl").rename(renamed)
    write(repo, "product/crates/results/extra.json", b"new")
    write(repo, "fixtures/new.json", b"new")
    write(repo, "product/crates/results/src/lib.rs", b"pub fn amount() -> i32 { 42 }")
    head = save(repo)
    return repo, head


def prepare(candidate, tmp_path):
    root, head = candidate
    return hash_corpus.prepare(root, head, {UNIT}, tmp_path)


def test_committed_walk_only(candidate, tmp_path, monkeypatch):
    repo, head = candidate
    git(repo, "replace", git(repo, "rev-parse", head + ":fixtures/a.json"),
        git(repo, "rev-parse", head + ":fixtures/new.json"))
    (repo / "fixtures/a.json").write_text("working copy")
    (repo / "core/untouched/old.json").unlink()
    (repo / MOVED).unlink()
    monkeypatch.setenv("GIT_DIR", str(tmp_path / "missing"))
    corpus = prepare(candidate, tmp_path)
    corpus.verify()
    assert {p.relative_to(corpus.folder).as_posix(): p.read_bytes()
            for p in corpus.folder.rglob("*") if p.is_file()} == {
        "0-fixtures/a.json": b"1", "0-fixtures/a/y.jsonl": b"2\n3\n",
        "1-core/reporting/result_export/tests/data.json": b"1",
        "1-core/untouched/old.json": b"\xff",
    }


@pytest.mark.parametrize("case", ["removed", "copy", "changed", "link", "mode", "reader"])
def test_unproven_input_stops_before_staging(candidate, tmp_path, case):
    repo, _ = candidate
    path = repo / MOVED
    if case == "removed":
        path.rename(path.with_name("same_bytes.json"))
    elif case == "copy":
        write(repo, "core/reporting/result_export/tests/data.json", path.read_bytes())
    elif case == "changed":
        path.write_bytes(b"1 ")
    elif case == "link":
        path.unlink()
        path.symlink_to(repo / "fixtures/a.json")
    elif case == "mode":
        git(repo, "config", "core.fileMode", "true")
        path.chmod(0o755)
    else:
        (repo / TEST).unlink()
    with pytest.raises(ValueError, match="hash (input|test)"):
        prepare((repo, save(repo)), tmp_path)
    assert not (tmp_path / "hash-corpus").exists()


@pytest.mark.parametrize("case", ["removed", "added", "renamed", "bytes", "link", "empty-dir"])
def test_recheck_after_test_command(candidate, tmp_path, case):
    corpus = prepare(candidate, tmp_path)
    path = corpus.folder / "0-fixtures/a.json"
    with pytest.raises(ValueError, match="hash input"):
        with hash_corpus.bind({}, ["cargo", "test", "--locked", "-p", corpus.package], corpus):
            if case == "removed":
                path.unlink()
            elif case == "added":
                path.with_name("copy.json").write_bytes(path.read_bytes())
            elif case == "renamed":
                path.rename(path.with_name("copy.json"))
            elif case == "empty-dir":
                (corpus.folder / "extra").mkdir()
            elif case == "bytes":
                path.write_bytes(b"1 ")
            else:
                path.unlink()
                path.symlink_to(candidate[0] / "fixtures/a.json")


def test_only_selected_result_commands_receive_the_corpus(candidate, tmp_path):
    repo, head = candidate
    assert hash_corpus.prepare(repo, head, {"crates/units"}, tmp_path) is None
    assert hash_corpus.prepare(repo, lineage.BASELINE, {UNIT}, tmp_path) is None
    corpus = prepare(candidate, tmp_path)
    for package in ("swbpipe-units", "swbpipe-results"):
        env = {hash_corpus.VARIABLE: "inherited"}
        with hash_corpus.bind(env, ["cargo", "test", "--locked", "-p", package, "--all-features"], corpus):
            if package == "swbpipe-results":
                assert env[hash_corpus.VARIABLE] == str(corpus.folder)
            else:
                assert hash_corpus.VARIABLE not in env


def test_workspace_and_assurance_use_identical_inputs(candidate, tmp_path, monkeypatch, capsys):
    repo, head = candidate
    monkeypatch.setenv(hash_corpus.VARIABLE, str(tmp_path / "untrusted"))
    with monkeypatch.context() as m:
        m.setattr(crate_check, "ROOT", repo)
        m.setattr(sys, "argv", ["crate_check.py", "--run"])
        m.setattr(crate_check, "builds", lambda window: [])
        m.setattr(crate_check.workspace, "stage_window", lambda *args: None)
        m.setattr(crate_check.workspace, "install_window", lambda stage: None)
        m.setattr(crate_check.workspace, "window_graph", lambda stage: {})
        m.setattr(crate_check.workspace, "check", lambda *args, **kwargs: None)
        m.setattr(crate_check.order, "check", lambda *args: None)
        m.setattr(crate_check.change, "plan", lambda *args: selection.Plan({UNIT}, (), False, ()))
        assert crate_check.main() == 0
        output = capsys.readouterr().out
        assert "cargo test --locked -p swbpipe-results" in output and ": 1 passed" in output
    report = assurance.run(repo, "local", lineage.BASELINE, head)
    assert report["lines"] == report["killed"] == report["mutants"] == 1


@pytest.mark.parametrize("workflow", ["governance-harness", "nightly-full-ci", "shallow-control"])
def test_workspace_checkout_reaches_hash_baseline(candidate, tmp_path, monkeypatch, workflow):
    repo, _ = candidate
    write(repo, "notes.txt", b"later")
    head = save(repo)
    if workflow == "shallow-control":
        options = ["--depth=2"]
    else:
        source = Path(__file__).resolve().parents[2] / ".github/workflows" / f"{workflow}.yml"
        job = yaml.load(source.read_text(), Loader=yaml.BaseLoader)["jobs"]["workspace"]
        checkout, = [s["with"] for s in job["steps"] if s.get("uses", "").startswith("actions/checkout@")]
        depth = checkout["fetch-depth"]
        options = [] if depth == "0" else ["--depth=" + depth]
        if "filter" in checkout:
            options.append("--filter=" + checkout["filter"])
    git(repo, "config", "uploadpack.allowFilter", "true")
    git(repo, "config", "uploadpack.allowAnySHA1InWant", "true")
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "file")
    monkeypatch.delenv("GIT_NO_LAZY_FETCH", raising=False)
    clone = tmp_path / "checkout"
    git(tmp_path, "clone", "-q", "--no-checkout", *options, repo.as_uri(), str(clone))
    if workflow == "shallow-control":
        with pytest.raises(subprocess.CalledProcessError):
            prepare((clone, head), tmp_path)
        assert not (tmp_path / "hash-corpus").exists()
        return
    git(clone, "sparse-checkout", "set", "--no-cone", *checkout["sparse-checkout"].splitlines())
    git(clone, "checkout", "-q", "--detach", head)
    assert not (clone / structure.RECORD).exists()
    missing = git(clone, "rev-list", "--objects", "--missing=print", head)
    corpus = prepare((clone, head), tmp_path)
    assert any(line.startswith("?") for line in missing.splitlines())
    corpus.verify()
    assert len(corpus.digests) == len(DATA)


def test_result_manifest_must_be_regular(candidate, tmp_path):
    repo, _ = candidate
    manifest = repo / "product/crates/results/Cargo.toml"
    manifest.unlink()
    manifest.symlink_to('[package]\nname = "other"\n')
    with pytest.raises(ValueError, match="result manifest"):
        prepare((repo, save(repo)), tmp_path)


def test_runner_and_crate_moves_keep_their_original_names(tmp_path, monkeypatch):
    repo = tmp_path / "repo"
    repo.mkdir()
    test_assurance_trials.seed(Path(__file__).resolve().parents[2], repo)
    moves = {
        "core/runner/headless": "product/runner",
        "core/product_physics": "product/crates/case-solving",
        "core/loads/stress_recovery": "product/crates/stress-recovery",
        "core/loads/self_weight_wasm": "product/crates/plan",
    }
    for source in moves:
        write(repo, source + "/tests/data.json", source.encode())
    monkeypatch.setattr(lineage, "BASELINE", save(repo))
    record = repo / structure.RECORD
    text = record.read_text().replace("`product/crates/results/` | planned", "`product/crates/results/` | built")
    row, = [line for line in text.splitlines() if line.startswith("| D-5 |")]
    plan = '{"paths":["product/crates/plan/Cargo.toml"],"unit":"product/crates/plan"}'
    record.write_text(text.replace(row, row.replace("| planned |", f"| {plan} |")))
    write(repo, TEST, b"#[test] fn check() {}")
    for source, dest in moves.items():
        target = repo / dest / "tests/data.json"
        target.parent.mkdir(parents=True, exist_ok=True)
        (repo / source / "tests/data.json").rename(target)
    corpus = prepare((repo, save(repo)), tmp_path)
    corpus.verify()
    for source in moves:
        assert (corpus.folder / ("1-" + source) / "tests/data.json").read_bytes() == source.encode()


def test_corpus_drift_reports_the_command_failure_too(candidate, tmp_path):
    corpus = prepare(candidate, tmp_path)
    with pytest.raises(ValueError) as failure:
        with hash_corpus.bind({}, ["cargo", "test", "--locked", "-p", corpus.package], corpus):
            (corpus.folder / "0-fixtures/a.json").unlink()
            raise ValueError("cargo test failed (exit 101)")
    assert "cargo test failed (exit 101)" in str(failure.value)
    assert "missing hash input 0-fixtures/a.json" in str(failure.value)


def test_original_and_relocated_names_select_the_hash_reader(candidate):
    repo, head = candidate
    record = structure.source(repo, head)
    parts, _ = structure.parse(record)
    rows = hash_corpus.departures.parse(record)
    for path in [*DATA, MOVED, "product/reference/fixtures/a/y.jsonl"]:
        assert hash_corpus.affected(repo, parts, rows, {path})
    assert not hash_corpus.affected(repo, parts, rows, {"product/crates/results/extra.json", "fixtures/new.json"})
    (repo / MOVED).unlink()
    save(repo)
    assert hash_corpus.affected(repo, parts, rows, {MOVED})
