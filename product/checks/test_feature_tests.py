"""A suite run once in a pull request still runs every test that only its features hold or alter."""
import os
from pathlib import Path
import re
import subprocess
import sys

import pytest

from product.checks import feature_tests, inherited, selection, verdict, workspace
from tools.ci import crate_check

ROOT = Path(__file__).resolve().parents[2]
UNIT = "crates/case-solving"
GATE = '#[cfg(any(test, feature = "law-probe"))]\n'
FILES = {
    "Cargo.toml": '[package]\nname = "probe"\nversion = "0.0.0"\nedition = "2021"\n[features]\nlaw-probe = []\n[workspace]\n',
    "src/lib.rs": GATE + "pub fn counted() -> u8 { 1 }\n"
                  '#[cfg(feature = "law-probe")]\npub mod entry { pub fn alter() -> u8 { 2 } }\n'
                  '#[cfg(feature = "law-probe")]\npub use entry::alter as law_probe;\n'
                  'pub const LAW_PROBE: bool = cfg!(feature = "law-probe");\n'
                  "/// ```\n/// assert!(true);\n/// ```\npub fn documented() {}\n"
                  "#[test] fn unit() { assert_eq!(counted(), 1); }\n",
    "tests/ordinary.rs": "#[test] fn ordinary() {}\n",
    "tests/probe.rs": '#![cfg(feature = "law-probe")]\n#[test] fn altered() { assert_eq!(probe::law_probe(), 2); }\n',
    "examples/show.rs": "fn main() {}\n",
}


@pytest.fixture
def product(tmp_path):
    for name, text in FILES.items():
        write(tmp_path, name, text)
    return tmp_path


def write(product, name, text, *, append=False):
    path = product / UNIT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text((path.read_text() if append else "") + text)


def commands(product, **options):
    return workspace.cargo_tests(product, UNIT, all_features=True, **options)


def listed(product, runs):
    """The harness and name of each test that Cargo itself lists for these commands."""
    found = set()
    for command in runs:
        argv = [*command, "--target-dir", str(product / "target"), "--", "--list"]
        argv.remove("--locked")
        env = verdict.isolate_cargo(dict(os.environ, CARGO_TERM_COLOR="never", CARGO_NET_OFFLINE="true"), argv)
        done = subprocess.run(argv, cwd=product / UNIT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        assert done.returncode == 0, done.stdout
        harness = None
        for line in done.stdout.splitlines():
            if launch := re.match(r"\s*(?:Running (?:unittests )?(\S+) \(|(Doc-tests) )", line):
                harness = launch[1] or launch[2]
            elif line.endswith(": test"):
                found.add((harness, line.removesuffix(": test")))
    return found


def test_the_short_run_holds_every_test_of_both_builds(product):
    default, full = commands(product)
    assert commands(product, once=True) == [default, [*default, "--all-features", "--test", "probe"]]
    assert full == [*default, "--all-features", "--all-targets"]
    every = listed(product, [default, full])
    assert every == listed(product, commands(product, once=True))
    assert {name for _, name in every - listed(product, [default])} == {"altered"}
    assert ("Doc-tests", "src/lib.rs - documented (line 8)") in every


@pytest.mark.parametrize("name,text,append", [
    ("src/lib.rs", '#[cfg(feature = "law-probe")]\n#[test] fn hidden() {}\n', True),
    ("src/lib.rs", '#[cfg(all(test, feature = "law-probe"))]\nmod hidden { #[test] fn hidden() {} }\n', True),
    ("src/lib.rs", '#[cfg(feature = "law-probe")]\nmod late { #[test] fn hidden() {} }\n', True),
    ("src/lib.rs", "#[cfg_attr(feature = \"law-probe\", test)]\n#[allow(dead_code)]\nfn hidden() {}\n", True),
    ("examples/show.rs", "#[test] fn hidden() {}\n", True),
    ("benches/pace.rs", "#[test] fn hidden() {}\n", False),
    ("tests/second.rs", '#[cfg(feature = "law-probe")]\n#[test] fn hidden() {}\n', False),
])
def test_a_test_only_the_features_hold_is_never_lost(product, name, text, append):
    write(product, name, text, append=append)
    every = listed(product, commands(product))
    assert any("hidden" in test for _, test in every - listed(product, commands(product)[:1]))
    assert every == listed(product, commands(product, once=True))


@pytest.mark.parametrize("name,text", [
    ("src/lib.rs", "#[test] fn reads() { assert!(!LAW_PROBE); }\n"),
    ("src/lib.rs", '#[test] fn reads() { assert!(!cfg!(feature = "law-probe")); }\n'),
    ("src/other.rs", '#[cfg(feature = "law-probe")]\nmod outside;\n'),
    ("src/other.rs", '#![cfg(feature = "law-probe")]\n'),
    ("src/other.rs", '#[cfg(not(feature = "law-probe"))]\npub fn ordinary_only() {}\n'),
    ("tests/shared/mod.rs", 'pub fn on() -> bool { cfg!(feature = "law-probe") }\n'),
    ("Cargo.toml", '[[test]]\nname = "ordinary"\n'),
    ("Cargo.toml", '[[bin]]\nname = "tool"\npath = "src/tool.rs"\n'),
])
def test_a_use_the_reading_cannot_settle_repeats_the_whole_suite(product, name, text):
    write(product, name, text, append=(product / UNIT / name).is_file())
    assert commands(product, once=True) == commands(product)


def test_a_test_that_names_the_feature_in_any_spelling_runs_again(product):
    write(product, "tests/reader.rs", "#[test] fn off() { assert!(!probe::LAW_PROBE); }\n")
    assert commands(product, once=True)[1][-4:] == ["--test", "probe", "--test", "reader"]


def test_only_the_two_suites_and_only_a_proposed_change_run_once(product):
    assert workspace.RUN_ONCE == ("crates/case-solving", "crates/solver-kernel")
    other = product / "crates/other"
    (product / UNIT).rename(other)
    [_, full] = workspace.cargo_tests(product, "crates/other", all_features=True, once=True)
    assert full[-2:] == ["--all-features", "--all-targets"]


@pytest.mark.parametrize("unit,repeated", [("crates/case-solving", {"support_law_probe"}), ("crates/solver-kernel", set())])
def test_the_two_suites_keep_every_gated_target(unit, repeated):
    package = ROOT / "product" / unit
    gated = {path.stem for path in package.glob("tests/*.rs") if "#![cfg(feature" in path.read_text()}
    assert repeated <= gated
    [default, *rest] = workspace.cargo_tests(ROOT / "product", unit, all_features=True, once=True)
    assert "--all-features" not in default and "--test" not in default
    whole = any("--all-targets" in command for command in rest)
    assert whole or gated <= {value for command in rest for value in command}


def test_a_command_for_named_targets_owes_only_their_exclusions(tmp_path):
    product = ROOT / "product"
    package = "open_pipe_stress_product_physics"
    argv = ["cargo", "test", "--locked", "-p", package]
    owed = inherited.admitted(argv, product)
    targets = {target for target, _ in owed}
    assert "src/lib.rs" in targets and "tests/rt_a3_nonlinear_k1_twins.rs" in targets
    assert inherited.admitted([*argv, "--test", "support_law_probe"], product) == {}
    named = inherited.admitted([*argv, "--test", "support_law_probe", "--test", "rt_a3_nonlinear_k1_twins"], product)
    assert named == {key: reason for key, reason in owed.items() if key[0] == "tests/rt_a3_nonlinear_k1_twins.rs"}


@pytest.fixture
def hosted(monkeypatch, tmp_path):
    """The workspace command up to its first build, with what it chose to run."""
    chosen = {}
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    base = subprocess.check_output(["git", "rev-parse", "HEAD^1"], cwd=ROOT, text=True).strip()
    monkeypatch.setattr(crate_check.order, "detached", lambda root: frozenset())
    monkeypatch.setattr(crate_check.order, "check", lambda *args: None)
    monkeypatch.setattr(crate_check.rust_inputs, "sources", lambda *args, **options: None)
    monkeypatch.setattr(workspace, "native_graph", lambda *args, **options: {"crates/case-solving": set()})
    monkeypatch.setattr(workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(workspace, "install_window", lambda *args: None)
    monkeypatch.setattr(workspace, "window_graph", lambda stage: {})
    monkeypatch.setattr(workspace, "check", lambda *args, **options: None)
    monkeypatch.setattr(crate_check.change, "plan", lambda *args: selection.Plan({"crates/case-solving"}, (), False, ()))
    monkeypatch.setattr(crate_check.hash_corpus, "prepare", lambda *args: None)
    monkeypatch.setattr(crate_check, "tests", lambda *args, once=False: chosen.update(once=once) or [])
    monkeypatch.setattr(crate_check, "assignments", lambda *args: {"primary": [], "cases": [None]})
    monkeypatch.setattr(crate_check.workspace_outputs, "expected", lambda *args: {"primary": "p", "cases": "c"})

    class Built(Exception):
        pass

    def build(*args, second=False):
        chosen["second"] = second
        raise Built

    monkeypatch.setattr(crate_check, "build_workspace", build)

    def invoke(event, role):
        chosen.clear()
        supplied = "" if event in ("schedule", "workflow_dispatch") else base
        for key, value in {"GITHUB_EVENT_NAME": event, "BASE_SHA": supplied, "GITHUB_OUTPUT": str(tmp_path / "out")}.items():
            monkeypatch.setenv(key, value)
        mode = ["--hosted", role] if role else ["--run"]
        monkeypatch.setattr(sys, "argv", ["crate_check.py", *mode, "--event", event, "--base", supplied, "--head", head])
        monkeypatch.setattr(crate_check.Command, "identity", lambda self: ())
        monkeypatch.setattr(crate_check, "assignments", lambda *args: {
            "primary": [], "cases": [crate_check.Command("a", "cargo", (), True)]})
        with pytest.raises(Built):
            crate_check.main()
        return chosen["once"], chosen["second"]

    return invoke


def test_full_runs_repeat_both_suites_and_only_the_second_mac_leaves_the_build(hosted):
    for event in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch"):
        once = event in ("pull_request", "merge_group")
        assert hosted(event, "primary") == (once, False)
        assert hosted(event, "cases") == (once, True)
        assert hosted(event, None) == (once, False)


@pytest.mark.parametrize("second", [False, True])
def test_the_second_mac_still_compiles_the_window(monkeypatch, tmp_path, second):
    ran, inspected = [], []
    monkeypatch.setattr(crate_check.subprocess, "check_output", lambda argv, **options: ran.append(argv[0]) or b"")
    monkeypatch.setattr(crate_check.subprocess, "run", lambda argv, **options: ran.append(argv[0]))
    monkeypatch.setattr(crate_check.rust_inputs, "compiled", lambda *args, **options: inspected.append(args))
    (tmp_path / "build").mkdir()
    crate_check.build_workspace(tmp_path, {"app"}, {}, tmp_path, tmp_path, frozenset(), second=second)
    assert ran == (["node"] if second else ["cargo", "node"]) and len(inspected) == (not second)


def test_the_reading_needs_no_named_list_of_tests():
    assert not re.search(r"support_law|exact_operation", Path(feature_tests.__file__).read_text())
