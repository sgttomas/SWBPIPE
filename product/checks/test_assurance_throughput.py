"""Test timing, profiles and first stops, including whole-plan fallbacks with real Cargo."""
import json
from pathlib import Path
import subprocess
from types import SimpleNamespace

import pytest

from product.checks import assurance_run, inherited, workspace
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
    assert b == [["cargo", "test", "--locked", "-p", "b", *workspace.CHECKED, *workspace.ORDINARY]]
    (product / "crates/b/Cargo.toml").write_text(
        (product / "crates/b/Cargo.toml").read_text().replace("= false", '= "false"'))
    with pytest.raises(ValueError, match="unknown package.metadata.swbpipe"):
        workspace.cargo_tests(product, "crates/b", all_features=True)


ASSERTIONS = ("#[test] fn on() { assert!(cfg!(debug_assertions)); assert!(!cfg!(inherited_flag)); }\n"
              "#[test] #[should_panic] fn overflow() { let _ = std::hint::black_box(i32::MAX) + 1; }\n"
              "/// ```\n/// assert!(!cfg!(inherited_flag));\n/// ```\npub fn documented() {}\n")


def host():
    return next(line.split()[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
                if line.startswith("host:"))


def inherit_overrides(product, monkeypatch):
    """Every inherited way to turn assertions off, add a flag or wrap the compiler, from environment and config."""
    triple = host().upper().replace("-", "_")
    for key, value in {"CARGO_PROFILE_TEST_DEBUG_ASSERTIONS": "false", "RUSTFLAGS": "--cfg inherited_flag",
                       f"CARGO_TARGET_{triple}_RUSTFLAGS": "-C debug-assertions=off -C overflow-checks=off",
                       "RUSTDOCFLAGS": "--cfg inherited_flag", "CARGO_BUILD_RUSTDOCFLAGS": "--cfg inherited_flag",
                       "RUSTC_WRAPPER": "/usr/bin/false", "RUSTC_WORKSPACE_WRAPPER": "/usr/bin/false"}.items():
        monkeypatch.setenv(key, value)
    write(product.parent, {".cargo/config.toml": '[build]\nrustflags = ["-C", "overflow-checks=off"]\n'
                                                   '[profile.test.package.b]\noverflow-checks = false\ndebug = 2\n'
                                                   'opt-level = 3\n'})
    with (product / "Cargo.toml").open("a") as manifest:
        manifest.write("[profile.test.package.a]\ndebug-assertions = false\noverflow-checks = false\nopt-level = 3\n"
                       "debug = 2\n")
    write(product, {".cargo/config.toml": (
        '[build]\nrustflags = ["--cfg", "inherited_flag"]\nrustdocflags = ["--cfg", "inherited_flag"]\n'
        'rustc-wrapper = "/usr/bin/false"\nrustc-workspace-wrapper = "/usr/bin/false"\n'
        f'[target.{host()}]\nrustflags = ["-C", "debug-assertions=off"]\n'
        '[profile.test]\nopt-level = 3\ndebug-assertions = false\noverflow-checks = false\n')})
    write(product, {"crates/a/src/lib.rs": LIB + ASSERTIONS, "crates/b/src/lib.rs": ASSERTIONS})


def test_prebuild_has_its_own_limit_and_inherited_overrides_are_dropped(product, monkeypatch):
    inherit_overrides(product, monkeypatch)
    commands = Recorder(build=170, test=60, mutant=30)
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.run("clean") == [5, 4]
    assert {limit for argv, limit in commands.calls if argv[:2] != ["cargo", "test"]} == {170}
    runs = [(argv, limit) for argv, limit in commands.calls if argv[:2] == ["cargo", "test"]]
    assert [limit for _, limit in runs] == [170, 60, 170, 60]
    assert [argv[-1] == "--no-run" for argv, _ in runs] == [True, False, True, False]


def test_workspace_reader_drops_inherited_overrides(product, monkeypatch):
    inherit_overrides(product, monkeypatch)
    for unit in ("crates/a", "crates/b"):
        for argv in workspace.cargo_tests(product, unit, all_features=False):
            assurance_run.verdict.run(argv, product, "cargo")


def test_mutant_tries_fast_targets_first_then_the_whole_plan(product, monkeypatch):
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 1.0)
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    suite.run("clean")
    assert suite.timings[("a", "tests/slow.rs")][0] >= 1.5 > suite.timings[("a", "tests/quick.rs")][0]
    assert suite.timings[("a", "src/lib.rs")][1] == 0
    origin = "product/crates/a/src/lib.rs"
    first = [list(argv) for _, argv in suite.stops(origin)]
    assert first[0][:5] == ["cargo", "test", "--locked", "-p", "a"] and first[0][-2:] == ["--test", "quick"]
    assert "--lib" not in first[0] and "slow" not in first[0] and first[1][4] == "b"
    lib = product / "crates/a/src/lib.rs"

    lib.write_text(LIB.replace("1 }", "-1 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    assert cargo_runs(commands) == [[*first[0], "--no-run"], first[0]]

    lib.write_text(LIB.replace("1 }", "2 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    ran = cargo_runs(commands)
    assert ran[:4] == [[*first[0], "--no-run"], first[0], [*first[1], "--no-run"], first[1]]
    assert ran[4:] == [[*suite.tests[0][1], "--no-run"], suite.tests[0][1]]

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


def test_outcome_pairs_harnesses_with_their_results():
    stderr = b"     Running unittests src/lib.rs (x)\n     Running tests/q.rs (y)\n   Doc-tests a\n"
    stdout = (b"running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; "
              b"finished in 0.00s\nrunning 1 test\ntest t ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; "
              b"0 measured; 0 filtered out; finished in 2.50s\nrunning 0 tests\ntest result: ok. 0 passed; "
              b"0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n")
    result = subprocess.CompletedProcess([], 0, stdout, stderr)
    assert assurance_run.outcome(result).harnesses == [("src/lib.rs", 0.0, 0), ("tests/q.rs", 2.5, 1)]


def test_target_flags_come_from_cargo_metadata(product):
    commands = Commands()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.targets[("a", "src/lib.rs")] == ["--lib"]
    assert suite.targets[("a", "tests/slow.rs")] == ["--test", "slow"]
    assert Path(product / "crates/b/tests/next.rs").is_file()


def test_first_stop_caps_each_unit_in_total(product, monkeypatch):
    suite = Suite(product, Commands(), True, {"crates/a"}, set())
    suite.timings = {("a", "src/lib.rs"): (0.0, 3), ("a", "tests/quick.rs"): (6.0, 1), ("a", "tests/slow.rs"): (9.0, 1),
                     ("b", "tests/next.rs"): (25.0, 1)}
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 10.0)
    [(_, argv)] = suite.stops("product/crates/a/src/lib.rs")
    assert argv[-3:] == ["--lib", "--test", "quick"] and "slow" not in argv
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 15.0)
    [(_, argv)] = suite.stops("product/crates/a/src/lib.rs")
    assert argv[-5:] == ["--lib", "--test", "quick", "--test", "slow"]


def test_a_target_that_passed_nothing_is_never_a_first_stop(tmp_path, monkeypatch):
    product = tmp_path / "export" / "product"
    write(product, {"Cargo.toml": '[workspace]\nmembers = ["crates/a"]\nresolver = "2"\n',
                    "crates/a/Cargo.toml": '[package]\nname = "a"\nversion = "0.0.0"\nedition = "2021"\n',
                    "crates/a/src/lib.rs": LIB,
                    "crates/a/tests/slow.rs": SLOW.replace("1500", "1200") + "assert_eq!(a::value(), 1); }\n"})
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 1.0)
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.run("clean") == [1]
    assert list(suite.stops("product/crates/a/src/lib.rs")) == []
    (product / "crates/a/src/lib.rs").write_text(LIB.replace("1 }", "2 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin="product/crates/a/src/lib.rs") is True
    assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == [suite.tests[0][1]]


def test_every_command_takes_its_declared_limit(tmp_path):
    with pytest.raises(ValueError, match="timed out after 0.5s"):
        Commands(test=0.5).run(tmp_path, ["sleep", "3"])
    with pytest.raises(ValueError, match="timed out after 0.4s"):
        Commands(build=0.4).require(tmp_path, ["sleep", "3"])

    class Fake(Commands):
        def __init__(self):
            super().__init__(build=170, test=60, mutant=30)
            self.limits = []

        def run(self, cwd, argv, **options):
            self.limits.append(options.get("limit"))
            return subprocess.CompletedProcess(argv, 0, b"", b"")

    suite = Suite.__new__(Suite)
    suite.commands, suite.product, suite.tsc, suite.units = Fake(), tmp_path, ["node", "tsc"], ["window/a"]
    suite.build("clean")
    assert suite.commands.limits == [170]


def test_each_command_compiles_at_its_declared_level_over_any_override(product, monkeypatch):
    inherit_overrides(product, monkeypatch)
    for unit, level in (("crates/a", "2"), ("crates/b", "0")):
        [argv] = workspace.cargo_tests(product, unit, all_features=False)
        env = assurance_run.verdict.isolate_cargo(dict(__import__("os").environ), argv)
        log = subprocess.run([*argv, "--no-run", "-v"], cwd=product, env=env, capture_output=True, text=True).stderr
        crate = unit.rsplit("/", 1)[-1]
        [line] = [line for line in log.splitlines() if f"--crate-name {crate} " in line and "--test" in line]
        assert "-C debuginfo=2" in line
        assert line.rstrip("`").endswith(f"-Cdebug-assertions=on -Coverflow-checks=on -Cdebuginfo=0 -Copt-level={level}")
    assert assurance_run.verdict.isolate_cargo({}, ["node", Path("helper.mjs")])["CARGO_ENCODED_RUSTFLAGS"] == (
        "-Cdebug-assertions=on\x1f-Coverflow-checks=on\x1f-Cdebuginfo=0")
    with pytest.raises(ValueError, match="ambiguous"):
        assurance_run.verdict.isolate_cargo({}, [Path("cargo"), "--config", "profile.test.opt-level=2",
                                                 "profile.test.opt-level=0"])


@pytest.mark.parametrize("metadata", ["[package.metadata]\nswbpipe = 1\n", "[package]\nmetadata = 1\n"])
def test_malformed_metadata_is_a_named_failure(product, metadata):
    manifest = product / "crates/a/Cargo.toml"
    text = manifest.read_text()
    manifest.write_text(text.replace('edition = "2021"\n', 'edition = "2021"\nmetadata = 1\n')
                        if metadata.startswith("[package]") else text + metadata)
    with pytest.raises(ValueError, match="unknown package.metadata.swbpipe"):
        workspace.cargo_tests(product, "crates/a", all_features=False)


def test_a_mutant_must_be_able_to_finish_every_command(product):
    suite = Suite(product, Commands(mutant=10), True, {"crates/a"}, set())
    suite.durations = {"cargo test -p a": 4.0}
    suite.require_margin()
    suite.durations["cargo test -p b"] = 6.0
    with pytest.raises(ValueError, match="cargo test -p b: an unmodified run of 6s leaves no margin"):
        suite.require_margin()


def test_same_node_command_in_two_units_keeps_both_times(tmp_path, monkeypatch):
    suite = Suite.__new__(Suite)
    suite.commands, suite.product, suite.kind = Commands(mutant=10), tmp_path, "node"
    suite.native, suite.durations = False, {}
    clock = iter((0.0, 6.0, 6.0, 6.2))
    monkeypatch.setattr(assurance_run, "time", SimpleNamespace(monotonic=clock.__next__))
    monkeypatch.setattr(suite.commands, "run", lambda cwd, argv, limit: subprocess.run(
        argv, cwd=cwd, capture_output=True, check=True))
    command = ["node", "--no-experimental-strip-types", "--test"]
    for name in ("window/a", "window/b"):
        unit = tmp_path / name
        write(unit, {"unit.test.mjs": 'import { test } from "node:test"; test("ran", () => {});\n'})
        assert suite.execute(unit, command, "clean") == 1
    with pytest.raises(ValueError, match="window/a.*unmodified run of 6s"):
        suite.require_margin()


def test_whole_plan_detects_mutation_before_later_inherited_exclusion(product):
    lib = product / "crates/b/src/lib.rs"
    check = "#[test] fn exact() { assert_eq!(value(), 1); }\n"
    registry = [{"package": "b", "target": "tests/next.rs", "test": "later", "reason": "on request",
                 "file": "product/crates/b/tests/next.rs", "from": "core/b/tests/next.rs"}]
    write(product, {"crates/b/src/lib.rs": LIB + check, inherited.REGISTRY: json.dumps(registry),
                    "crates/b/tests/next.rs": '#[test] fn positive() { assert!(b::value() > 0); }\n'
                                              '#[test] #[ignore = "on request"] fn later() {}\n'})
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/b"}, set())
    assert suite.run("clean") == [2]
    assert suite.excluded == {("b", "tests/next.rs", "later")}
    suite.timings["b", "src/lib.rs"] = (assurance_run.FIRST_STOP + 1, 1)
    origin = "product/crates/b/src/lib.rs"
    [(_, first)] = suite.stops(origin)
    assert first[-2:] == ["--test", "next"]
    lib.write_text(LIB.replace("1 }", "2 }") + check)
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == [first, suite.tests[0][1]]


def test_two_units_with_no_quick_tests_in_the_consumer_fall_back_to_the_whole_plan(tmp_path, monkeypatch):
    product = tmp_path / "export" / "product"
    write(product, {"Cargo.toml": '[workspace]\nmembers = ["crates/a", "crates/b"]\nresolver = "2"\n',
                    "crates/a/Cargo.toml": '[package]\nname = "a"\nversion = "0.0.0"\nedition = "2021"\n',
                    "crates/a/src/lib.rs": LIB,
                    "crates/a/tests/quick.rs": "#[test] fn sign() { assert!(a::value() > 0); }\n",
                    "crates/b/Cargo.toml": ('[package]\nname = "b"\nversion = "0.0.0"\nedition = "2021"\n'
                                            '[dependencies]\na = { path = "../a" }\n'),
                    "crates/b/src/lib.rs": "",
                    "crates/b/tests/slow.rs": SLOW.replace("1500", "1200") + "assert_eq!(a::value(), 1); }\n"})
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 1.0)
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set())
    assert suite.run("clean") == [1, 1]
    origin, lib = "product/crates/a/src/lib.rs", product / "crates/a/src/lib.rs"
    [(_, first)] = suite.stops(origin)
    assert first[4] == "a" and first[-2:] == ["--test", "quick"] and "--lib" not in first
    plan = [test for _, test in suite.tests]
    for value, detected, ran in (("-1", True, [first]), ("2", True, [first, *plan]), ("1 + 0", False, [first, *plan])):
        lib.write_text(LIB.replace("1 }", value + " }"))
        commands.calls.clear()
        assert suite.run("mutant", origin=origin) is detected
        assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == ran


def test_changed_integration_tests_run_before_rebuilding_unrelated_quick_targets(product):
    commands = Recorder()
    # Why: Running a quick test can still require rebuilding and linking every test binary in the package.
    irrelevant = [f"old{i}" for i in range(8)]
    write(product, {f"crates/a/tests/{name}.rs": "#[test] fn earlier() { assert!(a::value() < 10); }\n"
                    for name in irrelevant})
    changed = {"product/crates/a/tests/quick.rs", "product/crates/b/tests/next.rs"}
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths=changed)
    clean = suite.run("clean")
    assert clean == [10, 1]
    assert suite.run("instrumented") == clean
    origin = "product/crates/a/src/lib.rs"
    starts = [list(argv) for _, argv in suite.stops(origin)]
    assert starts[0] == [*suite.defaults["crates/a"], "--test", "quick"]
    assert starts[1] == [*suite.defaults["crates/b"], "--test", "next"]
    assert len(starts) == 3 and set(starts[2]) >= {*irrelevant, "slow"}
    assert "quick" not in starts[2]
    lib = product / "crates/a/src/lib.rs"
    for replacement, expected in [("-1", 1), ("100", 2), ("10", 3), ("2", 3)]:
        lib.write_text(LIB.replace("1 }", replacement + " }"))
        commands.calls.clear()
        assert suite.run("mutant", origin=origin) is True
        assert cargo_runs(commands) == [cmd for target in starts[:expected] for cmd in [[*target, "--no-run"], target]]
    lib.write_text(LIB.replace("1 }", "1 + 0 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is False
    assert [cmd for cmd in cargo_runs(commands) if cmd[-1] != "--no-run"] == [
        *starts, *(test for _, test in suite.tests)]


def test_changed_targets_share_the_clean_time_bound_and_use_the_exact_cargo_source(product, monkeypatch):
    write(product, {
        "crates/a/Cargo.toml": ('[package]\nname = "a"\nversion = "0.0.0"\nedition = "2021"\n'
                                '[[test]]\nname = "entry"\npath = "trials/special.rs"\n'),
        "crates/a/trials/special.rs": "#[test] fn another() {}\n",
    })
    changes = {"product/crates/a/trials/special.rs", "product/crates/a/tests/slow.rs",
               "product/crates/b/tests/quick.rs", "product/crates/a/src/lib.rs"}
    suite = Suite(product, Commands(), True, {"crates/a"}, set(), changed_paths=changes)
    suite.timings = {("a", "src/lib.rs"): (1., 2), ("a", "tests/quick.rs"): (1., 1),
                     ("a", "tests/slow.rs"): (0., 0), ("a", "trials/special.rs"): (2., 1)}
    origin = "product/crates/a/src/lib.rs"
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 4.)
    assert [cmd[len(suite.defaults["crates/a"]):] for _, cmd in suite.stops(origin)] == [
        ["--test", "entry"], ["--lib", "--test", "quick"]]
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 2.)
    assert [cmd[len(suite.defaults["crates/a"]):] for _, cmd in suite.stops(origin)] == [
        ["--lib", "--test", "quick"]]


@pytest.mark.parametrize("changed_quick", [True, False])
def test_a_remembered_target_cannot_displace_a_quicker_test(product, monkeypatch, changed_quick):
    write(product, {"crates/a/tests/slow.rs": SLOW + "while a::value() == 0 {} assert_eq!(a::value(), 1); }\n"})
    commands = Recorder(mutant=5)
    changed = {"product/crates/a/tests/slow.rs"}
    if changed_quick:
        changed.add("product/crates/a/tests/quick.rs")
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths=changed)
    suite.run("clean")
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 2.)
    suite.timings["a", "tests/quick.rs"] = (1., 1)
    suite.timings["a", "tests/slow.rs"] = (1.5, 1)
    source = "product/crates/a/src/lib.rs"
    library = product / "crates/a/src/lib.rs"
    library.write_text(LIB.replace("1 }", "2 }"))
    assert suite.run("mutant", origin=source) is True
    assert suite.detectors[source, "a"] == "tests/slow.rs"
    commands.calls.clear()
    library.write_text(LIB.replace("1 }", "0 }"))
    assert suite.run("mutant", origin=source) is True
    quick = [*suite.defaults["crates/a"], "--test", "quick"]
    assert cargo_runs(commands) == [[*quick, "--no-run"], quick]
    assert suite.detectors[source, "a"] == "tests/slow.rs"


def test_a_regression_outside_the_quick_group_can_precede_the_full_plan(product, monkeypatch):
    changed = {"product/crates/a/tests/slow.rs"}
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths=changed)
    suite.run("clean")
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 2.)
    suite.timings["a", "tests/quick.rs"] = (1., 1)
    suite.timings["a", "tests/slow.rs"] = (1.5, 1)
    source = "product/crates/a/src/lib.rs"
    initial = [argv for _, argv in suite.stops(source)]
    assert initial[0][-2:] == ["--test", "quick"]
    assert all("slow" not in argv for argv in initial)
    library = product / "crates/a/src/lib.rs"
    library.write_text(LIB.replace("1 }", "2 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=source) is True
    assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == [*initial, suite.tests[0][1]]

    library.write_text(LIB.replace("1 }", "3 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=source) is True
    only = [*suite.defaults["crates/a"], "--test", "slow"]
    assert cargo_runs(commands) == [cmd for target in [*initial, only] for cmd in [[*target, "--no-run"], target]]
    assert [argv for _, argv in suite.stops(source)] == [*initial, only]
    assert [argv for _, argv in suite.stops("product/crates/a/src/other.rs")] == initial
    # Why: A prior failure can reorder work but can never be evidence for the current edit.
    library.write_text(LIB.replace("1 }", "1 + 0 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=source) is False
    actual = [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"]
    assert actual == [*initial, only, *(cmd for _, cmd in suite.tests)]
    for timing in [(2.1, 1), (1., 0)]:
        suite.timings["a", "tests/slow.rs"] = timing
        assert [argv for _, argv in suite.stops(source)] == initial


def test_only_a_valid_cargo_failure_can_identify_the_next_harness():
    out = (b"running 1 test\ntest first ... ok\n"
           b"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n"
           b"running 1 test\ntest second ... FAILED\n"
           b"test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n")
    err = b"     Running tests/first.rs (one)\n"
    previous = []

    def detect(output, final):
        result = subprocess.CompletedProcess([], 101, output, err + final)
        return assurance_run.killed(result, "cargo", on_failure=previous.append)

    with pytest.raises(ValueError, match="no valid test outcome"):
        detect(out.replace(b"1 failed", b"2 failed"), b"     Running tests/second.rs (two)\n")
    assert detect(out, b"   Doc-tests example\n")
    assert previous == []
    assert detect(out, b"     Running tests/second.rs (two)\n")
    assert previous == ["tests/second.rs"]


def test_an_unchanged_detector_cannot_replace_a_prior_changed_regression(product, monkeypatch):
    write(product, {"crates/a/tests/slow.rs": "#[test] fn exact() { assert_ne!(a::value(), 2); }\n"})
    commands = Recorder()
    source = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(),
                  changed_paths={"product/crates/a/tests/slow.rs"})
    suite.run("clean")
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 2.)
    suite.timings["a", "tests/quick.rs"] = (1., 1)
    suite.timings["a", "tests/slow.rs"] = (1.5, 1)
    initial = [argv for _, argv in suite.stops(source)]
    for value in ["2", "-1", "2"]:
        (product / "crates/a/src/lib.rs").write_text(LIB.replace("1 }", value + " }"))
        commands.calls.clear()
        assert suite.run("mutant", origin=source) is True
        assert suite.detectors[source, "a"] == "tests/slow.rs"
    only = [*suite.defaults["crates/a"], "--test", "slow"]
    assert cargo_runs(commands) == [cmd for target in [*initial, only] for cmd in [[*target, "--no-run"], target]]
    suite.timings["a", "tests/quick.rs"] = (0.5, 1)
    starts = [cmd for _, cmd in suite.stops(source)]
    assert starts[0] == only
    assert sum(cmd.count("slow") for cmd in starts) == 1


def test_detector_does_not_displace_regressions_in_another_package_or_ordinary_target(product, monkeypatch):
    changed = {"product/crates/a/tests/quick.rs"}
    suite = Suite(product, Commands(), True, {"crates/a"}, set(), changed_paths=changed)
    suite.timings = {("a", "tests/quick.rs"): (1., 1), ("a", "tests/slow.rs"): (1.5, 1),
                     ("b", "tests/next.rs"): (1., 1)}
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 2.)
    source = "product/crates/a/src/lib.rs"
    initial = list(suite.stops(source))
    assert [argv[-1] for _, argv in initial] == ["quick", "next"]
    for candidate in ["tests/slow.rs", "tests/next.rs", "src/lib.rs", "missing"]:
        suite.detectors[source, "a"] = candidate
        assert list(suite.stops(source)) == initial


def test_only_the_mutated_unit_and_its_readers_get_shortcuts_but_every_unit_can_detect(product):
    manifest = product / "crates/b/Cargo.toml"
    write(product, {
        "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n',
        "crates/b/Cargo.toml": manifest.read_text() + '\n[features]\ndesktop = []\n',
        "crates/b/src/lib.rs": LIB,
        "crates/b/tests/next.rs": (
            '#[test] fn positive() { assert!(b::value() > 0); }\n'
            '#[test] #[cfg(feature="desktop")] fn enabled() { assert_ne!(b::value(), 2); }\n'),
        "crates/c/Cargo.toml": ('[package]\nname = "c"\nversion = "0.0.0"\nedition = "2021"\n'
                                '[dependencies]\nb = { path = "../b" }\n'),
        "crates/c/src/lib.rs": 'pub use b::value;\n',
        "crates/c/tests/direct.rs": '#[test] fn direct() { assert_ne!(c::value(), 3); }\n',
        "crates/d/Cargo.toml": ('[package]\nname = "d"\nversion = "0.0.0"\nedition = "2021"\n'
                                '[dependencies]\nc = { path = "../c" }\n'),
        "crates/d/src/lib.rs": '#[test] fn indirect() { assert_ne!(c::value(), 4); }\n',
        # Why: A test can also read another unit as data without a Cargo dependency.
        "crates/a/tests/slow.rs": ('#[test] fn source() { assert!(!include_str!("../../b/src/lib.rs")'
                                   '.contains("{ 5 }")); }\n'),
    })
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    commands = Recorder()
    changes = {"product/crates/a/tests/quick.rs", "product/crates/b/tests/next.rs"}
    suite = Suite(product, commands, True, {"crates/a", "crates/b"}, set(), changed_paths=changes)
    clean = suite.run("clean")
    assert clean == [2, 1, 2, 1, 1]
    assert suite.run("instrumented") == clean
    origin = "product/crates/b/src/lib.rs"
    starts = [argv for _, argv in suite.stops(origin)]
    assert [argv[4] for argv in starts] == ["b", "c", "d"]
    assert {argv[4] for _, argv in suite.stops("product/crates/both/src/lib.rs")} == {"a", "b", "c", "d"}
    assert {argv[4] for _, argv in suite.stops("product/crates/d/src/lib.rs")} == {"d"}
    plan = [argv for _, argv in suite.tests]
    featured, = (argv for argv in plan if "--all-features" in argv)
    assert featured[4] == "b"
    for replacement, expected in [("-1", starts[:1]), ("3", starts[:2]), ("4", starts),
                                   ("2", [*starts, featured]), ("5", [*starts, featured, plan[0]])]:
        (product / "crates/b/src/lib.rs").write_text(LIB.replace("1 }", replacement + " }"))
        commands.calls.clear()
        assert suite.run("mutant", origin=origin) is True
        assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == expected
    (product / "crates/b/src/lib.rs").write_text(LIB.replace("1 }", "1 + 0 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is False
    assert [argv for argv in cargo_runs(commands) if argv[-1] != "--no-run"] == [
        *starts, featured, *(test for test in plan if test != featured)]
    assert suite.tests == [(product, argv) for argv in plan]

def support_rebuild(product, name="quick"):
    with (product / "crates/a/Cargo.toml").open("a") as manifest:
        manifest.write('[package.metadata.swbpipe]\nordinary-rebuild = ' + json.dumps([name]) + '\n')


def test_pressure_in_a_build_warning_does_not_displace_a_level_zero_detection(product):
    support_rebuild(product)
    origin = "product/crates/a/src/lib.rs"
    source = LIB + 'fn example() { let _ = "Memory unavailable: PressureElevated { level: Warning }"; }\n'
    write(product, {"crates/a/src/lib.rs": source,
                    "crates/a/tests/quick.rs": "#[test] fn exact() { assert_eq!(a::value(), 1); }\n"})
    suite = Suite(product, Commands(), True, {"crates/a"}, set(), changed_paths={"product/crates/a/tests/quick.rs"})
    assert suite.run("clean") == [2, 1]
    suite.prepare_mutations()
    assert suite.rebuilds
    write(product, {"crates/a/src/lib.rs": source.replace("1 }", "2 }")})
    assert suite.run("mutant", origin=origin) is True


def test_only_the_failed_target_can_report_pressure(product):
    origin = "product/crates/a/src/lib.rs"
    first = '''#[test] fn sample() {
        use std::io::Write;
        std::io::stderr().write_all(b"Memory unavailable: PressureElevated { level: Warning }\\n").unwrap();
    }'''
    second = '''#[test] fn response() {
        if a::value() == 3 {
            panic!("{}", "resource_refusal: Some(WorkerGrowthRefused { cause: PressureElevated { level: Warning } })");
        }
        assert_eq!(a::value(), 1);
    }'''
    write(product, {"crates/a/tests/quick.rs": first, "crates/a/tests/slow.rs": second})
    changed = {f"product/crates/a/tests/{name}.rs" for name in ("quick", "slow")}
    suite = Suite(product, Commands(), True, {"crates/a"}, set(), changed_paths=changed)
    assert suite.run("clean") == [2, 1]
    suite.timings["a", "tests/quick.rs"] = (1., 1)
    suite.timings["a", "tests/slow.rs"] = (2., 1)
    first_group = next(iter(suite.stops(origin)))[1]
    assert first_group[-4:] == ["--test", "quick", "--test", "slow"]
    write(product, {"crates/a/src/lib.rs": LIB.replace("1 }", "2 }")})
    assert suite.run("mutant", origin=origin) is True
    write(product, {"crates/a/src/lib.rs": LIB.replace("1 }", "3 }")})
    with pytest.raises(ValueError, match="memory pressure"):
        suite.run("mutant", origin=origin)
    assert not suite.detectors
    suite.timings["a", "tests/slow.rs"] = (assurance_run.FIRST_STOP, 1)
    assert suite.regression("crates/a", "tests/slow.rs")
    with pytest.raises(ValueError, match="memory pressure"):
        suite.run("mutant", origin=origin)
    assert not suite.detectors
    write(product, {"crates/a/src/lib.rs": LIB.replace("1 }", "2 }")})
    assert suite.run("mutant", origin=origin) is True
    assert suite.detectors[origin, "a"] == "tests/slow.rs"


def test_an_optimised_regression_can_detect_with_a_checked_ordinary_rebuild(product):
    support_rebuild(product)
    commands = Recorder()
    origin = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(),
                  changed_paths={"product/crates/a/tests/quick.rs", "product/crates/b/tests/next.rs"})
    assert suite.run("clean") == [2, 1]
    original = [argv for _, argv in suite.stops(origin)]
    assert original[0] == [*suite.defaults["crates/a"], "--test", "quick"]
    ordinary = ["cargo", "test", "--locked", "-p", "a", *workspace.CHECKED, *workspace.ORDINARY, "--test", "quick"]
    commands.calls.clear()
    suite.prepare_mutations()
    assert cargo_runs(commands) == [[*ordinary, "--no-run"], ordinary]
    assert [argv for _, argv in suite.stops(origin)] == [ordinary, *original]
    assert suite.run("instrumented") == [2, 1]

    lib = product / "crates/a/src/lib.rs"
    lib.write_text(LIB.replace("1 }", "-1 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is True
    assert cargo_runs(commands) == [[*ordinary, "--no-run"], ordinary]
    assert commands.calls[-2][1] == commands.build and commands.calls[-1][1] == commands.mutant

    lib.write_text(LIB.replace("1 }", "1 + 0 }"))
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is False
    assert [argv for argv in cargo_runs(commands) if "--no-run" not in argv] == [
        ordinary, *original, *(argv for _, argv in suite.tests)]
    assert [argv for _, argv in suite.stops("product/crates/b/src/lib.rs")] == [original[1]]


def test_a_changed_target_must_pass_its_own_control_with_the_same_population(product):
    support_rebuild(product)
    quick = product / "crates/a/tests/quick.rs"
    commands = Recorder()
    origin = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(),
                  changed_paths={"product/crates/a/tests/quick.rs"})
    assert suite.run("clean") == [2, 1]
    original = list(suite.stops(origin))
    before = quick.read_text()
    quick.write_text(before.replace("> 0", "> 1"))
    with pytest.raises(ValueError, match="test failed"):
        suite.prepare_mutations()
    assert list(suite.stops(origin)) == original
    quick.write_text(before + "#[test] fn more() {}\n")
    with pytest.raises(ValueError, match="population"):
        suite.prepare_mutations()
    assert list(suite.stops(origin)) == original


def test_a_slow_ordinary_control_does_not_change_the_quick_plan(product, monkeypatch):
    support_rebuild(product, "slow")
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set(),
                  changed_paths={"product/crates/a/tests/slow.rs"})
    assert suite.run("clean") == [2, 1]
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 1)
    suite.timings["a", "tests/slow.rs"] = (.01, 1)
    origin = "product/crates/a/src/lib.rs"
    original = list(suite.stops(origin))
    commands.calls.clear()
    suite.prepare_mutations()
    assert len(cargo_runs(commands)) == 2
    assert list(suite.stops(origin)) == original

def test_assessment_only_adds_the_checked_rebuild_for_mutation(product, tmp_path):
    support_rebuild(product)
    from product.checks.assurance import evaluate
    from product.checks.assurance_source import Source

    origin = "product/crates/a/src/lib.rs"
    trial = ["cargo", "test", "--locked", "-p", "a", *workspace.CHECKED, *workspace.ORDINARY, "--test", "quick"]
    for enabled in (False, True):
        source = Source(origin, LIB.encode(), frozenset([1]), tmp_path / str(enabled), head="candidate")
        commands = Recorder()
        suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths={"product/crates/a/tests/quick.rs"})
        results = []
        assert evaluate(suite, [source], enabled, results) == []
        assert (product / "crates/a/src/lib.rs").read_text() == LIB
        runs = [argv for argv in cargo_runs(commands) if "--no-run" not in argv]
        plan = [argv for _, argv in suite.tests]
        if enabled:
            assert runs == [*plan, trial, *plan, trial]
            assert [r["outcome"] for r in results] == ["killed"]
        else:
            assert runs == [*plan, *plan] and not results


def test_the_rebuild_checks_the_launched_exclusions_and_never_promotes_an_unchanged_test(product):
    support_rebuild(product)
    target = "tests/quick.rs"
    original = "product/crates/a/" + target
    registry = [{"package": "a", "target": target, "test": "manual", "reason": "on request",
                 "file": original, "from": "core/a/" + target},
                {"package": "a", "target": "tests/slow.rs", "test": "other", "reason": "separate",
                 "file": "product/crates/a/tests/slow.rs", "from": "core/a/tests/slow.rs"}]
    write(product, {inherited.REGISTRY: json.dumps(registry)})
    for row in registry:
        with (product.parent / row["file"]).open("a") as stream:
            stream.write(f'#[test] #[ignore = "{row["reason"]}"] fn {row["test"]}() {{}}\n')
    commands = Recorder()
    source = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths={original, source})
    assert suite.run("clean") == [2, 1]
    assert suite.excluded == {("a", target, "manual"), ("a", "tests/slow.rs", "other")}
    commands.calls.clear()
    suite.prepare_mutations()
    tested, = [argv for argv in cargo_runs(commands) if "--no-run" not in argv]
    assert tested[-2:] == ["--test", "quick"] and "slow" not in tested
    assert next(suite.stops(source))[1] == tested
    quick = product.parent / original
    quick.write_text(quick.read_text().replace("on request", "other reason"))
    with pytest.raises(ValueError, match="unsuccessful Cargo test"):
        suite.prepare_mutations()
    assert not suite.rebuilds

@pytest.mark.parametrize("failure", ["control", "mutation", "slow"])
def test_an_optimised_target_does_not_implicitly_support_an_ordinary_rebuild(product, failure):
    """A level-2 test can overflow its stack, abort or run too slowly at level 0."""
    probe = {
        "control": "assert_eq!(depth(10_000_000, 0), 10_000_000);",
        "mutation": "let n = if a::value() < 0 { 10_000_000 } else { 10 }; assert_eq!(depth(n, 0), n);",
        "slow": "let total = (0..500_000_000u64).fold(0u64, u64::wrapping_add); assert_eq!(total, 124999999750000000);",
    }[failure]
    write(product, {
        "crates/a/tests/quick.rs": """
fn depth(n: u32, count: u32) -> u32 {
    if n == 0 { count } else { depth(n - 1, count + 1) }
}
#[test] fn sign() {
    """ + probe + """
    assert!(a::value() > 0);
}
""",
        "crates/a/tests/slow.rs": "#[test] fn additional() { assert_eq!(a::value(), 1); }\n",
    })
    commands = Recorder()
    origin = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths={"product/crates/a/tests/quick.rs"})
    assert suite.run("clean") == [2, 1]
    original = [argv for _, argv in suite.stops(origin)]
    commands.calls.clear()
    if failure == "slow":
        commands.test = 1
    suite.prepare_mutations()
    (product / "crates/a/src/lib.rs").write_text(LIB.replace("1 }", "-1 }"))
    assert suite.run("mutant", origin=origin) is True
    assert cargo_runs(commands) == [[*original[0], "--no-run"], original[0]]
    assert not suite.rebuilds

@pytest.mark.parametrize("setting", ['"quick"', '[]', '[""]', '[1]', '["quick", "quick"]',
                                     '["quick"]\ntest-optimised = false'])
def test_an_ordinary_rebuild_is_a_distinct_list_for_an_optimised_package(product, setting):
    with (product / "crates/a/Cargo.toml").open("a") as manifest:
        manifest.write("[package.metadata.swbpipe]\nordinary-rebuild = " + setting + "\n")
    with pytest.raises(ValueError, match="invalid ordinary-rebuild"):
        workspace.cargo_tests(product, "crates/a", all_features=True)


@pytest.mark.parametrize("name", ["absent", "a", "gated", "disabled"])
def test_only_default_integration_tests_can_be_named_for_the_extra_profile(product, name):
    support_rebuild(product, name)
    with (product / "crates/a/Cargo.toml").open("a") as manifest:
        manifest.write('[features]\nextra = []\n[[test]]\nname = "gated"\nrequired-features = ["extra"]\n'
                       '[[test]]\nname = "disabled"\ntest = false\n')
    write(product, {"crates/a/tests/gated.rs": "#[test] fn gated() {}\n",
                    "crates/a/tests/disabled.rs": "#[test] fn disabled() {}\n"})
    with pytest.raises(ValueError, match="ordinary-rebuild needs default integration tests"):
        workspace.native_graph(product)


def test_an_undeclared_neighbour_keeps_the_whole_changed_group_on_its_original_profile(product):
    support_rebuild(product)
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set(),
                  changed_paths={"product/crates/a/tests/quick.rs", "product/crates/a/tests/slow.rs"})
    assert suite.run("clean") == [2, 1]
    commands.calls.clear()
    suite.prepare_mutations()
    assert not commands.calls
    first = next(suite.stops("product/crates/a/src/lib.rs"))[1]
    assert first == [*suite.defaults["crates/a"], "--test", "quick", "--test", "slow"]


def test_a_timeout_in_a_declared_extra_command_fails_and_identifies_the_profile(product):
    support_rebuild(product, "slow")
    commands = Recorder()
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths={"product/crates/a/tests/slow.rs"})
    assert suite.run("clean") == [2, 1]
    commands.test = .5
    with pytest.raises(ValueError, match="level 0.*timed out"):
        suite.prepare_mutations()
    assert not suite.rebuilds

def test_an_unreported_mutation_in_a_declared_group_fails_at_the_named_profile(product):
    support_rebuild(product)
    commands = Recorder()
    origin = "product/crates/a/src/lib.rs"
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths={"product/crates/a/tests/quick.rs"})
    assert suite.run("clean") == [2, 1]
    suite.prepare_mutations()
    assert len(suite.rebuilds) == 1
    (product / "crates/a/src/lib.rs").write_text(LIB.replace("1 }", "std::process::exit(13) }"))
    commands.calls.clear()
    with pytest.raises(ValueError, match="a level 0 rebuild: cargo mutation produced no valid test outcome"):
        suite.run("mutant", origin=origin)
    runs = cargo_runs(commands)
    assert len(runs) == 2 and runs[-1] == next(iter(suite.rebuilds.values()))
    assert not suite.detectors


def window_plan(tmp_path):
    from product.checks.assurance_source import Source
    from product.checks.test_assurance_trials import commit, seed

    root = tmp_path / "source"
    root.mkdir()
    seed(Path(__file__).resolve().parents[2], root)
    unit = "window/tables"
    origin = "product/" + unit + "/fee.ts"
    body = "export const fee = (x:number) => x+1;\n"
    write(root / "product" / unit, {
        "fee.ts": body,
        "fee.test.ts": 'import {test} from "node:test";import {fee} from "./fee.js";\n'
                       'test("sign",()=>{if(fee(0)<0)throw Error("sign")});\n',
        "fee.limit.test.ts": 'import {test} from "node:test";import {fee} from "./fee.js";\n'
                             'test("limit",()=>{if(fee(0)>5)throw Error("limit")});\n',
        "fees.test.ts": 'import {test} from "node:test";import {fee} from "./fee.js";\n'
                        'test("exact",()=>{if(fee(0)!==1)throw Error("exact")});\n',
    })
    head = commit(root)
    product = assurance_run.export(root, head, tmp_path / "build")
    commands = Recorder()
    suite = Suite(product, commands, False, {unit}, {"window/shell"}, changed_paths={origin})
    source = Source(origin, body.encode(), frozenset([1]), tmp_path/"hits", head=head)
    suite.types([(unit, source)])
    return suite, commands, origin


def window_runs(commands):
    return [argv for argv, _ in commands.calls if "--test" in argv]


def test_window_regressions_run_first_only_after_an_independent_control_and_keep_the_full_fallback(tmp_path):
    suite, commands, origin = window_plan(tmp_path)
    assert suite.run("clean") == [3]
    commands.calls.clear()
    suite.prepare_mutations()
    checks = window_runs(commands)
    assert len(checks) == 1
    targets = ["dist/fee.limit.test.js", "dist/fee.test.js"]
    assert checks[0][-2:] == targets
    assert suite.run("instrumented") == [3]

    for value, killed, runs in [(-1, True, 1), (7, True, 1), (2, True, 2), (1, False, 2)]:
        (suite.product.parent / origin).write_text(f"export const fee = (x:number) => x+({value});\n")
        commands.calls.clear()
        assert suite.run("mutant", origin=origin) is killed
        calls = window_runs(commands)
        assert len(calls) == runs and calls[0][-2:] == targets
        assert all("--test-reporter=tap" in call for call in calls)
        if runs == 2:
            assert calls[1] == ["node", "--no-experimental-strip-types", "--test", "--test-reporter=tap"]
        assert commands.calls[0][0][:3] == ["node", "node_modules/typescript/bin/tsc", "--build"]
        assert "--noCheck" not in commands.calls[0][0]
    commands.calls.clear()
    assert suite.run("mutant", origin="product/window/tables/other.ts") is False
    assert len(window_runs(commands)) == 1
    assert window_runs(commands)[0][-1] == "--test-reporter=tap"


def test_extra_window_proof_refuses_population_drift_and_does_not_use_a_slow_control(tmp_path, monkeypatch):
    suite, commands, origin = window_plan(tmp_path)
    assert suite.run("clean") == [3]
    first = suite.product / "window/tables/dist/fee.test.js"
    original = first.read_text()
    first.write_text(original + '\ntest("additional",()=>{});\n')
    with pytest.raises(ValueError, match="population"):
        suite.prepare_mutations()
    first.write_text(original)
    monkeypatch.setattr(assurance_run, "FIRST_STOP", 0)
    suite.prepare_mutations()
    commands.calls.clear()
    assert suite.run("mutant", origin=origin) is False
    assert len(window_runs(commands)) == 1 and window_runs(commands)[0][-1] == "--test-reporter=tap"

def test_node_file_evidence_requires_unique_local_paths_and_counts(tmp_path):
    def read(data):
        result = subprocess.CompletedProcess([], 0, json.dumps(data).encode() + b"\nSWBPIPE node 3\n", b"")
        files = assurance_run.window_files(tmp_path, result)
        assert result.stdout == b"SWBPIPE node 3\n"
        return files

    name = str(tmp_path / "dist/fee.test.js")
    pair = [name, 3]
    assert read([pair]) == {"dist/fee.test.js": 3}
    for broken in (b"not-json", b"\xff\xfe"):
        result = subprocess.CompletedProcess([], 0, broken + b"\nSWBPIPE node 1\n", b"")
        with pytest.raises(ValueError, match="invalid Node file population"):
            assurance_run.window_files(tmp_path, result)
    for data in [{}, [1], [[name]], [[None, 3]], [["relative", 1]], [pair, pair],
                 [[name, True]], [[name, -1]], [[str(tmp_path.parent / "other.test.js"), 1]]]:
        with pytest.raises(ValueError):
            read(data)


@pytest.mark.parametrize("name, reason", [
    ("balance", "missing or unsuccessful node result"),
    ("skipped", "unexpected additional test result: skipped skipped or pending"),
])
def test_a_skipped_node_test_still_names_the_missing_clean_verdict(tmp_path, name, reason):
    suite, _, _ = window_plan(tmp_path)
    test = suite.product / "window/tables/fee.test.ts"
    test.write_text(test.read_text() + f'\ntest.skip("{name}",()=>{{}});\n')
    with pytest.raises(ValueError, match=reason):
        suite.run("clean")


def test_interruption_keeps_all_shortcuts_then_runs_its_own_complete_command_first(product, tmp_path, monkeypatch):
    from product.checks.assurance import evaluate
    from product.checks.assurance_source import Source

    # Why: Alphabetical order used to rebuild the consumer before its dependency's library ran.
    (product / "crates/b").rename(product / "crates/0-consumer")
    manifest = product / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace("crates/b", "crates/0-consumer"))
    code = LIB + """pub fn check(s: Result<i32,i32>) -> Result<i32,String> { s.map_err(|e| e.to_string()) }
#[test] fn failed_conversion() {
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(check(Err(7)),Err(String::from("7")));
}
"""
    write(product, {"crates/a/src/lib.rs": code,
                    "crates/a/tests/quick.rs": "#[test] fn good() { assert_eq!(a::check(Ok(3)),Ok(3)); }\n",
                    "crates/a/tests/slow.rs": "#[test] fn earlier() { assert!(a::value() > 0); }\n"})
    monkeypatch.setattr(assurance_run, "FIRST_STOP", .4)
    origin = "product/crates/a/src/lib.rs"
    source = Source(origin, code.encode(), frozenset([2]), tmp_path / "hits", head="candidate")
    commands = Recorder()
    changed = {"product/crates/a/tests/quick.rs", "product/crates/0-consumer/tests/next.rs"}
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths=changed)
    execute = suite.execute
    full = []

    def observe(cwd, command, mode, **options):
        if mode == "mutant" and options.get("complete", True):
            full.append(command)
        return execute(cwd, command, mode, **options)

    monkeypatch.setattr(suite, "execute", observe)
    results = []
    assert evaluate(suite, [source], True, results) == []
    assert [r["outcome"] for r in results] == ["killed", "interrupted"]
    assert suite.timings["a", "src/lib.rs"][0] >= .5
    assert "src/lib.rs" not in suite.quick("a")
    plan = [test for _, test in suite.tests]
    reader, own = plan
    assert own[4] == "a" and reader[4] == "b"
    quick = [*own, "--test", "quick"]
    consumer = [*reader, "--test", "next"]
    shortcuts = [quick, consumer, [*own, "--test", "slow"]]
    assert [cmd for cmd in cargo_runs(commands) if "--no-run" not in cmd] == [
        *plan, *plan, quick, *shortcuts, own]
    assert full == [own]
    assert (product / "crates/a/src/lib.rs").read_text() == code
    for interruption, expected in [(True, [own, reader]), (False, plan)]:
        commands.calls.clear()
        full.clear()
        assert not suite.run("mutant", origin=origin, interruption=interruption)
        assert [cmd for cmd in cargo_runs(commands) if "--no-run" not in cmd] == [*shortcuts, *expected]
        assert full == expected
        assert [cmd for _, cmd in suite.tests] == plan

    run = commands.run

    def empty(cwd, argv, **options):
        if argv == own:
            return subprocess.CompletedProcess(argv, 0, b"running 0 tests\n\ntest result: ok. 0 passed; 0 failed; "
                b"0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n", b"     Running unittests src/lib.rs (a)\n")
        return run(cwd, argv, **options)

    monkeypatch.setattr(commands, "run", empty)
    with pytest.raises(ValueError, match="cargo mutation produced no valid test outcome"):
        suite.run("mutant", origin=origin, interruption=True)


@pytest.mark.parametrize("early", ["crates/b/tests/next.rs", "crates/a/tests/slow.rs"])
def test_quick_detection_precedes_a_library_waiting_for_an_interrupted_worker(product, monkeypatch, early):
    # Why: A panic before signalling completion leaves a slower library test waiting for its worker.
    code = LIB + """pub fn check(s: Result<i32,i32>) -> Result<i32,String> { s.map_err(|e| e.to_string()) }
#[test] fn worker_reports() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    std::thread::sleep(Duration::from_millis(600));
    let (send, receive) = channel();
    let child = send.clone();
    std::thread::spawn(move || { let _ = check(Err(7)); child.send(()).unwrap(); });
    receive.recv_timeout(Duration::from_secs(30)).unwrap();
}
"""
    write(product, {"crates/a/src/lib.rs": code,
                    early: '#[test] fn reject() { assert_eq!(a::check(Err(7)), Err(String::from("7"))); }\n'})
    monkeypatch.setattr(assurance_run, "FIRST_STOP", .4)
    commands = Recorder(mutant=12)
    origin = "product/crates/a/src/lib.rs"
    changed = {"product/crates/a/tests/quick.rs", "product/crates/b/tests/next.rs"}
    suite = Suite(product, commands, True, {"crates/a"}, set(), changed_paths=changed)
    suite.run("clean")
    suite.prepare_mutations()
    assert "src/lib.rs" not in suite.quick("a")
    broken = code.replace("e.to_string()", '{ if std::hint::black_box(true) { panic!("interrupted") } e.to_string() }')
    write(product, {"crates/a/src/lib.rs": broken})
    commands.calls.clear()
    assert suite.run("mutant", origin=origin, interruption=True)
    calls = [cmd for cmd in cargo_runs(commands) if "--no-run" not in cmd]
    assert all("--test" in cmd for cmd in calls)
    assert calls[-1][-2:] == ["--test", Path(early).stem]
