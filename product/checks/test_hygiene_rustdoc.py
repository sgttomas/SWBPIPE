"""Exercise rustdoc discovery on an isolated committed library and on controls."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import pytest

from product.checks import hygiene, policy, test_hygiene as helpers, test_policy


ROOT = Path(__file__).resolve().parents[2]
CRATE = "product/crates/Fixture-Case"
MODULE = f"{CRATE}/src/Exact/Example.rs"
LIB = f"{CRATE}/src/lib.rs"
MANIFEST = f"{CRATE}/Cargo.toml"
WORKSPACE = '[workspace]\nmembers = ["crates/*"]\nresolver = "3"\n'
PACKAGE = """[package]
name = "author-trial"
version = "1.0.0"
edition = "2021"
[lib]
name = "example_core"
path = "src/lib.rs"
"""
MODULE_DECL = '#[path = "Exact/Example.rs"]\npub mod demo;\n'
DOC = """/// Take only a tagged input.
/// ```compile_fail
/// use example_core::demo::take;
/// take(5);
/// ```
/// The caller supplies the tag.
/// ```
/// use example_core::demo::{Tagged, take};
/// take(Tagged(5));
/// ```
pub fn take(_: Tagged) {}
pub struct Tagged(pub i32);
"""


def put(root, path, data):
    target = root / path
    target.parent.mkdir(exist_ok=True, parents=True)
    target.write_text(data)


@pytest.fixture
def crate(tmp_path):
    helpers.committed_checker(tmp_path)
    put(tmp_path, "product/Cargo.toml", WORKSPACE)
    put(tmp_path, MANIFEST, PACKAGE)
    put(tmp_path, LIB, MODULE_DECL)
    put(tmp_path, MODULE, "pub fn other() {}\n")
    return tmp_path, helpers.save(tmp_path)


def run(root, base):
    status, report = helpers.run(root, base)
    assert status != 2, report
    return {(f["path"], f["line"], f["rule"]) for f in report["findings"]}


def cargo(root):
    return subprocess.run(["cargo", "+1.97.1", "test", "--offline", "--doc", "--manifest-path", MANIFEST],
                          cwd=root, capture_output=True, env=dict(os.environ, CARGO_TARGET_DIR=str(root / "target")))


def test_real_positive_and_compile_fail_twins(crate):
    root, base = crate
    put(root, MODULE, DOC)
    helpers.save(root)
    assert not run(root, base)
    result = cargo(root)
    assert result.returncode == 0 and b"2 passed; 0 failed; 0 ignored" in result.stdout
    put(root, MODULE, DOC.replace("compile_fail", "rust"))
    rejected = cargo(root)
    assert rejected.returncode and b"E0308" in rejected.stdout + rejected.stderr
    assert b"1 passed; 1 failed" in rejected.stdout
    put(root, MODULE, DOC.replace("example_core", "absent_example"))
    broken = cargo(root)
    assert broken.returncode and b"E043" in broken.stdout + broken.stderr
    assert b"1 passed; 1 failed" in broken.stdout


def test_committed_blob_only_with_cold_cache_and_absent_sources(crate, monkeypatch):
    root, base = crate
    put(root, MODULE, DOC)
    helpers.save(root)
    shutil.rmtree(root / CRATE)
    put(root, "product/Cargo.toml", "invalid")
    home = root / "empty"
    home.mkdir()
    monkeypatch.setenv("CARGO_HOME", str(home))
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "")
    monkeypatch.setenv("GIT_NO_LAZY_FETCH", "1")
    monkeypatch.setenv("RUSTC_WRAPPER", "/missing")
    monkeypatch.setenv("RUSTDOCFLAGS", "--invalid")
    monkeypatch.setenv("RUSTDOC", "/missing")
    assert not run(root, base)
    assert not list(home.iterdir())


@pytest.mark.parametrize("action", [
    "private", "conditional", "conditional-module", "private-module", "not-reached",
    "non-library", "workspace", "disabled", "hidden", "build", "other-target",
    "unclosed", "ignore", "no_run", "text", "non-rust", "indented", "ordinary",
])
def test_wiring_changes_cannot_leave_dormant_imports(crate, action):
    root, _ = crate
    put(root, MODULE, DOC)
    base = helpers.save(root)
    changes = {
        "private": (MODULE, DOC.replace("pub fn take", "fn take")),
        "conditional": (MODULE, "#[cfg(doctest)]\n" + DOC),
        "conditional-module": (LIB, "#[cfg(doctest)]\n" + MODULE_DECL),
        "private-module": (LIB, MODULE_DECL.replace("pub mod", "mod")),
        "not-reached": (LIB, "pub fn other() {}\n"),
        "non-library": (MANIFEST, PACKAGE.replace("src/lib.rs", "src/absent.rs")),
        "workspace": ("product/Cargo.toml", WORKSPACE + 'exclude = ["crates/Fixture-Case"]\n'),
        "disabled": (MANIFEST, PACKAGE + "doctest = false\n"),
        "hidden": (MODULE, "#[doc(hidden)]\n" + DOC),
        "build": (f"{CRATE}/build.rs", 'fn main() { panic!("not for the checker"); }'),
        "other-target": (MODULE, DOC.replace("pub fn take", "pub(crate) fn take")),
        "unclosed": (MODULE, DOC.replace("/// ```\npub fn", "pub fn")),
        "ignore": (MODULE, DOC.replace("compile_fail", "ignore")),
        "no_run": (MODULE, DOC.replace("compile_fail", "no_run")),
        "text": (MODULE, DOC.replace("compile_fail", "text")),
        "non-rust": (MODULE, DOC.replace("compile_fail", "python")),
        "indented": (MODULE, DOC.replace("/// ```compile_fail", "///     ```compile_fail")),
        "ordinary": (MODULE, DOC.replace("///", "//")),
    }
    put(root, *changes[action])
    helpers.save(root)
    issues = run(root, base)
    assert any(path == MODULE and kind == "dead-code" for path, _, kind in issues)


@pytest.mark.parametrize("body, rule", [
    ("//let old = 3;", "dead-code"),
    ("/* let old = 3; */", "dead-code"),
    ("// Describe the next action.", "comment"),
    ("let TODO = 2;", "marker"),
    ("todo!();", "marker"),
    ("// PR #123", "graffiti"),
    ("#[allow(dead_code)]", "suppression"),
    ("# #![allow(dead_code)]", "suppression"),
])
def test_runnable_context_cannot_hide_findings(crate, body, rule):
    root, base = crate
    put(root, MODULE, DOC.replace("/// take(5);", "/// " + body))
    helpers.save(root)
    assert (MODULE, 4, rule) in run(root, base)


def test_public_method_requires_live_public_type(crate):
    root, base = crate
    example = DOC.replace("pub fn take(_: Tagged) {}\npub struct Tagged(pub i32);",
                          "pub fn take(_: Tagged) {}\n}")
    put(root, MODULE, "pub struct Tagged(pub i32);\nimpl Tagged {\n" + example)
    head = helpers.save(root)
    assert not run(root, base)
    put(root, MODULE, "struct Tagged(pub i32);\nimpl Tagged {\n" + example)
    helpers.save(root)
    assert any(f[2] == "dead-code" for f in run(root, head))


def test_review_reasons_do_not_require_tool_execution(tmp_path, monkeypatch):
    root, base = test_policy.repo.__wrapped__(tmp_path)
    put(root, test_policy.SOURCE, """/// ```ignore
/// #[ignore]
/// #[allow(dead_code, reason="Platform specific binding")]
/// fn run() {}
/// ```
pub fn sample() {}
""")
    put(root, test_policy.KERNEL + "/Cargo.toml", PACKAGE + "doctest = false\n")
    head = test_policy.commit(root)
    monkeypatch.setattr(hygiene, "_listed", lambda *args: pytest.fail("policy ran a compiler"))
    report = policy.evaluate(root, base, head, hygiene.changeset.between(root, base, head))
    reasons = {item["reason"] for item in report["triggers"] if item["trigger"] == 1}
    assert {"skip at line 1", "skip at line 2", "suppression at line 3", "skip at line 8"} <= reasons


def test_unavailable_tool_does_not_echo_a_diagnostic(crate, monkeypatch):
    root, base = crate
    put(root, MODULE, DOC)
    head = helpers.save(root)
    monkeypatch.setenv("PATH", str(Path(shutil.which("git")).parent))
    result = subprocess.run([sys.executable, "-B", "-m", "product.checks.hygiene", "--event", "local",
                             "--base", base, "--head", head], cwd=root, capture_output=True)
    assert result.returncode == 2
    assert json.loads(result.stdout)["error"] == "hygiene unavailable"
    assert b"Tagged" not in result.stdout + result.stderr


@pytest.mark.parametrize("kind, explicit, active", [
    ("lib", False, True), ("rlib", True, True),
    ("rlib,cdylib", False, True), ("staticlib,rlib", True, True),
    ("dylib", False, False), ("dylib", True, False),
    ("cdylib", False, False), ("cdylib", True, False),
    ("staticlib", False, False), ("staticlib", True, False),
])
def test_cargo_and_manifest_only_crate_type_transition(crate, kind, explicit, active):
    root, _ = crate
    put(root, MODULE, DOC)
    base = helpers.save(root)
    declaration = "crate-type = " + json.dumps(kind.split(",")) + "\n"
    put(root, MANIFEST, PACKAGE + declaration + ("doctest = true\n" if explicit else ""))
    head = helpers.save(root)
    listing = subprocess.run(
        ["cargo", "+1.97.1", "test", "--offline", "--quiet", "--manifest-path", MANIFEST, "--", "--list"],
        cwd=root, capture_output=True, env=dict(os.environ, CARGO_HOME=str(root / "cold"),
                                               CARGO_TARGET_DIR=str(root / "target")),
    )
    assert listing.returncode == 0
    assert listing.stdout.count(b": test") == (2 if active else 0)
    assert bool(run(root, base)) is not active
    if not active:
        put(root, MODULE, DOC.replace("take;", "{take};"))
        helpers.git(root, "add", MODULE)
        helpers.git(root, "commit", "-qm", "Edit the import")
        assert (MODULE, 3, "dead-code") in run(root, head)


def test_matching_line_in_an_unreferenced_file_does_not_count(crate):
    root, base = crate
    put(root, MODULE, DOC)
    orphan = f"{CRATE}/src/Other/Example.rs"
    put(root, orphan, DOC)
    helpers.save(root)
    assert {p for p, _, _ in run(root, base)} == {orphan}


def test_missing_or_shifted_listing_cannot_prove_an_example(crate, monkeypatch):
    root, base = crate
    put(root, MODULE, DOC)
    head = helpers.save(root)
    changes = hygiene.changeset.between(root, base, head)
    report = hygiene.inspect_changes(changes)
    for listing in (set(), {"src/Exact/Example.rs - demo::take (line 3): test"},
                    {"src/Exact/example.rs - demo::take (line 2): test"},
                    {"src/Exact/Example.rs - other::take (line 2): test"}):
        monkeypatch.setattr(hygiene, "_listed", lambda *args: listing)
        guarded = hygiene._with_doctests(root, base, head, changes, report)
        assert hygiene.Finding(MODULE, 3, "dead-code") in guarded.findings


def test_example_hidden_by_markdown_or_a_conditional_still_fails(crate):
    root, base = crate
    put(root, MODULE, "/// <!--\n" + DOC.replace("pub fn take", "/// -->\npub fn take"))
    helpers.save(root)
    assert (MODULE, 4, "dead-code") in run(root, base)
    put(root, MODULE, DOC.replace("/// take(5);", "/// #[cfg(any())]\n/// take(5);"))
    helpers.save(root)
    assert (MODULE, 3, "dead-code") in run(root, base)


def test_manifest_test_flag_alone_does_not_disable_doctests(crate):
    root, base = crate
    put(root, MODULE, DOC)
    put(root, MANIFEST, PACKAGE + "test = false\n")
    helpers.save(root)
    assert not run(root, base)
    result = cargo(root)
    assert result.returncode == 0 and b"2 passed; 0 failed; 0 ignored" in result.stdout
