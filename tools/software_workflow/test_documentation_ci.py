"""The route a change takes, and the document route's checks (DEL-10-04 REQ-012, REQ-013, AC-004, VER-002, VER-003).

The expected routes are the scope's rule, written here for each invented change: a change confined to declarative
specifications under execution/ or to Markdown that is not a build input takes the document route, whether it edits,
adds, renames or removes such files; every other change, a diff that cannot be read and a file the rule cannot place
take the product route."""
import json
import os
from pathlib import Path
import subprocess

import pytest

import documentation_ci as docs


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()


# The real guard checks the real repository (tools/validation/test_execution_boundary.py); here record calls.
GUARDED = []
CRATE = 'core/crate'
LIB = """//! A crate whose compile reads Markdown.
pub const README: &str = include_str!("../README.md");
pub const NOTES: &str = include_str!(
    "../../../validation/hand_calcs/notes.md"
);
pub const MANUAL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/manual.md"));
// include_str!("../../../docs/comment-only.md") is a comment, not a read.
pub const TEXT: &str = "include_str!(\"../../../docs/string-only.md\")";
"""


@pytest.fixture
def repo(tmp_path, monkeypatch):
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.email", "test@example.invalid")
    git(tmp_path, "config", "user.name", "Documentation CI fixture")
    files = {path: "before\n" for path in (
        "README.md", "AGENTS.md", "docs/note.md", "docs/manual.md", "docs/claims_registry.md", "docs/comment-only.md",
        "docs/string-only.md", "docs/THIRD_PARTY_NOTICES.md", "docs/third-party/licence.md", "tools/x/README.md",
        "validation/hand_calcs/notes.md", "apps/desktop/src/design/TOKENS.md", "apps/desktop/SMOKE.md",
        "core/code.py", "execution/PKG-04/DEL-04-08/ScopeOfWork.md", f"{CRATE}/README.md")}
    files.update({
        "execution/PKG-01/DEL-01-01/deliverable.yaml": "id: x\n", "execution/_Coordination/data.json": "{}\n",
        "execution/_Coordination/rows.csv": "a\n", f"{CRATE}/Cargo.toml": "[package]\nname = 'crate'\n",
        f"{CRATE}/src/lib.rs": LIB,
        "apps/desktop/src/view.ts": "import guide from '../../../docs/guide.md?raw';\nexport default guide;\n",
        "docs/guide.md": "imported\n"})
    for path, text in files.items():
        file = tmp_path / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "base")
    del GUARDED[:]
    monkeypatch.setattr(docs, "boundary_check", GUARDED.append)
    return tmp_path, git(tmp_path, "rev-parse", "HEAD")


def commit(root):
    git(root, "add", "-A")
    git(root, "commit", "-qm", "candidate")
    return git(root, "rev-parse", "HEAD")


def route(root, base, event="pull_request"):
    return docs.plan(root, event, base, commit(root))


def test_markdown_and_specifications_over_several_commits_take_the_document_route(repo):
    root, base = repo
    (root / "docs/note.md").write_text("first\n")
    commit(root)
    (root / "execution/PKG-04/DEL-04-08/ScopeOfWork.md").write_text("X1–X3\n")
    head = commit(root)
    selected = docs.plan(root, "pull_request", base, head)
    assert selected["mode"] == "documentation"
    assert selected["paths"] == ["docs/note.md", "execution/PKG-04/DEL-04-08/ScopeOfWork.md"]
    docs.verify(root, selected)
    # An omitted path or stale head must not be accepted as a documentation pass.
    for wrong in ({**selected, "paths": ["docs/note.md"]}, {**selected, "head": base}):
        with pytest.raises(ValueError):
            docs.verify(root, wrong)


@pytest.mark.parametrize("path", ["README.md", "AGENTS.md", "docs/note.md", "tools/x/README.md",
                                  # Read by tests only, not by the build: the tests run on main.
                                  "docs/claims_registry.md",
                                  # Named only in a comment or inside a string, which compile nothing.
                                  "docs/comment-only.md", "docs/string-only.md"])
def test_markdown_that_is_not_a_build_input_takes_the_document_route(repo, path):
    root, base = repo
    (root / path).write_text("edited prose\n")
    selected = route(root, base)
    assert selected["mode"] == "documentation", selected["reason"]


@pytest.mark.parametrize("change", ["add", "delete", "rename", "rename-into-docs"])
def test_adding_renaming_or_removing_markdown_that_is_not_a_build_input_is_a_document_change(repo, change):
    root, base = repo
    if change == "add":
        (root / "docs/new.md").write_text("new\n")
    elif change == "delete":
        (root / "docs/note.md").unlink()
    elif change == "rename":
        (root / "docs/note.md").rename(root / "docs/renamed.md")
    else:
        (root / "tools/x/README.md").rename(root / "docs/moved.md")
    selected = route(root, base)
    assert selected["mode"] == "documentation", selected["reason"]


@pytest.mark.parametrize("path, why", [
    (f"{CRATE}/README.md", "in a Cargo package directory"),
    ("validation/hand_calcs/notes.md", "named by a literal include_str! outside the package"),
    ("docs/manual.md", "named by concat!(env!(\"CARGO_MANIFEST_DIR\"), ...)"),
    ("docs/guide.md", "imported by desktop source"),
    ("apps/desktop/SMOKE.md", "in the desktop build tree"),
    ("apps/desktop/src/design/TOKENS.md", "in the desktop build tree"),
    ("docs/THIRD_PARTY_NOTICES.md", "a notice the application bundles"),
    ("docs/third-party/licence.md", "a licence the application bundles"),
])
def test_markdown_the_build_reads_takes_the_product_route(repo, path, why):
    root, base = repo
    (root / path).write_text("changed input\n")
    selected = route(root, base)
    assert selected["mode"] == "product", why
    assert "Markdown that the build reads" in selected["reason"]


def test_renaming_or_removing_a_markdown_build_input_takes_the_product_route(repo):
    root, base = repo
    (root / "validation/hand_calcs/notes.md").rename(root / "docs/notes.md")
    assert route(root, base)["mode"] == "product"


@pytest.mark.parametrize("source", [
    ("core/crate/src/more.rs", "pub const X: &str = include_str!(path!());\n"),
    ("core/crate/src/more.rs", "pub const X: &str = include_str!(concat!(\"a\", stringify!(b)));\n"),
    # Round-1 finding T2a: readers whose files cannot be resolved to a fixed set, whether or not ".md" appears.
    ("apps/desktop/src/glob.ts", "const dir = '../../../docs';\nexport const all = import.meta.glob(dir);\n"),
    ("apps/desktop/src/glob.ts", "export const all = import.meta.glob([PATTERN], { query: '?raw' });\n"),
    ("apps/desktop/src/glob.ts", "export const all = import.meta.glob(`../../../${area}/**`);\n"),
    ("apps/desktop/src/load.ts", "export const load = (name: string) => import(name);\n"),
    ("apps/desktop/src/load.ts", "export const load = (name: string) => import(base + name + '?raw');\n"),
])
def test_a_markdown_change_takes_the_product_route_when_a_build_reader_cannot_be_placed(repo, source):
    """An include the rule cannot resolve, or a desktop build read whose files it cannot resolve to a fixed set,
    leaves no Markdown change placeable: uncertainty takes the product route."""
    root, base = repo
    path, text = source
    (root / path).write_text(text)
    base = commit(root)
    (root / "docs/note.md").write_text("edited prose\n")
    selected = route(root, base)
    assert selected["mode"] == "product"
    assert "cannot be established" in selected["reason"]


@pytest.mark.parametrize("reader", [
    "export const all = import.meta.glob('../../../docs/**', { query: '?raw', import: 'default' });\n",
    "export const all = import.meta.glob(['../../../docs/*', '!../../../docs/x.txt'], { eager: true });\n",
    "export const all = import.meta.glob('/../../docs/*');\n",
    "export const load = (name: string) => import(`../../../docs/${name}?raw`);\n",
])
def test_markdown_in_the_reach_of_a_literal_glob_or_template_import_takes_the_product_route(repo, reader):
    """A Vite glob, or a template-literal dynamic import that Vite expands to one, reads every file it matches,
    though no ".md" appears in the source."""
    root, base = repo
    (root / "apps/desktop/src/reader.ts").write_text(reader)
    base = commit(root)
    (root / "docs/note.md").write_text("edited prose\n")
    selected = route(root, base)
    assert selected["mode"] == "product" and "Markdown that the build reads" in selected["reason"], selected
    # Markdown outside the reader's reach keeps the document route.
    (root / "tools/x/README.md").write_text("elsewhere\n")
    head = commit(root)
    assert docs.plan(root, "pull_request", git(root, "rev-parse", "HEAD~1"), head)["mode"] == "documentation"


def test_ignored_dynamic_imports_and_the_word_import_in_text_are_not_build_reads(repo):
    root, base = repo
    (root / "apps/desktop/src/runtime.ts").write_text(
        "export const load = (u: string) => import(/* @vite-ignore */ u);\n"
        "export const Note = () => <p>an accepted private import (DEC-036)</p>;\n")
    base = commit(root)
    (root / "docs/note.md").write_text("edited prose\n")
    assert route(root, base)["mode"] == "documentation"


@pytest.mark.parametrize("change", ["new-reader", "changed-reader", "glob-reader", "template-reader", "markdown-in-reach"])
def test_future_or_changed_build_readers_cannot_silently_enter_the_document_route(repo, change):
    """The protection of the removed reader audit (origin/main test_documentation_ci.py:157), against the build
    rule: a build reader already on the pull request's base, which a diff of the documents alone never shows, still
    sends the Markdown it reads to the product route."""
    root, _ = repo
    target = "docs/note.md"
    if change == "new-reader":
        (root / "core/crate/src/reads.rs").write_text('pub const NOTE: &str = include_str!("../../../docs/note.md");\n')
    elif change == "changed-reader":
        (root / f"{CRATE}/src/lib.rs").write_text(LIB + 'pub const NOTE: &str = include_str!("../../../docs/note.md");\n')
    elif change == "glob-reader":
        (root / "apps/desktop/src/all.ts").write_text("export default import.meta.glob('../../../docs/*', { query: '?raw' });\n")
    elif change == "template-reader":
        (root / "apps/desktop/src/one.ts").write_text("export const one = (n: string) => import(`../../../docs/${n}`);\n")
    else:
        target = "docs/new-input.md"  # a new file entering an existing reader's reach
        (root / "apps/desktop/src/all.ts").write_text("export default import.meta.glob('../../../docs/*.md');\n")
    # The reader is already on the base; checking only the pull request's diff would miss it.
    base = commit(root)
    (root / target).write_text("subsequent prose change\n")
    selected = route(root, base)
    assert selected["mode"] == "product" and "Markdown that the build reads" in selected["reason"], selected


def test_desktop_tests_are_not_build_sources(repo):
    root, base = repo
    (root / "apps/desktop/src/view.test.ts").write_text("export const all = import.meta.glob('../../../docs/*.md');\n")
    base = commit(root)
    (root / "docs/note.md").write_text("edited prose\n")
    assert route(root, base)["mode"] == "documentation"


@pytest.mark.parametrize("path", ["core/code.py", "docs/data.json", "docs/note.txt", ".github/workflows/x.yml"])
def test_code_mixed_changes_and_other_kinds_keep_product_checks(repo, path):
    root, base = repo
    (root / "README.md").write_text("updated prose\n")
    (root / path).parent.mkdir(parents=True, exist_ok=True)
    (root / path).write_text("changed input\n")
    assert route(root, base)["mode"] == "product"


@pytest.mark.parametrize("change", ["symlink", "executable", "binary", "empty"])
def test_structural_and_unreadable_changes_do_not_claim_the_document_route(repo, change):
    root, base = repo
    path = root / "docs/note.md"
    if change == "symlink":
        path.unlink()
        path.symlink_to("../README.md")
    elif change == "executable":
        path.chmod(0o755)
    elif change == "binary":
        path.write_bytes(b"bad\x00\xff")
    head = base if change == "empty" else commit(root)
    assert docs.plan(root, "pull_request", base, head)["mode"] == "product"


def test_a_candidate_that_is_not_checked_out_takes_the_product_route(repo):
    """Build inputs are read from the checked-out tree, so classifying another commit cannot place them."""
    root, base = repo
    (root / "docs/note.md").write_text("edited\n")
    head = commit(root)
    git(root, "checkout", "-q", base)
    selected = docs.plan(root, "pull_request", base, head)
    assert selected["mode"] == "product" and "cannot be established" in selected["reason"]


def test_missing_diff_or_dispatch_keeps_product_verification(repo):
    root, base = repo
    (root / "README.md").write_text("changed\n")
    head = commit(root)
    for event, previous in [("workflow_dispatch", base), ("pull_request", ""), ("pull_request", "missing"),
                            ("merge_group", ""), ("merge_group", "missing")]:
        assert docs.plan(root, event, previous, head)["mode"] == "product"


def queue(root, base, path, content):
    """The merge queue's temporary merge commit of a PR changing `path` onto a
    queue base that has advanced since the PR forked."""
    git(root, "checkout", "-qb", "candidate")
    (root / path).write_text(content)
    commit(root)
    git(root, "checkout", "-qb", "queue-base", base)
    (root / "execution/_Coordination/rows.csv").write_text("a\nb\n")
    queue_base = commit(root)
    git(root, "merge", "-q", "--no-ff", "--no-edit", "candidate")
    return queue_base, git(root, "rev-parse", "HEAD")


def test_merge_group_classifies_the_queued_diff_as_a_pull_request(repo):
    root, base = repo
    queue_base, head = queue(root, base, "docs/note.md", "queued prose\n")
    selected = docs.plan(root, "merge_group", queue_base, head)
    assert selected == docs.plan(root, "pull_request", queue_base, head)
    assert (selected["mode"], selected["base"], selected["paths"]) == ("documentation", queue_base, ["docs/note.md"])
    docs.verify(root, selected)
    with pytest.raises(ValueError):
        docs.verify(root, {**selected, "paths": []})


def test_merge_group_product_change_keeps_product_verification(repo):
    root, base = repo
    queue_base, head = queue(root, base, "core/code.py", "queued code\n")
    selected = docs.plan(root, "merge_group", queue_base, head)
    assert "core/code.py" in selected["paths"]
    assert not any(path.startswith("execution/") for path in selected["paths"])  # the base's advance
    assert selected == docs.plan(root, "pull_request", queue_base, head)
    assert selected["mode"] == "product"


def test_failed_document_consumer_cannot_pass(monkeypatch, repo):
    root, base = repo
    (root / "docs/note.md").write_text("changed\n")
    head = commit(root)
    monkeypatch.setitem(docs.DOCUMENT_TESTS, "docs/note.md", ["-c", "raise SystemExit(1)"])
    with pytest.raises(subprocess.CalledProcessError):
        docs.verify(root, docs.plan(root, "pull_request", base, head))


def test_aggregate_requires_classification_and_exact_route_job_states():
    """REQ-012: each job of the route ran and passed; on the document route every product job was skipped."""
    for mode, expected in (("documentation", "skipped"), ("product", "success")):
        results = {"changes": {"result": "success", "outputs": {"mode": mode}},
                   **{name: {"result": expected} for name in docs.PRODUCT_JOBS}}
        assert docs.require_results(results)
        for name in results:
            for state in ("success", "failure", "cancelled", "skipped", None):
                changed = json.loads(json.dumps(results))
                changed[name]["result"] = state
                assert docs.require_results(changed) == (state == results[name]["result"]), (mode, name, state)
            changed = dict(results)
            del changed[name]
            assert not docs.require_results(changed)
        for output in ({}, {"mode": "invalid"}, None):
            assert not docs.require_results({**results, "changes": {"result": "success", "outputs": output}})
    for unreadable in (None, [], "x"):
        assert not docs.require_results(unreadable)


@pytest.mark.parametrize("change", ["yaml", "json", "csv", "add", "delete", "rename", "mixed-kinds"])
def test_declarative_specification_changes_are_documents(repo, change):
    root, base = repo
    work = root / "execution/PKG-01/DEL-01-01"
    records = root / "execution/_Coordination"
    if change == "yaml":
        (work / "deliverable.yaml").write_text("id: DEL-01-01\n")
    elif change == "json":
        (records / "data.json").write_text('{"a": 1}\n')
    elif change == "csv":
        (records / "rows.csv").write_text("a,b\n1,2\n")
    elif change == "add":
        (root / "execution/PKG-02/DEL-02-01/ScopeOfWork.md").parent.mkdir(parents=True)
        (root / "execution/PKG-02/DEL-02-01/ScopeOfWork.md").write_text("new\n")
    elif change == "delete":
        (records / "rows.csv").unlink()
    elif change == "rename":
        (records / "data.json").rename(records / "renamed.json")
    else:
        (work / "deliverable.yaml").write_text("id: DEL-01-01\n")
        (records / "notes.txt").write_text("notes\n")
        (records / "hashes.sha256").write_text("0" * 64 + "  x\n")
    head = commit(root)
    selected = docs.plan(root, "pull_request", base, head)
    assert selected["mode"] == "documentation", selected["reason"]
    del GUARDED[:]
    docs.verify(root, selected)
    # The guard is the safety scans' (test_the_guard_runs_on_every_document_route_change), not verify's.
    assert GUARDED == []


@pytest.mark.parametrize("change", ["python", "script", "executable", "symlink", "binary", "code-and-spec", "unknown"])
def test_runnable_or_mixed_execution_changes_keep_product_checks(repo, change):
    root, base = repo
    records = root / "execution/_Coordination"
    if change == "python":
        (records / "derive.py").write_text("print(1)\n")
    elif change == "script":
        (records / "run.sh").write_text("echo\n")
    elif change == "executable":
        (records / "data.json").chmod(0o755)
    elif change == "symlink":
        (records / "data.json").unlink()
        (records / "data.json").symlink_to("rows.csv")
    elif change == "binary":
        (records / "data.json").write_bytes(b"\x00\xff")
    elif change == "code-and-spec":
        (records / "data.json").write_text('{"b": 2}\n')
        (root / "core/code.py").write_text("changed\n")
    else:
        (root / "unknown.cfg").write_text("x\n")
        (records / "data.json").write_text('{"b": 2}\n')
    assert docs.plan(root, "pull_request", base, commit(root))["mode"] == "product"


@pytest.mark.parametrize("path,text", [("execution/_Coordination/data.json", '{"a": 1, "a": 2}'), ("execution/_Coordination/data.json", "{"),
                                       ("execution/PKG-01/DEL-01-01/deliverable.yaml", "a: [1\n"), ("execution/_Coordination/rows.csv", "a,b\n1,2,3\n")])
def test_invalid_declarative_specifications_fail_document_checks(repo, path, text):
    root, base = repo
    (root / path).write_text(text)
    selected = docs.plan(root, "pull_request", base, commit(root))
    assert selected["mode"] == "documentation"
    with pytest.raises(ValueError, match="Invalid declarative specification"):
        docs.verify(root, selected)


def test_boundary_failure_and_selected_consumers_fail_the_document_route(repo, monkeypatch):
    root, base = repo
    (root / "execution/_Fixture").mkdir(parents=True)
    (root / "execution/_Fixture/note.md").write_text("note\n")
    selected = docs.plan(root, "pull_request", base, commit(root))
    assert selected["mode"] == "documentation"
    monkeypatch.setitem(docs.DOCUMENT_TESTS, "execution/_Fixture/", ["-c", "raise SystemExit(1)"])
    with pytest.raises(subprocess.CalledProcessError):
        docs.verify(root, selected)
    monkeypatch.setitem(docs.DOCUMENT_TESTS, "execution/_Fixture/", ["-c", "pass"])

    def fail(root):
        raise subprocess.CalledProcessError(1, "execution_boundary")
    monkeypatch.setattr(docs, "boundary_check", fail)
    with pytest.raises(subprocess.CalledProcessError):
        docs.document_checks(root, selected["paths"], consumers=False, guard=True)


@pytest.mark.parametrize("paths", [["README.md"], ["docs/note.md", "AGENTS.md"], ["execution/_Coordination/data.json"], []])
def test_the_guard_runs_on_every_document_route_change(repo, paths):
    """Round-1 finding T1a: the safety scans' structure-and-boundary step runs the guard whatever the diff holds,
    a README-only change included, and the document route runs that step (test_repository_checks.py)."""
    root, _ = repo
    del GUARDED[:]
    docs.document_checks(root, paths, consumers=False, guard=True)
    assert GUARDED == [root]


def test_the_real_guard_rejects_a_runnable_specification(tmp_path):
    """The verify path's boundary_check runs the maintained guard, not a stand-in."""
    git(tmp_path, "init", "-q")
    (tmp_path / "execution/PKG-01").mkdir(parents=True)
    (tmp_path / "execution/PKG-01/derive.py").write_text("print(1)\n")
    git(tmp_path, "add", ".")
    with pytest.raises(subprocess.CalledProcessError):
        docs.boundary_check(tmp_path)
