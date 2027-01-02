"""The execution/ boundary guard (tools/validation/execution_boundary.py): the real tree, and adversarial
probes from its threat model in temporary repositories."""
import importlib.util
import os
from pathlib import Path
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("execution_boundary", ROOT / "tools/validation/execution_boundary.py")
guard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guard)


def test_the_repository_keeps_execution_declarative():
    assert guard.check(ROOT) == []


class Repo:
    def __init__(self, root: Path):
        self.root = root
        subprocess.run(["git", "init", "-q", str(root)], check=True)
        self.write("execution/PKG-01/DEL-01-01/ScopeOfWork.md", "# Scope\n")

    def write(self, path, text, mode=None):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(text) if isinstance(text, bytes) else target.write_text(text)
        subprocess.run(["git", "-C", str(self.root), "add", "--", path], check=True)
        if mode:
            subprocess.run(["git", "-C", str(self.root), "update-index", f"--chmod={mode}", "--", path], check=True)

    def link(self, path, target):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        os.symlink(target, self.root / path)
        subprocess.run(["git", "-C", str(self.root), "add", "--", path], check=True)

    def findings(self):
        return {(kind, path) for kind, path, _, _ in guard.check(self.root, {})}


def test_document_update_still_checks_data_and_detects_new_python_entry_points(tmp_path, monkeypatch):
    repo = Repo(tmp_path)
    repo.write("guide.md", "old")
    repo.write("helper.py", "answer = 1\n")
    subprocess.run(["git", "-C", str(tmp_path), "-c", "user.name=Trial", "-c", "user.email=t@example.invalid",
                    "-c", "commit.gpgsign=false", "commit", "-qm", "base"], check=True)
    base = subprocess.check_output(["git", "-C", str(tmp_path), "rev-parse", "HEAD"], text=True).strip()
    repo.write("guide.md", "new")
    with monkeypatch.context() as patch:
        patch.setattr(guard, "python_findings", lambda *_: pytest.fail("repeated whole Python graph"))
        assert guard.check(tmp_path, {}, document_base=base) == []
        repo.write("execution/entry.json", b"\0")
        assert guard.check(tmp_path, {}, document_base=base)
    repo.write("guide.md", "#!/usr/bin/env python3\nimport execution\n")
    repo.write("execution/entry.json", "{}\n")
    assert any(path == "guide.md" for _, path, _, _ in guard.check(tmp_path, {}, document_base=base))
    repo.write("guide.md", "ordinary")
    repo.write("helper.py", "import execution\n")
    assert any(path == "helper.py" for _, path, _, _ in guard.check(tmp_path, {}, document_base=base))


EXEC_PROBES = {
    "disguised source read then compiled": 'from pathlib import Path\nROOT = Path(__file__).parents[1]\n'
        'source = (ROOT / "execution/PKG-01/x.txt").read_text()\nexec(compile(source, "x", "exec"))\n',
    "component-built path, runpy": 'import runpy\nfrom pathlib import Path\nbase = Path(__file__).parents[1]\n'
        'runpy.run_path(str(base / ("exec" + "ution") / "PKG-01" / "a.json"))\n',
    "sys.path": 'import sys\nfrom pathlib import Path\nsys.path.insert(0, str(Path(__file__).parents[1] / "execution" / "PKG-01"))\n',
    "sys.path slice": 'import sys\nsys.path[:] = ["execution/PKG-01"]\n',
    "PYTHONPATH": 'import os, subprocess\nsubprocess.run(["true"], env={**os.environ, "PYTHONPATH": "execution/PKG-01"})\n',
    "f-string loader": 'import importlib.util\nROOT = "."\nname = "x"\n'
        'spec = importlib.util.spec_from_file_location(name, f"{ROOT}/execution/{name}.md")\n',
    "interpreter argv": 'import subprocess, sys\nsubprocess.run([sys.executable, "execution/PKG-01/x.md"])\n',
    "shell string": 'import os\nos.system("python3 execution/PKG-01/x.txt --apply")\n',
    "package import": 'import execution.PKG_01\n',
    "dotted import_module": 'import importlib\nimportlib.import_module("execution.PKG_01.x")\n',
    "Python source under execution/": 'import runpy\nfrom pathlib import Path\nROOT = Path(__file__).parents[1]\n'
        'runpy.run_path(ROOT / "execution/PKG-01/DEL-01-01/dependencies/validate_staged.py")\n',
    "through a same-file helper": 'import runpy\n\ndef load(path):\n    return runpy.run_path(path)\n\n'
        'def main():\n    load("execution/PKG-01/x.json")\n',
    "pytest collection": 'import pytest\npytest.main(["execution/PKG-01"])\n',
    "dictionary path lookup": 'import runpy\npaths = {"entry": "execution/PKG-01/payload.txt"}\n'
        'runpy.run_path(paths["entry"])\n',
    "dictionary source lookup": 'from pathlib import Path\n'
        'sources = {"entry": Path("execution/PKG-01/payload.txt").read_text()}\n'
        'exec(compile(sources["entry"], "payload", "exec"))\n',
    "dictionary comprehension lookup": 'import runpy\npaths = {key: "execution/PKG-01/payload.txt" for key in ["entry"]}\n'
        'runpy.run_path(paths["entry"])\n',
    "dictionary iteration values": 'import runpy\npaths = {"entry": "execution/PKG-01/payload.txt"}\n'
        'for name, value in sorted(paths.items()):\n    runpy.run_path(value)\n',
    "dictionary iteration keys": 'import runpy\npaths = {"execution/PKG-01/payload.txt": "provenance"}\n'
        'for value in paths:\n    runpy.run_path(value)\n',
    "dictionary mutated keys": 'import runpy\npaths = {}\npaths["execution/PKG-01/payload.txt"] = "provenance"\n'
        'for value in paths:\n    runpy.run_path(value)\n',
    "dictionary updated keys": 'import runpy\npaths = {}\npaths.update({"execution/PKG-01/payload.txt": "provenance"})\n'
        'for value in paths:\n    runpy.run_path(value)\n',
    "dictionary get default": 'import runpy\npaths = {}\n'
        'runpy.run_path(paths.get("entry", "execution/PKG-01/payload.txt"))\n',
    "dictionary pop default": 'import runpy\npaths = {}\n'
        'runpy.run_path(paths.pop("entry", "execution/PKG-01/payload.txt"))\n',
    "dictionary get source default": 'from pathlib import Path\nsources = {}\n'
        'exec(compile(sources.get("entry", Path("execution/PKG-01/payload.txt").read_text()), "payload", "exec"))\n',
    "dictionary pop source default": 'from pathlib import Path\nsources = {}\n'
        'exec(compile(sources.pop("entry", Path("execution/PKG-01/payload.txt").read_text()), "payload", "exec"))\n',
}


@pytest.mark.parametrize("name", sorted(EXEC_PROBES))
def test_python_execution_edges_are_rejected_even_in_document_readers(tmp_path, name):
    repo = Repo(tmp_path)
    repo.write("tools/probe.py", EXEC_PROBES[name])
    repo.write("tools/release/check_release_readiness.py", EXEC_PROBES[name])  # a declared reader gains nothing
    found = repo.findings()
    assert {("exec", "tools/probe.py"), ("exec", "tools/release/check_release_readiness.py")} <= found
    assert {kind for kind, _ in found} <= {"exec", "read"}


def test_imported_module_constant_reaching_a_loader_is_rejected(tmp_path):
    repo = Repo(tmp_path)
    repo.write("tools/spec_paths.py", 'SPEC = "execution/PKG-01/x.md"\n')
    repo.write("tools/use.py", 'import runpy\nfrom tools.spec_paths import SPEC\nrunpy.run_path(SPEC)\n')
    repo.write("tools/use2.py", 'import runpy\nimport tools.spec_paths as paths\nrunpy.run_path(paths.SPEC)\n')
    repo.write("tools/use3.py", 'import runpy\ndef run():\n'
               '    from tools.spec_paths import SPEC as local_spec\n    runpy.run_path(local_spec)\n')
    repo.write("tools/use4.py", 'import runpy\nfrom tools import spec_paths\nrunpy.run_path(spec_paths.SPEC)\n')
    repo.write("tools/use5.py", 'import runpy\ndef run():\n'
               '    from tools import spec_paths as paths\n    runpy.run_path(paths.SPEC)\n')
    repo.write("tools/use6.py", 'import runpy\nfrom . import spec_paths as paths\nrunpy.run_path(paths.SPEC)\n')
    repo.write("tools/use7.py", 'import runpy\nimport tools.spec_paths\nrunpy.run_path(tools.spec_paths.SPEC)\n')
    assert repo.findings() == {("exec", f"tools/use{number if number > 1 else ''}.py") for number in range(1, 8)}


def test_package_imports_do_not_taint_unrelated_function_parameters(tmp_path):
    repo = Repo(tmp_path)
    repo.write("tools/spec_paths.py", 'SPEC = "execution/PKG-01/payload.txt"\n')
    repo.write("tools/scope.py", 'import runpy\ndef inspect():\n'
               '    from tools import spec_paths as paths\n    return paths.SPEC\n'
               'def execute(paths):\n    runpy.run_path(paths.SPEC)\n')
    assert repo.findings() == set()


def test_reexported_paths_propagate_to_convergence(tmp_path):
    repo = Repo(tmp_path)
    repo.write("tools/source.py", 'ENTRY = "execution/PKG-01/payload.txt"\n')
    previous = "source"
    for number in range(8):
        current = f"reexport{number}"
        repo.write(f"tools/{current}.py", f'from tools.{previous} import ENTRY\n')
        previous = current
    repo.write("tools/consumer.py", f'import runpy\nfrom tools.{previous} import ENTRY\nrunpy.run_path(ENTRY)\n')
    assert repo.findings() == {("exec", "tools/consumer.py")}


def test_unfinished_export_analysis_fails_closed(tmp_path, monkeypatch):
    repo = Repo(tmp_path)
    repo.write("tools/source.py", 'ENTRY = "execution/PKG-01/payload.txt"\n')
    repo.write("tools/reexport.py", 'from tools.source import ENTRY\n')
    repo.write("tools/consumer.py", 'import runpy\nfrom tools.reexport import ENTRY\nrunpy.run_path(ENTRY)\n')
    monkeypatch.setattr(guard, "MAX_EXPORT_ROUNDS", 2)
    assert ("unclassified", "tools/validation/execution_boundary.py") in repo.findings()


def test_unfinished_local_analysis_fails_closed(tmp_path, monkeypatch):
    repo = Repo(tmp_path)
    repo.write("tools/consumer.py", 'import runpy\nfirst = second\nsecond = third\n'
               'third = "execution/PKG-01/payload.txt"\nrunpy.run_path(first)\n')
    monkeypatch.setattr(guard, "MAX_LOCAL_ROUNDS", 2)
    assert ("unclassified", "tools/consumer.py") in repo.findings()


@pytest.mark.parametrize("mode", [None, "+x"])
@pytest.mark.parametrize("suffix", ["", ".js", ".rs", ".py", ".sh", ".json"])
@pytest.mark.parametrize("header,body", [
    ("#!/bin/sh", 'python3 execution/PKG-01/payload.txt'),
    ("#!/usr/bin/env python3", 'import runpy\nrunpy.run_path("execution/PKG-01/payload.txt")'),
    ("#!/usr/bin/env node", 'require("../execution/PKG-01/payload.txt")'),
])
def test_shebang_entrypoints_are_checked_before_suffixes(tmp_path, mode, suffix, header, body):
    repo = Repo(tmp_path)
    path = "tools/probe" + suffix
    repo.write(path, header + "\n" + body + "\n", mode=mode)
    repo.write(".github/workflows/ci.yml", f'jobs:\n  a:\n    steps:\n      - run: ./{path}\n')
    assert ("exec", path) in repo.findings()


@pytest.mark.parametrize("method", ["get", "pop"])
def test_dictionary_lookup_keys_do_not_taint_safe_defaults(tmp_path, method):
    repo = Repo(tmp_path)
    repo.write("tools/probe.py", 'import runpy\npaths = {}\n'
               f'runpy.run_path(paths.{method}("execution/PKG-01/provenance.txt", "tools/safe.py"))\n')
    assert repo.findings() == set()


@pytest.mark.parametrize("method", ["get", "pop"])
@pytest.mark.parametrize("arguments", [
    '*("entry", DEFAULT)', '*["entry", DEFAULT]',
    '*("entry", *(DEFAULT,))', '*(), "entry", *(DEFAULT,)',
    '*arguments', '"entry", *(DEFAULT,)',
])
@pytest.mark.parametrize("source", [False, True])
def test_unpacked_mapping_defaults_reaching_execution_are_rejected(tmp_path, method, arguments, source):
    repo = Repo(tmp_path)
    default = ('Path("execution/PKG-01/payload.txt").read_text()' if source
               else '"execution/PKG-01/payload.txt"')
    lookup = f'paths.{method}({arguments.replace("DEFAULT", default)})'
    sink = f'exec(compile({lookup}, "payload", "exec"))' if source else f'runpy.run_path({lookup})'
    probe = ('import runpy\nfrom pathlib import Path\npaths = {}\n'
             f'arguments = ("entry", {default})\n{sink}\n')
    repo.write("tools/probe.py", probe)
    repo.write("tools/release/check_release_readiness.py", probe)
    assert {("exec", "tools/probe.py"), ("exec", "tools/release/check_release_readiness.py")} <= repo.findings()


@pytest.mark.parametrize("method", ["get", "pop"])
def test_unpacked_dictionary_keys_do_not_taint_safe_defaults(tmp_path, method):
    repo = Repo(tmp_path)
    repo.write("tools/probe.py", 'import runpy\npaths = {}\n'
               f'runpy.run_path(paths.{method}(*("execution/PKG-01/provenance.txt", "tools/safe.py")))\n')
    assert repo.findings() == set()


@pytest.mark.parametrize("mode", [None, "+x"])
@pytest.mark.parametrize("header", ["#!/bin/sh", "#!/usr/bin/env node"])
def test_explicit_python_launch_is_analyzed_despite_a_conflicting_shebang(tmp_path, mode, header):
    repo = Repo(tmp_path)
    repo.write("tools/probe.py", header + '\nimport runpy\nfrom pathlib import Path\n'
               'runpy.run_path(Path(".") / ("exec" + "ution") / "PKG-01" / "payload.txt")\n', mode=mode)
    repo.write(".github/workflows/ci.yml", 'jobs:\n  a:\n    steps:\n      - run: python3 tools/probe.py\n')
    assert ("exec", "tools/probe.py") in repo.findings()


@pytest.mark.parametrize("text,mode", [
    ("#!/usr/bin/env unsupported-interpreter\ncontent\n", None),
    ("unclassified executable content\n", "+x"),
])
def test_unrecognized_entrypoint_interpreters_fail_closed(tmp_path, text, mode):
    repo = Repo(tmp_path)
    repo.write("tools/probe", text, mode=mode)
    assert ("unclassified", "tools/probe") in repo.findings()


def test_provenance_values_do_not_turn_generated_filenames_into_input_paths(tmp_path):
    repo = Repo(tmp_path)
    repo.write("tools/generate.py", 'from pathlib import Path\nimport json\n'
               'def generate():\n    return {"generated.json": json.dumps({"spec": "execution/PKG-01/ScopeOfWork.md"})}\n'
               'outputs = generate()\nfor name, text in sorted(outputs.items()):\n'
               '    (Path("fixtures") / name).write_text(text)\n')
    repo.write("core/a/src/lib.rs", '#![allow(dead_code)]\nfn source() {}\n')
    assert repo.findings() == set()


def test_product_reads_need_a_declared_document_reader_and_unknown_uses_are_exposed(tmp_path):
    repo = Repo(tmp_path)
    read = 'from pathlib import Path\nSPEC = Path("execution/PKG-01/x.md")\ntext = SPEC.read_text()\n'
    repo.write("tools/product.py", read)
    repo.write("tools/release/check_release_readiness.py", read)
    repo.write("tools/git_reader.py", 'import subprocess\nsubprocess.run(["git", "show", "HEAD:execution/PKG-01/x.md"])\n')
    repo.write("tools/unknown.py", 'import helper\nhelper.consume("execution/PKG-01/x.md")\n')
    assert repo.findings() == {("read", "tools/product.py"), ("read", "tools/git_reader.py"),
                               ("unclassified", "tools/unknown.py")}


def test_provenance_comments_exclusions_and_temporary_fixtures_are_not_edges(tmp_path):
    repo = Repo(tmp_path)
    repo.write("tools/provenance.py", '"""Design: execution/PKG-01/x.md section 3."""\n'
               '# python3 execution/PKG-01/x.py\nimport json, subprocess\n'
               'RECORD = {"specification": "execution/PKG-01/x.md", "basis": "execution/PKG-01/x.md §3 (S2)"}\n'
               'print(json.dumps(RECORD))\n'
               'subprocess.run(["git", "diff", "--", ":!execution/"])\n'
               'SKIP = ("target", "execution")\n'
               'def keep(name):\n    return name not in SKIP and not name.startswith("execution/")\n')
    repo.write("tests/test_fixture.py", 'def test_x(tmp_path):\n    p = tmp_path / "execution/_DAG/note.md"\n'
               '    p.parent.mkdir(parents=True)\n    p.write_text("x")\n')
    repo.write(".github/workflows/ci.yml", "jobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n"
               "        with:\n          sparse-checkout: |\n            /*\n            !/execution/\n")
    repo.write("core/a/src/lib.rs", '// execution/PKG-01/x.md\nconst SKIP: [&str; 1] = ["execution"];\n'
               'fn f(n: &str) -> bool { n.starts_with("execution/") }\n')
    repo.write("apps/ui/Panel.tsx", 'export const SOURCE = "execution/PKG-01/ScopeOfWork.md";\n')
    assert repo.findings() == set()


@pytest.mark.parametrize("path,text", [
    ("core/a/src/lib.rs", 'const S: &str = include_str!("../../../execution/PKG-01/x.json");\n'),
    ("core/a/src/mod.rs", '#[path = "../../../execution/PKG-01/x.rs"]\nmod x;\n'),
    ("apps/ui/load.ts", 'import data from "../../execution/PKG-01/x.json";\n'),
    ("apps/ui/load2.mjs", 'const p = path.join(root, "execution", "PKG-01");\n'),
    ("apps/ui/vite.config.ts", 'export default { test: { include: ["execution/PKG-01/**"] } };\n'),
    ("package.json", '{"scripts": {"x": "node execution/PKG-01/x.json"}}\n'),
    ("core/a/Cargo.toml", '[package]\nname = "a"\nbuild = "../../execution/PKG-01/build.rs"\n'),
    ("tools/run.sh", "#!/bin/sh\npython3 execution/PKG-01/x.md\n"),
    (".github/workflows/ci.yml", "jobs:\n  a:\n    steps:\n      - run: python3 execution/PKG-01/x.md\n"),
    ("software-workflow.json", '{"checks": {"x": {"cwd": ".", "command": ["python3", "execution/PKG-01/x.md"]}}}\n'),
    ("tools/site.pth", "execution/PKG-01\n"),
])
def test_other_language_and_entrypoint_edges_are_rejected(tmp_path, path, text):
    repo = Repo(tmp_path)
    repo.write(path, text)
    assert ("exec", path) in repo.findings()


def test_execution_holds_only_declarative_regular_files(tmp_path):
    repo = Repo(tmp_path)
    repo.write("execution/PKG-01/run.py", "print(1)\n")
    repo.write("execution/PKG-01/tool.sh", "echo\n")
    repo.write("execution/PKG-01/notes.md", "# notes\n", mode="+x")
    repo.write("execution/PKG-01/payload.txt", "#!/usr/bin/env python3\nprint(1)\n")
    repo.write("execution/PKG-01/package.json", "{}\n")
    repo.write("execution/PKG-01/.gitattributes", "*.md filter=lfs\n")
    repo.link("execution/PKG-01/link.md", "notes.md")
    repo.link("tools/shortcut.py", "../execution/PKG-01/notes.md")
    repo.write("execution/PKG-01/ok.yaml", "a: 1\n")
    assert repo.findings() == {("tree", f"execution/PKG-01/{name}") for name in (
        "run.py", "tool.sh", "notes.md", "payload.txt", "package.json", ".gitattributes", "link.md")} | {
        ("exec", "tools/shortcut.py")}


# The 22 helper sources that were admitted by path and SHA-256 until `execution/_ScopeChange/` left `main`;
# they remain in Git at the earlier version's last commit. No path or content under execution/ is admitted.
EARLIER_VERSION = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
FORMERLY_PINNED = "execution/_ScopeChange/SCA-011_2026-09-22_OWNERSHIP/"
FORMERLY_PINNED_SOURCES = (
    "application/carriers/apply_carriers.py",
    "application/carriers/validate_controls.py",
    "application/dependencies/apply_dependencies.py",
    "application/dependencies/backcheck_local_sources.py",
    "application/dependencies/repair_metadata.py",
    "application/dependencies/validate_repaired.py",
    "application/dependencies/validate_staged.py",
    "application/freeze_applied.py",
    "application/postchange_audit/assemble_report.py",
    "application/postchange_audit/audit_poststate.py",
    "application/postchange_audit/initial_exact_application/assemble_report.py",
    "application/postchange_audit/initial_exact_application/audit_poststate.py",
    "application/reconciliation/build_crosswalk.py",
    "application/review/independent_checks.py",
    "application/verify_application.py",
    "dependencies/build_candidate.py",
    "dependencies/build_local_previews.py",
    "dependencies/validate_candidate.py",
    "evidence/build_review_package.py",
    "evidence/prechange_audit/audit_baseline.py",
    "evidence/validate_all_sows.py",
    "interfaces/check_drafts.py",
)


def earlier_bytes(path: str) -> bytes:
    """A file's exact bytes in Git at the earlier version's last commit. The nightly run of `main` checks out the
    full history without contents (`filter: blob:none`), so Git fetches the contents when first read."""
    shown = subprocess.run(["git", "-C", str(ROOT), "cat-file", "blob", f"{EARLIER_VERSION}:{path}"], capture_output=True)
    if shown.returncode:
        pytest.fail(f"{path} cannot be read from Git at {EARLIER_VERSION}; this test needs that commit and its "
                    f"contents: {shown.stderr.decode(errors='replace').strip()}")
    return shown.stdout


@pytest.mark.parametrize("path", ["execution/x.py", "execution/PKG-01/DEL-01-01/x.py", "execution/_Decomposition/a/b/x.py",
                                  "execution/_ScopeChange/x.py", "execution/_Coordination/x.py"])
def test_python_source_is_refused_anywhere_under_execution(tmp_path, path):
    repo = Repo(tmp_path)
    repo.write(path, "print('accepted')\n")
    # The guard's own defaults: no exception may be configured for any path.
    assert ("tree", path, 0, "not a declarative specification file kind") in guard.check(tmp_path)
    assert ("tree", path) in repo.findings()


@pytest.mark.parametrize("source", FORMERLY_PINNED_SOURCES)
def test_formerly_pinned_helpers_are_refused_with_their_exact_bytes(tmp_path, source):
    # At its former path and with its former bytes, so an exception keyed on path, content or both is caught.
    path = FORMERLY_PINNED + source
    repo = Repo(tmp_path)
    repo.write(path, earlier_bytes(path))
    assert ("tree", path, 0, "not a declarative specification file kind") in guard.check(tmp_path)
    assert ("tree", path) in repo.findings()
