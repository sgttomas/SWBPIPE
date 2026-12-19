"""Check release-independent Cargo test settings in the workspace."""
import os
from pathlib import Path
import subprocess

import pytest

from product.checks import verdict, workspace

LIB = "pub fn value() -> i32 { 1 }\n"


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
        "crates/a/tests/slow.rs": "#[test] fn exact() { assert_eq!(a::value(), 1); }\n",
        "crates/b/Cargo.toml": ('[package]\nname = "b"\nversion = "0.0.0"\nedition = "2021"\n'
                                '[package.metadata.swbpipe]\ntest-optimised = false\n'
                                '[dependencies]\na = { path = "../a" }\n'),
        "crates/b/src/lib.rs": "",
        "crates/b/tests/next.rs": "#[test] fn next() { assert!(a::value() < 100); }\n",
    })
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True, capture_output=True)
    return product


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


def test_workspace_reader_drops_inherited_overrides(product, monkeypatch):
    inherit_overrides(product, monkeypatch)
    for unit in ("crates/a", "crates/b"):
        for argv in workspace.cargo_tests(product, unit, all_features=False):
            verdict.run(argv, product, "cargo")


def test_each_command_compiles_at_its_declared_level_over_any_override(product, monkeypatch):
    inherit_overrides(product, monkeypatch)
    for unit, level in (("crates/a", "2"), ("crates/b", "0")):
        [argv] = workspace.cargo_tests(product, unit, all_features=False)
        env = verdict.isolate_cargo(dict(os.environ), argv)
        log = subprocess.run([*argv, "--no-run", "-v"], cwd=product, env=env, capture_output=True, check=True, text=True).stderr
        crate = unit.rsplit("/", 1)[-1]
        [line] = [line for line in log.splitlines() if f"--crate-name {crate} " in line and "--test" in line]
        assert "-C debuginfo=2" in line
        assert line.rstrip("`").endswith(f"-Cdebug-assertions=on -Coverflow-checks=on -Cdebuginfo=0 -Copt-level={level}")
    assert verdict.isolate_cargo({}, ["node", Path("helper.mjs")])["CARGO_ENCODED_RUSTFLAGS"] == (
        "-Cdebug-assertions=on\x1f-Coverflow-checks=on\x1f-Cdebuginfo=0")
    with pytest.raises(ValueError, match="ambiguous"):
        verdict.isolate_cargo({}, [Path("cargo"), "--config", "profile.test.opt-level=2",
                                   "profile.test.opt-level=0"])


@pytest.mark.parametrize("metadata", [
    "metadata = 1", "[package.metadata]\nswbpipe = 1",
    '[package.metadata.swbpipe]\nordinary-rebuild = ["quick"]',
])
def test_unknown_package_options_are_rejected(product, metadata):
    with (product / "crates/a/Cargo.toml").open("a") as manifest:
        manifest.write(metadata + "\n")
    with pytest.raises(ValueError, match="unknown package.metadata.swbpipe"):
        workspace.cargo_tests(product, "crates/a", all_features=False)
