"""Two suites run once in a pull request while the places that mention their test features stay as reviewed."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import pytest

from product.checks import feature_tests, inherited, selection, verdict, workspace
from tools.ci import crate_check

ROOT = Path(__file__).resolve().parents[2]
UNIT, KERNEL = "crates/case-solving", "crates/solver-kernel"
FILES = {
    f"{KERNEL}/Cargo.toml": '[package]\nname = "kernel"\nversion = "0.0.0"\nedition = "2021"\n[features]\ncount-work = []\n[workspace]\n',
    f"{KERNEL}/src/lib.rs": '#[cfg(any(test, feature = "count-work"))]\npub fn counted() {}\n',
    f"{UNIT}/Cargo.toml": '[package]\nname = "probe"\nversion = "0.0.0"\nedition = "2021"\n[features]\nlaw-probe = []\n[workspace]\n',
    f"{UNIT}/src/lib.rs": "pub fn value() -> u8 {\n"
                          '    if cfg!(any(test, feature = "law-probe")) { 1 } else { 1 }\n}\n'
                          "#[test] fn unit() {}\n",
    f"{UNIT}/tests/ordinary.rs": "mod shared;\n#[test] fn ordinary() {}\n",
    f"{UNIT}/tests/shared/mod.rs": "",
    f"{UNIT}/tests/support_law_gate.rs": '#[cfg(not(feature = "law-probe"))]\n#[test] fn off() {}\n',
    f"{UNIT}/tests/support_law_probe.rs": '#![cfg(feature = "law-probe")]\n#[test] fn altered() {}\n',
    f"{UNIT}/examples/show.rs": "fn main() {}\n",
    "app/Cargo.toml": '[package]\nname = "consumer"\n',
}


@pytest.fixture
def root(tmp_path):
    for name, text in FILES.items():
        write(tmp_path, name, text)
    record(tmp_path)
    return tmp_path


def write(root, name, text, *, append=False):
    path = root / "product" / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text((path.read_text() if append else "") + text)
    if not (root / ".git").exists():
        subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(["git", "add", "-A", "product"], cwd=root, check=True)


def record(root):
    path = root / feature_tests.REVIEWED
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(feature_tests.mentions(root)))


def commands(product, unit=UNIT, *, once=False):
    return [command for _, _, command in crate_check.tests(product, {unit}, {}, {unit}, once=once)]


def cargo(root, command, *extra):
    argv = [*(arg for arg in command if arg != "--locked"), "--target-dir", str(root / "target"), *extra]
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TERM_COLOR="never", CARGO_NET_OFFLINE="true"), argv)
    return subprocess.run(argv, cwd=root / "product" / UNIT, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True)


def test_the_short_run_is_the_shipped_build_and_the_named_targets(root):
    default, full = commands(root / "product")
    assert full == [*default, "--all-features", "--all-targets"]
    named = [*default, "--all-features", "--examples", "--test", "support_law_gate", "--test", "support_law_probe"]
    assert commands(root / "product", once=True) == [default, named]
    assert commands(root / "product", KERNEL, once=True) == commands(root / "product", KERNEL)[:1]
    listed = [set(re.findall(r"^(\w+): test$", cargo(root, command, "--", "--list").stdout, re.M))
              for command in (default, full, named)]
    assert listed == [{"unit", "ordinary", "off"}, {"unit", "ordinary", "altered"}, {"altered"}]


def test_a_new_test_in_an_example_needs_no_feature_to_run(root):
    write(root, f"{UNIT}/examples/show.rs", "#[cfg_attr(all(), test)]\n#[allow(dead_code)]\nfn shown() { panic!() }\n", append=True)
    assert feature_tests.reviewed(root, set())
    default, named = commands(root / "product", once=True)
    assert [cargo(root, command).returncode for command in (default, named)] == [0, 101]


def test_what_a_feature_turns_on_is_recorded_whole(root):
    manifest = root / "product" / UNIT / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace("law-probe = []\n", 'law-probe = [\n  "one",\n  "two",\n]\n'))
    record(root)
    assert feature_tests.reviewed(root, set())
    manifest.write_text(manifest.read_text().replace('  "two",\n', '  "two",\n  "helper/loud",\n'))
    assert not feature_tests.reviewed(root, set())


# Why: Each of these six once passed the short run and failed the full one.
ESCAPES = {
    "an ordinary test sees another value": (
        "src/lib.rs", 'pub fn other() -> u8 { if cfg!(any(test, feature = "law-probe")) { 2 } else { 1 } }\n'),
    "an example test": ("examples/show.rs", '#[cfg_attr(feature = "law-probe", test)]\n#[allow(dead_code)]\nfn hidden() { panic!() }\n'),
    "an inline conditional test": ("src/lib.rs", 'mod inner { #[cfg_attr(feature = "law-probe", test)] fn hidden() { panic!() } }\n'),
    "a nested module's test": ("tests/shared/mod.rs", '#[cfg(feature = "law-probe")]\n#[test] fn hidden() { panic!() }\n'),
    "a macro's test": ("src/lib.rs", "macro_rules! gated { ($on:literal) => { #[cfg(feature = $on)] #[test] fn hidden() { panic!() } } }\n"),
    "a library test that does not compile": ("src/lib.rs", '#[cfg(all(test, feature = "law-probe"))]\ncompile_error!("hidden");\n'),
}


@pytest.mark.parametrize("name,text", [
    *((f"{UNIT}/{name}", text) for name, text in ESCAPES.values()),
    (f"{UNIT}/build.rs", 'fn main() { std::env::var("CARGO_FEATURE_LAW_PROBE").ok(); }\n'),
    (f"{UNIT}/build.rs", 'fn main() { std::env::vars().filter(|(k, _)| k.starts_with("CARGO_FEATURE_")).count(); }\n'),
    (f"{KERNEL}/Cargo.toml", '[dependencies]\nx = { path = "x", features = ["count_work"] }\n'),
    ("app/Cargo.toml", '[dependencies]\nprobe = { path = "../crates/case-solving", features = ["law-probe"] }\n'),
    ("app/src/lib.rs", "use kernel::count_work;\n"),
], ids=[*ESCAPES, "a build script", "a build script that lists features", "a manifest", "a consumer's manifest", "a consumer's source"])
def test_an_added_mention_repeats_both_suites(root, name, text):
    assert feature_tests.reviewed(root, set())
    write(root, name, text, append=(root / "product" / name).is_file())
    assert not feature_tests.reviewed(root, set())


@pytest.mark.parametrize("name,old,new", [
    (f"{UNIT}/src/lib.rs", '"law-probe"', '"law_probe"'),
    (f"{KERNEL}/src/lib.rs", '#[cfg(any(test, feature = "count-work"))]\n', ""),
    (f"{KERNEL}/src/lib.rs", "pub fn counted() {}", "pub fn other() {}\npub fn counted() {}"),
], ids=["changed", "removed", "governs another item"])
def test_a_changed_or_removed_mention_repeats_both_suites(root, name, old, new):
    path = root / "product" / name
    assert old in path.read_text()
    path.write_text(path.read_text().replace(old, new, 1))
    assert not feature_tests.reviewed(root, set())


def test_a_new_feature_and_an_updated_record_repeat_both_suites(root):
    manifest = root / "product" / UNIT / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace("law-probe = []\n", "law-probe = []\nsecond = []\n"))
    assert not feature_tests.reviewed(root, set())
    record(root)
    # Why: The change that updates the record is the one whose mentions nobody had reviewed yet.
    assert feature_tests.reviewed(root, set()) and not feature_tests.reviewed(root, {feature_tests.REVIEWED})


def test_a_fault_behind_a_reviewed_mention_is_left_to_the_nightly_run(root):
    """The accepted limit: a test outside the named targets that fails only with the feature on, with no mention changed."""
    write(root, f"{UNIT}/tests/ordinary.rs", '#[test] fn uses() { assert!(probe::helper()); }\n', append=True)
    write(root, f"{UNIT}/src/lib.rs", 'pub fn helper() -> bool { !on() }\n#[cfg(feature = "law-probe")]\nfn on() -> bool {\n    false\n}\n'
                                      '#[cfg(not(feature = "law-probe"))]\nfn on() -> bool {\n    false\n}\n', append=True)
    record(root)
    source = root / "product" / UNIT / "src/lib.rs"
    source.write_text(source.read_text().replace("    false\n", "    true\n", 1))
    assert feature_tests.reviewed(root, {f"product/{UNIT}/src/lib.rs"})
    assert [cargo(root, command).returncode for command in commands(root / "product", once=True)] == [0, 0]
    assert cargo(root, commands(root / "product")[-1]).returncode == 101


def test_the_application_never_turns_a_test_feature_on(tmp_path):
    feature_tests.require_unshipped(ROOT / "product")
    product = tmp_path / "product"
    for name, text in FILES.items():
        write(tmp_path, name, text.replace("[workspace]\n", ""))
    write(tmp_path, "Cargo.toml", '[workspace]\nmembers = ["app", "crates/*"]\nresolver = "2"\n')
    write(tmp_path, "app/src/lib.rs", "")
    consumer = ('[package]\nname = "swbpipe-app"\nversion = "0.0.0"\nedition = "2021"\n[features]\nsmoke = [{}]\n'
                '[dependencies]\nprobe = {{ path = "../crates/case-solving" }}\nkernel = {{ path = "../crates/solver-kernel" }}\n{}')
    for smoke, extra, message in (
            ("", "", None), ("", '[dev-dependencies]\nprobe = { path = "../crates/case-solving", features = ["law-probe"] }\n', None),
            ('"probe/law-probe"', "", "case-solving: the application enables the test feature law-probe"),
            ('"kernel/count-work"', "", "solver-kernel: the application enables the test feature count-work")):
        write(tmp_path, "app/Cargo.toml", consumer.format(smoke, extra))
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
        if message:
            with pytest.raises(ValueError, match=message):
                feature_tests.require_unshipped(product)
        else:
            feature_tests.require_unshipped(product)
    write(tmp_path, "app/Cargo.toml", consumer.format("", "").replace('kernel = { path = "../crates/solver-kernel" }\n', ""))
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    with pytest.raises(ValueError, match="solver-kernel: not found"):
        feature_tests.require_unshipped(product)


def test_only_the_two_suites_are_cut_and_their_targets_exist(root):
    assert feature_tests.SUITES.keys() == {UNIT, KERNEL}
    for unit, names in feature_tests.SUITES.items():
        assert all((ROOT / "product" / unit / "tests" / f"{name}.rs").is_file() for name in names if not name.startswith("--"))
    gated = {path.stem for path in (ROOT / "product" / UNIT).glob("tests/*.rs") if "#![cfg(feature" in path.read_text()}
    assert gated <= set(feature_tests.SUITES[UNIT])
    (root / "product" / UNIT).rename(root / "product/crates/other")
    assert commands(root / "product", "crates/other", once=True)[-1][-2:] == ["--all-features", "--all-targets"]


def test_a_command_for_named_targets_owes_only_their_exclusions():
    product = ROOT / "product"
    argv = ["cargo", "test", "--locked", "-p", "open_pipe_stress_product_physics"]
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
    head, base = subprocess.check_output(["git", "rev-parse", "HEAD", "HEAD^1"], cwd=ROOT, text=True).split()
    monkeypatch.setattr(crate_check.order, "detached", lambda root: frozenset())
    monkeypatch.setattr(crate_check.order, "check", lambda *args: None)
    monkeypatch.setattr(crate_check.rust_inputs, "sources", lambda *args, **options: None)
    monkeypatch.setattr(workspace, "native_graph", lambda *args, **options: {UNIT: set()})
    monkeypatch.setattr(workspace, "stage_window", lambda *args: None)
    monkeypatch.setattr(workspace, "install_window", lambda *args: None)
    monkeypatch.setattr(workspace, "window_graph", lambda stage: {})
    monkeypatch.setattr(workspace, "check", lambda *args, **options: None)
    monkeypatch.setattr(crate_check.change, "plan", lambda *args: selection.Plan({UNIT}, (), False, ()))
    monkeypatch.setattr(crate_check, "tests", lambda *args, once=False: chosen.update(once=once) or [])
    monkeypatch.setattr(crate_check, "assignments", lambda *args: {
        "primary": [], "cases": [crate_check.Command("a", "cargo", (), True)]})
    monkeypatch.setattr(crate_check.Command, "identity", lambda self: ())
    monkeypatch.setattr(crate_check.workspace_outputs, "expected", lambda *args: {"primary": "p", "cases": "c"})
    monkeypatch.setattr(feature_tests, "reviewed", lambda root, changed: chosen["clean"])
    monkeypatch.setattr(feature_tests, "require_unshipped", lambda product: chosen.update(proved=True))

    class Built(Exception):
        pass

    def build(*args, second=False):
        chosen["second"] = second
        raise Built

    monkeypatch.setattr(crate_check, "build_workspace", build)

    def invoke(event, role, clean=True):
        chosen.clear()
        chosen.update(clean=clean, proved=False)
        supplied = "" if event in ("schedule", "workflow_dispatch") else base
        for key, value in {"GITHUB_EVENT_NAME": event, "BASE_SHA": supplied, "GITHUB_OUTPUT": str(tmp_path / "out")}.items():
            monkeypatch.setenv(key, value)
        mode = ["--hosted", role] if role else ["--run"]
        monkeypatch.setattr(sys, "argv", ["crate_check.py", *mode, "--event", event, "--base", supplied, "--head", head])
        with pytest.raises(Built):
            crate_check.main()
        return chosen["once"], chosen["proved"], chosen["second"]

    return invoke


def test_only_a_reviewed_pull_request_runs_once_and_only_the_second_mac_leaves_the_build(hosted):
    for event in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch"):
        short = event == "pull_request"
        for role in ("primary", "cases", None):
            assert hosted(event, role) == (short, short, role == "cases")
            assert hosted(event, role, clean=False) == (False, short, role == "cases")


@pytest.mark.parametrize("second", [False, True])
def test_the_second_mac_still_compiles_the_window(monkeypatch, tmp_path, second):
    ran, inspected = [], []
    monkeypatch.setattr(crate_check.subprocess, "check_output", lambda argv, **options: ran.append(argv[0]) or b"")
    monkeypatch.setattr(crate_check.subprocess, "run", lambda argv, **options: ran.append(argv[0]))
    monkeypatch.setattr(crate_check.rust_inputs, "compiled", lambda *args, **options: inspected.append(args))
    (tmp_path / "build").mkdir()
    crate_check.build_workspace(tmp_path, {"app"}, {}, tmp_path, tmp_path, frozenset(), second=second)
    assert ran == (["node"] if second else ["cargo", "node"]) and len(inspected) == (not second)
