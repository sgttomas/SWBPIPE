"""Exercise each reporting contract with real child processes."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import pytest

from product.checks import verdict, workspace
from product.checks.verdict import run

ROOT = Path(__file__).resolve().parents[2]


def emit(stdout="", stderr="", exit_code=0):
    return [sys.executable, "-c", "import sys; print(sys.argv[1]); print(sys.argv[2], file=sys.stderr); "
            "sys.exit(int(sys.argv[3]))", stdout, stderr, str(exit_code)]


@pytest.mark.parametrize("kind", ["cargo", "node", "pytest", "external"])
def test_command_must_run_and_report(tmp_path, kind):
    with pytest.raises(ValueError):
        run([str(tmp_path / "missing")], tmp_path, kind)
    with pytest.raises(ValueError):
        run(emit(), tmp_path, kind, empty_ok=True)


SUCCESS = '{"passed":2,"failed":0,"skipped":0}'
UNITTEST = "Ran 2 tests in 0.01s\n\nOK"


@pytest.mark.parametrize("command", [
    emit(SUCCESS, exit_code=1),
    emit("", SUCCESS),
    emit(UNITTEST),
    emit("", "OK"),
    emit("", "Ran 0 tests in 0.01s\nOK"),
    emit("", "Ran 2 test in 0.01s\nOK"),
    emit("", ".s\n" + UNITTEST),
    emit("", "...\n" + UNITTEST),
    emit("", "test_one (Example.test_one) ... FAIL\n" + UNITTEST),
    emit("", UNITTEST + " (skipped=1)"),
    emit("", UNITTEST + "\ntrailing output"),
    emit("", "FAILED (errors=1)\n" + UNITTEST),
    emit(SUCCESS, UNITTEST),
    emit(SUCCESS, "Ran 1 test in 0.01s\nFAILED"),
    emit(SUCCESS, '{"passed":2,"failed":1,"skipped":0}'),
    emit(SUCCESS + "\n" + SUCCESS),
    emit(SUCCESS + "\ntrailing output"),
    emit('{"passed":2,"failed":1,"failed":0,"skipped":0}'),
    emit('{"passed":0,"failed":0,"skipped":0}'),
    emit('{"passed":2,"failed":0,"skipped":1}'),
    emit('{"passed":2,"failed":1,"skipped":0}'),
    emit('{"passed":2,"failed":0,"skipped":0,"cancelled":1}'),
    emit('{"passed":2,"failed":false,"skipped":0}'),
    emit('{"passed":true,"failed":0,"skipped":0}'),
    emit('{"passed":2.0,"failed":0,"skipped":0}'),
    emit('{"passed":2,"failed":0}'),
    emit('{"passed":2,'),
])
def test_reject_bad_external_result(tmp_path, command):
    with pytest.raises(ValueError):
        run(command, tmp_path, "external", empty_ok=True)


def test_external(tmp_path):
    run(emit("diagnostic\n" + SUCCESS), tmp_path, "external")
    command = [sys.executable, "-m", "unittest"]
    source = tmp_path / "test_example.py"
    source.write_text("import unittest\nclass Example(unittest.TestCase):\n    def test_pass(self): pass\n")
    run(command, tmp_path, "external")
    run([*command, "-q"], tmp_path, "external")
    run([*command, "-v"], tmp_path, "external")
    with source.open("a") as file:
        file.write("    @unittest.skip('not run')\n    def test_skip(self): pass\n")
    with pytest.raises(ValueError):
        run(command, tmp_path, "external")


def test_nested_metadata_keeps_diagnostics_separate_from_unittest_progress():
    root = Path(__file__).resolve().parents[2]
    reader = [sys.executable, "-c", """
from pathlib import Path
import sys
import time
import unittest
from product.checks import verdict, workspace

class Reader(unittest.TestCase):
    def test_first(self):
        self.assertTrue(Path("product").is_dir())

    def test_metadata(self):
        self.assertEqual(workspace.query(Path("product"), *sys.argv[2:]), {"packages": []})

unittest.main(argv=["reader"], verbosity=int(sys.argv[1]))
"""]
    notice = "    Blocking waiting for file lock on package cache"
    query = [sys.executable, "-c",
             "import sys\nprint(sys.argv[1])\nsys.stderr.buffer.write(sys.argv[2].encode())", '{"packages": []}']
    for message in (notice, notice + "\n", notice + "\r\n"):
        command = [*reader, "1", *query, message]
        report = subprocess.run(command, cwd=root, capture_output=True, text=True, check=True)
        assert report.stderr.splitlines()[:3] == [".", notice, "."]
        run(command, root, "external")
        run([*reader, "0", *query, message], root, "external")
    with pytest.raises(ValueError, match="unexpected additional test result"):
        run([*reader, "1", *query, "FAILED (errors=1)"], root, "external")
    with pytest.raises(ValueError, match=r"(?m)^metadata failed\r?$"):
        run([*reader, "1", *emit('{"packages": []}', "metadata failed", 1)], root, "external")


def test_carried_benchmark_graph_keeps_a_package_cache_wait_between_progress_dots():
    root = Path(__file__).resolve().parents[2]
    reader = [sys.executable, "-c", """
import json
import subprocess
import sys
import time
import unittest
from product.reference.carriage.test_support import SupportTests

start = subprocess.Popen
def waiting(command, **kwargs):
    assert list(command) == ["cargo", "metadata", "--locked", "--format-version=1"]
    package = dict(id="app", name="app", manifest_path=str(kwargs["cwd"] / "app/Cargo.toml"))
    graph = dict(packages=[package], workspace_members=["app"], resolve=dict(nodes=[dict(id="app", dependencies=[])]))
    return start([sys.executable, "-c", "import sys;print(sys.argv[1]);print(sys.argv[2],file=sys.stderr)",
                  json.dumps(graph), "    Blocking waiting for file lock on package cache"], **kwargs)

subprocess.Popen = waiting
suite = unittest.TestSuite([unittest.FunctionTestCase(lambda: None),
                            unittest.defaultTestLoader.loadTestsFromTestCase(SupportTests)])
unittest.TextTestRunner().run(suite)
"""]
    report = subprocess.run(reader, cwd=root, capture_output=True, text=True, check=True)
    assert report.stderr.splitlines()[:3] == [".", "    Blocking waiting for file lock on package cache", "."]
    run(reader, root, "external")


@pytest.mark.parametrize("code", [0, 101])
def test_query_forwards_diagnostic_bytes_without_changing_the_command_result(tmp_path, capfdbinary, code):
    command = [sys.executable, "-c", """
import sys
import time
sys.stderr.buffer.write(b"first\\r\\nsecond \\xff")
print("{}")
sys.exit(int(sys.argv[1]))
""", str(code)]
    if code:
        with pytest.raises(subprocess.CalledProcessError) as failure:
            workspace.query(tmp_path, *command)
        assert failure.value.returncode == code
        assert failure.value.output.strip() == b"{}"
    else:
        assert workspace.query(tmp_path, *command) == {}
    assert capfdbinary.readouterr().err == b"\nfirst\r\nsecond \xff\n"


def test_query_reports_a_wait_before_the_child_can_finish():
    root = Path(__file__).resolve().parents[2]
    child = """
import sys
import time
sys.stderr.buffer.write(b"waiting\\n")
sys.stderr.flush()
sys.stdin.read()
print("{}")
"""
    reader = """
from pathlib import Path
import sys
import time
from product.checks import verdict, workspace
workspace.query(Path("product"), sys.executable, "-c", sys.argv[1])
"""
    with (ThreadPoolExecutor(max_workers=1) as pool,
          subprocess.Popen([sys.executable, "-c", reader, child], cwd=root,
                           stdin=subprocess.PIPE, stderr=subprocess.PIPE) as process):
        try:
            notice = b"\nwaiting\n"
            assert pool.submit(process.stderr.read, len(notice)).result(timeout=10) == notice
        finally:
            process.stdin.close()
        assert process.wait(timeout=10) == 0


def test_pytest(tmp_path):
    source = tmp_path / "test_example.py"
    source.write_text("def test_one(): pass\ndef test_two(): pass\n")
    command = [sys.executable, "-m", "pytest", "-q"]
    run(command, tmp_path, "pytest")
    with pytest.raises(ValueError):
        run([*command, "-k", "one"], tmp_path, "pytest")
    with source.open("a") as file:
        file.write("import pytest\n@pytest.mark.skip\ndef test_skip(): pass\n")
    with pytest.raises(ValueError):
        run(command, tmp_path, "pytest")


@pytest.mark.parametrize("kind", ["node", "pytest"])
def test_terminal_marker_is_unique_and_on_stdout(tmp_path, kind):
    marker = f"SWBPIPE {kind} 1"
    for command in (emit("", marker), emit(marker, marker), emit(marker + "\n" + marker), emit(marker + "\nmore")):
        with pytest.raises(ValueError):
            run(command, tmp_path, kind)


def test_cargo(tmp_path):
    (tmp_path / "src").mkdir()
    (tmp_path / "Cargo.toml").write_text('[package]\nname="example"\nversion="0.1.0"\nedition="2024"\n')
    source = tmp_path / "src/lib.rs"
    source.touch()
    subprocess.run(["cargo", "generate-lockfile"], cwd=tmp_path, check=True)
    command = ["cargo", "test", "--locked", "-p", "example"]
    run(command, tmp_path, "cargo", empty_ok=True)
    with pytest.raises(ValueError):
        run(command, tmp_path, "cargo")
    passed = "#[test] fn pass() {}\n"
    source.write_text("//! ```\n//! assert_eq!(1, 1);\n//! ```\n" + passed)
    run(command, tmp_path, "cargo")
    with pytest.raises(ValueError):
        run([*command, "--", "not_a_test"], tmp_path, "cargo", empty_ok=True)
    for extra in ("#[test] #[ignore] fn ignored() {}", "#[test] fn fail() { panic!() }",
                  "#[test] fn exit() { std::process::exit(0) }"):
        source.write_text(passed + extra)
        with pytest.raises(ValueError):
            run(command, tmp_path, "cargo", empty_ok=True)


def test_cargo_reports_each_harness_on_stdout(tmp_path):
    suite = ("running 1 test\ntest name ... ok\n"
             "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s")
    for command in (emit(suite, suite), emit(suite, "Running unittests lib.rs\nDoc-tests example"),
                    emit(suite + "\nrunning 1 test"), emit(suite.replace("1 passed", "2 passed"))):
        with pytest.raises(ValueError):
            run(command, tmp_path, "cargo")


def test_a_shared_folder_keeps_libraries_and_never_a_program_from_another_export(tmp_path, monkeypatch):
    """An earlier export has newer files, so Cargo alone would run its program for the later one."""
    library = tmp_path / "library"
    (library / "src").mkdir(parents=True)
    (library / "Cargo.toml").write_text('[package]\nname="library"\nversion="0.1.0"\nedition="2024"\n')
    (library / "src/lib.rs").touch()

    def export(answer, age):
        product = tmp_path / answer / "product"
        for name in ("part", "app"):
            (product / name / "src").mkdir(parents=True)
            (product / name / "Cargo.toml").write_text(f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2024"\n[dependencies]\n'
                                                       + ('part={path="../part"}\n' if name == "app" else f'library={{path="{library}"}}\n'))
        (product / "Cargo.toml").write_text('[workspace]\nmembers=["part","app"]\nresolver="3"\n')
        (product / "part/src/lib.rs").write_text(f'pub const ANSWER: &str = "{answer}";')
        (product / "app/src/main.rs").write_text('fn main() { println!("{}", part::ANSWER) }')
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
        for path in product.rglob("*"):
            os.utime(path, (age, age))
        return product

    def answer(product, target):
        built = subprocess.run(["cargo", "build", "--locked", "--offline", "--message-format=json", "--target-dir", str(target)],
                               cwd=product, check=True, capture_output=True)
        fresh = {r["target"]["name"]: r["fresh"] for r in map(json.loads, built.stdout.splitlines()) if "fresh" in r}
        return subprocess.check_output([target / "debug/app"], text=True).strip(), fresh

    now = time.time()
    first, second = export("first", now), export("second", now - 86400)
    unguarded = tmp_path / "unguarded"
    assert answer(first, unguarded)[0] == answer(second, unguarded)[0] == "first"

    monkeypatch.delenv(verdict.LIBRARIES, raising=False)
    assert verdict.library_target(first, tmp_path / "own") == tmp_path / "own"
    monkeypatch.setenv(verdict.LIBRARIES, str(tmp_path / "shared"))
    target = verdict.library_target(first, tmp_path / "own")
    assert answer(first, target)[0] == "first"
    assert verdict.library_target(first, tmp_path / "own") == target
    assert answer(first, target)[1] == {"library": True, "part": True, "app": True}
    assert verdict.library_target(second, tmp_path / "own") == target
    assert not (target / "debug/app").exists()
    assert answer(second, target) == ("second", {"library": True, "part": False, "app": False})


def test_every_product_package_in_a_shared_build_is_one_that_cargo_removes():
    """`cargo clean --workspace` passes over a local package that is not a member of the workspace."""
    data = workspace.query(ROOT / "product", "cargo", "metadata", "--locked", "--all-features", "--format-version=1")
    needs = {node["id"]: node["dependencies"] for node in data["resolve"]["nodes"]}
    names = {package["id"]: package["name"] for package in data["packages"]}
    reached = {i for i in data["workspace_members"]
               if names[i] in {"swbpipe-app", "swbpipe-assistant-tools", "swbpipe-operations"}}
    assert len(reached) == 3
    while more := {need for i in reached for need in needs[i]} - reached:
        reached |= more
    local = {package["id"] for package in data["packages"] if package["source"] is None}
    assert reached & local <= set(data["workspace_members"])


def test_node(tmp_path):
    stage = tmp_path / "clean workspace"
    member = stage / "window" / "example"
    member.mkdir(parents=True)
    (stage / "package.json").write_text('{"private":true,"workspaces":["window/*"]}')
    (member / "package.json").write_text(
        '{"name":"example","type":"module","scripts":{"test":"node --no-experimental-strip-types --test"}}')
    (member / "probe.test.ts").write_text('throw Error("uncompiled source executed")')
    command = ["npm", "test", "--workspace", "window/example"]
    run(command, stage, "node", empty_ok=True)
    with pytest.raises(ValueError):
        run(command, stage, "node")
    dist = member / "dist"
    dist.mkdir()
    (dist / "example.test.js").write_text(
        'import test, {describe} from "node:test"; describe("suite", () => { test("pass", () => {}); });')
    run(command, stage, "node")
    for extra in ('test.skip("skip", () => {});', 'test.todo("pending");',
                  'describe.skip("suite", () => {});', 'test("fail", () => { throw Error(); });',
                  'test("cancel", {signal: AbortSignal.abort()}, () => {});',
                  'test("exit", () => process.exit(0));'):
        (dist / "probe.test.js").write_text('import test, {describe} from "node:test";' + extra)
        with pytest.raises(ValueError):
            run(command, stage, "node")


def test_cargo_progress_does_not_replace_a_terminal_result(tmp_path):
    notice = "test slow_pass has been running for over 60 seconds"
    summary = "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 61.01s"
    prefix = f"running 2 tests\n{notice}\ntest short ... ok\n"
    launch = "     Running unittests src/lib.rs (target/debug/deps/example-0)"
    run(emit(prefix + "test slow_pass ... ok\n" + summary, launch), tmp_path, "cargo")
    for result in ("", notice, "test slow_pass ... ignored", "test slow_pass ... FAILED"):
        with pytest.raises(ValueError):
            run(emit(prefix + result + "\n" + summary, launch), tmp_path, "cargo")
    with pytest.raises(ValueError, match="without a launched harness"):
        run(emit(prefix + "test slow_pass ... ok\n" + summary), tmp_path, "cargo")
