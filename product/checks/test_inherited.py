"""An ignored Rust test passes only as a registered exclusion carried from the baseline, and never counts."""
import json
from pathlib import Path
import subprocess

import pytest

from product.checks import inherited, structure, verdict
from product.checks.assurance_run import Commands, killed

ROOT = Path(__file__).resolve().parents[2]
REASON = "measured only on request"


def test_repository_registry_matches_its_sources():
    assert inherited.check(ROOT) == len(inherited.entries(ROOT / "product"))


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def commit(repo, files, message):
    for name, text in files.items():
        path = repo / name
        if text is None:
            path.unlink()
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    git(repo, "add", "-A")
    git(repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-qm", message)
    return git(repo, "rev-parse", "HEAD")


def manifest(name):
    return f'[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2021"\n'


LIB = '#[cfg(test)]\nmod census;\n'
CENSUS = f'#[test]\nfn ordinary() {{}}\n\n#[test]\n#[ignore = "{REASON}"]\nfn long_census() {{}}\n'
ENTRY = {"package": "moved", "target": "src/lib.rs", "test": "census::long_census",
         "file": "product/crates/moved/src/census.rs", "from": "core/old/src/census.rs", "reason": REASON}


def record(tmp_path, state):
    """Write a minimal product record, in the fixture repository, whose one unit is planned or built."""
    path = tmp_path / "repo" / structure.RECORD
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("## 13. Parts\n| MOD-01 | Moved | x | x | x | none |\n| MOD-20 | Window | x | x | x | none |\n"
            f"### Locations\n| MOD-01 | Moved | `product/crates/moved/` | {state} |\n"
            "| MOD-20 | Window | `product/window/` | external |\n## 14. End\n")


ORIGINAL = {"core/old/Cargo.toml": manifest("old"), "core/old/src/lib.rs": LIB, "core/old/src/census.rs": CENSUS}
PLACEHOLDER = {"product/crates/moved/Cargo.toml": manifest("placeholder"), "product/crates/moved/src/lib.rs": ""}


@pytest.fixture
def pending(tmp_path):
    """The baseline, then a later commit where the unit is still planned and the original remains."""
    repo = tmp_path / "repo"
    repo.mkdir()
    git(repo, "init", "-q")
    record(tmp_path, "planned")
    baseline = commit(repo, ORIGINAL, "baseline")
    commit(repo, PLACEHOLDER, "placeholder")
    return repo, baseline


@pytest.fixture
def history(pending, tmp_path):
    repo, baseline = pending
    record(tmp_path, "built")
    commit(repo, {**dict.fromkeys(ORIGINAL), "product/crates/moved/Cargo.toml": manifest("moved"),
                  "product/crates/moved/src/lib.rs": LIB,
                  "product/crates/moved/src/census.rs": CENSUS.replace("fn ordinary() {}", "fn ordinary() { }")},
           "move")
    return repo, baseline


def test_pending_exclusion_stays_at_its_original_declaration(pending):
    repo, baseline = pending
    assert inherited.check(repo, baseline=baseline, registry=[ENTRY]) == 1
    with pytest.raises(ValueError, match="absent at"):
        inherited.check(repo, baseline=baseline, registry=[{**ENTRY, "from": "core/old/src/absent.rs"}])
    with pytest.raises(ValueError, match="expected one ignore attribute"):
        inherited.check(repo, baseline=baseline, registry=[{**ENTRY, "reason": "not the original"}])
    commit(repo, {"core/old/src/census.rs": CENSUS.replace("fn long_census()", "fn long_census(_: ())")}, "edit")
    with pytest.raises(ValueError, match="differs from its baseline"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_built_unit_must_hold_the_moved_declaration(pending, tmp_path):
    repo, baseline = pending
    record(tmp_path, "built")
    commit(repo, {}, "built without the declaration")
    with pytest.raises(ValueError, match="missing from its built unit"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_carried_exclusion_is_admitted(history):
    repo, baseline = history
    assert inherited.check(repo, baseline=baseline, registry=[ENTRY]) == 1


@pytest.mark.parametrize("change,message", [
    ({"package": "other"}, "not in package"),
    ({"target": "tests/census.rs", "test": "long_census"}, "does not hold"),
    ({"test": "census::renamed"}, "does not mark test"),
    ({"reason": "a different reason"}, "expected one ignore attribute"),
    ({"from": "core/old/src/absent.rs"}, "absent at"),
    ({"file": "product/crates/moved/src/absent.rs"}, "missing from its built unit"),
    ({"file": "elsewhere/census.rs"}, "missing from its built unit"),
])
def test_entry_must_match_baseline_and_harness(history, change, message):
    repo, baseline = history
    with pytest.raises(ValueError, match=message):
        inherited.check(repo, baseline=baseline, registry=[{**ENTRY, **change}])


@pytest.mark.parametrize("edit,message", [
    (lambda s: s + '\n#[test]\n#[cfg_attr(not(feature = "x"), ignore)]\nfn hidden() {}\n', "unregistered ignore"),
    (lambda s: s + "\n#[test]\n#[ignore]\nfn hidden() {}\n", "unregistered ignore"),
    (lambda s: s + "\n  #[ignore = \"other\"]\n", "unregistered ignore"),
    (lambda s: s + f'\n#[test]\n#[ignore="{REASON}"]\nfn copied() {{}}\n', "expected one ignore attribute"),
    (lambda s: s.replace("fn long_census()", "fn long_census(_: ())"), "differs from its baseline"),
    (lambda s: s.replace("#[test]\n#[ignore", "#[tokio::test]\n#[ignore"), "does not mark test"),
], ids=["conditional", "bare", "unattached", "copied-reason", "changed-signature", "other-harness-macro"])
def test_moved_source_cannot_add_or_alter_an_exclusion(history, edit, message):
    repo, baseline = history
    path = repo / ENTRY["file"]
    commit(repo, {ENTRY["file"]: edit(path.read_text())}, "edit")
    with pytest.raises(ValueError, match=message):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_unregistered_ignore_anywhere_in_product_fails(history):
    repo, baseline = history
    commit(repo, {"product/crates/moved/tests/slow.rs": "#[test]\n#[ignore = \"slow\"]\nfn slow() {}\n"}, "new")
    with pytest.raises(ValueError, match="tests/slow.rs:2: unregistered ignore"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])
    with pytest.raises(ValueError, match="unregistered ignore"):
        inherited.check(repo, baseline=baseline, registry=[])


def test_registry_shape(tmp_path):
    for data in ({}, [{**ENTRY, "extra": "x"}], [{**ENTRY, "reason": ""}], [{**ENTRY, "reason": " r"}],
                 [ENTRY, ENTRY]):
        with pytest.raises(ValueError):
            inherited.parse(json.dumps(data))
    with pytest.raises(ValueError, match="duplicate"):
        inherited.parse('[{"package": "a", "package": "b"}]')


def libtest(*suites, doc=False):
    """Compose Cargo output: each suite is (harness, [(name, outcome)]) with a consistent summary."""
    out, err = [], []
    for harness, tests in suites:
        err.append(f"     Running {harness} (target/debug/deps/x-0)")
        out.append(f"running {len(tests)} test{'s' if len(tests) != 1 else ''}")
        ignored = sum(o.startswith("ignored") for _, o in tests)
        out += [f"test {name} ... {outcome}" for name, outcome in tests]
        out.append(f"test result: ok. {len(tests) - ignored} passed; 0 failed; {ignored} ignored; "
                   "0 measured; 0 filtered out; finished in 0.01s")
    if doc:
        err.append("   Doc-tests example")
        out += ["running 1 test", f"test src/lib.rs - f (line 1) ... ignored, {REASON}",
                "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s"]
    return "\n".join(out), "\n".join(err)


ADMITTED = {("src/lib.rs", "census::long_census"): REASON}
LIB_SUITE = ("unittests src/lib.rs", [("census::ordinary", "ok"), ("census::long_census", f"ignored, {REASON}")])
TESTS_SUITE = ("tests/other.rs", [("other", "ok")])


def parse(out, err, admitted=ADMITTED, *, complete=True):
    lines = (line for line in out.splitlines() if line.strip())
    return verdict._cargo(lines, (line.strip() for line in err.splitlines() if line.strip()), admitted,
                          complete=complete)


def test_registered_exclusion_passes_nothing():
    assert parse(*libtest(LIB_SUITE, TESTS_SUITE)) == 2


@pytest.mark.parametrize("suites,doc", [
    ([("tests/census.rs", LIB_SUITE[1]), TESTS_SUITE], False),
    ([("unittests src/lib.rs", [("census::ordinary", "ok"), ("census::long_census", "ignored, other")])], False),
    ([("unittests src/lib.rs", [("census::ordinary", "ok"), ("census::long_census", "ignored")])], False),
    ([("unittests src/lib.rs", [*LIB_SUITE[1], ("census::long_census", f"ignored, {REASON}")])], False),
    ([("unittests src/lib.rs", [*LIB_SUITE[1], ("census::new", f"ignored, {REASON}")])], False),
    ([LIB_SUITE], True),
    ([("unittests src/lib.rs", [("census::ordinary", "ok"), ("census::long_census", "ok")])], False),
    ([TESTS_SUITE], False),
], ids=["other-harness", "other-reason", "no-reason", "reported-twice", "unregistered", "in-doctest",
        "ran-as-ordinary", "harness-unreported"])
def test_exclusion_must_be_the_registered_one(suites, doc):
    with pytest.raises(ValueError):
        parse(*libtest(*suites, doc=doc))


def test_summary_must_agree_with_the_exclusions():
    out, err = libtest(LIB_SUITE)
    for summary in ("1 passed; 0 failed; 0 ignored", "2 passed; 0 failed; 1 ignored", "0 passed; 0 failed; 2 ignored"):
        with pytest.raises(ValueError, match="summary"):
            parse(out.replace("1 passed; 0 failed; 1 ignored", summary), err)
    with pytest.raises(ValueError, match="summary"):
        parse(out.replace("0 filtered out", "1 filtered out"), err)


def test_focused_run_owes_only_its_launched_harnesses():
    out, err = libtest(TESTS_SUITE)
    assert parse(out, err, complete=False) == 1
    out, err = libtest(("unittests src/lib.rs", [("census::ordinary", "ok"), ("census::long_census", "ok")]))
    with pytest.raises(ValueError):
        parse(out, err, complete=False)


PASSING = f'#[test] fn pass() {{}}\n#[test]\n#[ignore = "{REASON}"]\nfn long_census() {{}}\n'


def cargo_crate(tmp_path, body):
    (tmp_path / "src").mkdir(exist_ok=True)
    (tmp_path / "Cargo.toml").write_text(manifest("example"))
    (tmp_path / "src/lib.rs").write_text(body)
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=tmp_path, check=True, capture_output=True)


def test_real_cargo_run(tmp_path, monkeypatch):
    crate = tmp_path / "product"
    registry = crate / inherited.REGISTRY
    registry.parent.mkdir(parents=True)
    live = {**ENTRY, "package": "example", "test": "long_census", "file": "product/src/lib.rs"}
    registry.write_text(json.dumps([live]))
    cargo_crate(crate, PASSING)
    command = ["cargo", "test", "--offline", "--locked", "-p", "example"]
    verdict.run(command, crate, "cargo")
    for entry in ({**live, "package": "other"}, {**live, "file": "product/src/absent.rs"}):
        registry.write_text(json.dumps([entry]))
        with pytest.raises(ValueError, match="missing or unsuccessful"):
            verdict.run(command, crate, "cargo")
    registry.write_text(json.dumps([live]))
    (crate / "src/lib.rs").write_text(PASSING + '#[test] #[ignore = "new"] fn slow() {}\n')
    with pytest.raises(ValueError, match="missing or unsuccessful"):
        verdict.run(command, crate, "cargo")


def test_mutant_report_admits_only_the_failing_harness_exclusions(tmp_path):
    crate = tmp_path / "crate"
    crate.mkdir()
    cargo_crate(crate, PASSING.replace("fn pass() {}", "fn check() { assert_eq!(1, 2); }"))
    result = Commands().run(crate, ["cargo", "test", "--offline", "--lib"])
    assert result.returncode == 101
    assert killed(result, "cargo", {("src/lib.rs", "long_census"): REASON})
    for admitted in (None, {("src/lib.rs", "long_census"): "other"}, {("tests/x.rs", "long_census"): REASON},
                     {("src/lib.rs", "long_census"): REASON, ("src/lib.rs", "absent"): REASON}):
        with pytest.raises(ValueError, match="no valid test outcome"):
            killed(result, "cargo", admitted)


def test_command_package_is_unambiguous():
    assert inherited.package(["cargo", "test", "-p", "a"]) == "a"
    assert inherited.package(["cargo", "test", "-p", "a", "-p", "b"]) is None
    assert inherited.package(["cargo", "test"]) is None


def mutant_report(tmp_path, lib, integration):
    crate = tmp_path / "crate"
    crate.mkdir()
    cargo_crate(crate, lib)
    (crate / "tests").mkdir()
    (crate / "tests/t.rs").write_text(integration)
    result = Commands().run(crate, ["cargo", "test", "--offline"])
    assert result.returncode == 101
    return result


def test_a_detection_still_requires_every_earlier_harness_in_full(tmp_path):
    failing = "#[test] fn fails() { assert_eq!(1, 2); }\n"
    result = mutant_report(tmp_path, '#[test] fn ok() {}\n#[test] #[ignore = "unregistered"] fn sneaky() {}\n', failing)
    with pytest.raises(ValueError, match="no valid test outcome"):
        killed(result, "cargo", {})
    assert killed(result, "cargo", {("src/lib.rs", "sneaky"): "unregistered"})
    with pytest.raises(ValueError, match="no valid test outcome"):
        killed(result, "cargo", {("src/lib.rs", "sneaky"): "unregistered", ("src/lib.rs", "absent"): "r"})


def test_a_failing_harness_cannot_borrow_another_harness_s_exclusion(tmp_path):
    shared = f'#[test]\n#[ignore = "{REASON}"]\nfn shared_name() {{}}\n'
    result = mutant_report(tmp_path, shared, '#[test] fn fails() { assert_eq!(1, 2); }\n'
                                             '#[test] #[ignore = "wrong"] fn other() {}\n')
    admitted = {("src/lib.rs", "shared_name"): REASON, ("tests/t.rs", "shared_name"): REASON}
    with pytest.raises(ValueError, match="no valid test outcome"):
        killed(result, "cargo", admitted)
    assert killed(result, "cargo", {("src/lib.rs", "shared_name"): REASON, ("tests/t.rs", "other"): "wrong"})


@pytest.mark.parametrize("extra", [
    '#[test] #[ignore = "hidden"] fn same_line() {}\n',
    "#[test]\n#[core::prelude::v1::ignore]\nfn qualified() {}\n",
    "#[test]\n#[cfg_attr(all(), /* ] */ ignore)]\nfn bracket_in_comment() {}\n",
    '#[test]\n#[cfg_attr(feature = "a]b", ignore)]\nfn bracket_in_string() {}\n',
    "mod inner {\n    #![ignore]\n}\n",
    "macro_rules! generated { () => { #[test] #[ignore] fn hidden() {} }; }\n",
], ids=["same-line", "qualified", "bracket-in-comment", "bracket-in-string", "inner", "macro-body"])
def test_every_spelling_of_an_ignore_is_found(history, extra):
    repo, baseline = history
    commit(repo, {"product/crates/moved/src/other.rs": extra}, "add")
    with pytest.raises(ValueError, match="other.rs:.*unregistered ignore"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_literal_text_is_not_an_attribute(history):
    repo, baseline = history
    commit(repo, {"product/crates/moved/src/other.rs": 'const S: &str = r#"\n#[ignore]\n"#;\n'}, "add")
    assert inherited.check(repo, baseline=baseline, registry=[ENTRY]) == 1
    moved = (repo / ENTRY["file"]).read_text()
    declaration = f'#[test]\n#[ignore = "{REASON}"]\nfn long_census() {{}}\n'
    commit(repo, {ENTRY["file"]: moved.replace(declaration, f'const S: &str = r#"\n{declaration}"#;\n')}, "hide")
    with pytest.raises(ValueError, match="not a Rust ignore attribute"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_a_pending_original_cannot_be_removed(pending):
    repo, baseline = pending
    commit(repo, {"core/old/src/census.rs": None}, "remove")
    with pytest.raises(ValueError, match="removed before its unit is built"):
        inherited.check(repo, baseline=baseline, registry=[ENTRY])


def test_the_committed_registry_governs(history, tmp_path):
    repo, baseline = history
    registry = tmp_path / "repo" / "product" / inherited.REGISTRY
    with pytest.raises(ValueError, match="unregistered ignore"):
        inherited.check(repo, baseline=baseline)
    commit(repo, {f"product/{inherited.REGISTRY}": json.dumps([ENTRY])}, "register")
    registry.write_text("[]")
    assert inherited.check(repo, baseline=baseline) == 1
    commit(repo, {f"product/{inherited.REGISTRY}": "[]"}, "unregister")
    registry.write_text(json.dumps([ENTRY]))
    with pytest.raises(ValueError, match="unregistered ignore"):
        inherited.check(repo, baseline=baseline)
