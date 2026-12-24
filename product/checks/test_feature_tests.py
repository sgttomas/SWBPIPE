"""Two suites run once in a pull request while the places that mention their test features stay as reviewed."""
import json
import os
from pathlib import Path
import re
import subprocess

import pytest

from product.checks import feature_tests, inherited, selection, verdict, workspace
from tools.ci import crate_check
from tools.software_workflow import test_crate_check

ROOT = Path(__file__).resolve().parents[2]
hosted = test_crate_check.hosted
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


def test_a_test_file_git_does_not_yet_track_is_a_new_mention(root):
    assert feature_tests.reviewed(root, set())
    path = root / "product" / UNIT / "tests/new.rs"
    path.write_text('#[cfg(feature = "law-probe")]\n#[test] fn hidden() { panic!() }\n')
    assert not feature_tests.reviewed(root, set())


def commands(product, unit=UNIT, *, once=False):
    return [command for _, _, command in crate_check.tests(product, {unit}, {}, {unit}, once=once)]


def cargo(root, command, *extra, unit=UNIT):
    argv = [*(arg for arg in command if arg != "--locked"), "--target-dir", str(root / "target"), *extra]
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TERM_COLOR="never", CARGO_NET_OFFLINE="true"), argv)
    return subprocess.run(argv, cwd=root / "product" / unit, env=env, stdout=subprocess.PIPE,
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
    manifest.write_text(manifest.read_text().replace("law-probe = []\n", 'one = []\ntwo = []\nthree = []\nlaw-probe = [\n  "one",\n  "two",\n]\n'))
    record(root)
    assert feature_tests.reviewed(root, set())
    manifest.write_text(manifest.read_text().replace('  "two",\n', '  "two",\n  "three",\n'))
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


CONDITION = '#[cfg(feature = "law-probe")]\n'


@pytest.mark.parametrize("before,after", [
    (CONDITION + "#[test]\nfn first() {}\n#[test]\nfn second() { panic!() }\n",
     "#[test]\nfn first() {}\n" + CONDITION + "#[test]\nfn second() { panic!() }\n"),
    (CONDITION + "#[test] fn first() {}\n#[test] fn second() { panic!() }\n",
     "#[test] fn first() {}\n" + CONDITION + "#[test] fn second() { panic!() }\n"),
    ('#[cfg(all(\n    feature = "law-probe",\n))]\n#[test]\nfn first() {}\n#[test]\nfn second() { panic!() }\n',
     '#[test]\nfn first() {}\n#[cfg(all(\n    feature = "law-probe",\n))]\n#[test]\nfn second() { panic!() }\n'),
    ("mod a {\n    " + CONDITION + "    #[test]\n    fn same() {}\n}\nmod b {\n    #[test]\n    fn same() {}\n}\n",
     "mod a {\n    #[test]\n    fn same() {}\n}\nmod b {\n    " + CONDITION + "    #[test]\n    fn same() {}\n}\n"),
    ('fn a() {\n    let _ = cfg!(feature = "law-probe");\n}\nfn b() {\n}\n',
     'fn a() {\n}\nfn b() {\n    let _ = cfg!(feature = "law-probe");\n}\n'),
    (CONDITION + "#[test]\nfn first() {}\n#[test]\nfn second() { panic!() }\n",
     CONDITION + "#[test]\nfn second() { panic!() }\n#[test]\nfn first() {}\n"),
    ("fn a() {\n    " + CONDITION + "    step();\n    step();\n    step();\n}\nfn step() {}\n",
     "fn a() {\n    step();\n    " + CONDITION + "    step();\n    step();\n}\nfn step() {}\n"),
], ids=["two tests", "attributes on one line", "a condition over several lines", "the same test in two modules", "two functions",
        "two tests swapped under it", "two lines that read the same"])
def test_a_condition_moved_between_items_repeats_the_suite(root, before, after):
    write(root, f"{UNIT}/tests/moved.rs", before)
    record(root)
    assert feature_tests.reviewed(root, set())
    write(root, f"{UNIT}/tests/moved.rs", after)
    assert not feature_tests.reviewed(root, set())


def test_a_moved_condition_that_hides_a_failure_is_run(root):
    """The reviewer's reproduction, with the real commands."""
    broken = "#[test]\nfn first() {}\n%s#[test]\nfn second() { panic!() }\n"
    write(root, f"{UNIT}/tests/moved.rs", CONDITION + "#[test]\nfn first() {}\n#[test]\nfn second() {}\n")
    record(root)
    write(root, f"{UNIT}/tests/moved.rs", broken % CONDITION)
    assert not feature_tests.reviewed(root, set())
    default, full = commands(root / "product")
    assert [cargo(root, command).returncode for command in (default, full)] == [0, 101]


@pytest.mark.parametrize("name", [f"{UNIT}/benches/pace.rs", f"{KERNEL}/benches/pace.rs", f"{KERNEL}/examples/show.rs"])
def test_an_ordinary_test_in_a_new_target_is_run(root, name):
    unit = name.rsplit("/", 2)[0]
    assert commands(root / "product", unit, once=True) != commands(root / "product", unit)
    write(root, name, "#[test] fn plain() { panic!() }\n" + ("fn main() {}\n" if "examples" in name else ""))
    assert feature_tests.reviewed(root, set())
    assert commands(root / "product", unit, once=True) == commands(root / "product", unit)
    codes = [cargo(root, command, unit=unit).returncode for command in commands(root / "product", unit, once=True)]
    assert codes == [0, 101]


@pytest.mark.parametrize("text", ['[[test]]\nname = "ordinary"\ntest = false\n', '[[bench]]\nname = "pace"\npath = "src/lib.rs"\n',
                                  '[lib]\ntest = false\n'])
def test_a_target_left_out_by_the_manifest_repeats_the_suite(root, text):
    write(root, f"{UNIT}/Cargo.toml", text, append=True)
    assert commands(root / "product", once=True) == commands(root / "product")


def test_a_build_script_leaves_the_suite_short(root):
    write(root, f"{UNIT}/build.rs", "fn main() {}\n")
    assert feature_tests.reviewed(root, set())
    assert commands(root / "product", once=True) != commands(root / "product")


def test_the_real_suites_are_shortened_with_no_target_left_untested():
    for unit in feature_tests.SUITES:
        assert feature_tests.uncovered(ROOT / "product", unit) == []
        assert commands(ROOT / "product", unit, once=True) != commands(ROOT / "product", unit)


def test_a_mention_changed_inside_a_suite_selects_that_suite():
    graph = workspace.native_graph(ROOT / "product")
    checks, tracked = selection.inventory(ROOT, None, None)
    inside = [path for path in feature_tests.mentions(ROOT) if path.startswith("product/crates/") and "[" not in path]
    assert inside
    for path in inside:
        plan = selection.select(graph, checks, tracked, {path})
        assert next(unit for unit in feature_tests.SUITES if path.startswith(f"product/{unit}/")) in plan.units
    assert not feature_tests.SUITES.keys() & selection.select(graph, checks, tracked, {feature_tests.REVIEWED}).units


def test_an_unreadable_record_or_source_repeats_both_suites(root):
    (root / feature_tests.REVIEWED).write_text("not JSON")
    assert not feature_tests.reviewed(root, set())
    record(root)
    write(root, f"{UNIT}/src/lib.rs", "fn (\n", append=True)
    assert not feature_tests.reviewed(root, set())


def test_a_new_feature_and_an_updated_record_repeat_both_suites(root):
    manifest = root / "product" / UNIT / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace("law-probe = []\n", "law-probe = []\nsecond = []\n"))
    assert not feature_tests.reviewed(root, set())
    record(root)
    # Why: The change that updates the record is the one whose mentions nobody had reviewed yet.
    assert feature_tests.reviewed(root, set()) and not feature_tests.reviewed(root, {feature_tests.REVIEWED})


@pytest.mark.parametrize("table", ["dependencies", "target.'cfg(unix)'.dependencies"])
def test_an_optional_dependency_is_a_feature_and_repeats_the_suite(root, table):
    """The reviewer's reproduction: Cargo makes the feature, and the manifest's own table never lists it."""
    package = '[package]\nname = "{}"\nversion = "0.0.0"\nedition = "2021"\n{}'
    write(root, "crates/helper/Cargo.toml", package.format("helper", "[features]\nboom = []\n[workspace]\n"))
    write(root, "crates/helper/src/lib.rs", 'pub fn v() -> u8 { if cfg!(feature = "boom") { 2 } else { 1 } }\n')
    write(root, "crates/optdep/Cargo.toml", package.format(
        "optdep", '[dependencies]\nhelper = { path = "../helper", features = ["boom"] }\n[workspace]\n'))
    write(root, "crates/optdep/src/lib.rs", "")
    write(root, f"{UNIT}/Cargo.toml", '[dependencies]\nhelper = { path = "../helper" }\n', append=True)
    write(root, f"{UNIT}/tests/ordinary.rs", "#[test] fn seen() { assert_eq!(helper::v(), 1); }\n", append=True)
    record(root)
    assert feature_tests.reviewed(root, set())
    header = "" if table == "dependencies" else f"[{table}]\n"
    write(root, f"{UNIT}/Cargo.toml", header + 'optdep = { path = "../optdep", optional = true }\n', append=True)
    assert not feature_tests.reviewed(root, set())
    assert [cargo(root, command).returncode for command in commands(root / "product")] == [0, 101]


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


def test_the_application_never_turns_a_test_feature_on(tmp_path, monkeypatch):
    monkeypatch.setenv("CARGO_TERM_COLOR", "always")
    feature_tests.require_unshipped(ROOT / "product")
    product = tmp_path / "product"
    for name, text in FILES.items():
        write(tmp_path, name, text.replace("[workspace]\n", ""))
    write(tmp_path, "Cargo.toml", '[workspace]\nmembers = ["app", "crates/*"]\nresolver = "2"\n')
    write(tmp_path, "app/src/lib.rs", "")
    write(tmp_path, "crates/extra/Cargo.toml", '[package]\nname = "extra"\nversion = "0.0.0"\nedition = "2021"\n')
    write(tmp_path, "crates/extra/src/lib.rs", "")
    write(tmp_path, f"{UNIT}/Cargo.toml", '[dependencies]\nextra = { path = "../extra", optional = true }\n', append=True)
    consumer = ('[package]\nname = "swbpipe-app"\nversion = "0.0.0"\nedition = "2021"\n[features]\nsmoke = [{}]\n'
                '[dependencies]\nprobe = {{ path = "../crates/case-solving" }}\nkernel = {{ path = "../crates/solver-kernel" }}\n{}')
    for smoke, extra, message in (
            ("", "", None), ("", '[dev-dependencies]\nprobe = { path = "../crates/case-solving", features = ["law-probe"] }\n', None),
            ('"probe/law-probe"', "", "case-solving: the application enables the test feature law-probe"),
            ('"kernel/count-work"', "", "solver-kernel: the application enables the test feature count-work"),
            ('"probe/extra"', "", "case-solving: the application enables the test feature extra")):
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


def test_only_a_reviewed_pull_request_runs_once(hosted, monkeypatch):
    seen = {}
    monkeypatch.setattr(feature_tests, "reviewed", lambda root, changed: seen["clean"])
    monkeypatch.setattr(feature_tests, "require_unshipped", lambda product: seen.update(proved=True))
    for event in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch"):
        for role in ("primary", "cases", None):
            for clean in (True, False):
                seen.update(clean=clean, proved=False)
                short = event == "pull_request"
                assert hosted(event, role)["options"] == {"once": short and clean} and seen["proved"] == short
