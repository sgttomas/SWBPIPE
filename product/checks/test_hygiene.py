"""Exercise the comment rules on complete source blobs and on committed changes."""
import json
from pathlib import Path
import shutil
import subprocess
import sys

import pytest
import yaml

from product.checks import changeset, hygiene, lineage, structure


def change(path, source, added=None, old=None):
    lines = range(1, len(source.splitlines()) + 1) if added is None else added
    return changeset.Change(path if old is not None else None, path,
                            old.encode() if old is not None else None, source.encode(), frozenset(lines))


def check(source, extension="py", **kwargs):
    return hygiene.inspect_changes([change("product/example." + extension, source, **kwargs)])


def rules(findings):
    return {(item.line, item.rule) for item in findings}


@pytest.mark.parametrize("path", [
    "product/crates/units/src/main.rs", "product/checks/sample.rs",
    "product/reference/generate.py", "product/window/view3d/a.tsx",
    "tools/ci/a.py", "tests/test_file.py", ".github/actions/run.mjs", "build.cjs",
])
@pytest.mark.parametrize("marker", ["TODO", "fixme", "Hack", "XXX", "WORKAROUND", "DEPRECATED"])
def test_marker_everywhere(path, marker):
    prefix = "#" if path.endswith(".py") else "//"
    item = change(path, f"{prefix} Why: {marker} issue 15 to be solved later.\n")
    assert (1, "marker") in rules(hygiene.inspect_changes([item]).findings)


@pytest.mark.parametrize("extension, source", [
    ("py", 'url = "https://x.test/# TODO"\ns = """\n# noqa\n# DEL-03-02\n"""\n'),
    ("pyi", 'def f(x: str = "# FIXME") -> None: ...'),
    ("py", 's = f"literal # TODO {1 + 2}"'),
    ("rs", 'let s = r###" // TODO: #[allow(foo)] /* HACK */ "###;'),
    ("rs", 'let b = br#"#[ignore] // FIXME"#; let c = \'/\';'),
    ("ts", 'const r = /[//]TODO/; const url = "https://x.invalid/#1";'),
    ("js", 'const text = `\n // HACK\n ${"// eslint-disable"}\n`;'),
    ("tsx", 'const example = <div title="// HACK">/* not code */ // TODO</div>;'),
    ("jsx", 'const row = <a href="https://x.invalid/#4"># DEL-03-01</a>;'),
    ("mts", 'export const sample = "/* eslint-disable */";'),
    ("cts", 'const sample = "\\\"// FIXME";'),
    ("mjs", 'const url = "https://example.invalid/";'),
    ("cjs", 'module.exports = "test.skip()";'),
])
def test_literals_are_not_comments_or_directives(extension, source):
    assert check(source, extension) == hygiene.Report(1, (), ())


@pytest.mark.parametrize("extension, source, line", [
    ("rs", 'let a = "//"; /* outer /* FIXME */ end */', 1),
    ("js", 'const t = `// not a comment ${ 2 /* HACK */ }`;', 1),
    ("ts", 'const url = "https://x"; // XXX', 1),
    ("tsx", 'const a = <p>{/* TODO */}</p>', 1),
    ("py", 'text = "#"; value = 2  # FIXME', 1),
    ("py", 'a = f"""{2  # FIXME\n}"""', 1),
    ("rs", '/* original\n * TODO\n */ fn f() {}', 2),
    ("js", '/** Docs\n * @deprecated\n */ export function f() {}', 2),
])
def test_real_comment_after_or_inside_literal(extension, source, line):
    assert (line, "marker") in rules(check(source, extension, added={line}).findings)


def test_changed_lines_only_and_deterministic_order():
    first = change("tools/changed.py", "# TODO\nx = 2\n# plain\n", {2, 3}, "# TODO\nx = 1\n")
    second = change("product/a.rs", "// FIXME\nfn f() {}")
    removed = changeset.Change("deleted.py", None, b"# TODO", None, frozenset())
    ignored = change("docs/notes.md", "# TODO")
    original = [first, second, removed, ignored]
    result = hygiene.inspect_changes(original)
    assert result == hygiene.inspect_changes(reversed(original))
    assert result.checked == 2
    assert [(x.path, x.line, x.rule) for x in result.findings] == [
        ("product/a.rs", 1, "comment"), ("product/a.rs", 1, "marker"), ("tools/changed.py", 3, "comment")
    ]


@pytest.mark.parametrize("extension, source", [
    ("py", "# noqa"), ("py", "# noqa: F401"), ("py", "v = 1 # type: ignore"),
    ("py", "# type: ignore[attr-defined]"), ("py", "# pyright: ignore"),
    ("py", "# ruff: noqa: F401"), ("py", "# fmt: off"),
    ("py", "# pylint: disable=all"), ("py", "# pragma: no cover"),
    ("py", "# noqa: F401 -   "), ("py", "# noqa: F401 - reason"),
    ("py", "# Why: suppress this # noqa"),
    ("ts", "// @ts-ignore"), ("ts", "// @ts-nocheck"), ("ts", "// @ts-expect-error"),
    ("js", "/* eslint-disable */"), ("js", "// eslint-disable-next-line no-alert"),
    ("js", "// eslint-disable-line -- missing rule"), ("js", "/* istanbul ignore next */"),
    ("rs", "#[allow(dead_code)] fn f(){}"), ("rs", "#![allow(unused)]"),
    ("rs", '#[expect(unused, reason=" ")] fn f(){}'),
    ("rs", '#[allow(dead_code, /* reason = "false reason" */)] fn f(){}'),
    ("rs", '#[cfg_attr(unix, allow(unused))] fn f(){}'),
    ("rs", 'macro_rules! define { () => { #[allow(unused)] fn f(){} } }'),
])
def test_unjustified_suppression_is_a_failure_and_a_review_fact(extension, source):
    result = check(source, extension)
    assert (1, "suppression") in rules(result.findings)
    assert (1, "suppression") in rules(result.review)


@pytest.mark.parametrize("extension, source", [
    ("py", "import plugin  # noqa: F401 - Registers the loader hooks."),
    ("py", "a = f()  # type: ignore[call-overload]  # The binding accepts descriptors."),
    ("py", "# pyright: ignore[reportMissingImports] - Optional platform module."),
    ("ts", "// @ts-expect-error TS2345: Exercise a malformed caller.\nf(1);"),
    ("js", "// eslint-disable-next-line no-console -- The CLI writes its result here.\nconsole.log(1);"),
    ("js", "/* eslint-disable-next-line @typescript-eslint/no-unused-vars -- Required callback signature */"),
    ("rs", '#[allow(dead_code, reason = "Platform callback entry")] fn f() {}'),
    ("rs", '#[cfg_attr(test, expect(clippy::unused_self, reason = r"Trait fixes the signature"))] fn f(){}'),
])
def test_qualified_suppression_requires_review(extension, source):
    report = check(source, extension)
    assert not report.findings
    assert rules(report.review) == {(1, "suppression")}


@pytest.mark.parametrize("extension, source", [
    ("py", "@pytest.mark.skipif(True, reason='Platform')\ndef test_x(): pass"),
    ("py", "pytest.skip('No host')"), ("py", "self.skipTest('No host')"),
    ("rs", "#[ignore]\n#[test]\nfn check() {}"),
    ("rs", '#[cfg_attr(unix, ignore = "Host only")] fn f() {}'),
    ("ts", "test.skip('x', () => {});"), ("js", "describe.only('x', () => {});"),
    ("js", "test('x', { skip: true }, () => {});"),
])
def test_skip_is_reported(extension, source):
    assert (1, "skip") in rules(check(source, extension).review)


@pytest.mark.parametrize("extension, source", [
    ("py", "# x = 123"), ("py", "# print(item)"), ("py", "# if ready:\n#     return value"),
    ("ts", "// const x = getValue();"), ("js", "/* doWork(); */"),
    ("rs", "// let x = 4;"), ("rs", "// fn f() {}"), ("rs", "// Why: return input;"),
])
def test_dead_code_has_its_own_diagnostic(extension, source):
    assert (1, "dead-code") in rules(check(source, extension).findings)


@pytest.mark.parametrize("text", [
    "See PR #182", "DEL-03-01 moved the reader", "SOW-042 is checked here",
    "Review round 2 requested this", "I changed this last session", "Second review",
    "See https://example.invalid/pull/314", "We added this check",
])
def test_workflow_metadata_does_not_belong_in_explanations(text):
    assert (1, "graffiti") in rules(check("# Why: " + text).findings)


@pytest.mark.parametrize("extension, source", [
    ("py", "#!/usr/bin/env python3\n# coding: utf-8\nprint(1)"),
    ("py", '# Why: The OS closes the pipe before the child exits.'),
    ("py", 'def public():\n    """Return the byte count."""\n    return 1'),
    ("rs", "/// Return the length.\npub fn size() -> u32 { 1 }"),
    ("rs", "// SAFETY: The lock keeps the buffer alive.\nfn f() {}"),
    ("ts", "/** Return the length. */\nexport function size() { return 1; }"),
])
def test_local_reason_or_required_documentation(extension, source):
    assert not check(source, extension).findings


def test_warrant_metadata_is_limited_to_check_context():
    text = "# Warrant: DEL-01-02 AC-001 requires the check to run."
    assert not hygiene.inspect_changes([change("product/checks/demo.py", text)]).findings
    assert (1, "graffiti") in rules(check(text).findings)
    assert check("# Warrant: anything").findings


@pytest.mark.parametrize("comment", ["# increment count", "# Why: x", "# Why:", "# Why: " + "text " * 36])
def test_comment_default(comment):
    assert (1, "comment") in rules(check(comment).findings)


def test_plain_narrative_fails_only_the_comment_rule():
    assert rules(check("# Read the next record.").findings) == {(1, "comment")}
    assert not check("# Why: The stream can split a record across reads.").findings


def git(root, *args):
    return changeset.git(root, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                         "-c", "commit.gpgsign=false", *args).decode().strip()


def save(root):
    git(root, "add", "-A")
    git(root, "commit", "-qm", "revision")
    return git(root, "rev-parse", "HEAD")


def run(root, base, head="HEAD"):
    result = subprocess.run([sys.executable, "-B", "-m", "product.checks.hygiene", "--event", "local",
                             "--base", base, "--head", head], cwd=root, capture_output=True, text=True)
    assert "sensitive-sample" not in result.stdout + result.stderr
    return result.returncode, json.loads(result.stdout)


def test_cli_reads_git_objects_and_rejects_unavailable_input(tmp_path):
    committed_checker(tmp_path)
    file = tmp_path / "tools.py"
    file.write_text("# old comment\nvalue = 1\n")
    base = save(tmp_path)
    file.write_text("# old comment\nvalue = 2  # TODO sensitive-sample\n")
    head = save(tmp_path)
    file.write_text("value = 3\n")
    status, result = run(tmp_path, base)
    assert status == 1 and result["base"] == base and result["head"] == head
    assert {"path": "tools.py", "line": 2, "rule": "marker"} in result["findings"]
    assert all(x["line"] == 2 for x in result["findings"])
    clean = save(tmp_path)
    status, result = run(tmp_path, head)
    assert status == 0 and result["head"] == clean and result["checked"] == 1
    assert run(tmp_path, base, head)[0] == 2
    assert run(tmp_path, "absent")[0] == 2
    file.write_bytes(b"\xffsensitive-sample")
    save(tmp_path)
    assert run(tmp_path, clean)[0] == 2
    file.write_bytes(b"\0sensitive-sample")
    save(tmp_path)
    assert run(tmp_path, clean)[0] == 2


@pytest.mark.parametrize("name, job", [
    ("governance-harness", "readers"), ("nightly-full-ci", "repository-regressions"),
])
def test_parsers_installed_before_regressions(name, job):
    path = Path(__file__).resolve().parents[2] / ".github/workflows" / (name + ".yml")
    steps = yaml.load(path.read_text(), Loader=yaml.BaseLoader)["jobs"][job]["steps"]
    reader, = [i for i, s in enumerate(steps) if "product.checks.change --external" in s.get("run", "")]
    command = "python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt"
    install, = [s for s in steps[:reader] if s.get("run") == command]
    assert "if" not in install and "continue-on-error" not in install


def test_multiline_directive_scope_covers_changed_lint_and_deleted_reason():
    previous = '#[allow(\nunused,\nreason="Records an ABI field",\n)]\nfn f(){}'
    renamed = previous.replace("unused", "dead_code")
    report = check(renamed, "rs", old=previous, added={2})
    assert report.review == (hygiene.Finding("product/example.rs", 2, "suppression"),)
    assert not report.findings
    missing = previous.replace('reason="Records an ABI field",\n', "")
    report = check(missing, "rs", old=previous, added=set())
    assert (1, "suppression") in rules(report.findings)
    assert report.review == report.findings
    unrelated = missing.replace("fn f()", "fn other()")
    report = check(unrelated, "rs", old=missing, added={4})
    assert not report.findings and not report.review


@pytest.mark.parametrize("source", [
    '#[allow(warnings, reason="Cannot use these lints")] fn f(){}',
    '#[allow(clippy::all, reason="Too many checks")] fn f(){}',
    '#[allow(dead_code, reason="TODO: update later")] fn f(){}',
    '#[cfg_attr(test, allow(dead_code), allow(unused, reason="Valid second reason"))] fn f(){}',
    '#[rustfmt::skip] fn f(){}',
])
def test_unqualified_attributes_do_not_borrow_reasons(source):
    report = check(source, "rs")
    assert (1, "suppression") in rules(report.findings)
    assert (1, "suppression") in rules(report.review)


@pytest.mark.parametrize("extension, text", [
    ("rs", '/// let discarded = 0;\npub fn active() {}'),
    ("rs", '#[doc = "let old = 1;"] pub fn active(){}'),
    ("js", '/** const noLongerUsed = 42; */ export const used = 1;'),
    ("py", '# Why: print("do not execute")'),
])
def test_exceptions_do_not_allow_dead_code(extension, text):
    assert (1, "dead-code") in rules(check(text, extension).findings)


@pytest.mark.parametrize("extension, text", [
    ("js", 'test["skip"]("pending",()=>{});'), ("ts", 'it.skip.each([1])("example",f);'),
    ("rs", "#![cfg_attr(any(test, unix), ignore)]"),
    ("py", "@unittest.skipUnless(ready, 'unsupported')\ndef test_x(): pass"),
])
def test_nested_test_controls(extension, text):
    assert (1, "skip") in rules(check(text, extension).review)


@pytest.mark.parametrize("extension, text", [
    ("rs", 'let x = iter.skip(2);'), ("js", 'console.log("skip");'),
    ("ts", 'const options = {only: false, skip: false};'),
    ("ts", 'const heading = "support.skip";'), ("py", 'names = ["skip", "xfail"]'),
])
def test_ordinary_uses_are_not_test_directives(extension, text):
    assert not check(text, extension).review


def test_malformed_source_never_counts_as_a_success():
    for extension, text in [("py", 's = """'), ("rs", "/* unfinished"), ("ts", "const f = (")]:
        with pytest.raises(ValueError, match="cannot analyze source"):
            check(text, extension)


@pytest.mark.parametrize("extension, prefix, statement", [
    ("py", "#", "flag = 1"),
    ("ts", "//", "const flag = 1;"),
    ("js", "//", "const flag = 1;"),
    ("rs", "//", "let flag = 1;"),
])
def test_prefix_does_not_hide_other_rules(extension, prefix, statement):
    for text, rule in [
        ("Why: the socket closes first; " + statement, "dead-code"),
        ("Why: review round 2 changed this", "graffiti"),
        ("Why: a pull request 75 decision", "graffiti"),
        ("Why: DEL-08-03 requires this", "graffiti"),
        ("Why: SOW-023 requires this", "graffiti"),
        ("Why: I fixed the last issue", "graffiti"),
        ("Narrate this operation", "comment"),
    ]:
        assert (1, rule) in rules(check(f"{prefix} {text}", extension).findings)
    assert not check(f"{prefix} Why: Pipe reads can return before the full frame arrives.", extension).findings


@pytest.mark.parametrize("extension, pattern", [
    ("py", "{} = 1"), ("ts", "const {} = 1;"), ("js", "const {} = 1;"), ("rs", "let {} = 1;"),
])
def test_marker_identifiers(extension, pattern):
    for marker in ["TODO", "FIXME", "HACK", "XXX", "WORKAROUND", "DEPRECATED"]:
        assert (1, "marker") in rules(check(pattern.format(marker), extension).findings)
    assert not check(pattern.format("todo_count"), extension).findings
    assert (1, "marker") in rules(check("fn f(){todo!()}", "rs").findings)


def test_missing_or_misplaced_explanations():
    for ext, text in [
        ("js", "/** */ export const empty = 0;"),
        ("js", "/** Prose. */ console.log(1);"),
        ("js", "// SAFETY: This is a narrative."),
        ("py", "# Warrant: CON-04: This is in the wrong file."),
        ("rs", "// SAFETY:"),
        ("py", "print(1)\n#!/usr/bin/env python3"),
    ]:
        assert (len(text.splitlines()), "comment") in rules(check(text, ext).findings)
    path = "product/checks/example.py"
    for text in ["# Warrant:", "# Warrant: CON-04:", "# Warrant: CON-04: PR #42 asked for this."]:
        assert hygiene.inspect_changes([change(path, text)]).findings


def test_skip_alias_and_ordinary_variable():
    text = "from unittest import skip as disabled\n@disabled('reason')\ndef test_x(): pass"
    assert rules(check(text).review) == {(2, "skip")}
    assert not check("skip = 3\nprint(skip)").review


def test_disguised_or_unscoped_suppressions():
    for ext, text in [
        ("py", "# pylint: disable=all - Suppress every warning"),
        ("ts", "// @ts-expect-error: No specific diagnostic"),
        ("js", "// eslint-disable no-alert -- Across all calls"),
        ("py", "# noqa: F401 - Words here # type: ignore"),
        ("py", "# Why: no check # pragma: no cover"),
    ]:
        result = check(text, ext)
        assert (1, "suppression") in rules(result.review)
        assert (1, "suppression") in rules(result.findings)


def committed_checker(root):
    git(root, "init", "-q")
    git(root, "config", "core.autocrlf", "false")
    checks = root / "product/checks"
    checks.mkdir(parents=True)
    for module in (hygiene, changeset, lineage, structure):
        shutil.copyfile(module.__file__, checks / Path(module.__file__).name)


def test_no_implicit_fixture_or_sibling_exclusion(tmp_path):
    committed_checker(tmp_path)
    base = save(tmp_path)
    paths = ["tests/fixtures/example.py", "tests/fixtures/sibling.py", "tests/example.py"]
    for name in paths:
        path = tmp_path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('sample = "# TODO"\n')
    clean = save(tmp_path)
    status, report = run(tmp_path, base)
    assert status == 0 and report["checked"] == len(paths)
    for name in paths:
        path = tmp_path / name
        path.write_text(path.read_text() + "# Why: TODO handle split records.\n")
    save(tmp_path)
    status, report = run(tmp_path, clean)
    assert status == 1
    assert report["findings"] == [
        {"path": name, "line": 2, "rule": "marker"} for name in sorted(paths)
    ]


def test_cli_reports_exact_lines_and_review_facts(tmp_path):
    committed_checker(tmp_path)
    samples = {
        "src.rs": 'fn f() {} /*\n * before\n */\n',
        "src.tsx": 'const ui = <p>{"// FIXME"}</p>;\n',
        "src.js": 'const pattern = /[//]HACK/;\n',
        "src.py": "url = 'https://example.test/# TODO'\n",
        "moved.py": "# TODO\n",
    }
    for name, text in samples.items():
        (tmp_path / name).write_text(text)
    base = save(tmp_path)
    (tmp_path / "src.rs").write_text(samples["src.rs"].replace("before", "TODO"))
    (tmp_path / "src.tsx").write_text(samples["src.tsx"] + "// DEL-01-01\n")
    (tmp_path / "src.js").write_text(samples["src.js"] + "/* runOld(); */\n")
    (tmp_path / "src.py").write_text(samples["src.py"] + "import x  # noqa\n")
    (tmp_path / "moved.py").rename(tmp_path / "new.py")
    head = save(tmp_path)
    status, report = run(tmp_path, base, head)
    assert status == 1
    assert report["checked"] == 5 and report["lineage"]["count"] == 0
    facts = {(f["path"], f["line"], f["rule"]) for f in report["findings"]}
    assert {(path, line, rule) for path, line, rule in facts if rule != "comment"} == {
        ("src.rs", 2, "marker"), ("src.tsx", 2, "graffiti"), ("src.js", 2, "dead-code"),
        ("src.py", 2, "suppression"), ("new.py", 1, "marker"),
    }
    assert report["review"] == [{"path": "src.py", "line": 2, "rule": "suppression"}]
    (tmp_path / "src.py").write_text(samples["src.py"] + "import x  # noqa: F401 - Registers handlers.\n")
    (tmp_path / "src.rs").write_text((tmp_path / "src.rs").read_text() + "#[ignore]\nfn test_x() {}")
    (tmp_path / "src.js").write_text(samples["src.js"] + "test.skip('x', () => {});\n")
    save(tmp_path)
    status, report = run(tmp_path, head)
    assert status == 0 and report["findings"] == []
    assert report["review"] == [
        {"path": "src.js", "line": 2, "rule": "skip"},
        {"path": "src.py", "line": 2, "rule": "suppression"},
        {"path": "src.rs", "line": 4, "rule": "skip"},
    ]


def test_historical_inputs_are_filtered_only_by_verified_lineage(tmp_path, monkeypatch):
    committed_checker(tmp_path)
    source = tmp_path / "core/source.rs"
    dest = tmp_path / "product/destination.rs"
    source.parent.mkdir()
    source.write_text("// TODO\nfn f() {}\n")
    base = save(tmp_path)
    monkeypatch.setattr(lineage, "BASELINE", base)

    def inspect(head):
        raw = changeset.diff(tmp_path, "local", base, head)
        filtered = lineage.for_source_checks(tmp_path, base, head, raw)
        return hygiene.inspect_changes(filtered), lineage.report(filtered)

    shutil.copyfile(source, dest)
    copy, info = inspect(save(tmp_path))
    assert (1, "marker") in rules(copy.findings) and info["count"] == 0
    git(tmp_path, "switch", "-q", "--detach", base)
    source.rename(dest)
    moved, info = inspect(save(tmp_path))
    assert moved.checked == 0 and not moved.findings
    assert info["moves"] == [{"source": "core/source.rs", "destination": "product/destination.rs",
                              "changed_lines": 0}]
    dest.write_text(dest.read_text() + "// FIXME\n")
    edited, info = inspect(save(tmp_path))
    assert rules(edited.findings) == {(3, "marker"), (3, "comment")}
    assert info["count"] == 1 and info["moves"][0]["changed_lines"] == 1
    git(tmp_path, "switch", "-q", "--detach", base)
    source.rename(dest)
    dest.write_text(dest.read_text() + "fn extra() {}\n")
    simultaneous, info = inspect(save(tmp_path))
    assert (1, "marker") in rules(simultaneous.findings) and info["count"] == 0


def test_missing_parser_stops_analysis_without_a_fallback(tmp_path):
    committed_checker(tmp_path)
    base = save(tmp_path)
    (tmp_path / "new.js").write_text("const name = 'sensitive-sample';")
    head = save(tmp_path)
    result = subprocess.run([sys.executable, "-S", "-B", "-m", "product.checks.hygiene", "--event", "local",
                             "--base", base, "--head", head], cwd=tmp_path,
                            capture_output=True, text=True, env={"PATH": str(Path(shutil.which("git")).parent)})
    assert result.returncode == 2
    assert json.loads(result.stdout)["error"] == "hygiene unavailable"
    assert "sensitive-sample" not in result.stdout + result.stderr


def test_relocated_suppression_stays_in_the_raw_policy_input(tmp_path, monkeypatch):
    committed_checker(tmp_path)
    old = tmp_path / "apps/input.py"
    old.parent.mkdir()
    old.write_text("import os\nimport plugin  # noqa: F401 - Registers handlers.\n")
    base = save(tmp_path)
    monkeypatch.setattr(lineage, "BASELINE", base)
    old.rename(tmp_path / "product/input.py")
    head = save(tmp_path)
    raw = changeset.diff(tmp_path, "local", base, head)
    source = lineage.for_source_checks(tmp_path, base, head, raw)
    assert hygiene.inspect_changes(source).checked == 0
    assert hygiene.inspect_changes(raw).review == (hygiene.Finding("product/input.py", 2, "suppression"),)


@pytest.mark.parametrize("extension, source", [
    ("py", "# mypy: ignore-errors"),
    ("py", "# pyright: reportMissingImports=false"),
    ("py", "# noqa: F401 - return result"),
    ("js", "/* eslint no-alert: off */"),
    ("rs", '#[expect(unused, reason="return None;")] fn f(){}'),
])
def test_blanket_switches_and_disabled_code_are_not_explanations(extension, source):
    result = check(source, extension)
    assert (1, "suppression") in rules(result.review)
    assert (1, "suppression") in rules(result.findings)


def test_each_nested_directive_is_reported_on_its_own_line():
    source = """#[cfg_attr(unix,
    allow(dead_code),
    ignore)] fn f() {}"""
    result = check(source, "rs")
    assert rules(result.review) == {(2, "suppression"), (3, "skip")}
    assert rules(result.findings) == {(2, "suppression")}


@pytest.mark.parametrize("extension, text", [
    ("py", "value = 1  #!/usr/bin/python3"),
    ("py", "value = 1  # coding: utf-8"),
    ("rs", "/// Describe an internal helper.\nfn helper() {}"),
    ("rs", '#[doc = "Describe an internal helper."] fn helper() {}'),
])
def test_annotation_must_be_attached_to_its_target(extension, text):
    assert (1, "comment") in rules(check(text, extension).findings)


def test_rust_api_docs_cross_attributes_and_trait_members():
    source = """//! Module documentation.
/// Expose the transport.
#[cfg(unix)]
pub trait Transport {
    /// Read the next message.
    fn read();
}
"""
    assert not check(source, "rs").findings
