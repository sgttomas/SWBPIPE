"""Prebuilt, profiled and first-stop Rust runs keep the meaning of the whole plan, with real Cargo."""
from pathlib import Path
import subprocess

import pytest

from product.checks import assurance_run, workspace
from product.checks.assurance_run import Commands, Suite

LIB = "pub fn value() -> i32 { 1 }\n"
SLOW = "use std::{thread, time::Duration};\n#[test] fn exact() { thread::sleep(Duration::from_millis(1500)); "


def write(root, files):
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)


@pytest.fixture
def product(tmp_path):
    product = tmp_path / "export" / "product"
    write(product, {
        "Cargo.toml": '[workspace]\nmembers = ["crates/a", "crates/b"]\nresolver = "2"\n',
        "crates/a/Cargo.toml": '[package]\nname = "a"\nversion = "0.0.0"\nedition = "2021"\n',
        "crates/a/src/lib.rs": LIB,
        # The quick target sees only the sign; the slow one pins the value.
        "crates/a/tests/quick.rs": "#[test] fn sign() { assert!(a::value() > 0); }\n",
        "crates/a/tests/slow.rs": SLOW + "assert_eq!(a::value(), 1); }\n",
        "crates/b/Cargo.toml": ('[package]\nname = "b"\nversion = "0.0.0"\nedition = "2021"\n'
                                '[package.metadata.swbpipe]\ntest-optimised = false\n'
                                '[dependencies]\na = { path = "../a" }\n'),
        "crates/b/src/lib.rs": "",
        "crates/b/tests/next.rs": "#[test] fn next() { assert!(a::value() < 100); }\n",
    })
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    return product


class Recorder(Commands):
    def __init__(self, **limits):
        super().__init__(**limits)
        self.calls = []

    def run(self, cwd, argv, **options):
        self.calls.append((list(argv), options.get("limit")))
        return super().run(cwd, argv, **options)


def cargo_runs(commands):
    return [argv for argv, _ in commands.calls if argv[:2] == ["cargo", "test"]]


def test_declared_profile_and_feature_runs(product):
    a = workspace.cargo_tests(product, "crates/a", all_features=True)
    b = workspace.cargo_tests(product, "crates/b", all_features=True)
    assert a == [["cargo", "test", "--locked", "-p", "a", *workspace.CHECKED, *workspace.OPTIMISED]]
    assert b == [["cargo", "test", "--locked", "-p", "b", *workspace.CHECKED]]
    (product / "crates/b/Cargo.toml").write_text(
        (product / "crates/b/Cargo.toml").read_text().replace("= false", '= "false"'))
    with pytest.raises(ValueError, match="unknown package.metadata.swbpipe"):
        workspace.cargo_tests(product, "crates/b", all_features=True)


def test_prebuild_has_its_own_limit_and_inherited_profiles_are_dropped(product, monkeypatch):
    # Why: An inherited override that disabled assertions would otherwise change every optimised run.
    monkeypatch.setenv("CARGO_PROFILE_TEST_DEBUG_ASSERTIONS", "false")
    monkeypatch.setenv("RUSTFLAGS", "-C debug-assertions=off")
    (product / "crates/a/tests/assertions.rs").write_text("#[test] fn on() { assert!(cfg!(debug_assertions)); }\n")
    commands = Recorder(build=170, test=60, mutant=30)
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.run("clean") == [3, 1]
    runs = [(argv, limit) for argv, limit in commands.calls if argv[:2] == ["cargo", "test"]]
    assert [limit for _, limit in runs] == [170, 60, 170, 60]
    assert [argv[-1] == "--no-run" for argv, _ in runs] == [True, False, True, False]


def test_mutant_tries_fast_targets_first_then_the_whole_plan(product, monkeypatch):
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 1.0)
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    suite.run("clean")
    assert suite.timings[("a", "tests/slow.rs")] >= 1.5 > suite.timings[("a", "tests/quick.rs")]
    origin = "product/crates/a/src/lib.rs"
    first = [list(argv) for _, argv in suite.stops(origin)]
    assert first[0][:5] == ["cargo", "test", "--locked", "-p", "a"] and "--lib" in first[0]
    assert "quick" in first[0] and "slow" not in first[0] and first[1][4] == "b"
    lib = product / "crates/a/src/lib.rs"

    # A quick target detects a sign change; nothing else runs.
    lib.write_text(LIB.replace("1 }", "-1 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    assert cargo_runs(commands) == [[*first[0], "--no-run"], first[0]]

    # Only the slow target detects this change: the first stops miss, the whole plan runs.
    lib.write_text(LIB.replace("1 }", "2 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    ran = cargo_runs(commands)
    assert ran[:4] == [[*first[0], "--no-run"], first[0], [*first[1], "--no-run"], first[1]]
    assert ran[4:] == [[*suite.tests[0][1], "--no-run"], suite.tests[0][1]]

    # No target detects this change: every first stop and the whole plan run before a survivor.
    lib.write_text(LIB.replace("1 }", "1 + 0 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is False
    assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == [*first, *(t for _, t in suite.tests)]


def test_mutant_build_failure_is_a_check_failure(product):
    suite = Suite(product, Commands(), True, {"crates/a"}, set())
    suite.run("clean")
    (product / "crates/a/src/lib.rs").write_text("pub fn value() -> i32 { \"1\" }\n")
    with pytest.raises(ValueError, match="Rust mutant build failed"):
        suite.run("mutant", origin="product/crates/a/src/lib.rs")


def test_durations_pair_harnesses_with_their_results():
    stderr = b"     Running unittests src/lib.rs (x)\n     Running tests/q.rs (y)\n   Doc-tests a\n"
    stdout = (b"running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; "
              b"finished in 0.00s\nrunning 1 test\ntest t ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; "
              b"0 measured; 0 filtered out; finished in 2.50s\nrunning 0 tests\ntest result: ok. 0 passed; "
              b"0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n")
    assert assurance_run.verdict.durations(stdout, stderr) == [("src/lib.rs", 0.0), ("tests/q.rs", 2.5)]


def test_target_flags_come_from_cargo_metadata(product):
    commands = Commands()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.targets[("a", "src/lib.rs")] == ["--lib"]
    assert suite.targets[("a", "tests/slow.rs")] == ["--test", "slow"]
    assert Path(product / "crates/b/tests/next.rs").is_file()


def test_workspace_reader_drops_inherited_profiles(product, monkeypatch):
    monkeypatch.setenv("RUSTFLAGS", "-C debug-assertions=off")
    (product / "crates/a/tests/assertions.rs").write_text("#[test] fn on() { assert!(cfg!(debug_assertions)); }\n")
    for argv in workspace.cargo_tests(product, "crates/a", all_features=False):
        assurance_run.verdict.run(argv, product, "cargo")


def test_first_stop_caps_each_unit_in_total(product, monkeypatch):
    suite = Suite(product, Commands(), True, {"crates/a"}, set())
    suite.timings = {("a", "src/lib.rs"): 0.0, ("a", "tests/quick.rs"): 6.0, ("a", "tests/slow.rs"): 9.0,
                     ("b", "tests/next.rs"): 25.0}
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 10.0)
    # Each of quick and slow fits alone; together they exceed the cap, so only the quicker runs. b has none.
    [(_, argv)] = suite.stops("product/crates/a/src/lib.rs")
    assert argv[-3:] == ["--lib", "--test", "quick"] and "slow" not in argv
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 15.0)
    [(_, argv)] = suite.stops("product/crates/a/src/lib.rs")
    assert argv[-5:] == ["--lib", "--test", "quick", "--test", "slow"]
