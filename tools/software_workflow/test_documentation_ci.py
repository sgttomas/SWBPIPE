"""The two routes of harness, their checks and aggregate (DEL-01-01)."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

import documentation_ci as docs


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()


# The real guard checks the real repository (tools/validation/test_execution_boundary.py); here record calls.
GUARDED = []


@pytest.fixture
def repo(tmp_path, monkeypatch):
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.email", "test@example.invalid")
    git(tmp_path, "config", "user.name", "Documentation CI fixture")
    files = {path: "before\n" for path in (
        "README.md", "AGENTS.md", "docs/note.md", "docs/sub/deep.md", "docs/THIRD_PARTY_NOTICES.md",
        "tools/x/README.md", "product/docs/guide.md", "product/crates/units/README.md", "execution/PRODUCT_STRUCTURE.md",
        ".github/ISSUE_TEMPLATE/README.md", "product/checks/check.py", "execution/PKG-04/DEL-04-08/ScopeOfWork.md")}
    files.update({
        "execution/PKG-01/DEL-01-01/deliverable.yaml": "id: x\n", "execution/_Coordination/data.json": "{}\n",
        "execution/_Coordination/rows.csv": "a\n"})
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


def test_root_license_uses_document_checks_and_retains_every_declared_reader(repo):
    from product.checks import selection

    root, _ = repo
    (root / "product/checks/outside.json").write_text(json.dumps({"documents": ["LICENSE", "README.md"]}))
    path = root / "LICENSE"
    path.write_text("Copyright (c) 2026 Company\n")
    base = commit(root)
    for text in ("Copyright (c) 2027 Company\n", "Entirely different terms.\n"):
        path.write_text(text)
        head = commit(root)
        for event in ("pull_request", "merge_group", "push"):
            proposal = docs.plan(root, event, base, head)
            assert proposal["mode"] == "documentation"
            docs.verify(root, proposal)
        assert docs.plan(root, "workflow_dispatch", base, head)["mode"] == "product"
    reader = selection.Check("terms", "product/checks/swbpipe-checks.json", ("read",), ("LICENSE",))
    argument = selection.Check("notice", "product/checks/swbpipe-checks.json", ("read", "LICENSE"), ("elsewhere",))
    for readers in ([], [reader], [argument]):
        chosen = selection.select({"app": set()}, readers, set(), {"LICENSE"}, locations=set(),
                                  documents=docs.document_roots(root, head))
        assert chosen == selection.Plan(set(), tuple(readers), False, ())
    path.write_bytes(b"binary\x00license")
    assert route(root, base)["mode"] == "product"
    path.write_text("executable\n")
    path.chmod(0o755)
    assert route(root, base)["mode"] == "product"
    path.chmod(0o644)
    (root / "README.md").write_text("another document\n")
    assert route(root, base)["mode"] == "documentation"
    (root / "product/checks/check.py").write_text("changed\n")
    assert route(root, base)["mode"] == "product"


@pytest.mark.parametrize("argument", ['"../../../../LICENSE"', 'concat!(env!("CARGO_MANIFEST_DIR"), "/../../../LICENSE")',
                                      'env!("UNKNOWN_PATH")'])
def test_native_document_input_requires_the_workspace_and_rejects_a_false_skip(repo, argument, monkeypatch):
    from product.checks import native_readers

    root, _ = repo
    checks = root / "product/checks"
    (checks / "outside.json").write_text(json.dumps({"documents": ["LICENSE"]}))
    (checks / "swbpipe-checks.json").write_text(json.dumps({
        "checks": [{"id": "unrelated", "argv": ["check"], "inputs": ["other"]}]}))
    unit = root / "product/crates/units"
    (unit / "Cargo.toml").write_text('[package]\nname = "units"\nversion = "0.1.0"\n')
    (unit / "tests").mkdir()
    (unit / "tests/reader.rs").write_text(
        f'#[test] fn year() {{ assert!(include_str!({argument}).contains("2026")); }}\n')
    (root / "LICENSE").write_text("Copyright 2026\n")
    base = commit(root)
    (root / "LICENSE").write_text("Copyright 2027\n")
    head = commit(root)
    env = {"GITHUB_EVENT_NAME": "pull_request", "HEAD_SHA": head, "BASE_SHA": base,
           "GITHUB_RUN_ID": "101", "GITHUB_RUN_ATTEMPT": "1"}
    for event in ("pull_request", "merge_group", "push"):
        assert docs.plan(root, event, base, head)["mode"] == "product"
    with monkeypatch.context() as broken:
        broken.setattr(native_readers, "readers", lambda *args: set())
        proof = docs.document_plan(root, None, env)
        assert proof
    assert not docs.confirm_documents(root, proof, env)


def test_runtime_reader_blocks_both_document_proofs(repo, tmp_path_factory):
    import main_evidence
    from product.checks import native_readers

    root, _ = repo
    checks = root / "product/checks"
    (checks / "outside.json").write_text(json.dumps({"documents": ["LICENSE"]}))
    (checks / "swbpipe-checks.json").write_text(json.dumps({
        "checks": [{"id": "unrelated", "argv": ["check"], "inputs": ["other"]}]}))
    unit = root / "product/crates/units"
    (unit / "Cargo.toml").write_text('[package]\nname="units"\nversion="0.1.0"\nedition="2024"\n')
    (unit / "src").mkdir()
    (unit / "src/lib.rs").touch()
    (root / "LICENSE").write_text("Copyright 2026\n")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=unit, check=True)
    base = commit(root)
    git(root, "switch", "-qc", "reader")
    (unit / "tests").mkdir()
    (unit / "tests/runtime.rs").write_text("""
#[test]
fn year() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../LICENSE")).unwrap();
    assert!(text.contains("2026"));
}
""")
    tested = commit(root)
    target = tmp_path_factory.mktemp("runtime")

    def exercise(directory):
        return subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "runtime",
                               "--target-dir", str(target)], cwd=directory / "product/crates/units",
                              text=True, capture_output=True)

    before = exercise(root)
    assert before.returncode == 0 and "test year ... ok" in before.stdout
    git(root, "switch", "-qc", "advanced", base)
    (root / "LICENSE").write_text("Copyright 2027\n")
    advanced = commit(root)
    assert docs.unconsumed(root, docs.plan(root, "pull_request", base, advanced))
    git(root, "merge", "-q", "--no-ff", "-m", "join", "reader")
    head = git(root, "rev-parse", "HEAD")
    after = exercise(root)
    assert after.returncode == 101 and "test year ... FAILED" in after.stdout
    env = {"GITHUB_EVENT_NAME": "pull_request", "HEAD_SHA": head, "BASE_SHA": tested,
           "GITHUB_RUN_ID": "101", "GITHUB_RUN_ATTEMPT": "1"}
    assert docs.plan(root, "pull_request", tested, head)["mode"] == "product"
    assert not docs.document_plan(root, None, env)
    assert native_readers.readers(root, {"crates/units"}, {"product/crates/units/tests/runtime.rs"},
                                  {"LICENSE"}, {}, {}, set()) == {"crates/units"}
    with pytest.raises(main_evidence.Unproved, match="main advanced"):
        main_evidence.merged(root, head, advanced)

    # Why: A runtime path assembled dynamically need not be recognizable to a source scan.
    git(root, "switch", "-q", "reader")
    git(root, "sparse-checkout", "set", "--no-cone", *docs.BUILD_SPARSE_CHECKOUT)
    assert not (root / "LICENSE").exists()
    absent = exercise(root)
    assert absent.returncode == 101 and "NotFound" in absent.stdout


def test_document_verdict_tracks_consumers_before_any_build(repo, monkeypatch):
    from test_hosted_ci_workflows import HARNESS, workflow
    from product.checks import local, selection

    root, _ = repo
    # Why: Routing follows the registered names independently of the checkout pattern tests.
    owner = root / "product/checks/outside.json"
    owner.write_text(json.dumps({"documents": ["NOTICE", "docs/"]}))
    declaration = root / "product/checks/swbpipe-checks.json"
    reader = {"id": "title", "argv": ["check"], "inputs": ["docs/source.md"]}
    declaration.write_text(json.dumps({"checks": [reader]}))
    base = commit(root)
    assert not selection.documents_only(root, base, base, {"docs/THIRD_PARTY_NOTICES.md"})
    (root / "NOTICE").write_text("New terms\n")
    (root / "docs/note.md").write_text("New description\n")
    head = commit(root)
    jobs = workflow(HARNESS)["jobs"]
    env = {"GITHUB_EVENT_NAME": "pull_request", "HEAD_SHA": head, "BASE_SHA": base,
           "GITHUB_RUN_ID": "101", "GITHUB_RUN_ATTEMPT": "1"}
    for key, value in env.items():
        monkeypatch.setenv(key, value)
    selected = docs.plan(root, "pull_request", base, head)
    docs.verify(root, selected)
    proof = docs.document_plan(root, selected, env)
    assert proof
    for event in ("merge_group", "push"):
        other = {**env, "GITHUB_EVENT_NAME": event}
        assert docs.confirm_documents(root, docs.document_plan(root, selected, other), other)
        assert not docs.confirm_documents(root, proof, other)
    results = {key: {"result": "skipped", "outputs": {}} for key in jobs["harness"]["needs"]}
    results["changes"] = {"result": "success", "outputs": {"mode": "documentation", "documents": proof}}
    results["safety"] = {"result": "success"}
    monkeypatch.setattr(docs, "ROOT", root)
    monkeypatch.setattr(sys, "argv", ["documentation_ci.py", "aggregate"])

    def passes(items):
        monkeypatch.setenv("RESULTS", json.dumps(items))
        return docs.main() == 0

    assert passes(results)
    for name in results:
        assert not passes({key: val for key, val in results.items() if key != name})
        assert not passes({**results, name: {"result": "cancelled"}})
    assert not passes({**results, "readers": {"result": "skipped", "outputs": {"checks": "stale"}}})
    for key, value in (("GITHUB_RUN_ATTEMPT", "2"), ("GITHUB_RUN_ID", "100"), ("HEAD_SHA", base),
                       ("BASE_SHA", head), ("GITHUB_EVENT_NAME", "workflow_dispatch")):
        with monkeypatch.context() as altered:
            altered.setenv(key, value)
            assert not passes(results)
    monkeypatch.setattr(local, "route_for", lambda *args: "documentation")
    monkeypatch.setattr(local.workspace, "stage_window", lambda *args: pytest.fail("prepared the product"))
    local.examine(root, local.options(["plan", "--base", base]), root, [])
    reader["inputs"].append("NOT*")
    declaration.write_text(json.dumps({"checks": [reader]}))
    amended = commit(root)
    (root / "NOTICE").write_text("Revised again\n")
    fresh = commit(root)
    assert not docs.document_plan(root, docs.plan(root, "push", amended, fresh),
                                  {**env, "GITHUB_EVENT_NAME": "push", "HEAD_SHA": fresh, "BASE_SHA": amended})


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


@pytest.mark.parametrize("path, mode", [
    ("README.md", "documentation"), ("AGENTS.md", "documentation"), ("docs/note.md", "documentation"),
    ("docs/sub/deep.md", "documentation"),
    ("docs/THIRD_PARTY_NOTICES.md", "product"), ("execution/PRODUCT_STRUCTURE.md", "product"),
    # Markdown anywhere else takes the product route, whatever reads it or does not.
    ("tools/x/README.md", "product"), ("product/docs/guide.md", "product"),
    ("product/crates/units/README.md", "product"), (".github/ISSUE_TEMPLATE/README.md", "product"),
    # Only Markdown: other kinds under docs/ or at the root are product changes.
    ("docs/data.json", "product"), ("docs/note.txt", "product"), ("notes.txt", "product"), ("product/checks/check.py", "product"),
])
def test_an_edit_takes_the_route_its_path_gives(repo, path, mode):
    root, base = repo
    (root / path).parent.mkdir(parents=True, exist_ok=True)
    (root / path).write_text("edited\n")
    selected = route(root, base)
    assert selected["mode"] == mode, selected["reason"]


@pytest.mark.parametrize("old, new, mode", [
    ("docs/note.md", "docs/renamed.md", "documentation"),
    ("docs/note.md", "README2.md", "documentation"),
    ("docs/THIRD_PARTY_NOTICES.md", "docs/moved.md", "product"),
    ("execution/PRODUCT_STRUCTURE.md", "docs/moved.md", "product"),
    ("execution/_Coordination/data.json", "execution/_Coordination/renamed.json", "documentation"),
    # A rename across the boundary is a deletion on one side and an addition on the other, and both count.
    ("tools/x/README.md", "docs/moved.md", "product"),
    ("docs/note.md", "tools/x/moved.md", "product"),
    ("docs/note.md", "execution/_Coordination/moved.md", "documentation"),
    ("execution/_Coordination/data.json", "docs/data.json", "product"),
    ("docs/note.md", "docs/note.txt", "product"),
])
def test_a_rename_is_routed_by_both_of_its_paths(repo, old, new, mode):
    root, base = repo
    (root / new).parent.mkdir(parents=True, exist_ok=True)
    (root / old).rename(root / new)
    selected = route(root, base)
    assert selected["mode"] == mode, selected["reason"]
    assert {old, new} <= set(selected["paths"])


@pytest.mark.parametrize("path, mode", [
    ("docs/note.md", "documentation"), ("README.md", "documentation"),
    ("execution/_Coordination/rows.csv", "documentation"),
    ("tools/x/README.md", "product"), ("product/checks/check.py", "product"),
])
def test_a_deletion_is_routed_by_its_path(repo, path, mode):
    root, base = repo
    (root / path).unlink()
    assert route(root, base)["mode"] == mode


def test_a_deletion_checks_the_side_that_exists(repo):
    """Round-2 finding: a deletion under execution/ skipped the suffix and encoding checks. The deleted side is
    checked: a runnable kind or a binary file removed from there is not a document change."""
    root, _ = repo
    records = root / "execution/_Coordination"
    (records / "derive.py").write_text("print(1)\n")
    (records / "blob.json").write_bytes(b"\x00\xff")
    (root / "docs/binary.md").write_bytes(b"\x00\xff")
    base = commit(root)
    for gone in ("execution/_Coordination/derive.py", "execution/_Coordination/blob.json", "docs/binary.md"):
        git(root, "checkout", "-q", base)
        (root / gone).unlink()
        selected = route(root, base)
        assert selected["mode"] == "product", (gone, selected["reason"])


def test_the_build_checkout_leaves_out_execution_and_document_route_files(tmp_path):
    """The build jobs' checkout patterns (documentation_ci.BUILD_SPARSE_CHECKOUT, which the workflow's build jobs
    carry: test_hosted_ci_workflows.py) and the route rule cannot drift apart. Git itself applies the patterns to an
    invented tree. The workspace check reads the omitted structure from Git."""
    registered = docs.document_roots(docs.ROOT, "HEAD") - {"docs/"}
    paths = [*registered, "AGENTS.md", "notes.txt", "docs/note.md", "docs/sub/deep.md", "docs/data.json", "docs/x.txt",
             *docs.BUILD_INPUT_DOCUMENTS,
             "docs/third-party/LICENSE.txt", "tools/README.md", "product/docs/guide.md", "product/crates/units/README.md",
             "product/crates/units/src/lib.rs", "execution/PRODUCT_STRUCTURE.md", "execution/PKG-01/ScopeOfWork.md",
             "execution/PKG-01/deliverable.yaml", ".github/workflows/x.yml", "src/README.md", "Cargo.toml"]
    origin = tmp_path / "origin"
    for path in paths:
        (origin / path).parent.mkdir(parents=True, exist_ok=True)
        (origin / path).write_text("x\n")
    git(origin, "init", "-q")
    git(origin, "-c", "user.email=t@example.invalid", "-c", "user.name=T", "add", ".")
    git(origin, "-c", "user.email=t@example.invalid", "-c", "user.name=T", "commit", "-qm", "tree")
    clone = tmp_path / "clone"
    subprocess.run(["git", "clone", "-q", "--no-checkout", str(origin), str(clone)], check=True)
    git(clone, "-c", "core.ignorecase=false", "sparse-checkout", "set", "--no-cone", *docs.BUILD_SPARSE_CHECKOUT)
    git(clone, "-c", "core.ignorecase=false", "checkout", "-q")
    absent = {path for path in paths if not (clone / path).exists()}
    assert absent == {path for path in paths if docs.declarative(path) or docs.document_markdown(path)
                      or path in registered and path not in docs.BUILD_INPUT_DOCUMENTS}
    assert git(clone, "show", "HEAD:execution/PRODUCT_STRUCTURE.md") == "x"
    # The named exceptions are kept in the build checkout and take the product route.
    assert docs.BUILD_INPUT_DOCUMENTS == ("docs/THIRD_PARTY_NOTICES.md",)
    for path in docs.BUILD_INPUT_DOCUMENTS:
        assert (clone / path).exists() and not docs.document_markdown(path)


@pytest.mark.parametrize("paths, mode", [
    (["docs/PRD.md"], "documentation"),
    (["docs/PRD.sha256"], "product"),
    (["docs/PRD.md", "docs/PRD.sha256"], "product"),
])
def test_a_change_to_the_accepted_prd_or_its_pin_is_routed_and_still_pinned(repo, paths, mode):
    """docs/PRD.md is document-route Markdown; its pin is not, so a change to the pin takes the product route. The
    safety scans of either route hold the PRD to its pin (tools/ci/repository_checks.py, test_repository_checks.py)."""
    root, _ = repo
    for path in ("docs/PRD.md", "docs/PRD.sha256"):
        (root / path).write_text("accepted\n")
    base = commit(root)
    for path in paths:
        (root / path).write_text("changed\n")
    selected = route(root, base)
    assert selected["mode"] == mode, selected["reason"]
    assert selected["paths"] == paths


@pytest.mark.parametrize("path", ["product/checks/check.py", "docs/data.json", "docs/note.txt", ".github/workflows/x.yml"])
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
    queue_base, head = queue(root, base, "product/checks/check.py", "queued code\n")
    selected = docs.plan(root, "merge_group", queue_base, head)
    assert "product/checks/check.py" in selected["paths"]
    assert not any(path.startswith("execution/") for path in selected["paths"])  # the base's advance
    assert selected == docs.plan(root, "pull_request", queue_base, head)
    assert selected["mode"] == "product"


def test_documents_with_retired_consumers_do_not_require_their_tests(repo):
    root, base = repo
    for name in ("security/threat_model.md", "security/redaction_export_controls.md",
                 "security/secret_private_library_handling.md", "architecture/plugin_boundary.md",
                 "local_analysis/local_fea_handoff_guidance.md"):
        path = root / "docs" / name
        path.parent.mkdir(exist_ok=True)
        path.write_text("invented\n")
    selected = route(root, base)
    assert selected["mode"] == "documentation"
    docs.verify(root, selected)  # The fixture has no product tests.


def test_aggregate_requires_classification_and_exact_route_job_states():
    """Check actual job names independently of the implementation’s list of conditional jobs."""
    for mode, expected in (("documentation", "skipped"), ("product", "success")):
        results = {"changes": {"result": "success", "outputs": {"mode": mode}},
                   "safety": {"result": "success"}, "workspace": {"result": expected},
                   "reader-plan": {"result": "success", "outputs": {}}, "readers": {"result": "success"},
                   "workspace-plan": {"result": expected}, "workspace-cases": {"result": expected},
                   "native-build": {"result": "success"}, "numerical": {"result": "success"}, "declarations": {"result": "success"}}
        assert docs.require_results(results)
        for name in results:
            for state in ("success", "failure", "cancelled", "skipped", None):
                changed = json.loads(json.dumps(results))
                changed[name]["result"] = state
                assert docs.require_results(changed) == (state == results[name]["result"]), (mode, name, state)
            changed = dict(results)
            del changed[name]
            assert not docs.require_results(changed)
        for output in ({}, {"mode": "invalid"}, {"mode": []}, "invalid", None):
            assert not docs.require_results({**results, "changes": {"result": "success", "outputs": output}})
    for unreadable in (None, [], "x"):
        assert not docs.require_results(unreadable)


@pytest.mark.parametrize("mode, state", [("documentation", "skipped"), ("product", "success")])
def test_every_extra_dependency_counts_in_the_hosted_aggregate(mode, state):
    from test_hosted_ci_workflows import ATTEMPT, add_reader_plan, add_workspace

    results = {"changes": {"result": "success", "outputs": {"mode": mode}},
               "safety": {"result": "success"}, "workspace": {"result": state},
               "reader-plan": {"result": "success", "outputs": {}}, "readers": {"result": "success"},
               "workspace-plan": {"result": state}, "workspace-cases": {"result": state},
               "native-build": {"result": "success"}, "numerical": {"result": "success"}, "declarations": {"result": "success"}}
    base, head = "a" * 40, "b" * 40
    add_reader_plan(results, "pull_request", base=base, head=head, numerical=False, active=(), digest="e" * 64)
    results["readers"]["outputs"] = {"checks": f"checks:{base}:{head}:{base}:not-selected:none:" + "e" * 64}
    if mode == "product":
        add_workspace(results, "pull_request")
    for extra in ("failure", "skipped", "cancelled", None, "success"):
        results["extra"] = {"result": extra}
        result = subprocess.run([sys.executable, docs.__file__, "aggregate"],
                                env={**os.environ, **ATTEMPT, "HEAD_SHA": head, "BASE_SHA": base, "GITHUB_EVENT_NAME": "pull_request",
                                     "RESULTS": json.dumps(results)}, capture_output=True)
        assert result.returncode == (0 if extra == "success" else 1)
        assert b"Traceback" not in result.stderr
    for malformed in (None, {"outputs": {}}, "success"):
        assert not docs.require_results({**results, "extra": malformed})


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
        (root / "product/checks/check.py").write_text("changed\n")
    else:
        (root / "unknown.cfg").write_text("x\n")
        (records / "data.json").write_text('{"b": 2}\n')
    assert docs.plan(root, "pull_request", base, commit(root))["mode"] == "product"


@pytest.mark.parametrize("path,text", [
    ("execution/_Coordination/data.json", '{"inert-sentinel": 1, "inert-sentinel": 2}'),
    ("execution/_Coordination/data.json", '{"inert-sentinel"'),
    ("execution/PKG-01/DEL-01-01/deliverable.yaml", "a: [inert-sentinel\n"),
    ("execution/PKG-01/DEL-01-01/deliverable.yaml", "a: b\ninert-sentinel: [c\n"),
    ("execution/_Coordination/rows.csv", "a,b\n1,2,inert-sentinel\n"),
])
def test_invalid_declarative_specifications_fail_document_checks(repo, path, text):
    root, base = repo
    (root / path).write_text(text)
    selected = docs.plan(root, "pull_request", base, commit(root))
    assert selected["mode"] == "documentation"
    with pytest.raises(ValueError, match="Invalid declarative specification") as failure:
        docs.verify(root, selected)
    # Why: a parser's message may quote the offending source, so only the path and failure kind are reported.
    assert "inert-sentinel" not in str(failure.value)


def test_an_unestablished_route_does_not_repeat_the_error(repo, monkeypatch):
    root, base = repo
    (root / "README.md").write_text("changed\n")
    head = commit(root)

    def fail(*args):
        raise ValueError("inert-sentinel")

    monkeypatch.setattr(docs, "changes", fail)
    selected = docs.plan(root, "pull_request", base, head)
    assert selected["mode"] == "product" and "ValueError" in selected["reason"]
    assert "inert-sentinel" not in json.dumps(selected)


def test_boundary_failure_fails_the_document_route(repo, monkeypatch):
    root, base = repo
    (root / "execution/_Fixture").mkdir(parents=True)
    (root / "execution/_Fixture/note.md").write_text("note\n")
    selected = docs.plan(root, "pull_request", base, commit(root))
    assert selected["mode"] == "documentation"
    def fail(root):
        raise subprocess.CalledProcessError(1, "execution_boundary")
    monkeypatch.setattr(docs, "boundary_check", fail)
    with pytest.raises(subprocess.CalledProcessError):
        docs.document_checks(root, selected["paths"], guard=True)


@pytest.mark.parametrize("paths", [["README.md"], ["docs/note.md", "AGENTS.md"], ["execution/_Coordination/data.json"], []])
def test_the_guard_runs_on_every_document_route_change(repo, paths):
    """Round-1 finding T1a: the safety scans' structure-and-boundary step runs the guard whatever the diff holds,
    a README-only change included, and the document route runs that step (test_repository_checks.py)."""
    root, _ = repo
    del GUARDED[:]
    docs.document_checks(root, paths, guard=True)
    assert GUARDED == [root]


def test_the_real_guard_rejects_a_runnable_specification(tmp_path):
    """The verify path's boundary_check runs the maintained guard, not a stand-in."""
    git(tmp_path, "init", "-q")
    (tmp_path / "execution/PKG-01").mkdir(parents=True)
    (tmp_path / "execution/PKG-01/derive.py").write_text("print(1)\n")
    git(tmp_path, "add", ".")
    with pytest.raises(subprocess.CalledProcessError):
        docs.boundary_check(tmp_path)


@pytest.mark.parametrize("event", ["pull_request", "merge_group", "push"])
def test_document_input_runs_exactly_its_reader_and_holds_the_verdict(repo, event):
    from product.checks import change, selection

    root, _ = repo
    product = root / "product"
    reader = product / "reader.py"
    reader.write_text(
        'import json\nfrom pathlib import Path\n'
        'status = Path("docs/note.md").read_text().strip()\n'
        'if status != "absent": print(json.dumps({"passed": int(status == "ok"), '
        '"failed": int(status == "failed"), "skipped": int(status == "skipped")}))\n'
    )
    declaration = {"checks": [
        {"id": "read-note", "argv": [sys.executable, "product/reader.py"],
         "inputs": ["product/reader.py", "docs/note.md"]},
        {"id": "unrelated", "argv": ["absent-reader"], "inputs": ["docs/sub/deep.md"]},
    ]}
    (product / selection.DECLARATION).write_text(json.dumps(declaration))
    base = commit(root)
    for status in ("ok", "absent", "empty", "skipped", "failed"):
        (root / "docs/note.md").write_text(status)
        head = commit(root)
        route = docs.plan(root, event, base, head)
        assert route["mode"] == "documentation" and route["paths"] == ["docs/note.md"]
        docs.verify(root, route)
        fork, paths = selection.candidate(root, event, base, head)
        checks, tracked = selection.inventory(root, fork, paths)
        selected = selection.select({}, checks, tracked, paths, locations=set())
        assert [c.id for c in selected.checks] == ["read-note"]
        assert not selected.regressions and not selected.units
        if status == "ok":
            change.external(root, selected)
        else:
            reason = "expected terminal" if status == "absent" else "invalid or unsuccessful"
            with pytest.raises(ValueError, match=reason):
                change.external(root, selected)

def test_sparse_push_classifies_and_parses_both_sides_of_the_whole_change(repo):
    root, base = repo
    spec = root / "execution/_Coordination/data.json"
    spec.write_text("{")
    middle = commit(root)
    (root / "README.md").write_text("later")
    head = commit(root)
    git(root, "sparse-checkout", "set", "--no-cone", "/tools/")
    assert not spec.exists()
    complete = docs.plan(root, "push", base, head)
    assert complete["mode"] == "documentation" and complete["base"] == base
    with pytest.raises(ValueError, match="data.json"):
        docs.verify(root, complete)
    docs.verify(root, docs.plan(root, "push", middle, head))
