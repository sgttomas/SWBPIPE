"""Exercise rustdoc discovery on an isolated committed library and on controls."""
import json
import os
import shutil
import subprocess
import sys

import pytest

from product.checks import hygiene, policy, test_hygiene as helpers, test_policy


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
    allow_only_git(monkeypatch)
    report = policy.evaluate(root, base, head, hygiene.changeset.between(root, base, head))
    reasons = {item["reason"] for item in report["triggers"] if item["trigger"] == 1}
    assert {"skip at line 1", "skip at line 2", "suppression at line 3", "skip at line 8"} <= reasons


def allow_only_git(monkeypatch):
    popen = subprocess.Popen

    def checked(argv, *args, **kwargs):
        assert argv[0] == "git"
        return popen(argv, *args, **kwargs)

    monkeypatch.setattr(subprocess, "Popen", checked)


@pytest.mark.parametrize("edition", ["2021", "2024"])
def test_neither_scanner_invokes_candidate_tools(tmp_path, monkeypatch, edition):
    root, _ = test_policy.repo.__wrapped__(tmp_path)
    put(root, "product/Cargo.toml", WORKSPACE)
    put(root, test_policy.KERNEL + "/Cargo.toml", PACKAGE.replace("2021", edition))
    base = test_policy.commit(root)
    put(root, test_policy.SOURCE, "/// Fenced.\n/// ```rust\n/// assert_eq!(1 + 1, 2);\n/// ```\npub fn f() {}")
    head = test_policy.commit(root)
    allow_only_git(monkeypatch)
    changes = hygiene.changeset.between(root, base, head)
    assert hygiene.Finding(test_policy.SOURCE, 3, "dead-code") in hygiene.inspect_changes(changes).findings
    assert not hygiene._committed_report(root, base, head, changes).findings
    assert policy.evaluate(root, base, head, changes)["review_required"]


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


def test_unreachable_sibling_does_not_match_on_item_name_and_line(crate):
    root, base = crate
    put(root, MODULE, DOC)
    sibling = f"{CRATE}/src/Exact/Other.rs"
    put(root, sibling, DOC)
    put(root, LIB, MODULE_DECL.replace("Example.rs", "Other.rs"))
    helpers.save(root)
    assert (MODULE, 3, "dead-code") in run(root, base)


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


def test_frequent_unchanged_import_is_rechecked_when_example_becomes_text(crate):
    root, _ = crate
    block = "/// Example.\n/// ```\n/// use example_core::f0;\n/// f0();\n/// ```\npub fn f{}() {{}}\n"
    old = "".join(block.format(i) for i in range(4)) + "\n" * 205
    put(root, LIB, old)
    base = helpers.save(root)
    put(root, LIB, old.replace("/// ```", "/// ```text", 1).replace("/// f0();", "/// Example only.", 1))
    helpers.save(root)
    assert (LIB, 3, "dead-code") in run(root, base)


@pytest.mark.parametrize("doc, expected", [
    ("/// ```text\n/// example\n/// ````\n/// ```ignore\n/// ```", {(4, "skip")}),
    ("///  Summary.\n///  ```ignore\n///  ```", {(2, "skip")}),
    ("///   ~~~ignore\n///   ~~~", {(1, "skip")}),
    ("//! ```ignore\n//! ```", {(1, "skip")}),
    ("/**\n * ```ignore\n * ```\n */", {(2, "skip")}),
    ('#[doc = "```ignore\\n```"]', {(1, "skip")}),
    ('#[doc = "```\\n#[allow(dead_code)]\\n```"]', {(1, "suppression")}),
    ('#[doc = r"```\n#[ignore]\n```"]', {(2, "skip")}),
    ("//! ```\n//! #[allow(dead_code)]\n//! ```", {(2, "suppression")}),
    ("/**\n * ```\n * #[allow(dead_code)]\n * ```\n */", {(3, "suppression")}),
    ("/// ```text\n/// a\n/// ````\n/// ```\n/// #[allow(unused)]\n/// #[ignore]\n/// ```",
     {(5, "suppression"), (6, "skip")}),
    ("#![doc(test(attr(allow(dead_code))))]", {(1, "suppression")}),
])
def test_review_facts_survive_documentation_forms(doc, expected):
    report = helpers.check(doc + "\npub fn f() {}", "rs")
    assert helpers.rules(report.review) == expected
    assert {row for row in helpers.rules(report.findings) if row[1] == "suppression"} == {
        row for row in expected if row[1] == "suppression"
    }


def test_deleted_multiline_example_reason():
    old = """/// ```
/// #[allow(
///     dead_code,
///     reason = "Host callback dispatch"
/// )]
/// fn f() {}
/// ```
pub fn example() {}
"""
    changed = old.replace('///     reason = "Host callback dispatch"\n', "")
    report = helpers.check(changed, "rs", old=old, added=set())
    assert (2, "suppression") in helpers.rules(report.findings)
    assert (2, "suppression") in helpers.rules(report.review)
    unrelated = helpers.check(old + "\n", "rs", old=old, added={9})
    assert not unrelated.findings and not unrelated.review


@pytest.mark.parametrize("document", [
    "lib.doctest = false", "lib = { doctest = false }", '"lib"."doctest"=false',
])
def test_toml_library_skip_uses_semantics(document):
    item = helpers.change(MANIFEST, document)
    assert helpers.rules(hygiene.inspect_changes([item]).review) == {(1, "skip")}
    for text in ("# " + document, 'note = "doctest = false"', "[package.metadata]\ndoctest=false"):
        assert not hygiene.inspect_changes([helpers.change(MANIFEST, text)]).review


@pytest.mark.parametrize("change", ["parent", "method", "impl"])
def test_parent_exclusion_dependencies_and_hidden_items(crate, change):
    root, _ = crate
    source = "pub struct Tagged(pub i32);\nimpl Tagged {\n" + DOC.replace("pub struct Tagged(pub i32);", "}")
    put(root, MODULE, source)
    base = helpers.save(root)
    if change == "parent":
        put(root, "product/Cargo.toml", WORKSPACE + 'exclude = ["crates"]\n')
    else:
        at = "impl Tagged {" if change == "impl" else "pub fn take(_: Tagged) {"
        put(root, MODULE, source.replace(at, at + " #![doc(hidden)]"))
    helpers.save(root)
    assert (MODULE, 5, "dead-code") in run(root, base)


@pytest.mark.parametrize("path, text", [
    ("product/Cargo.toml", 'workspace = "bad"'),
    ("product/Cargo.toml", WORKSPACE + "package = []"),
    (MANIFEST, 'lib = "bad"\n' + PACKAGE.split("[lib]")[0]),
    (MANIFEST, "features = []\n" + PACKAGE),
    (MANIFEST, PACKAGE.replace('"author-trial"', "123")),
])
def test_invalid_manifest_types_are_unavailable(crate, path, text):
    root, base = crate
    put(root, MODULE, DOC)
    put(root, path, text)
    helpers.save(root)
    status, report = helpers.run(root, base)
    assert status == 2 and report["error"] == "hygiene unavailable"


@pytest.mark.parametrize("count", [197, 215, 500])
def test_repeated_lines_have_exact_dormancy_sets(crate, count):
    root, _ = crate
    single = "/// let result = 1;\n"
    source = "/// First.\n/// ```rust\n" + single * count + "/// ```\npub fn entry(){}\n"
    adjacent = "/// Other.\n/// ```text\n" + single * 3 + "/// ```\npub fn other(){}\n"
    put(root, MODULE, source + adjacent)
    base = helpers.save(root)
    for text, expected in [
        (source.replace("First.", "Active."), 0),
        (source.replace("```rust", "```text").replace("/// ```\n", "/// ~~~\n").replace("entry", "revised"), count),
        (source.replace("```rust", "```text").replace("/// ```\n", "/// let other = 2;\n/// ```\n"), count + 1),
    ]:
        put(root, MODULE, text + adjacent)
        helpers.save(root)
        assert run(root, base) == {(MODULE, line, "dead-code") for line in range(3, 3 + expected)}


@pytest.mark.parametrize("excluded, active", [
    ("crates", False), ("crates/", False), ("crates/*", True), ("crates/Fixture-Case", False),
])
def test_workspace_exclusion_matches_cargo_directory_rules(crate, excluded, active):
    root, _ = crate
    put(root, MODULE, DOC)
    base = helpers.save(root)
    put(root, "product/Cargo.toml", WORKSPACE + f'exclude = ["{excluded}"]\n')
    helpers.save(root)
    result = subprocess.run(["cargo", "+1.97.1", "metadata", "--offline", "--no-deps",
                             "--format-version", "1", "--manifest-path", "product/Cargo.toml"],
                            cwd=root, capture_output=True, check=True)
    assert bool(json.loads(result.stdout)["workspace_members"]) is active
    failures = run(root, base)
    assert failures == (set() if active else {(MODULE, i, "dead-code") for i in (3, 4, 8, 9)})


@pytest.mark.parametrize("gap", ["\n\n", "#[inline]\n\n", "// Why: Preserve layout.\n\n"])
def test_discontinuous_docs_cannot_match_another_fence(crate, gap):
    root, base = crate
    opening = "/// ```text\n" + gap
    put(root, LIB, opening + "/// ```\n/// use dead::path;\n/// ```\n/// ```\npub fn f() {}\n")
    helpers.save(root)
    assert (LIB, 5, "dead-code") in run(root, base)


def test_independent_comment_on_same_line_stays_disabled(crate):
    root, base = crate
    put(root, LIB, """/// ```
/// let n = 3;
/* Why: let old = f(); */ /// let current = n;
/// ```
pub fn f() {}
""")
    helpers.save(root)
    assert (LIB, 3, "dead-code") in run(root, base)


@pytest.mark.parametrize("addition", ["dependencies", "dev-dependencies", "dev_dependencies",
                                      "build-dependencies", "build_dependencies", "include"])
def test_unrelated_edit_then_real_disable(crate, addition):
    root, _ = crate
    put(root, MODULE, DOC)
    base = helpers.save(root)
    if addition == "include":
        put(root, LIB, '#![doc = include_str!("../README.md")]\n' + MODULE_DECL)
        put(root, f"{CRATE}/README.md", "Library summary.")
    else:
        put(root, "product/crates/extra/src/lib.rs", "")
        put(root, "product/crates/extra/Cargo.toml", '[package]\nname="extra"\nversion="0.1.0"\n')
        put(root, MANIFEST, PACKAGE + f'[{addition}]\nextra = {{ path = "../extra" }}\n')
    active = helpers.save(root)
    assert not run(root, base)
    trial = cargo(root)
    assert trial.returncode == 0 and b"2 passed; 0 failed; 0 ignored" in trial.stdout
    manifest = (root / MANIFEST).read_text()
    put(root, MANIFEST, manifest.replace("[lib]", "[lib]\ndoctest=false"))
    helpers.git(root, "add", MANIFEST)
    helpers.git(root, "commit", "-qm", "Disable documentation tests")
    assert run(root, active) == {(MODULE, line, "dead-code") for line in (3, 4, 8, 9)}


def test_standard_module_path_does_not_credit_an_unlinked_file(crate):
    root, base = crate
    put(root, LIB, "pub mod outer;\n")
    put(root, f"{CRATE}/src/outer.rs", "pub mod demo;\n")
    linked, dormant = f"{CRATE}/src/outer/demo.rs", f"{CRATE}/src/demo.rs"
    put(root, linked, DOC)
    put(root, dormant, DOC)
    helpers.save(root)
    assert run(root, base) == {(dormant, line, "dead-code") for line in (3, 4, 8, 9)}


@pytest.mark.parametrize("key", ["build_dependencies", "dev_dependencies"])
@pytest.mark.parametrize("inherited", [True, False])
def test_underscore_dependencies_follow_effective_edition(crate, key, inherited):
    root, base = crate
    put(root, MODULE, DOC)
    put(root, "product/crates/extra/src/lib.rs", "")
    put(root, "product/crates/extra/Cargo.toml", '[package]\nname="extra"\nversion="0.1.0"\n')
    declaration = 'edition.workspace=true' if inherited else 'edition = "2024"'
    manifest = PACKAGE.replace('edition = "2021"', declaration)
    if inherited:
        put(root, "product/Cargo.toml", WORKSPACE + '[workspace.package]\nedition="2024"\n')
    put(root, MANIFEST, manifest + f'[{key}]\nextra = {{ path = "../extra" }}\n')
    helpers.save(root)
    status, report = helpers.run(root, base)
    assert status == 2 and report["error"] == "hygiene unavailable"
    invalid = cargo(root)
    assert invalid.returncode and key.encode() in invalid.stderr


@pytest.mark.parametrize("build, path", [("", "build.rs"), ("true", "build.rs"),
                                         ('"scripts/custom.rs"', "scripts/custom.rs"), ("false", "build.rs")])
def test_build_script_choice_is_independent_of_dependencies(crate, build, path):
    root, _ = crate
    put(root, MODULE, DOC)
    put(root, "product/crates/extra/src/lib.rs", "")
    put(root, "product/crates/extra/Cargo.toml", '[package]\nname="extra"\nversion="0.1.0"\n')
    dependencies = """[build-dependencies]
extra = {path="../extra"}
[target.'cfg(unix)'.dependencies]
extra = {path="../extra"}
"""
    put(root, MANIFEST, PACKAGE + dependencies)
    base = helpers.save(root)
    if build:
        put(root, MANIFEST, PACKAGE.replace("[lib]", f"build = {build}\n[lib]") + dependencies)
    put(root, f"{CRATE}/{path}", 'fn main() { panic!("synthetic script selected"); }')
    helpers.save(root)
    assert bool(run(root, base)) == (build != "false")
    trial = cargo(root)
    if build == "false":
        assert trial.returncode == 0 and b"2 passed; 0 failed; 0 ignored" in trial.stdout
    else:
        assert trial.returncode != 0 and b"synthetic script selected" in trial.stderr


def test_git_beside_rust_tools_does_not_invoke_them(tmp_path, monkeypatch):
    root, _ = test_policy.repo.__wrapped__(tmp_path)
    put(root, "product/Cargo.toml", WORKSPACE)
    put(root, test_policy.KERNEL + "/Cargo.toml", PACKAGE.replace("2021", "2024"))
    base = test_policy.commit(root)
    put(root, test_policy.SOURCE, "/// ```\n/// assert_eq!(1 + 1, 2);\n/// ```\npub fn f() {}\n")
    head = test_policy.commit(root)
    tools = root / "tools-on-path"
    tools.mkdir()
    (tools / "git").symlink_to(shutil.which("git"))
    for name in ("rustdoc", "rustc", "cargo", "rustup"):
        tool = tools / name
        tool.write_text('#!/bin/sh\nprintf invoked > "$SENTINEL"\nexit 99\n')
        tool.chmod(0o755)
    marker = root / "tool-invoked"
    monkeypatch.setenv("PATH", str(tools))
    monkeypatch.setenv("SENTINEL", str(marker))
    changes = hygiene.changeset.between(root, base, head)
    assert hygiene.Finding(test_policy.SOURCE, 2, "dead-code") in hygiene.inspect_changes(changes).findings
    assert not hygiene._committed_report(root, base, head, changes).findings
    assert policy.evaluate(root, base, head, changes)["review_required"]
    assert not marker.exists()


def test_malformed_input_is_unavailable_and_redacted(crate):
    root, base = crate
    put(root, MODULE, 'pub fn f() { /* sensitive-sample')
    helpers.save(root)
    status, report = helpers.run(root, base)
    assert status == 2 and report["error"] == "hygiene unavailable" and report["path"] == MODULE


@pytest.mark.parametrize("missing", [True, False])
def test_documented_crate_parser_failure_is_redacted(crate, missing):
    root, base = crate
    put(root, MODULE, DOC if missing else "/// ```\npub fn f() { /* sensitive-sample")
    head = helpers.save(root)
    tools = root / "tools-on-path"
    tools.mkdir()
    (tools / "git").symlink_to(shutil.which("git"))
    for name in ("rustdoc", "rustc", "rustup", "cargo"):
        binary = tools / name
        binary.write_text('#!/bin/sh\nprintf invoked > marker\nexit 99\n')
        binary.chmod(0o755)
    python = [sys.executable, "-S"] if missing else [sys.executable]
    result = subprocess.run([*python, "-B", "-m", "product.checks.hygiene", "--event", "local",
                             "--base", base, "--head", head], cwd=root, capture_output=True,
                            env={"PATH": str(tools)})
    assert not result.stderr and b"sensitive-sample" not in result.stdout
    assert result.returncode == 2 and not (root / "marker").exists()
    assert json.loads(result.stdout) == {
        "error": "hygiene unavailable", "kind": "_SourceError", "path": LIB if missing else MODULE,
    }


@pytest.mark.parametrize("indent, executable", [("   ", True), ("    ", False), ("\t", False)])
def test_indentation_controls_whether_a_fence_closes(crate, indent, executable):
    root, base = crate
    put(root, LIB, f"/// ```text\n/// {indent}```\n/// ```\n/// use dead::path;\n/// ```\npub fn f() {{}}\n")
    helpers.save(root)
    trial = cargo(root)
    if executable:
        assert trial.returncode and b"E043" in trial.stdout + trial.stderr
        assert not run(root, base)
    else:
        assert trial.returncode == 0
        assert (LIB, 4, "dead-code") in run(root, base)


@pytest.mark.parametrize("first", [
    "/// ```text\n///     ```\n/// ```",
    "/// ```text\n/// \t```\n/// ```",
    "/// ```text ``",
    "//! ```text",
    "/** ```text */ pub fn g() {}",
    '#[doc = "```text"] pub fn g() {}',
])
def test_fence_state_cannot_swallow_the_next_directive(first):
    start = first.count("\n") + 2
    ignored = first + "\n/// ```ignore\n/// ```\npub fn f() {}"
    assert helpers.rules(helpers.check(ignored, "rs").review) == {(start, "skip")}
    code = first + "\n/// ```\n/// #[allow(dead_code)]\n/// #[ignore]\n/// ```\npub fn f() {}"
    report = helpers.check(code, "rs")
    assert helpers.rules(report.review) == {(start + 1, "suppression"), (start + 2, "skip")}
    assert (start + 1, "suppression") in helpers.rules(report.findings)


@pytest.mark.parametrize("attribute", ["test", "core::prelude::v1::test", "::core::prelude::v1::test"])
def test_unit_test_function_does_not_host_live_documentation(crate, attribute):
    root, base = crate
    text = "/// ```\n/// use dead::path;\n/// ```\npub fn f() {}"
    put(root, LIB, text)
    active = helpers.save(root)
    assert not run(root, base)
    put(root, LIB, text.replace("pub fn", f"#[{attribute}]\npub fn"))
    helpers.save(root)
    trial = cargo(root)
    assert trial.returncode == 0 and b"0 passed; 0 failed" in trial.stdout
    assert (LIB, 2, "dead-code") in run(root, active)


@pytest.mark.parametrize("old, added", [
    ("[features]\ntrue = []\n", "false = []\n"),
    ("[package.metadata.true]\na = 1\n", "[package.metadata.false]\nb = 2\n"),
    ("[features]\n\"true\" = []\n", "\"false\" = []\n"),
])
def test_unrelated_false_keys_do_not_change_a_library_skip(crate, old, added):
    root, _ = crate
    manifest = PACKAGE + "doctest = false\n" + old
    put(root, MANIFEST, manifest)
    base = helpers.save(root)
    put(root, MANIFEST, manifest + added)
    head = helpers.save(root)
    assert cargo(root).returncode == 0
    assert not run(root, base)
    changes = hygiene.changeset.between(root, base, head)
    assert not hygiene.inspect_changes(changes).review


def test_probe_collision_does_not_hide_a_real_skip(tmp_path):
    root, base = test_policy.repo.__wrapped__(tmp_path)
    name = test_policy.KERNEL + "/Cargo.toml"
    keys = '[package.metadata]\n"flag=true" = 1\n"flag=false" = 2\n'
    put(root, name, PACKAGE + "doctest = false\n" + keys)
    head = test_policy.commit(root)
    changes = hygiene.changeset.between(root, base, head)
    assert helpers.rules(hygiene.inspect_changes(changes).review) == {(8, "skip")}
    triggers = policy.evaluate(root, base, head, changes)["triggers"]
    assert any(t["path"] == name and t["reason"] == "skip at line 8" for t in triggers)


def test_malformed_original_does_not_use_probe_recovery(crate):
    root, base = crate
    put(root, MANIFEST, PACKAGE + "doctest = false\ndoctest = true\n")
    helpers.save(root)
    code, report = helpers.run(root, base)
    assert code == 2 and report["error"] == "hygiene unavailable"


@pytest.mark.parametrize("message", ["output", "test output", "bench output", "core::prelude::v1::test"])
def test_attribute_message_is_not_a_test_attribute(crate, message):
    root, _ = crate
    source = "/// An example.\n/// ```\n/// let count = 42;\n/// assert_eq!(count, 42);\n/// ```\npub fn f() {}\n"
    put(root, LIB, source)
    base = helpers.save(root)
    put(root, LIB, source.replace("pub fn", f'#[must_use = "{message}"]\npub fn'))
    helpers.save(root)
    assert not run(root, base)
    result = cargo(root)
    assert result.returncode == 0 and b"1 passed; 0 failed" in result.stdout
