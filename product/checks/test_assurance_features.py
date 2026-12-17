"""Check whole Cargo targets that detect a fault only with all features enabled."""
import json
from types import SimpleNamespace

import pytest

from product.checks import inherited
from product.checks.assurance_run import Suite
from product.checks.test_assurance_throughput import Recorder, cargo_runs, product, write


ORIGIN = "product/crates/b/src/lib.rs"
ENTRY = "product/crates/b/tests/next.rs"
SOURCE = """pub fn value() -> i32 { 1 }
#[test] #[cfg(feature="desktop")]
fn reader() { assert_ne!(value(), 3); }
"""


def feature_suite(product, *, changed=(ORIGIN, ENTRY)):
    with (product / "crates/b/Cargo.toml").open("a") as manifest:
        manifest.write('\n[features]\ndesktop = []\n')
    write(product, {
        "crates/b/src/lib.rs": SOURCE,
        "crates/b/tests/next.rs": """
#[test] fn positive() { assert!(b::value() > 0); }
#[test] #[cfg(feature="desktop")]
fn start() { assert_ne!(b::value(), 2); }
""",
    })
    suite = Suite(product, Recorder(), True, {"crates/b"}, set(), changed_paths=changed)
    assert suite.run("clean") == [1, 3]
    suite.commands.calls.clear()
    return suite


def test_a_feature_failure_changes_only_the_next_search_in_the_same_source(product):
    suite = feature_suite(product)
    ordinary, full = [cmd for _, cmd in suite.tests]
    launch = [*ordinary, "--all-features", "--test", "next"]
    unit = [*ordinary, "--all-features", "--lib"]
    default = [*ordinary, "--test", "next"]
    suite.prepare_mutations()
    controls = cargo_runs(suite.commands)
    assert len(controls) == 4
    for cmd in (unit, launch):
        assert controls.count(cmd) == controls.count([*cmd, "--no-run"]) == 1
    assert suite.run("instrumented") == [1, 3]

    def change(value, expected, *, origin=ORIGIN, detected=True):
        write(product, {"crates/b/src/lib.rs": SOURCE.replace("{ 1 }", "{ " + value + " }")})
        suite.commands.calls.clear()
        assert suite.run("mutant", origin=origin) is detected
        assert cargo_runs(suite.commands) == [run for cmd in expected for run in ([*cmd, "--no-run"], cmd)]

    change("2", [default, full])
    change("2", [default, full], origin="product/crates/b/src/other.rs")
    change("2", [default, launch])
    change("3", [default, launch, full])
    change("3", [default, unit])
    change("-1", [default])
    change("2", [default, full])
    change("1 + 0", [default, launch, full, ordinary], detected=False)
    change("1 + 0", [default, full, ordinary], detected=False)
    assert [cmd for _, cmd in suite.tests] == [ordinary, full]


def test_no_unchecked_target_runs_first(product):
    manifest = product / "crates/b/Cargo.toml"
    manifest.write_text(manifest.read_text().replace("test-optimised = false", "test-optimised = true"))
    suite = feature_suite(product, changed=(ORIGIN,))
    suite.prepare_mutations()
    ordinary, full = [cmd for _, cmd in suite.tests]
    assert "profile.test.opt-level=2" in ordinary
    assert [cmd for cmd in cargo_runs(suite.commands) if "--no-run" not in cmd] == [
        [*ordinary, "--all-features", "--lib"]]
    write(product, {"crates/b/src/lib.rs": SOURCE.replace("{ 1 }", "{ 2 }")})
    for _ in range(2):
        suite.commands.calls.clear()
        assert suite.run("mutant", origin=ORIGIN)
        assert [cmd for cmd in cargo_runs(suite.commands) if "--no-run" not in cmd] == [
            [*ordinary, "--test", "next"], full]


def test_default_detection_precedes_a_feature_target_that_would_hang(product):
    manifest = product / "crates/b/Cargo.toml"
    # Why: The feature target detects the first change but cannot finish on the second one.
    lib = """pub fn value() -> i32 { 1 }
#[test] #[cfg(feature="desktop")]
fn reader() {
    assert_ne!(value(), 3);
    if value() == 2 { std::thread::sleep(std::time::Duration::from_secs(30)); }
}
"""
    write(product, {
        "crates/b/Cargo.toml": manifest.read_text() + '\n[features]\ndesktop = []\n',
        "crates/b/src/lib.rs": lib,
        "crates/b/tests/next.rs": "#[test] fn catches_second() { assert_ne!(b::value(), 2); }\n",
    })
    suite = Suite(product, Recorder(mutant=12), True, {"crates/b"}, set(), changed_paths={ORIGIN, ENTRY})
    assert suite.run("clean") == [1, 2]
    suite.prepare_mutations()
    write(product, {"crates/b/src/lib.rs": lib.replace("{ 1 }", "{ 3 }")})
    assert suite.run("mutant", origin=ORIGIN)
    assert suite.feature_detectors[ORIGIN][-2:] == ["--all-features", "--lib"]
    write(product, {"crates/b/src/lib.rs": lib.replace("{ 1 }", "{ 2 }")})
    suite.commands.calls.clear()
    assert suite.run("mutant", origin=ORIGIN)
    assert not suite.feature_detectors
    default = [*suite.defaults["crates/b"], "--test", "next"]
    assert cargo_runs(suite.commands) == [[*default, "--no-run"], default]


def test_timeout_in_a_remembered_integration_test_cannot_earn_a_library_detection(product):
    manifest = product / "crates/b/Cargo.toml"
    write(product, {
        "crates/b/Cargo.toml": manifest.read_text() + '\n[features]\ndesktop = []\n',
        "crates/b/src/lib.rs": SOURCE,
        "crates/b/tests/next.rs": """
#[test] fn basic() { assert!(b::value() > 0); }
#[test] #[cfg(feature="desktop")]
fn previous() {
    assert_ne!(b::value(), 2);
    if b::value() == 3 { std::thread::sleep(std::time::Duration::from_secs(30)); }
}
""",
    })
    suite = Suite(product, Recorder(mutant=12), True, {"crates/b"}, set(), changed_paths={ORIGIN, ENTRY})
    assert suite.run("clean") == [1, 3]
    suite.prepare_mutations()
    lib = product.parent / ORIGIN
    lib.write_text(SOURCE.replace("{ 1 }", "{ 2 }"))
    assert suite.run("mutant", origin=ORIGIN)
    assert suite.feature_detectors[ORIGIN][-3:] == ["--all-features", "--test", "next"]
    lib.write_text(SOURCE.replace("{ 1 }", "{ 3 }"))
    suite.commands.calls.clear()
    with pytest.raises(ValueError, match="--all-features --test next timed out"):
        suite.run("mutant", origin=ORIGIN)
    assert not suite.feature_detectors
    assert not any("--all-targets" in cmd for cmd in cargo_runs(suite.commands))
    # Why: The separate control can detect this fault. It cannot excuse a timed-out command in the actual search.
    assert suite.execute(product, suite.tests[1][1], "mutant")


def test_a_reader_outside_the_mutated_package_cannot_supply_a_feature_shortcut(product):
    manifest = product / "crates/b/Cargo.toml"
    write(product, {
        "crates/b/Cargo.toml": manifest.read_text() + '\n[features]\ndesktop = []\n',
        "crates/a/tests/slow.rs": "#[test] fn basic() { assert_ne!(a::value(), 0); }\n",
        "crates/b/tests/next.rs": """
#[test] fn positive() { assert!(a::value() > 0); }
#[test] #[cfg(feature="desktop")]
fn consumer() { assert_ne!(a::value(), 2); }
""",
    })
    origin = "product/crates/a/src/lib.rs"
    for changed in ({"crates/a"}, {"crates/a", "crates/b"}):
        write(product, {"crates/a/src/lib.rs": "pub fn value() -> i32 { 1 }\n"})
        suite = Suite(product, Recorder(), True, changed, set(), changed_paths={origin, ENTRY})
        assert suite.run("clean") == [2, 1, 2]
        suite.prepare_mutations()
        assert bool(suite.feature_targets) == ("crates/b" in changed)
        write(product, {"crates/a/src/lib.rs": "pub fn value() -> i32 { 2 }\n"})
        assert suite.run("mutant", origin=origin)
        assert not suite.feature_detectors


def test_feature_target_must_match_the_enabled_population_before_mutation(product):
    suite = feature_suite(product)
    write(product, {"crates/b/tests/next.rs": "#[test] fn positive() { assert!(b::value() > 0); }\n"})
    with pytest.raises(ValueError, match="changed test population"):
        suite.prepare_mutations()


def test_a_wrong_target_with_the_right_count_disqualifies_the_whole_set(product, monkeypatch):
    suite = Suite(product, Recorder(), True, {"crates/b"}, set(), changed_paths={ORIGIN, ENTRY})
    suite.feature_runs["b"] = [("src/lib.rs", 1, 2), ("tests/next.rs", 2, 1)]
    commands = []

    def control(cwd, cmd, mode, *, complete):
        commands.append(cmd[-1])
        row = ("src/lib.rs", 1, 2) if cmd[-1] == "--lib" else ("tests/other.rs", 2, 1)
        return SimpleNamespace(harnesses=[row]), 0.01

    monkeypatch.setattr(suite, "execute", control)
    with pytest.raises(ValueError, match="changed test population.*tests/next.rs"):
        suite.prepare_feature_targets()
    assert commands == ["--lib", "next"]
    assert not suite.feature_targets


def test_feature_controls_check_the_target_and_its_ignored_tests(product):
    registry = [{"package": "b", "target": "tests/next.rs", "test": "manual", "reason": "by request",
                 "file": ENTRY, "from": "core/b/tests/next.rs"}]
    suite = feature_suite(product)
    target = product.parent / ENTRY
    write(product, {inherited.REGISTRY: json.dumps(registry)})
    with target.open("a") as tests:
        tests.write('#[test] #[ignore = "by request"] fn manual() {}\n')
    assert suite.run("clean") == [1, 3]
    suite.prepare_mutations()
    assert suite.excluded == {("b", "tests/next.rs", "manual")}
    lib = product.parent / ORIGIN
    lib.write_text(SOURCE.replace("{ 1 }", "{ 3 }"))
    assert suite.run("mutant", origin=ORIGIN)
    control = [*suite.defaults["crates/b"], "--all-features", "--lib"]
    assert suite.feature_detectors[ORIGIN] == control
    # Why: Only the full command owes the exclusion from the sibling target.
    lib.write_text(SOURCE.replace("{ 1 }", "{ 1 + 0 }"))
    suite.commands.calls.clear()
    assert not suite.run("mutant", origin=ORIGIN)
    assert control in cargo_runs(suite.commands)
    lib.write_text(SOURCE)
    target.write_text(target.read_text().replace("by request", "renamed"))
    with pytest.raises(ValueError, match="unsuccessful Cargo test"):
        suite.prepare_mutations()


def test_a_feature_only_detector_cannot_hide_a_build_failure_or_host_pressure(product):
    suite = feature_suite(product)
    suite.prepare_mutations()
    lib = product.parent / ORIGIN
    lib.write_text(SOURCE.replace("{ 1 }", "{ 3 }"))
    assert suite.run("mutant", origin=ORIGIN)
    assert ORIGIN in suite.feature_detectors
    lib.write_text(SOURCE.replace("assert_ne!(value(), 3)", 'panic!("Memory unavailable: PressureElevated")'))
    with pytest.raises(ValueError, match="memory pressure"):
        suite.run("mutant", origin=ORIGIN)
    assert not suite.feature_detectors
    lib.write_text(SOURCE.replace("{ 1 }", "{ 3 }"))
    assert suite.run("mutant", origin=ORIGIN)
    lib.write_text(SOURCE.replace("assert_ne!(value(), 3)", "missing_function()"))
    with pytest.raises(ValueError, match="Rust mutant build failed"):
        suite.run("mutant", origin=ORIGIN)
    assert not suite.feature_detectors


@pytest.mark.parametrize("limit,elapsed,expected", [
    (60, 20.00, True), (60, 20.01, False), (12, 6.00, True), (12, 6.01, False),
])
def test_feature_controls_keep_their_own_time_bound(product, monkeypatch, limit, elapsed, expected):
    suite = Suite(product, Recorder(mutant=limit), True, {"crates/b"}, set(), changed_paths={ORIGIN, ENTRY})
    suite.feature_runs["b"] = [("src/lib.rs", 0.1, 1)]
    calls = []

    def control(cwd, cmd, mode, *, complete):
        calls.append((cwd, cmd, mode, complete))
        return SimpleNamespace(harnesses=[("src/lib.rs", 0.1, 1)]), elapsed

    monkeypatch.setattr(suite, "execute", control)
    suite.prepare_feature_targets()
    command = [*suite.defaults["crates/b"], "--all-features", "--lib"]
    assert calls == [(product, command, "feature control", False)]
    assert suite.feature_targets == ({("b", "src/lib.rs"): command} if expected else {})


@pytest.mark.parametrize("limit,first,second,targets", [
    (60, 6, 14, ["next", "--lib"]), (60, 6, 14.01, ["next"]), (60, 21, 22, []),
    (12, 6, 7, ["next"]), (12, 6.01, 7, []),
])
def test_only_quick_proven_library_and_changed_integration_targets_qualify(
        product, monkeypatch, limit, first, second, targets):
    paths = {ENTRY, "product/crates/b/tests/binary.rs"}
    suite = Suite(product, Recorder(mutant=limit), True, {"crates/b"}, set(), changed_paths=paths)
    suite.feature_runs["b"] = [("src/lib.rs", second, 3), ("tests/next.rs", first, 1),
                               ("missing", 1, 1), ("tests/binary.rs", 1, 1), ("tests/empty.rs", 1, 0)]
    suite.targets["b", "tests/binary.rs"] = ["--bin", "other"]
    suite.targets["b", "tests/empty.rs"] = ["--lib"]
    checked = []

    def control(cwd, cmd, mode, *, complete):
        checked.append(cmd[-1])
        row = ("src/lib.rs", second, 3) if cmd[-1] == "--lib" else ("tests/next.rs", first, 1)
        return SimpleNamespace(harnesses=[row]), 0.01

    monkeypatch.setattr(suite, "execute", control)
    suite.prepare_feature_targets()
    assert checked == targets
