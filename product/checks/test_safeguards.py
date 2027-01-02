"""Publication boundaries on invented Git histories and the committed product graph."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
import yaml

from product.checks import safeguards as guard
from product.checks import safeguards_git as history

ROOT = Path(__file__).resolve().parents[2]
ACTION = ROOT / ".github/actions/check-safety/action.yml"
EXTERNAL = "".join(("CAE", "PIPE"))
LOCAL = "".join(("SWB", "PIPE"))


def git(root, *args, data=None):
    result = subprocess.run(["git", "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid",
                             "-c", "commit.gpgsign=false", *args], cwd=root, capture_output=True, input=data, check=True)
    return result.stdout.decode().strip()


def save(root, path=None, data=b"", message="Trial"):
    if path:
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    git(root, "add", "--all")
    git(root, "commit", "--quiet", "--allow-empty", "-F", "-", data=message.encode())
    return git(root, "rev-parse", "HEAD")


@pytest.fixture
def repo(tmp_path, monkeypatch):
    git(tmp_path, "init", "-q")
    for path, text in {
        "product/Cargo.toml": '[workspace]\nmembers = ["crates/*"]\n',
        "product/package.json": '{"workspaces":["window/*"]}',
        "product/crates/test/Cargo.toml": '[package]\nname = "example"\n',
        "product/window/test/package.json": '{"name":"test"}',
    }.items():
        p = tmp_path / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    base = save(tmp_path)
    monkeypatch.chdir(tmp_path)
    return tmp_path, base


@pytest.fixture(scope="session")
def binary(tmp_path_factory):
    return guard.build_linter(tmp_path_factory.mktemp("linter"))


def inspect(binary, base):
    head = git(Path.cwd(), "rev-parse", "HEAD")
    return guard.inspect(binary, base, head, set())


def observed(report):
    return {(f["commit"], f["line"], f["kind"]) for f in report["findings"]}


def run(root, base, event, *, inventory=None, hidden=()):
    head = git(root, "rev-parse", "HEAD")
    env = dict(os.environ, PYTHONPATH=str(ROOT), GIT_NO_LAZY_FETCH="1", EVENT=event, BASE_SHA=base, HEAD_SHA=head)
    if event == "local":
        command = [sys.executable, "-B", "-m", "product.checks.safeguards",
                   "--event", "local", "--base", base, "--head", head]
        if inventory is not None:
            command.append("--private-digests")
    else:
        steps = yaml.safe_load(ACTION.read_text())["runs"]["steps"]
        step, = [s["run"] for s in steps if "product.checks.safeguards " in s.get("run", "")]
        command = ["bash", "-e", "-c", step]
    result = subprocess.run(command, cwd=root, env=env, input=inventory, capture_output=True)
    if any(value in result.stdout + result.stderr for value in hidden):
        pytest.fail("sensitive output")
    assert not result.stderr
    return result.returncode, json.loads(result.stdout)


def credentials():
    return [
        ("openai-key", "sk-" + "example" * 7),
        ("private-key", "-----BEGIN " + "PRIVATE KEY-----"),
        ("github-token", "ghp_" + "0" * 36),
    ]


@pytest.mark.parametrize("event", ["local", "pull_request", "merge_group", "push"])
def test_both_publication_routes_reject_intermediate_and_message_only_forms(repo, event):
    root, base = repo
    clean = save(root)
    assert run(root, base, event)[0] == 0
    expected = set()
    secrets = []
    for kind, value in credentials():
        payload = value.encode()
        secrets.append(payload)
        introduced = save(root, "fixture.bin", b"\xff\n" + payload + b"\0")
        (root / "fixture.bin").unlink()
        save(root)
        message = save(root, message="Trial\n\n" + value)
        expected.update([(introduced, 2, "credential-" + kind), (message, 3, "credential-" + kind)])
    assert git(root, "rev-parse", "HEAD^{tree}") == git(root, "rev-parse", clean + "^{tree}")
    status, report = run(root, base, event, hidden=secrets)
    assert status == 1 and observed(report) == expected
    assert report["commits"] == 10 and report["versions"] == 3
    assert report["product_inputs"] == (4 if event == "local" else 0)
    assert report["unchanged_product_inputs"] == (0 if event == "local" else 4)
    assert {f["location"] for f in report["findings"]} == {"fixture.bin", "commit message"}


def test_unchanged_product_keeps_all_introduced_versions_and_messages(repo, binary, monkeypatch):
    root, base = repo
    indicator = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    bad = save(root, "product/app/guide", indicator, message=indicator.decode())
    (root / "product/app/guide").unlink()
    head = save(root, "LICENSE", b"Replacement terms.")
    full = guard.inspect(binary, base, head, set())
    assert observed(full) == {(bad, 1, "protected-standards")}
    assert {item["location"] for item in full["findings"]} == {"product/app/guide", "commit message"}
    assert full["product_inputs"] == 4 and full["unchanged_product_inputs"] == 0
    for event in ("schedule", "workflow_dispatch"):
        assert guard.inspect(binary, base, head, set(), event=event) == full
    measured = []
    original = guard.lint

    def record(program, inputs):
        measured.extend(inputs)
        return original(program, inputs)

    monkeypatch.setattr(guard, "lint", record)
    report = guard.inspect(binary, base, head, set(), event="pull_request")
    assert report == {**full, "product_inputs": 0, "unchanged_product_inputs": 4}
    assert measured == ["commit message", "product/app/guide", "commit message", "LICENSE"]
    with monkeypatch.context() as patch:
        patch.setattr(guard.leaks, "git", lambda *args: b"040000 tree ")
        assert guard.inspect(binary, base, head, set(), event="pull_request") == full
    changed = save(root, "product/reference/fixture", b"changed outside the shipped set")
    assert guard.inspect(binary, base, changed, set(), event="push")["product_inputs"] == 4


def test_missing_unchanged_blob_still_stops_the_scan(repo, binary):
    root, _ = repo
    base = save(root, "product/app/guide", b"Unchanged file")
    head = save(root, "docs/note.md", b"Ordinary text")
    oid = git(root, "rev-parse", "HEAD:product/app/guide")
    (root / ".git/objects" / oid[:2] / oid[2:]).unlink()
    with pytest.raises(ValueError):
        guard.inspect(binary, base, head, set(), event="pull_request")


def test_merge_result_and_parent_history_are_both_examined(repo, binary):
    root, base = repo
    git(root, "switch", "-qc", "side")
    _, _, (kind, value) = credentials()
    first = save(root, "version", value.encode())
    save(root, "version", b"clean")
    git(root, "switch", "-q", "--detach", base)
    save(root, "other", b"unchanged input")
    git(root, "merge", "-q", "--no-commit", "--no-ff", "side")
    merge = save(root, "only-in-merge", value.encode("utf-16"))
    report = inspect(binary, base)
    assert observed(report) == {(c, 1, "credential-" + kind) for c in (first, merge)}
    assert report["versions"] == 4


def test_merge_does_not_recharge_text_inherited_from_second_parent(repo, binary):
    root, start = repo
    base = save(root, "old.txt", private("private"))
    git(root, "switch", "-q", "--detach", start)
    save(root, "other.txt", b"plain")
    git(root, "merge", "-q", "--no-ff", "-m", "Combined", base)
    report = inspect(binary, base)
    assert report["commits"] == 2 and report["versions"] == 1
    assert not report["findings"]


def test_missing_history_paths_and_diagnostics(repo):
    root, base = repo
    _, _, (_, value) = credentials()
    save(root, value, b"ordinary")
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[value.encode()])
        assert status == 1 and report["findings"][0]["kind"] == "credential-path"
        assert run(root, value, event, hidden=[value.encode()])[0] == 2
    shallow = root.parent / (root.name + "-shallow")
    git(root, "clone", "--depth=1", "--quiet", root.as_uri(), str(shallow))
    for event in ("local", "pull_request"):
        assert run(shallow, "HEAD", event, hidden=[value.encode()])[0] == 2


def test_deleted_intermediate_blob_is_unavailable(repo):
    root, base = repo
    save(root, "gone", b"inert")
    oid = git(root, "rev-parse", "HEAD:gone")
    (root / "gone").unlink()
    save(root)
    (root / ".git/objects" / oid[:2] / oid[2:]).unlink()
    for event in ("local", "pull_request"):
        assert run(root, base, event)[0] == 2


def private(label):
    return ("Classification: " + label + "\n").encode()


@pytest.mark.parametrize("path, layout", [
    ("sample.out", "node   x   y\n1   0   1"),
    ("sample.pcf", "ISOGEN-FILES demo\nPIPE\n    END-POINT 0 0 0 1"),
    ("sample.model", '{"nodes":[{"id":1}]}'),
])
def test_origin_and_layout_are_distinct(repo, binary, path, layout):
    root, base = repo
    data = layout.encode()
    good = save(root, path, data)
    assert not inspect(binary, base)["findings"]
    digest = hashlib.sha256(data).hexdigest().encode()
    status, report = run(root, base, "local", inventory=digest, hidden=[digest, data])
    assert status == 1 and observed(report) == {(good, 1, "private-data")}
    bad = save(root, path, private("confidential") + data)
    assert observed(inspect(binary, base)) == {(bad, 1, "private-data")}


def test_unusable_requested_inventory_fails_closed(repo):
    root, base = repo
    assert run(root, base, "local", inventory=b"")[0] == 2
    assert run(root, base, "local", inventory=b"wrong", hidden=[b"wrong"])[0] == 2


def test_move_and_unrelated_edit_do_not_make_existing_material_new(repo, binary):
    root, _ = repo
    base = save(root, "original.txt", private("private"))
    git(root, "mv", "original.txt", "moved.txt")
    save(root)
    save(root, "moved.txt", private("private") + b"unrelated text\n")
    assert not inspect(binary, base)["findings"]
    changed = save(root, "moved.txt", private("private") * 2)
    assert observed(inspect(binary, base)) == {(changed, 2, "private-data")}
    copy = save(root, "copied.txt", private("private"))
    assert (copy, 1, "private-data") in observed(inspect(binary, base))


@pytest.mark.parametrize("path", ["product/docs/user-guide/example.md", "product/app/templates/listing",
                                  "product/window/test/packs/new.json", "outside.txt"])
def test_labelled_grid_and_rule_pack_are_caught_anywhere(repo, binary, path):
    root, base = repo
    grid = "\n".join(["1 2 3 4", "5 6 7 8", "9 10 11 12"])
    save(root, path, grid.encode())
    assert not inspect(binary, base)["findings"]
    protected = save(root, path, ("Code table\n" + grid).encode())
    payload = dict(standard="Invented 17", rules=[{"item": 1}])
    pack = save(root, path, json.dumps(payload).encode())
    save(root, path, b"plain")
    report = inspect(binary, base)
    assert {(f["commit"], f["kind"]) for f in report["findings"]} == {
        (protected, "protected-standards"), (pack, "protected-standards")
    }


def claims():
    return [
        ("evaluation", "Comparison of " + EXTERNAL + " results with " + LOCAL + " results"),
        ("evaluation", "Evaluation of " + EXTERNAL),
        ("public-performance", EXTERNAL + " performs " + "well"),
        ("public-agreement", EXTERNAL + " and " + LOCAL + " agree " + "closely"),
        *(("compliance", subject + " complies with the " + "code")
          for subject in (LOCAL, "The results", "The report", "The rule outcome")),
    ]


def test_real_configuration_with_runtime_text_only(repo):
    root, base = repo
    control = EXTERNAL + " MBF stores model data. This report is not a statement of code compliance."
    save(root, "plain.md", control.encode(), control)
    assert run(root, base, "pull_request")[0] == 0
    expected = set()
    hidden = []
    for index, (kind, text) in enumerate(claims()):
        hidden.append(text.encode())
        file_commit = save(root, f"sample-{index}.md", b"Title\n" + text.encode())
        message_commit = save(root, message=text)
        expected.update([(file_commit, 2, kind), (message_commit, 1, kind)])
    status, report = run(root, base, "pull_request", hidden=hidden)
    assert status == 1 and observed(report) == expected


def test_population_from_git_includes_text_outside_workspace_sources(repo, binary, monkeypatch):
    root, base = repo
    for name in ("product/docs/theory/equations", "product/docs/user-guide/example.md",
                 "product/app/packs/limits", "product/window/test/templates/report"):
        save(root, name, b"Invented content.")
    tracked = set(git(root, "ls-files", "product").splitlines())
    actual = guard.lint
    examined = set()

    def instrument(program, inputs):
        result = actual(program, inputs)
        examined.update(result)
        return result

    monkeypatch.setattr(guard, "lint", instrument)
    assert inspect(binary, base)["product_inputs"] == len(tracked)
    assert tracked <= examined
    omitted = "product/docs/theory/equations"

    def incomplete(program, inputs):
        result = actual(program, inputs)
        result.pop(omitted, None)
        return result

    monkeypatch.setattr(guard, "lint", incomplete)
    with pytest.raises(guard.Incomplete) as exc:
        inspect(binary, base)
    assert exc.value.location == omitted


@pytest.mark.parametrize("response", [b"", b"1 checked\n", b"0 checked\n0 checked\n", b"0 1 unexpected\n0 checked\n"])
def test_linter_must_account_for_exact_input(monkeypatch, response):
    monkeypatch.setattr(subprocess, "run", lambda *args, **kw: subprocess.CompletedProcess([], 0, response))
    with pytest.raises((guard.Incomplete, ValueError)):
        guard.lint(Path("unused"), {"product/app/guide": "One line."})


def test_linter_is_isolated_and_retains_its_tests(tmp_path):
    def metadata(manifest):
        data = subprocess.check_output([*guard.CARGO, "metadata", "--manifest-path", manifest,
                                        "--offline", "--locked", "--all-features", "--format-version=1"])
        return json.loads(data)

    tools = metadata(guard.MANIFEST)
    application = metadata(ROOT / "product/Cargo.toml")
    checker, = tools["workspace_members"]
    assert application["workspace_members"]
    assert checker not in {item["id"] for item in application["packages"]}
    assert all("protected_content_linter" not in item["name"] for item in application["packages"])
    command = [*guard.CARGO, "test", "--manifest-path", guard.MANIFEST, "--offline", "--locked",
               "--target-dir", tmp_path, "--quiet"]
    result = subprocess.run(command, capture_output=True, text=True)
    assert result.returncode == 0
    assert "test result: ok." in result.stdout and "0 failed; 0 ignored" in result.stdout


def test_private_marker_in_blob_link_and_message_are_redacted(repo, binary):
    root, base = repo
    payload = private("confidential")
    link = root / "example"
    link.symlink_to(payload.decode().strip())
    c = save(root, "binary.dat", b"\x00\xff\n" + payload, payload.decode())
    report = inspect(binary, base)
    assert len(report["findings"]) == 3
    assert observed(report) == {(c, 1, "private-data"), (c, 2, "private-data")}
    assert {item["location"] for item in report["findings"]} == {"redacted file 1", "redacted file 2", "commit message"}


def test_edited_continuation_of_a_prohibited_statement_is_new(repo, binary):
    root, _ = repo
    subject = EXTERNAL + " performs\n"
    base = save(root, "example", (subject + "well").encode())
    new = save(root, "example", (subject + "poorly").encode())
    assert observed(inspect(binary, base)) == {(new, 1, "public-performance")}


def test_inherited_marker_then_introduced_standards_data(repo, binary):
    root, base = repo
    heading = "Code table\n"
    save(root, "notes", heading.encode())
    new = save(root, "notes", (heading + "1 2 3 4\n" * 3).encode())
    assert {(c, kind) for c, _, kind in observed(inspect(binary, base))} == {(new, "protected-standards")}


def test_events_and_incomplete_comparisons(repo, binary):
    root, base = repo
    head = save(root, "other", b"plain")
    for event in ("schedule", "workflow_dispatch"):
        assert history.revisions(event, "", "HEAD") == (base, head)
    for event in ("push", "local", "pull_request", "merge_group"):
        with pytest.raises(ValueError):
            history.revisions(event, "", head)
        with pytest.raises(ValueError):
            history.revisions(event, base, base)
    assert not inspect(binary, base)["findings"]


def test_promotion_to_shipped_text_applies_even_to_byte_identical_moves(repo, binary):
    root, _ = repo
    indicator = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    base = save(root, "legacy/source", indicator)
    git(root, "mv", "legacy/source", "legacy/renamed")
    save(root)
    assert not inspect(binary, base)["findings"]
    (root / "product/docs").mkdir()
    git(root, "mv", "legacy/renamed", "product/docs/report")
    promoted = save(root)
    assert observed(inspect(binary, base)) == {(promoted, 1, "protected-standards")}
    assert not inspect(binary, promoted)["findings"]
    save(root, "legacy/ordinary", b"Invented example")
    git(root, "mv", "legacy/ordinary", "product/docs/example")
    save(root)
    assert not inspect(binary, promoted)["findings"]


def test_declared_runner_is_a_workspace_member_outside_shipped_inputs(repo, binary):
    root, base = repo
    manifest = b'[workspace]\nmembers = ["crates/*", "runner/bindings/*"]\n'
    save(root, "product/Cargo.toml", manifest)
    with pytest.raises(ValueError):
        inspect(binary, base)
    save(root, "product/runner/bindings/example/Cargo.toml", b'[package]\nname = "trial"\n')
    report = inspect(binary, base)
    assert not report["findings"] and report["product_inputs"] == 4


def test_exact_carried_code_and_new_publication_have_distinct_scopes(repo, binary, monkeypatch):
    root, _ = repo
    content = b'const SAMPLE: &str = "' + b"OPS_SYNTHETIC_" + b'PROTECTED_TABLE";\n'
    base = save(root, "core/legacy.rs", content)
    monkeypatch.setattr(history.lineage, "BASELINE", base)
    target = "product/crates/test/legacy.rs"
    git(root, "mv", "core/legacy.rs", target)
    moved = save(root)
    assert not inspect(binary, base)["findings"]
    digest = hashlib.sha256(content).hexdigest()
    assert observed(guard.inspect(binary, base, moved, {digest})) == {(moved, 1, "private-data")}
    edited = save(root, target, content + content)
    assert observed(inspect(binary, base)) == {(edited, 2, "protected-standards")}
    (root / "product/crates/test/examples").mkdir()
    git(root, "mv", target, "product/crates/test/examples/published.rs")
    promoted = save(root)
    assert observed(inspect(binary, edited)) == {(promoted, line, "protected-standards") for line in (1, 2)}


def test_exact_move_cannot_hide_a_credential(repo):
    root, _ = repo
    kind, value = credentials()[0]
    original = save(root, "legacy", value.encode())
    git(root, "mv", "legacy", "relocated")
    moved = save(root)
    for event in ("local", "pull_request"):
        code, report = run(root, original, event, hidden=[value.encode()])
        assert code == 1 and observed(report) == {(moved, 1, "credential-" + kind)}


def merge_tree(root, left, right, tree):
    oid = git(root, "commit-tree", tree + "^{tree}", "-p", left, "-p", right, "-m", "Trial merge")
    git(root, "switch", "--detach", "-q", oid)
    return oid


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("resolution", ["clean", "restored", "deleted_at_merge"])
def test_crossed_history_scans_every_published_side_and_fork(repo, reverse, resolution):
    root, clean = repo
    marker = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    save(root, "left.txt", marker)
    both = save(root, "right.txt", b"line\n" + marker)
    fork = clean if resolution == "deleted_at_merge" else both
    sides = []
    for side in ("left.txt", "right.txt"):
        git(root, "switch", "-q", "--detach", fork)
        if fork == clean:
            git(root, "restore", "--source", both, "--", side)
        else:
            (root / side).unlink()
        sides.append(save(root))
    base = merge_tree(root, *sides, clean)
    git(root, "switch", "--detach", "-q", sides[0])
    branch = save(root, "extra", b"ordinary")
    parents = (sides[1], branch) if reverse else (branch, sides[1])
    crossing = merge_tree(root, *parents, clean if resolution == "clean" else both)
    assert set(git(root, "merge-base", "--all", crossing, base).splitlines()) == set(sides)
    with pytest.raises(ValueError):
        history.revisions("pull_request", base, crossing)
    joined = merge_tree(root, crossing, base, both if resolution == "deleted_at_merge" else clean)
    if resolution == "deleted_at_merge":
        (root / "left.txt").unlink()
        (root / "right.txt").unlink()
        save(root)
    assert git(root, "rev-parse", "HEAD^{tree}") == git(root, "rev-parse", base + "^{tree}")
    source = joined if resolution == "deleted_at_merge" else crossing
    expected = set() if resolution == "clean" else {
        (source, 1, "protected-standards"), (source, 2, "protected-standards")}
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[marker])
        assert status == int(bool(expected)) and observed(report) == expected


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("change", ["delete", "edit", "copy", "single", "unchanged", "discard", "continued", "footer"])
def test_crossed_history_traces_a_move_already_on_the_published_side(repo, change, reverse):
    root, _ = repo
    marker = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    content = b"first\n" + marker
    fork = save(root, "original", content)
    if change in ("copy", "single"):
        git(root, "mv", "original", "sibling")
    elif change == "edit":
        (root / "original").write_bytes(b"first\n")
    elif change != "unchanged":
        (root / "original").unlink()
    left = save(root, "left", b"ordinary")
    git(root, "switch", "-q", "--detach", fork)
    git(root, "mv", "original", "relocated")
    right = save(root)
    if change in ("continued", "footer"):
        right = save(root, "relocated", content + b"\nfooter")
    if change == "continued":
        git(root, "mv", "relocated", "final")
        branch = save(root)
    else:
        branch = save(root, "ordinary", b"other")
    base = merge_tree(root, left, right, left)
    if change == "discard":
        tree = left
    else:
        git(root, "switch", "-q", "--detach", branch)
        if change in ("edit", "copy"):
            git(root, "restore", "--source", left, "--", "sibling" if change == "copy" else "original")
        tree = save(root)
    parents = (branch, left) if reverse else (left, branch)
    crossing = merge_tree(root, *parents, tree)
    merge_tree(root, crossing, base, base)
    assert set(git(root, "merge-base", "--all", crossing, base).splitlines()) == {left, right}
    assert git(root, "rev-parse", "HEAD^{tree}") == git(root, "rev-parse", base + "^{tree}")
    expected = set() if change in ("unchanged", "discard", "single") else {(crossing, 2, "protected-standards")}
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[marker])
        assert status == int(bool(expected)) and observed(report) == expected


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("move", ["overwrite", "rotate", "swap", "link", "two_steps", "copy"])
def test_crossed_published_move_to_an_occupied_path(repo, binary, move, reverse):
    root, _ = repo
    marker = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    content = b"first\n" + marker
    if move == "link":
        (root / "b").symlink_to("ordinary")
    else:
        (root / "b").write_bytes(b"ordinary")
    fork = save(root, "a", content)
    (root / "a").unlink()
    left = save(root)
    git(root, "switch", "-q", "--detach", fork)
    if move in ("rotate", "two_steps"):
        git(root, "mv", "b", "c")
        if move == "two_steps":
            save(root)
    if move == "copy":
        (root / "b").write_bytes(content)
    else:
        git(root, "mv", "-f", "a", "b")
    if move == "swap":
        (root / "a").write_bytes(b"ordinary")
    right = save(root)
    if (root / "a").exists():
        (root / "a").unlink()
    tree = save(root)
    base = merge_tree(root, left, right, left)
    parents = (right, left) if reverse else (left, right)
    crossing = merge_tree(root, *parents, tree)
    merge_tree(root, crossing, base, base)
    assert git(root, "rev-parse", "HEAD^{tree}") == git(root, "rev-parse", base + "^{tree}")
    expected = {(crossing, 2, "protected-standards")}
    assert observed(inspect(binary, base)) == expected
    if move == "rotate":
        for event in ("local", "pull_request"):
            code, report = run(root, base, event, hidden=[marker])
            assert code == 1 and observed(report) == expected


@pytest.mark.parametrize("history_kind", ["continued", "renamed_anchor", "ordinary"])
def test_single_exact_name_after_a_published_move_is_not_a_copy(repo, binary, history_kind):
    root, _ = repo
    fork = save(root, "original", b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE")
    if history_kind != "continued":
        git(root, "mv", "original", "sibling")
    left = save(root, "other", b"ordinary")
    if history_kind == "renamed_anchor":
        git(root, "mv", "sibling", "left_name")
    anchor = save(root)
    git(root, "switch", "-q", "--detach", fork)
    git(root, "mv", "original", "relocated")
    right = save(root)
    git(root, "mv", "relocated", "final")
    branch = save(root)
    if history_kind == "ordinary":
        base = left
        merge_tree(root, left, branch, branch)
    else:
        base = merge_tree(root, left, right, left)
        crossing = merge_tree(root, anchor, branch, branch)
        merge_tree(root, crossing, base, base)
    assert not inspect(binary, base)["findings"]


@pytest.mark.parametrize("reverse", [False, True])
def test_crossed_resolution_keeps_a_move_even_when_the_other_parent_sees_an_addition(repo, reverse):
    root, _ = repo
    marker = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE"
    fork = save(root, "original", marker)
    (root / "original").unlink()
    left = save(root)
    git(root, "switch", "-q", "--detach", fork)
    right = save(root)
    git(root, "mv", "original", "relocated")
    tree = save(root)
    base = merge_tree(root, left, right, left)
    parents = (left, right) if reverse else (right, left)
    crossing = merge_tree(root, *parents, tree)
    joined = merge_tree(root, crossing, base, crossing)
    with history.Blobs() as blobs:
        entries = list(history.introduced(base, joined, blobs))
    assert {e.source for e in entries if e.commit == crossing and e.path == "relocated"} == {"original", None}
    assert [(e.path, e.source) for e in entries if e.commit == joined and e.path] == [("relocated", None)]


def test_crossed_resolution_is_checked_once_against_identical_inputs(repo, binary):
    root, start = repo
    left = save(root, "left", b"one")
    git(root, "switch", "--detach", "-q", start)
    right = save(root, "right", b"two")
    base = merge_tree(root, left, right, start)
    change = save(root, "resolution", b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE")
    crossing = merge_tree(root, right, left, change)
    merge_tree(root, base, crossing, base)
    report = inspect(binary, base)
    assert observed(report) == {(crossing, 1, "protected-standards")}
    assert report["versions"] == 1


@pytest.mark.parametrize("removed", [False, True])
def test_crossed_history_traces_a_rename_against_an_independent_removal(repo, binary, removed):
    root, _ = repo
    original = save(root, "original", b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE")
    if removed:
        (root / "original").unlink()
    left = save(root, "left", b"ordinary")
    git(root, "switch", "--detach", "-q", original)
    right = save(root, "right", b"ordinary")
    git(root, "mv", "original", "relocated")
    renamed = save(root)
    base = merge_tree(root, left, right, left)
    crossing = merge_tree(root, renamed, left, renamed)
    merge_tree(root, crossing, base, base)
    assert set(git(root, "merge-base", "--all", crossing, base).splitlines()) == {left, right}
    expected = {(crossing, 1, "protected-standards")} if removed else set()
    assert observed(inspect(binary, base)) == expected


def test_crossed_merges_reuse_the_raw_diff_but_examine_every_restoration(repo, binary, monkeypatch):
    root, _ = repo
    start = save(root, "before", b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE")
    (root / "before").unlink()
    left = save(root, "left", b"ordinary")
    git(root, "switch", "--detach", "-q", start)
    right = save(root, "right", b"ordinary")
    git(root, "mv", "before", "after")
    renamed = save(root)
    later = save(root, "extra", b"ordinary")
    base = merge_tree(root, left, right, left)
    first = merge_tree(root, renamed, left, renamed)
    second = merge_tree(root, later, left, later)
    both = merge_tree(root, first, second, left)
    merge_tree(root, base, both, base)
    original = history.git
    reads = []

    def record(*args):
        if args[0] == "diff-tree" and "--raw" in args and "--no-renames" in args:
            reads.append(args[-3:-1])
        return original(*args)

    monkeypatch.setattr(history, "git", record)
    for _ in range(2):
        reads.clear()
        assert observed(inspect(binary, base)) == {(commit, 1, "protected-standards") for commit in (first, second)}
        assert reads.count((right, renamed)) == 1


def test_move_history_recomputes_origins_and_keeps_reading_when_space_runs_out(repo, monkeypatch):
    root, start = repo
    first = save(root, "source", b"example")
    git(root, "mv", "source", "destination")
    second = save(root)
    oid = git(root, "rev-parse", first + ":source").encode()
    with history.Blobs() as blobs:
        diff = blobs.edge(first, second)
        original = {"source": {"earlier"}}
        moved = history._moved_paths(diff, original, {})
        assert moved == {"destination": {"earlier"}}
        moved["destination"].clear()
        assert history._moved_paths(blobs.edge(first, second), {}, {oid: {"other"}}) == {
            "destination": {"source", "other"}}
        assert history._side_origins(second, first, {}, blobs) == {"destination": {"source"}}
        assert history._side_origins(second, first, {oid: {"fork"}}, blobs) == {
            "destination": {"source", "fork"}}
        blobs._diff_bytes_left = 0
        # Why: A rename has an observable destination even when the edge cannot be stored.
        assert history._moved_paths(blobs.edge(second, first), {}, {}) == {"source": {"destination"}}
        expected = blobs.edge(start, first)
        assert history._moved_paths(expected, {}, {}) == {}
        with monkeypatch.context() as patch:
            def fail(*args):
                raise subprocess.CalledProcessError(1, "git")
            patch.setattr(history, "git", fail)
            assert blobs.edge(first, second) == diff
            for pair in ((start, first), (second, first), (start, second)):
                with pytest.raises(subprocess.CalledProcessError):
                    blobs.edge(*pair)
        assert blobs.edge(start, first) == expected


@pytest.mark.parametrize("resolution", ["restore", "line", "discard", "credential", "inherited"])
def test_merge_against_published_history(repo, resolution):
    root, start = repo
    name = "history.txt"
    kind, value = credentials()[0]
    statement = value if resolution == "credential" else EXTERNAL + " performs " + "well"
    hidden = (statement.encode(),)
    carrying = ("first\n" + statement + "\n").encode()
    old = save(root, name, carrying)
    if resolution == "line":
        (root / name).write_text("first\n")
    elif resolution != "inherited":
        (root / name).unlink()
    base = save(root)
    git(root, "switch", "-q", "--detach", start if resolution == "inherited" else old)
    if resolution == "inherited":
        side = save(root, "plain", b"ordinary")
        tree = save(root, name, carrying + b"clean footer\n")
    elif resolution == "credential":
        side = tree = save(root, "other", b"ordinary")
    else:
        side = save(root, name, carrying + b"clean footer\n")
        tree = base if resolution == "discard" else side
    merge = merge_tree(root, side, base, tree)
    if resolution == "credential":
        (root / name).unlink()
        save(root)
    for event in ("local", "pull_request"):
        code, report = run(root, base, event, hidden=hidden)
        if resolution in {"discard", "inherited"}:
            assert code == 0 and not report["findings"]
        else:
            reason = "credential-" + kind if resolution == "credential" else "public-performance"
            assert code == 1 and observed(report) == {(merge, 2, reason)}


def test_reverted_credential_containers_on_both_routes(repo):
    root, base = repo
    good = save(root, ".env.example", b"MODE=local")
    for name in (".env", ".env.local", "sample.p12", "sample.pfx", "sample.keychain-db"):
        path = root / name
        path.write_bytes(b"inert")
        git(root, "add", "--force", name)
    added = save(root)
    for name in (".env", ".env.local", "sample.p12", "sample.pfx", "sample.keychain-db"):
        (root / name).unlink()
    save(root)
    assert git(root, "rev-parse", "HEAD^{tree}") == git(root, "rev-parse", good + "^{tree}")
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[b"inert"])
        assert status == 1 and len(report["findings"]) == 5
        assert observed(report) == {(added, 1, "credential-store"), (added, 1, "credential-environment")}


def test_indirect_disclosure_and_policy_mention(repo):
    root, base = repo
    clause = "how closely " + EXTERNAL + " and " + LOCAL + " agree"
    save(root, "notes", ("Do not publish " + clause + ".").encode())
    assert run(root, base, "pull_request")[0] == 0
    a = save(root, "notes", ("We report " + clause + " on this case").encode())
    b = save(root, message="Observed " + clause + " on this sample")
    status, report = run(root, base, "pull_request", hidden=[clause.encode()])
    assert status == 1 and observed(report) == {(x, 1, "public-agreement") for x in (a, b)}


def test_extending_an_existing_grid_is_an_addition(repo, binary):
    root, _ = repo
    data = ("Code table\n" + "1 2 3 4\n" * 3).encode()
    base = save(root, "old", data)
    saved = save(root, "old", data + b"5 6 7 8\n")
    assert (saved, 5, "protected-standards") in observed(inspect(binary, base))


def test_governing_wording_on_both_routes(repo):
    root, _ = repo
    definition = "Protected standards content is content " + "reproduced from a published code or standard."
    wording = "It does not ship, reproduce or interpret published codes and standards."
    scope = "A change that adds protected standards content is refused. " + wording
    base = save(root, "governance.md", (definition + "\n" + scope).encode())
    save(root, "governance.md", (definition + "\n" + scope.replace("A change", "Any change")).encode())
    save(root, "quoted.md", wording.encode())
    save(root, "feature.md", ("\n".join((
        "The owner forbids publishing anything about agreement with " + EXTERNAL + ".",
        "The comparison with " + EXTERNAL + " stays the person's.",
        "Show the difference between " + EXTERNAL + " and " + LOCAL + " values side by side.",
    ))).encode())
    for event in ("local", "pull_request"):
        code, report = run(root, base, event)
        assert code == 0 and not report["findings"]
    refusal = save(root, "quoted.md", (wording + "\nThis pack " + "reprod" + "uces a published code.").encode())
    for event in ("local", "pull_request"):
        code, report = run(root, base, event)
        assert code == 1 and observed(report) == {(refusal, 2, "protected-standards")}


@pytest.mark.parametrize("base_change", ["delete", "clean", "edit"])
@pytest.mark.parametrize("reverse", [False, True])
def test_old_rename_does_not_hide_new_merge_content(repo, binary, base_change, reverse):
    root, _ = repo
    original = b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE\n"
    fork = save(root, "original.txt", original)
    if base_change == "delete":
        (root / "original.txt").unlink()
    else:
        (root / "original.txt").write_bytes((original if base_change == "edit" else b"") + b"footer\n")
    base = save(root)
    git(root, "switch", "--detach", "-q", fork)
    git(root, "mv", "original.txt", "renamed.txt")
    side = save(root)
    git(root, "switch", "--detach", "-q", base)
    tree = save(root, "renamed.txt", original)
    parents = (base, side) if reverse else (side, base)
    merge = merge_tree(root, *parents, tree)
    assert observed(inspect(binary, base)) == {(merge, 1, "protected-standards")}


def test_old_rename_onto_unchanged_content_stays_a_move(repo, binary):
    root, _ = repo
    fork = save(root, "original.txt", b"OPS_SYNTHETIC_" + b"PROTECTED_TABLE\n")
    base = save(root, "unrelated", b"main")
    git(root, "switch", "--detach", "-q", fork)
    git(root, "mv", "original.txt", "renamed.txt")
    side = save(root)
    tree = save(root, "unrelated", b"main")
    merge_tree(root, side, base, tree)
    assert not inspect(binary, base)["findings"]


def test_reproduction_punctuation_preserves_the_claim(repo, binary):
    root, base = repo
    verb = "repro" + "duces"
    source = "published code"
    claims = [
        f"This rule pack {verb} a {source}, with minor edits.",
        f"This rule pack {verb}_ a {source}.",
        "Cop" + "ied from published standards, this table gives allowables.",
        "Table cop" + "ied from ASME, section 3.",
        "Ex" + "cerpt from a published standard, for convenience.",
        "Transcri" + "bed from " + "B31J, appendix A.",
        f"This pack {verb}, in full, " + "ASME B31.3.",
    ]
    for i, line in enumerate(claims):
        commit = save(root, f"packs/example-{i}", line.encode())
        assert (commit, 1, "protected-standards") in observed(inspect(binary, base))


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("mode", ["restored", "removed", "inherited"])
def test_intermediate_published_parents(repo, binary, reverse, mode):
    root, _ = repo
    kind, value = credentials()[0]
    content = value.encode() if mode == "removed" else private("confidential")
    start = save(root, "history", content if mode != "inherited" else b"plain")
    if mode == "inherited":
        (root / "history").write_bytes(content)
    else:
        (root / "history").unlink()
    first = save(root)
    second = save(root, "second", b"unrelated")
    base = save(root, "third", b"latest")
    git(root, "switch", "-q", "--detach", start)
    side = save(root, "side", b"ordinary")
    tree = save(root, "history", content + b"\nfooter") if mode != "removed" else side
    parents = (first, side) if reverse else (side, first)
    first_merge = restored = merge_tree(root, *parents, tree)
    if mode == "removed":
        (root / "history").unlink()
    for ancestor, path, payload in [(second, "second", b"unrelated"), (base, "third", b"latest")]:
        tree = save(root, path, payload)
        parents = (ancestor, restored) if reverse else (restored, ancestor)
        restored = merge_tree(root, *parents, tree)
    reason = "credential-" + kind if mode == "removed" else "private-data"
    expected = set() if mode == "inherited" else {(first_merge, 1, reason)}
    assert observed(inspect(binary, base)) == expected
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[content])
        assert status == int(bool(expected)) and observed(report) == expected


@pytest.mark.parametrize("mode", ["retained", "changed", "unchanged", "copy"])
def test_chained_rename_origin_not_chosen_by_matching_blob(repo, binary, mode):
    root, _ = repo
    content = private("private")
    start = save(root, "original", content)
    if mode == "retained":
        (root / "original").unlink()
    elif mode == "changed":
        (root / "original").write_bytes(b"revised")
    base = save(root, "other", content)
    git(root, "switch", "-q", "--detach", start)
    git(root, "mv", "original", "middle")
    save(root)
    git(root, "mv", "middle", "last")
    save(root)
    side = save(root, "last", content + b"unrelated\n")
    if mode == "copy":
        (root / "original").write_bytes(content)
    tree = save(root, "other", content)
    merge = merge_tree(root, side, base, tree)
    expected = set() if mode == "unchanged" else {(merge, 1, "private-data")}
    assert observed(inspect(binary, base)) == expected


def test_definitions_and_affirmative_clauses(repo, binary):
    root, base = repo
    source = "repro" + "duced from a published code or standard."
    term = "Protected standards content"
    definitions = ("is content", "is the content", "means content", "is text", ": content")
    for index, relation in enumerate(definitions):
        save(root, f"term-{index}", f"{term} {relation} {source}".encode())
    assert not inspect(binary, base)["findings"]
    verb = "repro" + "duces"
    for index, framing in enumerate(("This rule pack is the content ", "This pack is text ",
                                     "Protected standards content is not shipped, but this document is text ")):
        claim = save(root, f"sample-{index}", (framing + source).encode())
        assert (claim, 1, "protected-standards") in observed(inspect(binary, base))
    negative = "It does not ship, reproduce or interpret published codes and standards"
    for index, separator in enumerate((". ", "; ", ", but ", ", yet ")):
        data = f"{negative}{separator}the pack {verb} a published code."
        claim = save(root, f"mixed-{index}", data.encode())
        assert (claim, 1, "protected-standards") in observed(inspect(binary, base))


@pytest.mark.parametrize("reverse", [True, False])
def test_integrated_parents_cannot_retain_both_origin_and_rename(repo, binary, reverse):
    root, _ = repo
    data = private("confidential")
    base = save(root, "original", data)
    git(root, "mv", "original", "relocated")
    renamed = save(root)
    git(root, "switch", "-q", "--detach", base)
    current = save(root, "ordinary", b"change")
    parents = (current, renamed) if reverse else (renamed, current)
    copy = save(root, "relocated", data)
    merge = merge_tree(root, *parents, copy)
    assert observed(inspect(binary, base)) == {(merge, 1, "private-data")}
    save(root, "later", b"other")
    assert observed(inspect(binary, base)) == {(merge, 1, "private-data")}


def test_merge_and_wording_refusals_at_both_entry_points(repo):
    root, _ = repo
    data = private("confidential")
    fork = save(root, "original", data)
    (root / "original").unlink()
    base = save(root, "retained", data)
    git(root, "switch", "-q", "--detach", fork)
    git(root, "mv", "original", "renamed")
    side = save(root)
    tree = save(root, "retained", data)
    merge = merge_tree(root, side, base, tree)
    grammar = save(root, "pack", b"This pack repro" + b"duces a published code, with edits.")
    feature = "The difference between " + EXTERNAL + " and " + LOCAL + " values shown"
    first = save(root, "feature", (feature + " is small.").encode())
    second = save(root, message="No " + feature[4:] + ".")
    for event in ("local", "pull_request"):
        status, report = run(root, base, event, hidden=[feature[4:].encode()])
        assert status == 1
        assert observed(report) == {
            (merge, 1, "private-data"), (grammar, 1, "protected-standards"),
            (first, 1, "public-agreement"), (second, 1, "public-agreement"),
        }
