"""Exercise the live change checks on disposable native and window packages."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

from product.checks import assurance, structure
from product.checks.assurance_run import Commands, Suite, export, killed
from product.checks.assurance_source import Source


SEED = "17a512f77c61319cc9ba611a4dcde509c9678da4"
RUST = """pub fn fee(x: i32) -> i32 {
    if x > 0 { return x + 1; }
    0
}
"""
WINDOW = """export function fee(x: number) {
    if (x > 0) return x + 1;
    return 0;
}
"""


def commit(root):
    def git(*args):
        return subprocess.check_output(
            ["git", "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
             "-c", "commit.gpgsign=false", *args], cwd=root, text=True).strip()
    git("add", "-A")
    git("commit", "-qm", "fixture")
    return git("rev-parse", "HEAD")


def seed(root, trial):
    paths = ["product/Cargo.toml", "product/Cargo.lock", "product/package.json", "product/package-lock.json",
             "product/tsconfig.json", "product/app", "product/window", "product/crates", "product/checks/window.mjs"]
    record = trial / structure.RECORD
    record.parent.mkdir()
    record.write_text(structure.source(root, SEED), encoding="utf-8")
    with tempfile.TemporaryFile() as stream:
        subprocess.run(["git", "archive", SEED, "--", *paths], cwd=root, stdout=stream, check=True)
        stream.seek(0)
        with tarfile.open(fileobj=stream) as archive:
            archive.extractall(trial, filter="data")
    (trial / "product/crates/units/src/lib.rs").write_text("")
    (trial / "product/window/tables/index.ts").write_text("export {};\n")
    subprocess.run(["git", "init", "-q"], cwd=trial, check=True)
    return commit(trial)


def fixture(trial, case):
    rust = trial / "product/crates/units"
    window = trial / "product/window/tables"
    samples = [(1, 2), (0, 0), (-1, 0)]
    if case == "boundary":
        samples.remove((0, 0))
    rust_code, ts_code = RUST, WINDOW
    if case == "branch":
        rust_code = RUST.replace("    if", "    if x > 9 {}\n    if")
        ts_code = WINDOW.replace("    if", "    if (x > 9) {}\n    if")
    extra = case == "line"
    (rust / "src/lib.rs").write_text(rust_code + ("pub fn unused() -> i32 { 5 }\n" if extra else ""))
    (window / "index.ts").write_text(ts_code + ("export function unused() { return 5; }\n" if extra else ""))
    assertions = [f"assert_eq!(swbpipe_units::fee({x}), {y});" for x, y in samples]
    checks = [f"strictEqual(fee({x}), {y});" for x, y in samples]
    if case == "mutation":
        assertions = [f"let _ = swbpipe_units::fee({x});" for x, _ in samples]
        checks = [f"fee({x});" for x, _ in samples]
    (rust / "tests").mkdir(exist_ok=True)
    (rust / "tests/fee.rs").write_text("#[test] fn fee() { " + " ".join(assertions) + " }\n")
    (window / "fee.test.ts").write_text(
        'import { test } from "node:test";\nimport { strictEqual } from "node:assert";\n'
        'import { fee } from "./index.js";\ntest("fee", () => { ' + " ".join(checks) + ' });\n')
    return commit(trial)


def check_sites(result, boundary=False):
    expected = {
        "product/crates/units/src/lib.rs": [(2, 10), (2, 12), (2, 25), (2, 27), (3, 5)],
        "product/window/tables/index.ts": [(2, 11), (2, 13), (2, 25), (2, 27), (3, 12)],
    }
    verdicts = {}
    for path, sites in expected.items():
        if result["coverage"][path]["lines"] != [1, 2, 3]:
            raise ValueError(f"wrong executable lines: {path}")
        for row, col in sites:
            verdicts[f"{path}:{row}:{col}"] = "survivor" if boundary and (row, col) == sites[0] else "killed"
    if (result["files"] != 2 or result["branches"] != 4 or result["mutants"] != 10
            or len(result["results"]) != len(verdicts)
            or {r["site"]: r["outcome"] for r in result["results"]} != verdicts):
        raise ValueError("incomplete mixed-language control")


def rejection(findings, kind):
    if not findings or any(f.kind != kind for f in findings):
        raise ValueError(f"did not isolate {kind}: {findings}")
    try:
        assurance.require_success(findings)
    except ValueError:
        assurance.require_success([f for f in findings if f.kind != kind])
    else:
        raise ValueError(f"accepted {kind} control")
    return len(findings)


def expect_failure(reason, action, *args):
    try:
        action(*args)
    except ValueError as error:
        if reason not in str(error):
            raise ValueError(f"expected {reason}, received {error}") from error
    else:
        raise ValueError(f"accepted {reason}")


def invalid_evidence(trial, base, rust):
    if rust:
        unit, impl, test = "crates/units", "src/lib.rs", "tests/append.rs"
        code = 'pub fn append(a:String, b:&str)->String { a + b }'
        assertion = '#[test] fn check(){ assert_eq!(swbpipe_units::append("a".into(), "b"), "ab"); }'
        language = "Rust"
    else:
        unit, impl, test = "window/tables", "index.ts", "append.test.ts"
        code = 'export function append(a:string, b:string):string { return a + b; }'
        assertion = ('import {test} from "node:test"; import {strictEqual} from "node:assert"; '
                     'import {append} from "./index.js"; test("concat",()=>strictEqual(append("a","b"),"ab"));')
        language = "TypeScript"
    with tempfile.TemporaryDirectory(prefix="assurance-invalid-") as tmp:
        directory = Path(tmp).resolve()
        product = export(trial, base, directory)
        module = product / unit
        file = module / impl
        file.write_text(code)
        parts, _ = structure.parse(structure.source(trial, base))
        suite = Suite(product, Commands(), rust, {unit}, {p.path for p in parts.values() if p.planned})
        expect_failure("no tests passed", suite.run, "clean")
        path = module / test
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(assertion.replace('"ab"', '"wrong"'))
        expect_failure(f"{suite.kind} clean test failed", suite.run, "clean")
        path.write_text(assertion)
        source = Source(file.relative_to(directory).as_posix(), file.read_bytes(), frozenset({1}),
                        directory / "hits", head=base)
        mutant, = source.mutants
        if mutant.replacement != b"-":
            raise ValueError("expected the string addition mutation")
        results = []
        expect_failure(f"{language} mutant build failed", assurance.evaluate, suite, [source], True, results)
        if results or file.read_bytes() != source.data:
            raise ValueError("unbuildable mutation was recorded or the input was changed")
        expect_failure("missing mutation report", killed, None, suite.kind)
        expect_failure("empty mutation report", killed, subprocess.CompletedProcess([], 0, b"", b""), suite.kind)


def drill(root: Path) -> dict[str, int]:
    counts = {}
    with tempfile.TemporaryDirectory(prefix="assurance-trial-") as tmp:
        trial = Path(tmp)
        base = seed(root, trial)
        for rust in (True, False):
            invalid_evidence(trial, base, rust)
        strong = fixture(trial, "clean")
        check_sites(assurance.run(trial, "push", base, strong))
        weak = fixture(trial, "boundary")
        result, observed = assurance.assess(trial, "local", base, weak)
        check_sites(result, boundary=True)
        if rejection(observed, "survivor") != 2:
            raise ValueError("missing boundary survivor")
        for attack in ("line", "branch", "mutation"):
            head = fixture(trial, attack)
            event = "push" if attack == "mutation" else "pull_request"
            _, observed = assurance.assess(trial, event, base, head)
            kind = "survivor" if attack == "mutation" else attack
            for language, marker in (("rust", "product/crates/units/"), ("typescript", "product/window/tables/")):
                findings = [f for f in observed if f.site.startswith(marker)]
                counts[language + "_" + attack] = rejection(findings, kind)
            if subprocess.check_output(["git", "status", "--porcelain"], cwd=trial):
                raise ValueError("trial checkout was modified")
    return counts


if __name__ == "__main__":
    print(json.dumps(drill(Path(__file__).resolve().parents[2]), sort_keys=True))
