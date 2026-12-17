"""Check whole Cargo targets that detect a fault only with all features enabled."""
import pytest

from product.checks import assurance_run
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
    change("2", [launch])
    change("3", [launch, default, full])
    change("3", [unit])
    change("-1", [unit, default])
    change("2", [default, full])
    change("1 + 0", [launch, default, full, ordinary], detected=False)
    change("1 + 0", [default, full, ordinary], detected=False)
    assert [cmd for _, cmd in suite.tests] == [ordinary, full]


def test_no_unchecked_target_runs_first(product):
    suite = feature_suite(product, changed=(ORIGIN,))
    suite.prepare_mutations()
    ordinary, full = [cmd for _, cmd in suite.tests]
    assert [cmd for cmd in cargo_runs(suite.commands) if "--no-run" not in cmd] == [
        [*ordinary, "--all-features", "--lib"]]
    write(product, {"crates/b/src/lib.rs": SOURCE.replace("{ 1 }", "{ 2 }")})
    for _ in range(2):
        suite.commands.calls.clear()
        assert suite.run("mutant", origin=ORIGIN)
        assert [cmd for cmd in cargo_runs(suite.commands) if "--no-run" not in cmd] == [
            [*ordinary, "--test", "next"], full]


def test_feature_target_must_match_the_enabled_population_before_mutation(product):
    suite = feature_suite(product)
    write(product, {"crates/b/tests/next.rs": "#[test] fn positive() { assert!(b::value() > 0); }\n"})
    with pytest.raises(ValueError, match="changed test population"):
        suite.prepare_mutations()
