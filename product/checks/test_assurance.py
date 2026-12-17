"""Counterexamples for changed-site coverage and mutation reports."""
import subprocess
import sys
from pathlib import Path

import pytest

from product.checks import assurance as check
from product.checks.assurance_run import Commands, count, killed
from product.checks.assurance_source import Source


def source(tmp_path, path, body, rows=None):
    return Source(path, body.encode(), frozenset(rows or range(1, 1 + len(body.splitlines()))), tmp_path / "hits", head="candidate")


@pytest.mark.parametrize("path", [
    "product/reference/core/loads/user_loads/src/lib.rs", "product/reference/translator/weight.rs",
    "product/checks/script.ts", "product/runner/src/main.rs", "docs/notes.md", "product/Cargo.lock",
    "product/app/tests/fee.rs", "product/window/tables/test/fee.ts", "product/window/tables/fee.test.ts",
])
def test_nonproduct_or_tests(path):
    assert check.product_source(path, {"app", "window/tables"}, {"checks", "runner", "reference"}) is None


def test_module_paths_are_not_fixed_to_a_single_build_root():
    for name in ("crates/new-plan/src/lib.rs", "app/generated/client.ts", "window/tables/helper.mts",
                 "app/src/contest.rs", "app/src/testament.ts", "app/generated/fee.js"):
        unit = str(Path(name).parent.parent)
        assert check.product_source("product/" + name, {unit}, set()) == unit
    with pytest.raises(ValueError, match="unassigned"):
        check.product_source("product/unknown/src/lib.rs", {"app"}, {"checks"})
    with pytest.raises(ValueError, match="unrecognized"):
        check.product_source("product/app/plugin.swift", {"app"}, set())


def test_test_items_and_type_only_sources(tmp_path):
    code = "#[cfg(test)]\nmod tests { fn foo() { x(); } }\n#[test]\nfn it_works() { assert!(true); }"
    assert not source(tmp_path, "src/lib.rs", code).probes
    assert not source(tmp_path, "types.ts", "export type X = number; export interface T {}").probes
    assert not source(tmp_path, "blank.rs", "  // ordinary text").probes
    with pytest.raises(ValueError, match="parse"):
        source(tmp_path, "broken.rs", "fn f( {")


def test_mutations_touch_only_changed_token_bytes(tmp_path):
    data = "pub fn f(α: i32) -> bool {\n    let β = α + 12;\n    β <= 0 && α != 2\n}"
    one = source(tmp_path, "lib.rs", data, {3})
    assert one.lines == {3}
    assert [m.replacement for m in one.mutants] == [b"<", b"1", b"||", b"==", b"0"]
    for mutant in one.mutants:
        changed = mutant.apply(one.data)
        assert changed != one.data
        assert changed.splitlines()[:2] == one.data.splitlines()[:2]
    assert not source(tmp_path, "lib.rs", data, {4}).probes


def test_interruption_is_distinct_from_value_replacement(tmp_path):
    value = source(tmp_path, "lib.rs", "pub fn pass(n: i32) -> i32 { n }")
    assert [m.interruption for m in value.mutants] == [False]
    assert value.mutants[0].apply(value.data).endswith(b"{ 0 }")
    effect = source(tmp_path, "effect.ts", "function run() { sideEffect(); }")
    assert effect.mutants and all(m.interruption for m in effect.mutants)


def test_rust_range_end_prefixes_are_not_binary_operators(tmp_path):
    program = """fn count(rows: &[u8], position: &usize) -> usize { rows[..*position].len() }
fn scaled(rows: &[u8], n: &usize, start: usize, k: usize) -> usize { rows[start.. /* end */ *n * k].len() }
fn negative(n: i32) -> i32 { (..-n).end }
fn borrowed(n: u32) -> u32 { *(..&n).end }
fn both(a: bool, b: bool) -> bool { **(..&&a).end && b }
fn upper(n: u32) -> std::ops::RangeToInclusive<u32> { ..=n }
"""
    trial = source(tmp_path, "bounds.rs", program)
    edits = [(m.line, m.description(trial.data)) for m in trial.mutants]
    assert sorted(edits) == [(1, "replace returned value"), (2, "* to /"), (3, "- to removed"),
                             (4, "replace returned value"), (5, "&& to ||"), (6, "interrupt")]
    assert len([p for p in trial.probes if p.kind == "branch"]) == 4
    assert any(b"*n / k" in m.apply(trial.data) for m in trial.mutants)
    assert any(b"..&&a).end || b" in m.apply(trial.data) for m in trial.mutants)
    main = b"""fn main() {
        let rows = [0; 10];
        assert_eq!(count(&rows, &3), 3);
        assert_eq!(scaled(&rows, &4, 1, 2), 7);
        assert_eq!(negative(5), -5);
        assert_eq!(borrowed(4), 4);
        assert!(!both(false, true) && !both(true, false) && both(true, true));
        assert_eq!(upper(6).end, 6);
    }"""
    trial.folder.mkdir()
    for expected, code in [(True, trial.data), (True, trial.instrument()),
                           *((False, m.apply(trial.data)) for m in trial.mutants)]:
        exe = tmp_path / "bounds"
        subprocess.run(["rustc", "--edition=2024", "-", "-o", exe], input=code + main, check=True)
        result = subprocess.run([exe], capture_output=True)
        assert result.returncode == (0 if expected else 101), result.stderr
    assert not check.coverage(trial)


@pytest.mark.parametrize("expr,edits", [
    ("..**end", []), ("a.. *end", []), ("..(*end)", []), ("a..=*end", []),
    ("a..-end", ["- to removed"]), (".. *end - offset", ["- to +"]),
    ("a..b * c", ["* to /"]), ("a..=b - c", ["- to +"]),
    ("(..) * factor", ["* to /"]), ("(a..) & mask", ["& to |"]),
    ("a && b", ["&& to ||"]), ("a..(b && c)", ["&& to ||"]),
])
def test_rust_range_end_changes_only_the_immediate_prefix(tmp_path, expr, edits):
    trial = source(tmp_path, "range.rs", f"fn use_it() {{ let index = {expr}; }}")
    assert [m.description(trial.data) for m in trial.mutants if not m.interruption] == edits


@pytest.mark.parametrize("path,program", [
    ("lib.rs", "pub fn fee(x: i32) -> i32 { if x > 0 { return 5; } 0 }"),
    ("index.ts", "export function fee(x:number) { if (x > 0) return 5; return 0; }"),
])
def test_missing_empty_foreign_and_partial_reports(tmp_path, path, program):
    measured = source(tmp_path, path, program)
    with pytest.raises(ValueError, match="missing"):
        check.coverage(measured)
    measured.folder.mkdir()
    with pytest.raises(ValueError, match="empty"):
        check.coverage(measured)
    foreign = measured.folder / "another-run"
    foreign.write_bytes(b"1")
    with pytest.raises(ValueError, match="unexpected"):
        check.coverage(measured)
    foreign.unlink()
    for p in measured.probes:
        (measured.folder / str(p.key)).write_bytes(measured.marker(p.key).encode())
    assert not check.coverage(measured)
    for kind in ("branch", "line"):
        probe = next(p for p in measured.probes if p.kind == kind)
        file = measured.folder / str(probe.key)
        file.unlink()
        findings = check.coverage(measured)
        assert [issue.kind for issue in findings] == [kind]
        with pytest.raises(ValueError, match=path):
            check.require_success(findings)
        file.write_bytes(b"0")
        with pytest.raises(ValueError, match="invalid"):
            check.coverage(measured)
        file.write_bytes(measured.marker(probe.key).encode())
    other = Source(path, program.encode(), frozenset({1}), measured.folder, head="another")
    with pytest.raises(ValueError, match="stale"):
        check.coverage(other)


@pytest.mark.parametrize("kind", ["cargo", "node"])
@pytest.mark.parametrize("status,text", [(0, b""), (1, b"FAILED"), (101, b"compile failed"), (124, b"timed out")])
def test_absent_or_failed_tool_is_never_a_kill(kind, status, text):
    result = subprocess.CompletedProcess([], status, text, b"")
    with pytest.raises(ValueError):
        killed(result, kind)
    with pytest.raises(ValueError):
        count(result, kind)


def test_timeout_and_missing_tool_are_errors(tmp_path):
    with pytest.raises(ValueError, match="timed out"):
        Commands().run(tmp_path, [sys.executable, "-c", "import time; time.sleep(10)"], limit=0.08)
    with pytest.raises(ValueError, match="exhausted"):
        Commands(0).run(tmp_path, [sys.executable, "-V"])
    with pytest.raises(FileNotFoundError):
        Commands().require(tmp_path, [str(tmp_path / "missing")])


@pytest.mark.parametrize("path,program", [
    ("a.rs", """pub fn run(a: bool, count: &mut i32) -> bool {
    if a && { *count += 1; *count == 1 } { return true; }
    false
}
fn main() {
    let mut n = 0;
    assert!(!run(false, &mut n));
    assert_eq!(n, 0);
    assert!(run(true, &mut n));
    assert_eq!(n, 1);
    assert!(!run(true, &mut n));
    assert_eq!(n, 2);
}
"""),
    ("a.mjs", """function run(a, rhs) {
    if (a && rhs()) return true;
    return false;
}
let n = 0;
const rhs = () => { n++; return n === 1; };
if (run(false, rhs) || n !== 0 || !run(true, rhs) || n !== 1 || run(true, rhs) || n !== 2) throw Error();
"""),
])
def test_live_short_circuit_keeps_the_original_side_effects(tmp_path, path, program):
    measured = source(tmp_path, path, program, {1, 2, 3})
    file = tmp_path / path
    measured.folder.mkdir()
    for body in (measured.data, measured.instrument()):
        file.write_bytes(body)
        if measured.rust:
            subprocess.run(["rustc", "--edition=2024", str(file), "-o", "trial"], cwd=tmp_path, check=True)
            command = [str(tmp_path / "trial")]
        else:
            command = ["node", str(file)]
        subprocess.run(command, cwd=tmp_path, check=True, timeout=10)
    assert not check.coverage(measured)
    assert len([p for p in measured.probes if p.kind == "branch"]) == 6


@pytest.mark.parametrize("literal,expected", [
    ("1_u32", "0_u32"), ("0_f64", "1_f64"), ("64_usize", "0_usize"),
    ("1_000.0_f64", "0.0_f64"), ("0x0_u8", "1_u8"), ("0xff64", "0"),
    ("0x7fff_ffff_i32", "0_i32"), ("0b01_01", "0"), ("0o0_0", "1"),
    ("0.0e+10_f32", "1.0_f32"), ("1e-300f64", "0.0f64"), ("42_", "0"),
])
def test_rust_numeric_sites(tmp_path, literal, expected):
    sample = source(tmp_path, "lib.rs", f"fn f() {{ let n = {literal}; }}")
    mutant, = sample.mutants
    assert not mutant.interruption
    assert mutant.apply(sample.data) == f"fn f() {{ let n = {expected}; }}".encode()


@pytest.mark.parametrize("literal,expected", [("1_000", "0"), ("0x80n", "0n"), (".25", "0.0"), ("0e3", "1.0")])
def test_typescript_numeric_sites(tmp_path, literal, expected):
    sample = source(tmp_path, "index.ts", f"export const n = {literal};")
    mutant, = sample.mutants
    assert not mutant.interruption
    assert mutant.apply(sample.data) == f"export const n = {expected};".encode()


@pytest.mark.parametrize("language", ["rust", "typescript"])
def test_hand_enumeration_and_generated_destination(tmp_path, language):
    from product.checks.test_assurance_trials import RUST, WINDOW

    rust = language == "rust"
    path = "product/crates/units/generated/fee.rs" if rust else "product/window/tables/generated/fee.ts"
    assert check.product_source(path, {"crates/units", "window/tables"}, set())
    body = RUST if rust else WINDOW
    measured = source(tmp_path, path, body)
    assert measured.lines == {1, 2, 3}
    assert [(p.line, p.label.split()[-1]) for p in measured.probes if p.kind == "branch"] == [
        (2, "true"), (2, "false")
    ]
    assert [(m.line, m.column) for m in measured.mutants] == [
        (2, 10 if rust else 11), (2, 12 if rust else 13), (2, 25), (2, 27), (3, 5 if rust else 12),
    ]
    change = source(tmp_path, path, body, {3})
    assert change.lines == {3}
    assert not any(p.kind == "branch" for p in change.probes)
    assert len(change.mutants) == 1


def test_verified_move_and_ordinary_copy_use_different_lines(tmp_path, monkeypatch):
    from product.checks import changeset, lineage, test_assurance_trials as trials

    root = tmp_path / "trial"
    root.mkdir()
    trials.seed(Path(__file__).resolve().parents[2], root)
    old = root / "core/old.rs"
    old.parent.mkdir()
    old.write_text(trials.RUST)
    base = trials.commit(root)
    monkeypatch.setattr(lineage, "BASELINE", base)
    new = root / "product/crates/units/src/moved.rs"
    old.rename(new)
    moved = trials.commit(root)
    summary = check.run(root, "pull_request", base, moved)
    assert summary["mode"] == "not-applicable"
    assert summary["lineage"]["moves"] == [
        {"source": "core/old.rs", "destination": "product/crates/units/src/moved.rs", "changed_lines": 0}
    ]
    new.write_text(trials.RUST.replace("+ 1", "+ 2"))
    edited = trials.commit(root)
    adjusted = lineage.for_source_checks(root, base, edited, changeset.between(root, base, edited))
    addition, = [c for c in adjusted if c.path]
    assert addition.added == {2}
    assert source(tmp_path, addition.path, addition.new.decode(), addition.added).lines == {2}
    old.write_text(trials.RUST)
    copy = trials.commit(root)
    changes = lineage.for_source_checks(root, base, copy, changeset.between(root, base, copy))
    assert not lineage.report(changes)["moves"]
    assert changes[0].added == {1, 2, 3, 4}


def test_reject_absent_observations_for_an_entire_changed_file(tmp_path):
    for file in ("lib.rs", "other.rs"):
        program = source(tmp_path, file, "fn foo() { run(); }")
        if file == "lib.rs":
            program.folder.mkdir()
            for probe in program.probes:
                (program.folder / str(probe.key)).write_text(program.marker(probe.key))
            assert check.coverage(program) == []
        else:
            with pytest.raises(ValueError, match="other.rs.*stale"):
                check.coverage(program)


@pytest.mark.parametrize("kind", ["node", "cargo"])
@pytest.mark.parametrize("failure, expected", [
    ("missing", "missing mutation report"),
    ("empty", "empty mutation report"),
    ("no-verdict", "missing mutation verdict"),
    ("no-sites", "no applicable mutation evidence"),
    ("unchanged", r":1:\d+: ineffective mutation edit"),
])
def test_empty_mutation_result_does_not_establish_detection(tmp_path, kind, failure, expected):
    if kind == "cargo":
        program = source(tmp_path, "lib.rs", "pub fn plus(x: i32) -> i32 { x + 1 }")
    else:
        program = source(tmp_path, "index.ts", "export function plus(x:number) { return x + 1; }")
    assert len(program.mutants) == 2
    if failure == "no-sites":
        program.mutants.clear()
    if failure == "unchanged":
        from dataclasses import replace
        program.mutants[0] = replace(program.mutants[0], replacement=b"+")
    file = tmp_path / program.path
    file.write_bytes(program.data)

    class Silent:
        product = tmp_path / "product"

        def prepare_mutations(self):
            pass

        def run(self, mode, **_):
            if mode == "instrumented":
                for p in program.probes:
                    (program.folder / str(p.key)).write_text(program.marker(p.key))
            if mode != "mutant":
                return [1]
            if failure == "no-verdict":
                return None
            report = None if failure == "missing" else subprocess.CompletedProcess([], 0, b"", b"")
            return killed(report, kind)

    results = []
    with pytest.raises(ValueError, match=expected):
        check.evaluate(Silent(), [program], True, results)
    assert not results
    assert file.read_bytes() == program.data


@pytest.mark.parametrize("language", ["rust", "typescript"])
def test_several_boolean_decisions_on_the_same_line(tmp_path, language):
    if language == "rust":
        path = "nested.rs"
        text = "fn f(a:bool,b:bool)->bool { a && b || !a }"
        entry = "fn main(){ assert!(f(false,false)); assert!(!f(true,false)); assert!(f(true,true)); }"
    else:
        path = "nested.mjs"
        text = "const f = (a,b) => a && b || !a;"
        entry = "if (!f(false,false) || f(true,false) || !f(true,true)) throw Error();"
    program = source(tmp_path, path, text + "\n" + entry, {1})
    file = tmp_path / path
    program.folder.mkdir()
    file.write_bytes(program.instrument())
    if program.rust:
        subprocess.run(["rustc", "--edition=2024", str(file), "-o", "nested"], cwd=tmp_path, check=True)
        command = [str(tmp_path / "nested")]
    else:
        command = ["node", str(file)]
    subprocess.run(command, cwd=tmp_path, check=True, timeout=10)
    assert len([p for p in program.probes if p.kind == "branch"]) == 8
    assert not check.coverage(program)


@pytest.mark.parametrize("path,body", [
    ("a.rs", "fn f(a:i32,b:i32) -> bool { let mut n = a * b; n += 1; n = b; n >= 4 && a != b || false }"),
    ("a.ts", "function f(a:number,b:number) { let n = a * b; n += 1; n = b; return n >= 4 && a !== b || false; }"),
])
def test_each_eligible_occurrence_is_a_separate_edit(tmp_path, path, body):
    sample = source(tmp_path, path, body)
    expected = [
        ("*", "/"), ("+=", "-="), ("1", "0"), ("n = b", "()" if sample.rust else "void 0"),
        (">=", ">"), ("4", "0"), ("&&", "||"), ("!=", "==") if sample.rust else ("!==", "==="),
        ("||", "&&"), ("false", "true"),
    ]
    assert [(body[m.start:m.end], m.replacement.decode()) for m in sample.mutants] == expected
    assert len(set(m.apply(sample.data) for m in sample.mutants)) == len(expected)


def test_each_trial_requires_a_defect_and_a_clean_control():
    from product.checks.test_assurance_trials import check_sites, rejection

    with pytest.raises(ValueError, match="did not isolate"):
        rejection([], "line")
    with pytest.raises(ValueError, match="did not isolate"):
        rejection([check.Issue("branch", "unit")], "line")
    with pytest.raises((KeyError, ValueError)):
        check_sites({"coverage": {}})


@pytest.mark.parametrize("path, program", [
    ("lib.rs", "macro_rules! opaque { () => { 0 } }"),
    ("lib.rs", "fn f(x:Option<i32>){ if let Some(n)=x && n>0 {} }"),
    ("index.ts", "let x = false; x ||= true;"),
])
def test_unsupported_changes_must_be_named(tmp_path, path, program):
    with pytest.raises(ValueError, match=path + ":1: unsupported"):
        source(tmp_path, path, program)


def test_trial_report_prevents_a_partial_run(tmp_path):
    program = source(tmp_path, "lib.rs", "pub fn plus(x: i32) -> i32 { x + 1 }")
    file = tmp_path / program.path
    file.write_bytes(program.data)

    class Interrupted:
        product = tmp_path / "product"
        attempted = 0

        def prepare_mutations(self):
            pass

        def run(self, mode, **_):
            if mode == "instrumented":
                for p in program.probes:
                    (program.folder / str(p.key)).write_text(program.marker(p.key))
            if mode == "mutant":
                self.attempted += 1
                if self.attempted == 2:
                    raise ValueError("build timeout")
                return True
            return [1]

    results = []
    with pytest.raises(ValueError, match="lib.rs:1:.*build timeout"):
        check.evaluate(Interrupted(), [program], True, results)
    assert len(results) == 1
    assert file.read_bytes() == program.data


@pytest.mark.parametrize("path,code", [
    ("main.rs", "fn main(){ for i in [1, 2] { if i == 1 { break; } } }"),
    ("main.mjs", "for (const i of [1, 2]) { if (i === 1) break; }"),
])
def test_break_is_not_exhaustion(tmp_path, path, code):
    sample = source(tmp_path, path, code)
    sample.folder.mkdir()
    file = tmp_path / path
    file.write_bytes(sample.instrument())
    if sample.rust:
        subprocess.run(["rustc", "--edition=2024", str(file), "-o", "trial"], cwd=tmp_path, check=True)
        command = [str(tmp_path / "trial")]
    else:
        command = ["node", str(file)]
    subprocess.run(command, cwd=tmp_path, check=True, timeout=10)
    issues = check.coverage(sample)
    assert any(issue.site.endswith("iterator exhausted") for issue in issues)
    assert not any(issue.site.endswith("loop body") for issue in issues)


@pytest.mark.parametrize("body, verdict", [
    ("process.exit(1);", None),
    ("import { test } from 'node:test'; test('example', () => { throw Error(); });", True),
    ("import { test } from 'node:test'; test('example', () => {});", False),
])
def test_node_process_failure_is_not_a_detected_mutation(tmp_path, body, verdict):
    (tmp_path / "example.test.mjs").write_text(body)
    result = Commands().run(tmp_path, ["node", "--test", "--test-reporter=tap"])
    if verdict is None:
        with pytest.raises(ValueError, match="no valid test outcome"):
            killed(result, "node")
    else:
        assert killed(result, "node") is verdict


@pytest.mark.parametrize("program,partial,additional,missed", [
    ("const f=(n=9)=>n;", "if(f()!==9) throw Error();", "if(f(1)!==1) throw Error();", "argument supplied"),
    ("function f(n=9){return n;}", "if(f(1)!==1) throw Error();", "if (f()!==9) throw Error();", "argument default"),
    ("function f(o){const {v=9}=o;return v;}", "if(f({})!==9)throw Error();",
     "if(f({v:3})!==3)throw Error();", "argument supplied"),
    ("function f(x){return x?.m?.(3);}", "if(f()!==undefined || f({})!==undefined) throw Error();",
     "if(f({k:2,m(v){return this.k+v;}})!==5) throw Error();", "method available"),
    ("function f(x){return x?.b?.m?.(3);}", "f();f({});f({b:{m(v){return v;}}});",
     "f({b:{}});", "method absent"),
    ("function f(x){return x.m?.(3);}", "if(f({})!==undefined) throw Error();",
     "if(f({k:2,m(v){return this.k+v;}})!==5) throw Error();", "method available"),
    ("const f=(x)=>x?.a?.b;", "if(f(undefined)!==undefined||f({a:{b:3}})!==3) throw Error();",
     "if(f({})!==undefined)throw Error();", "?. false"),
])
def test_optional_evaluation(tmp_path, program, partial, additional, missed):
    measured = source(tmp_path, "optional.mjs", program)
    measured.folder.mkdir()
    script = tmp_path / measured.path
    for exercise, expected in ((partial, [check.Issue("branch", f"optional.mjs:1 {missed}")]), (additional, [])):
        script.write_bytes(measured.instrument() + b"\n" + exercise.encode())
        subprocess.run(["node", script], check=True, timeout=10)
        assert check.coverage(measured) == expected


def test_compiler_type_information_is_required_for_inferred_results(tmp_path):
    sample = source(tmp_path, "sizes.ts", "function size(xs: number[]) {return xs.length;}")
    with pytest.raises(ValueError, match="missing or stale"):
        sample.refine({})
    from hashlib import sha256
    with pytest.raises(ValueError, match="missing return type"):
        sample.refine({"digest": sha256(sample.data).hexdigest(), "returns": {}, "edits": {}})


@pytest.mark.parametrize("path, body", [
    ("retry.tsx", 'type Builder<T> = import("./types").Builder<T>;\nconst a = f<typeof import("./π")>();'),
    ("retry.tsx", 'type Builder<T> = import("./types").Builder<T>;\nconst a = useState<import("./x").Item[]>([]);'),
    ("retry.rs", "fn f(){ let x: fn(&mut _) = g; }"),
    ("retry.rs", "fn f(){ let x = raw::<L>(false); }"),
])
def test_grammar_retry_preserves_original_source(tmp_path, path, body):
    sample = source(tmp_path, path, body)
    assert sample.probes
    assert sample.data == body.encode()
    assert b"r_w" not in sample.instrument()
    for mutant in sample.mutants:
        assert body.encode()[:mutant.start] == mutant.apply(sample.data)[:mutant.start]


def test_fallthrough_does_not_credit_an_unmatched_case(tmp_path):
    program = source(tmp_path, "switch.mjs", """
function f(n) {
  switch (n) {
    case 0:
    case 1:
      return "hit";
    default:
      return "miss";
  }
}
""")
    program.folder.mkdir()
    script = tmp_path / program.path
    for exercise, missing in [
        ('if(f(0)!=="hit" || f(2)!=="miss") throw Error();', [check.Issue("branch", "switch.mjs:5 switch arm")]),
        ('if(f(1)!=="hit") throw Error();', []),
    ]:
        script.write_bytes(program.instrument() + exercise.encode())
        subprocess.run(["node", script], check=True, timeout=10)
        assert check.coverage(program) == missing


def test_export_ignores_replacement_objects_and_local_git_overrides(tmp_path, monkeypatch):
    from product.checks import test_assurance_trials as trials
    from product.checks.assurance_run import export

    trial = tmp_path / "repo"
    trial.mkdir()
    trials.seed(Path(__file__).resolve().parents[2], trial)
    strong = trials.fixture(trial, "clean")
    weak = trials.fixture(trial, "boundary")

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=trial).decode().strip()

    paths = ["product/crates/units/tests/fee.rs", "product/window/tables/fee.test.ts"]
    for path in paths:
        git("replace", git("rev-parse", f"{weak}:{path}"), git("rev-parse", f"{strong}:{path}"))
        assert git("show", f"{weak}:{path}") != (trial / path).read_text().strip()
    monkeypatch.setenv("GIT_DIR", str(tmp_path / "absent"))
    monkeypatch.setenv("GIT_GRAFT_FILE", str(tmp_path / "unused"))
    export(trial, weak, tmp_path / "copy")
    for path in paths:
        assert (tmp_path / "copy" / path).read_bytes() == (trial / path).read_bytes()


def test_host_pressure_is_not_a_mutation_detection(tmp_path):
    (tmp_path / "Cargo.toml").write_text('[package]\nname="grant"\nversion="0.0.0"\nedition="2024"\n')
    (tmp_path / "src").mkdir()
    lib = tmp_path / "src/lib.rs"
    command = ["cargo", "test", "--offline", "--lib"]
    commands = Commands()
    lib.write_text('#[test] fn solve() { assert_eq!(2 + 1, 3); }')
    assert count(commands.run(tmp_path, command), "cargo") == 1
    lib.write_text('#[test] fn solve() { Err::<(), _>("Memory unavailable: PressureElevated { level: Warning }").unwrap(); }')
    refused = commands.run(tmp_path, command)
    assert refused.returncode == 101 and b"solve ... FAILED" in refused.stdout
    remembered = []
    for complete in (True, False):
        with pytest.raises(ValueError, match="memory pressure"):
            killed(refused, "cargo", complete=complete, on_failure=remembered.append)
    assert not remembered
    lib.write_text('''#[test] fn solve() {
        let expected = r#"PressureElevated { level: Warning } or {"kind":"pressure_elevated"}"#;
        println!("PressureElevated control {expected}");
        assert_eq!(2 - 1, 3);
    }''')
    changed = commands.run(tmp_path, command)
    assert killed(changed, "cargo", on_failure=remembered.append)
    assert len(remembered) == 1


@pytest.mark.parametrize("detail", [
    b'Memory unavailable: PressureElevated { level: Critical }',
    b'resource_refusal: Some(PressureElevated { level: Warning })',
    b'"resource_refusal":{"kind":"pressure_elevated","level":"warning"}',
    b'"resource_refusal": Object {"kind": String("pressure_elevated"), "level": String("critical")}',
    br'\"resource_refusal\":{\"kind\":\"pressure_elevated\",\"level\":\"critical\"}',
    b'resource_refusal: Some(WorkerGrowthRefused { granted_bytes: 4, requested_bytes: 6, '
    b'cause: PressureElevated { level: Warning } })',
    b'"resource_refusal":{"cause":{"kind":"pressure_elevated","level":"critical"},'
    b'"granted_bytes":4,"kind":"worker_growth_refused","requested_bytes":6}',
    b'"resource_refusal": Object {"cause": Object {"kind": String("pressure_elevated"), '
    b'"level": String("warning")}, "kind": String("worker_growth_refused")}',
    b'ResourceUnavailable { refusal: PressureElevated { level: Critical }, pool: PoolStatus { ... } }',
    b'"refusal":{"kind":"pressure_elevated","level":"warning"}',
    b'queue_reason: Some(PressureElevated { level: Warning })',
    b'"queue_reason":{"kind":"pressure_elevated","level":"warning"}',
    b'last_refusal: Some(PressureElevated { level: Critical })',
    b'assertion `left == right` failed\n  left: Object {"kind": String("pressure_elevated")}\n right: Null',
    br'\\\"resource_refusal\\\":{\\\"kind\\\":\\\"pressure_elevated\\\",\\\"level\\\":\\\"warning\\\"}',
    b'assertion `left == right` failed\n  left: Some(PressureElevated { level: Warning })\n right: None',
])
def test_worker_pressure_refusal_invalidates_a_failing_cargo_report(detail):
    report = (b"running 1 test\ntest solve ... FAILED\n\nfailures:\n"
              b"test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n")
    launch = b"     Running tests/session.rs (session)\n"
    assert killed(subprocess.CompletedProcess([], 101, report, launch), "cargo")
    for out, err in ((report.replace(b"failures:\n", b"failures:\n" + detail + b"\n"), launch),
                     (report, launch + detail + b"\n")):
        remembered = []
        with pytest.raises(ValueError, match="memory pressure"):
            killed(subprocess.CompletedProcess([], 101, out, err), "cargo", on_failure=remembered.append)
        assert not remembered


@pytest.mark.parametrize("check", [
    'assert_eq!("unknown", "Memory unavailable: PressureElevated { level: Warning }");',
    'assert_eq!("failed", "refused", "{}", "resource_refusal: Some(PressureElevated { level: Warning })");',
    'assert_eq!("failed", "refused", "{}", r#"{"resource_refusal":{"kind":"pressure_elevated"}}"#);',
    'assert_eq!(Some(PressureElevated { level: Critical }), Some(PressureElevated { level: Warning }));',
    'assert_eq!(None, Some(PressureElevated { level: Warning }), "{status}");',
    'assert_eq!(Some("failed"), Some("refused"), "{status}");',
    'assert_eq!(State::Failed, State::Refused, "{status}");',
    'assert_eq!(growth(1), growth(2));',
    'assert_eq!(r#"{"cause":{"kind":"pressure_elevated"},"value":1}"#, '
    'r#"{"cause":{"kind":"pressure_elevated"},"value":2}"#);',
    'assert_eq!("Memory unavailable: PressureElevated { level: Critical }", '
    '"Memory unavailable: PressureElevated { level: Warning }");',
])
def test_a_test_expecting_pressure_can_still_detect_a_wrong_answer(tmp_path, check):
    (tmp_path / "Cargo.toml").write_text('[package]\nname="scripted"\nversion="0.0.0"\nedition="2024"\n')
    (tmp_path / "src").mkdir()
    (tmp_path / "src/lib.rs").write_text('''
        #[derive(Debug, PartialEq)] enum State { Failed, Refused }
        #[derive(Debug, PartialEq)] enum Level { Critical, Warning }
        #[derive(Debug, PartialEq)] struct PressureElevated { level: Level }
        #[derive(Debug, PartialEq)] struct WorkerGrowthRefused { cause: PressureElevated, granted_bytes: u64 }
        #[test] fn scripted() {
            use Level::*;
            let status = "queue_reason: Some(PressureElevated { level: Warning })";
            let growth = |granted_bytes| WorkerGrowthRefused { cause: PressureElevated { level: Warning }, granted_bytes };
        ''' + check + " }")
    result = Commands().run(tmp_path, ["cargo", "test", "--offline", "--lib"])
    assert b"assertion `left == right` failed" in result.stdout
    assert killed(result, "cargo")


def test_one_expected_refusal_cannot_mask_pressure_on_another_failure(tmp_path):
    (tmp_path / "Cargo.toml").write_text('[package]\nname="pair"\nversion="0.0.0"\nedition="2024"\n')
    (tmp_path / "src").mkdir()
    lib = tmp_path / "src/lib.rs"
    scripted = '''#[test] fn middle() {
        assert_eq!("unknown", "Memory unavailable: PressureElevated { level: Warning }");
    }'''
    unrelated = '#[test] fn b() { assert_eq!(1,2); }'
    refused = '#[test] fn b() { Err::<(), _>("Memory unavailable: PressureElevated { level: Critical }").unwrap(); }'
    for body in [unrelated, refused, refused.replace("fn b()", "fn z()")]:
        lib.write_text(scripted + body)
        report = Commands().run(tmp_path, ["cargo", "test", "--offline", "--lib"])
        assert b"2 failed" in report.stdout
        if body == unrelated:
            assert killed(report, "cargo")
        else:
            with pytest.raises(ValueError, match="memory pressure"):
                killed(report, "cargo")


def test_rustdoc_compile_failure_is_not_a_detection(tmp_path):
    (tmp_path / "Cargo.toml").write_text('[package]\nname="example"\nversion="0.0.0"\nedition="2024"\n')
    (tmp_path / "src").mkdir()
    lib = tmp_path / "src/lib.rs"
    lib.write_text('/// ```\n/// let n: i32 = "wrong";\n/// ```\npub fn example() {}\n')
    result = Commands().run(tmp_path, ["cargo", "test", "--offline", "--doc"])
    assert result.returncode == 101 and b"FAILED" in result.stdout
    with pytest.raises(ValueError, match="Rust mutant build failed"):
        killed(result, "cargo")
    lib.write_text('#[test] fn check() {println!("error: red"); assert_eq!(1,2);}')
    ordinary = Commands().run(tmp_path, ["cargo", "test", "--offline", "--lib"])
    assert b"error: red" in ordinary.stdout
    assert killed(ordinary, "cargo")


@pytest.mark.parametrize("ext", ["rs", "mjs"])
@pytest.mark.parametrize("op,first,second,third", [
    ("||", "true,0", "false,0", "false,20"),
    ("&&", "false,0", "true,20", "true,0"),
])
def test_rhs_must_reach_both_outcomes(tmp_path, ext, op, first, second, third):
    if ext == "rs":
        body = f"fn f(a:bool,x:i32)->i32 {{if a {op} x > 10 {{1}} else {{0}}}}"
    else:
        body = f"function f(a,x) {{ if (a {op} x > 10) return 1; else return 0; }}"
    sample = source(tmp_path, "probe." + ext, body)
    sample.folder.mkdir()
    path = tmp_path / sample.path
    for calls, missing in (([first, second], True), ([third], False)):
        entry = "".join(f"f({args});" for args in calls)
        if sample.rust:
            entry = "fn main(){" + entry + "}"
        path.write_bytes(sample.instrument() + b"\n" + entry.encode())
        if sample.rust:
            subprocess.run(["rustc", "--edition=2024", path, "-o", "probe"], cwd=tmp_path, check=True)
            command = [tmp_path / "probe"]
        else:
            command = ["node", path]
        subprocess.run(command, cwd=tmp_path, check=True, timeout=10)
        issues = check.coverage(sample)
        assert len(issues) == int(missing)
        if missing:
            assert issues[0].kind == "branch" and op + " right" in issues[0].site


def test_catch_alone_cannot_credit_normal_completion(tmp_path):
    sample = source(tmp_path, "probe.mjs", "function parse(s){ try { return JSON.parse(s); } catch { return -1; }}")
    sample.folder.mkdir()
    script = tmp_path / sample.path
    for code, missing in [('parse("bad");', True), ('parse("42");', False)]:
        script.write_bytes(sample.instrument() + b"\n" + code.encode())
        subprocess.run(["node", script], cwd=tmp_path, check=True, timeout=10)
        issues = check.coverage(sample)
        assert len(issues) == int(missing)
        if missing:
            assert issues[0].site.endswith("try completed")


def test_type_reexports_casts_fields_and_patterns_are_not_values(tmp_path):
    assert not source(tmp_path, "a.ts", "export type { Foo as Bar };").probes
    cast = source(tmp_path, "a.ts", "function f(x:number){ return (x as 1) + 1; }")
    assert len(cast.mutants) == 2 and all(m.start > cast.data.index(b"as 1") + 3 for m in cast.mutants)
    field = source(tmp_path, "b.ts", "class B {\n value:number;\n constructor(v:number) {this.value=v;}\n}")
    assert 2 not in field.lines
    matched = source(tmp_path, "c.rs", "fn f(b:bool)->i32 {match b {true=>1,false=>2}}")
    assert [matched.data[m.start:m.end] for m in matched.mutants] == [b"1", b"2"]


def test_rust_module_test_reachability(tmp_path):
    from product.checks import assurance_rust, test_assurance_trials as trials

    base = trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "lib.rs").write_text("#[cfg(test)] mod tests;\n#[cfg(all(test,not(miri)))] mod nested;\n")
    (src / "tests.rs").write_text("fn helper() -> i32 { 3 }")
    (src / "nested.rs").write_text("fn helper() -> i32 { 4 }")
    head = trials.commit(tmp_path)
    report = check.run(tmp_path, "local", base, head)
    assert report["mode"] == "not-applicable"
    (src / "lib.rs").write_text('#[cfg(test)] mod tests;\n#[path="tests.rs"] mod shipped;\n')
    changed = trials.commit(tmp_path)
    assert "product/crates/units/src/tests.rs" not in assurance_rust.test_modules(tmp_path, changed, "crates/units")
    assert not source(tmp_path, "module.rs", "#[cfg(all(test,not(miri)))] mod t {fn helper(){ f(); }}").probes
    assert source(tmp_path, "module.rs", "#[cfg(any(test,unix))] mod t {fn helper(){ f(); }}").probes


def test_explicit_module_directory_is_respected(tmp_path):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "adapter/lib").mkdir(parents=True)
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter;')
    (src / "adapter/lib.rs").write_text("#[cfg(test)] mod cases;")
    (src / "adapter/cases.rs").write_text("fn helper(n: i32) -> i32 { n + 1 }")
    (src / "adapter/lib/cases.rs").write_text("fn alternative() {}")
    head = trials.commit(tmp_path)
    expected = "product/crates/units/src/adapter/cases.rs"
    assert assurance_rust.test_modules(tmp_path, head, "crates/units") == {expected}
    (src / "adapter/cases.rs").write_text("fn helper(n: i32) -> i32 { n + 2 }")
    edits = trials.commit(tmp_path)
    assert check.run(tmp_path, "local", head, edits)["mode"] == "not-applicable"
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter; mod adapter_copy;')
    (src / "adapter_copy.rs").write_text('#[path="adapter/cases.rs"] mod shared;')
    changed = trials.commit(tmp_path)
    assert not assurance_rust.test_modules(tmp_path, changed, "crates/units")
    (src / "adapter_copy.rs").write_text('#[path="adapter/lib/../cases.rs"] mod shared;')
    changed = trials.commit(tmp_path)
    assert not assurance_rust.test_modules(tmp_path, changed, "crates/units")


def test_module_paths_match_compiler_inputs(tmp_path):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    files = {
        "lib.rs": 'mod both; #[path = "both.rs"] mod alias; mod outer;',
        "both.rs": '#[cfg(test)] mod cases;',
        "cases.rs": "fn test_helper() {}",
        "both/cases.rs": "fn other_helper() {}",
        "outer.rs": """
#[cfg(test)] #[path="shared.rs"] mod test_path;
#[path=r#"shared.rs"#] mod normal_path;
#[path="group"] mod selected { #[cfg(test)] mod nested; }
mod inner { #[cfg(test)] #[path="other.rs"] mod r#type; }
""",
        "shared.rs": "fn shared() {}",
        "group/nested.rs": "fn nested() {}",
        "outer/inner/other.rs": "fn local() {}",
    }
    for name, body in files.items():
        path = unit / "src" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)
    head = trials.commit(tmp_path)

    def compiled(flag):
        subprocess.run(["rustc", "--edition=2021", flag, "src/lib.rs", "--emit=dep-info=inputs.d"],
                       cwd=unit, check=True, capture_output=True)
        return set((unit / "inputs.d").read_text().splitlines()[0].split()[1:])

    normal = compiled("--crate-type=lib")
    tests = compiled("--test") - normal
    assert tests == {"src/cases.rs", "src/both/cases.rs", "src/group/nested.rs", "src/outer/inner/other.rs"}
    assert "src/shared.rs" in normal
    (unit / "src/lib.rs").write_text("")
    assert assurance_rust.test_modules(tmp_path, head, "crates/units") == {
        f"product/crates/units/{name}" for name in tests
    }


@pytest.mark.parametrize("other", [
    '#[cfg_attr(unix, path="helper.rs")] mod other;',
    r'#[path="hel\x70er.rs"] mod other;',
    'include!("helper.rs");',
    'fn caller() { #[path="helper.rs"] mod local; }',
])
def test_uncertain_module_origin_does_not_remove_coverage(tmp_path, other):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "lib.rs").write_text("#[cfg(test)] mod helper;\n" + other)
    (src / "helper.rs").write_text("fn value() -> usize { 1 }")
    assert not assurance_rust.test_modules(tmp_path, trials.commit(tmp_path), "crates/units")


def test_verified_unchanged_python_tool(tmp_path, monkeypatch):
    from product.checks import lineage, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    old = tmp_path / "core/generator.py"
    old.parent.mkdir()
    old.write_text("print(123)\n")
    base = trials.commit(tmp_path)
    monkeypatch.setattr(lineage, "BASELINE", base)
    new = tmp_path / "product/crates/units/generator.py"
    old.rename(new)
    head = trials.commit(tmp_path)
    report = check.run(tmp_path, "local", base, head)
    assert report["mode"] == "not-applicable"
    assert report["lineage"]["moves"] == [
        {"source": "core/generator.py", "destination": "product/crates/units/generator.py", "changed_lines": 0}
    ]
    new.write_text("print(321)\n")
    with pytest.raises(ValueError, match="unrecognized"):
        check.run(tmp_path, "local", base, trials.commit(tmp_path))
    new.write_text("print(123)\n")
    old.write_text("print(123)\n")
    with pytest.raises(ValueError, match="unrecognized"):
        check.run(tmp_path, "local", base, trials.commit(tmp_path))


def test_native_test_data_and_git_rules():
    for path in (".gitignore", "support/.gitignore", "tests/sample.hex", "tests/vectors/SHA256SUMS"):
        assert check.product_source("product/app/" + path, {"app"}, set()) is None
    for path in ("src/example.hex", "src/SHA256SUMS", "tests/tool.py", "tests/blob.unknown"):
        with pytest.raises(ValueError, match="unrecognized"):
            check.product_source("product/app/" + path, {"app"}, set())


def check_shipped_module(tmp_path, shared, head, *extra):
    from product.checks import assurance_rust

    unit = tmp_path / "product/crates/units"
    subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "src/lib.rs", *extra, "--emit=metadata,dep-info=inputs.d"],
                   cwd=unit, check=True, capture_output=True)
    compiled = (unit / "inputs.d").read_text().splitlines()[0].split()[1:]
    assert shared.resolve() in {(unit / path).resolve() for path in compiled}
    assert shared.relative_to(tmp_path).as_posix() not in assurance_rust.test_modules(tmp_path, head, "crates/units")


@pytest.mark.parametrize("setup, source", [
    ('mod sel { #![path="group"] mod nested; pub use nested::value; } '
     'pub use sel::value; #[cfg(test)] #[path="group"] mod t { mod nested; }', "group/nested.rs"),
    ('#[path="glue.inc"] mod glue;', "helper.rs"),
    ('#[path="../../external.rs"] mod external;', "helper.rs"),
    ('macro_rules! load { () => { #[path="helper.rs"] mod live; } } load!();', "helper.rs"),
    ('macro_rules! load { ($i:item) => {$i} } load!(#[path="helper.rs"] mod live;);', "helper.rs"),
    ('mod alias;', "real/mod.rs"),
])
def test_indirect_normal_build_keeps_shared_module(tmp_path, setup, source):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    src = unit / "src"
    shared = src / source
    shared.parent.mkdir(parents=True, exist_ok=True)
    shared.write_text("pub fn value() -> i32 { 42 }")
    if source == "real/mod.rs":
        (src / "alias").symlink_to("real", target_is_directory=True)
        setup += " #[cfg(test)] mod real;"
    elif source == "helper.rs":
        (src / "glue.inc").write_text('#[path="helper.rs"] mod helper;')
        (unit.parent / "external.rs").write_text('#[path="units/src/helper.rs"] mod helper;')
        setup += " #[cfg(test)] mod helper;"
    (src / "lib.rs").write_text(setup)
    check_shipped_module(tmp_path, shared, trials.commit(tmp_path))


def test_inner_path_product_edit_requires_real_coverage(tmp_path):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "lib.rs").write_text("""
mod sel { #![path="group"] mod nested; pub use nested::value; }
pub use sel::value;
#[cfg(test)] #[path="group"] mod t { mod nested; }
#[test] fn test_value() { assert_eq!(value(), 42); }
""")
    (src / "group").mkdir()
    shared = src / "group/nested.rs"
    shared.write_text("pub fn value() -> i32 { 41 }")
    base = trials.commit(tmp_path)
    shared.write_text("pub fn value() -> i32 { 42 }")
    report = check.run(tmp_path, "local", base, trials.commit(tmp_path))
    assert report["files"] == report["lines"] == 1
    assert report["mutants"] == report["killed"] == 1
    assert report["coverage"][shared.relative_to(tmp_path).as_posix()]["lines"] == [1]


@pytest.mark.parametrize("route", [
    'mod inner { #![path="adapter"] pub mod cases; }',
    'mod inner { #![cfg_attr(all(), path="adapter")] pub mod cases; }',
    'mod outer;',
    'core :: include ! ("inc.rs");',
    'core::/* separator */include!("inc.rs");',
    'use core::include as load; load!("inc.rs");',
    'use core::{include as load}; load!("inc.rs");',
    'macro_rules! load { () => { #[path="adapter/cases.rs"] pub mod shipped; } } load!();',
    'mod alias;',
])
def test_explicit_test_tree_has_a_second_production_route(tmp_path, route):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    src = unit / "src"
    (src / "adapter").mkdir()
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter;\n' + route)
    (src / "adapter/lib.rs").write_text("#[cfg(test)] mod cases;")
    (src / "adapter/mod.rs").write_text("pub mod cases;")
    (src / "outer.rs").write_text('#![path="adapter/x.rs"]\npub mod cases;')
    (src / "inc.rs").write_text('#[path="adapter/cases.rs"] pub mod shipped;')
    shared = src / "adapter/cases.rs"
    shared.write_text("pub fn value() -> i32 { 42 }")
    if route == "mod alias;":
        (src / "alias").symlink_to("adapter", target_is_directory=True)
    check_shipped_module(tmp_path, shared, trials.commit(tmp_path))


def test_local_modules_in_test_bodies_do_not_change_other_tests(tmp_path):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "lib.rs").write_text("""
thread_local! { static COUNT: u32 = const { 0 }; }
macro_rules! local_type { () => { pub struct Data; } }
local_type!();
#[cfg(test)] mod helper;
#[cfg(test)] mod tests { fn t() { mod local {} } }
#[test] fn example() { include!("literal.rs"); }
""")
    (src / "helper.rs").write_text("fn helper() {}")
    (src / "literal.rs").write_text("()")
    head = trials.commit(tmp_path)
    assert assurance_rust.test_modules(tmp_path, head, "crates/units") == {"product/crates/units/src/helper.rs"}


@pytest.mark.parametrize("route", [
    '#[test] include!("inc.rs");',
    '#[test] core::include!("inc.rs");',
    '#[test] include!{"inc.rs"}',
    'macro_rules! pass { ($i:item) => { $i } } '
    '#[test] pass!(#[path="adapter/cases.rs"] pub mod shipped;);',
])
def test_test_attribute_does_not_disable_a_macro(tmp_path, route):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "adapter").mkdir()
    (src / "adapter/lib.rs").write_text("#[cfg(test)] mod cases;")
    (src / "inc.rs").write_text('#[path="adapter/cases.rs"] pub mod shipped;')
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter;\n' + route +
                                '\npub fn exported() -> i32 { shipped::value() }')
    shared = src / "adapter/cases.rs"
    shared.write_text("pub fn value() -> i32 { 42 }")
    check_shipped_module(tmp_path, shared, trials.commit(tmp_path))


@pytest.mark.parametrize("route", [
    'pub fn run() -> i32 { dep::load!(); shipped::value() }',
    'use dep::load as format; pub fn run() -> i32 { format!(); shipped::value() }',
    'extern crate dep as supplier; #[path="."] mod client { use super::supplier::*; '
    'pub fn run() -> i32 { json!(); shipped::value() } }',
    'use dep::*; pub fn run() -> i32 { load!(); shipped::value() }',
    'use dep::load; pub fn run() -> i32 { load!(); shipped::value() }',
    'pub fn run() { assert_eq!({dep::load!(); shipped::value()}, 42); }',
    'use dep::load; #[cfg(test)] macro_rules! load { () => {} } load!();',
    'use dep::load; #[cfg(any())] macro_rules! load { () => {} } load!();',
    'macro_rules! wrap { () => { dep::load!(); } } wrap!();',
    'macro_rules! wrap { ($i:item) => { $i } } wrap!(dep::load!(););',
    'macro_rules! r#thread_local { ($($x:tt)*) => { dep::load!(); } } thread_local!{static X: () = ();}',
    'macro_rules! thread_local { ($($x:tt)*) => { dep::load!(); } } '
    '#[path="."] mod redirect {thread_local!{static X: () = ();}} use redirect::shipped;',
    '#[macro_use] extern crate dep; thread_local! { static X: () = (); }',
    '#[cfg_attr(all(), macro_use)] extern crate dep; thread_local! { static X: () = (); }',
])
def test_supplier_macro_keeps_normal_source_in_scope(tmp_path, route):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "adapter").mkdir()
    (src / "adapter/lib.rs").write_text("#[cfg(test)] mod cases;")
    shared = src / "adapter/cases.rs"
    shared.write_text("pub fn value() -> i32 { 42 }")
    if "json!" in route:
        with (src.parent / "Cargo.toml").open("a") as manifest:
            manifest.write('\n[dependencies.serde_json]\nversion = "1"\n')
        (tmp_path / "product/Cargo.lock").write_text(
            '[[package]]\nname = "serde_json"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n')
    export = "" if "fn run()" in route else "pub fn exported() -> i32 { shipped::value() }"
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter;\n' + route + "\n" + export)
    head = trials.commit(tmp_path)
    dep = tmp_path / "dep.rs"
    dep.write_text("""
#[macro_export] macro_rules! json { () => { #[path="adapter/cases.rs"] pub mod shipped; }; }
#[macro_export] macro_rules! load { () => { #[path="adapter/cases.rs"] pub mod shipped; }; }
#[macro_export] macro_rules! thread_local { ($($x:tt)*) => { #[path="adapter/cases.rs"] pub mod shipped; }; }
""")
    subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "dep.rs"],
                   cwd=tmp_path, check=True, capture_output=True)
    check_shipped_module(tmp_path, shared, head, "--extern", f"dep={tmp_path}/libdep.rlib")


@pytest.mark.parametrize("content", [
    '#![doc = "Resolves the load path"]',
    '#![cfg(test)]\ninclude!("body.rs");',
    'use std::fmt; #[derive(Clone, Debug)] pub struct Item; '
    'pub fn show() -> String { format!("{:?}", vec![Item]) }',
    '#[cfg(test)] macro_rules! test_only { () => { mod hidden; } }',
])
def test_inactive_indirection_preserves_test_classification(tmp_path, content):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "lib.rs").write_text("mod auxiliary; #[cfg(test)] mod helper;")
    (src / "auxiliary.rs").write_text(content)
    (src / "body.rs").write_text("fn body() {}")
    (src / "helper.rs").write_text("fn helper() {}")
    head = trials.commit(tmp_path)
    assert "product/crates/units/src/helper.rs" in assurance_rust.test_modules(tmp_path, head, "crates/units")


@pytest.mark.parametrize("route", [
    '#[test] include!("inc.rs");',
    'macro_rules! wrap { () => { swbpipe_units::load!(); } } wrap!();',
    'macro_rules! pass { ($($t:tt)*) => { $($t)* } } pass!(swbpipe_units::load!(););',
    '#[macro_use] extern crate swbpipe_units; thread_local! { static X: () = (); }',
])
def test_macro_product_edit_requires_coverage(tmp_path, route):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    crates = tmp_path / "product/crates"
    (crates / "units/src/lib.rs").write_text("""
#[macro_export] macro_rules! load { () => { #[path="shared.rs"] pub mod shipped; }; }
#[macro_export] macro_rules! thread_local { ($($x:tt)*) => { #[path="shared.rs"] pub mod shipped; }; }
""")
    src = crates / "model-records/src"
    (src / "inc.rs").write_text('#[path="shared.rs"] pub mod shipped;')
    (src / "lib.rs").write_text(route + """
#[cfg(test)] mod shared;
pub fn exported() -> i32 { shipped::value() }
#[test] fn check_value() { assert_eq!(exported(), 42); }
""")
    shared = src / "shared.rs"
    shared.write_text("pub fn value() -> i32 { 41 }")
    base = trials.commit(tmp_path)
    shared.write_text("pub fn value() -> i32 { 42 }")
    report = check.run(tmp_path, "local", base, trials.commit(tmp_path))
    assert report["coverage"][shared.relative_to(tmp_path).as_posix()]["lines"] == [1]
    assert report["files"] == report["lines"] == report["mutants"] == report["killed"] == 1


@pytest.mark.parametrize("route", [
    '#[pm::ship] pub fn entry() {}',
    '#[derive(pm::Ship)] pub struct Value;',
    '#[cfg_attr(all(), pm::ship)] pub fn entry() {}',
    'use pm::Ship as Debug; #[derive(Debug)] pub struct Value;',
    'use pm::ship as serde; #[serde] pub fn entry() {}',
])
def test_procedural_macro_keeps_normal_source_in_scope(tmp_path, route):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    src = tmp_path / "product/crates/units/src"
    (src / "adapter").mkdir()
    (src / "adapter/lib.rs").write_text("#[cfg(test)] mod cases;")
    shared = src / "adapter/cases.rs"
    shared.write_text("pub fn value() -> i32 { 42 }")
    (src / "lib.rs").write_text('#[path="adapter/lib.rs"] mod adapter;\n' + route +
                                '\npub fn exported() -> i32 { shipped::value() }')
    head = trials.commit(tmp_path)
    dep = tmp_path / "pm.rs"
    dep.write_text(r'''
extern crate proc_macro;
use proc_macro::TokenStream;
fn module() -> TokenStream { r#"#[path="adapter/cases.rs"] pub mod shipped;"#.parse().unwrap() }
#[proc_macro_attribute]
pub fn ship(_:TokenStream, _:TokenStream) -> TokenStream { module() }
#[proc_macro_derive(Ship)]
pub fn derive(_:TokenStream) -> TokenStream { module() }
''')
    subprocess.run(["rustc", "--edition=2021", "--crate-type=proc-macro", "pm.rs"],
                   cwd=tmp_path, check=True, capture_output=True)
    library, = tmp_path.glob("libpm.*")
    check_shipped_module(tmp_path, shared, head, "--extern", f"pm={library}")


@pytest.mark.parametrize("alternative", ["path", "lock", "alias"])
def test_registry_macro_names_need_a_known_source(tmp_path, alternative):
    from product.checks import assurance_rust, test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    src = unit / "src/lib.rs"
    src.write_text("""
use serde::{Deserialize, Serialize};
use serde_json::json;
#[derive(Serialize, Deserialize)]
pub struct Record { #[serde(default)] pub id: u8 }
pub fn value() -> serde_json::Value { json!([format!("{}", 42)]) }
#[cfg(test)] mod helper;
""")
    (unit / "src/helper.rs").write_text("fn helper() {}")
    manifest = unit / "Cargo.toml"
    with manifest.open("a") as output:
        output.write('\n[dependencies.serde]\nversion = "1"\nfeatures = ["derive"]\n'
                     '[dependencies.serde_json]\nversion = "1"\n')
    lock = tmp_path / "product/Cargo.lock"
    lock.write_text("".join(f'[[package]]\nname = "{name}"\n'
                            'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                            for name in ["serde", "serde_derive", "serde_json"]))
    head = trials.commit(tmp_path)
    assert assurance_rust.test_modules(tmp_path, head, "crates/units") == {"product/crates/units/src/helper.rs"}
    if alternative == "path":
        with manifest.open("a") as output:
            output.write('path = "../other"\n')
    elif alternative == "lock":
        with lock.open("a") as output:
            output.write('[[package]]\nname = "serde_derive"\n')
    else:
        src.write_text(src.read_text().replace("serde_json::json", "supplier::publish as json"))
    assert not assurance_rust.test_modules(tmp_path, trials.commit(tmp_path), "crates/units")


def test_assurance_native_inputs_are_committed_and_isolated(tmp_path):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    lib = unit / "src/lib.rs"
    lib.write_text("pub fn value() -> i32 { 41 }")
    inputs = {
        "fixtures/example.json": b"42",
        "schemas/example.yaml": b"type: integer",
        "validation/references/case/SHA256SUMS": b"reference",
        "validation/evidence/comparison/input.json": b"measured",
        "apps/desktop/src/lib.rs": b"pub fn live() {}",
        "tools/guard.rs": b"fn inspection() {}",
    }
    for name, data in inputs.items():
        target = tmp_path / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (unit / "tests").mkdir(exist_ok=True)
    (unit / "tests/external.rs").write_text(r"""
#[test]
fn check_inputs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let read = |file| std::fs::read_to_string(root.join(file)).unwrap();
    assert_eq!(swbpipe_units::value().to_string(), include_str!("../../../../fixtures/example.json"));
    assert_eq!(include_bytes!("../../../../schemas/example.yaml"), b"type: integer");
    assert_eq!(read("validation/references/case/SHA256SUMS"), "reference");
    assert_eq!(read("validation/evidence/comparison/input.json"), "measured");
    assert_eq!(read("apps/desktop/src/lib.rs"), "pub fn live() {}");
    assert_eq!(read("tools/guard.rs"), "fn inspection() {}");
    assert!(!root.join("fixtures/untracked.json").exists());
    assert!(!root.join("apps/desktop/Cargo.toml").exists());
}
""")
    (tmp_path / "apps/desktop/Cargo.toml").write_text("unrelated")
    base = trials.commit(tmp_path)
    lib.write_text("pub fn value() -> i32 { 42 }")
    head = trials.commit(tmp_path)
    for name in inputs:
        (tmp_path / name).write_bytes(b"checkout bytes")
    (tmp_path / "fixtures/untracked.json").write_text("extra")
    report = check.run(tmp_path, "local", base, head)
    assert report["files"] == report["lines"] == report["mutants"] == report["killed"] == 1
    assert all((tmp_path / name).read_bytes() == b"checkout bytes" for name in inputs)


@pytest.mark.parametrize("name", ["fixtures", "fixtures/ref.json", "schemas/link", "validation", "validation/references/input",
                                  "validation/evidence/fixture.json", "apps/desktop/lib.rs"])
def test_native_input_link_cannot_reach_checkout(tmp_path, name):
    from product.checks import test_assurance_trials as trials
    from product.checks.assurance_run import export

    repo = tmp_path / "repo"
    repo.mkdir()
    trials.seed(Path(__file__).resolve().parents[2], repo)
    link = repo / name
    link.parent.mkdir(parents=True, exist_ok=True)
    link.symlink_to(repo / "product/Cargo.toml")
    head = trials.commit(repo)
    with pytest.raises(ValueError, match="non-regular workspace entry"):
        export(repo, head, tmp_path / "build", native_inputs=True)
    assert not (tmp_path / "build" / name).exists()
    export(repo, head, tmp_path / "product-only")
    assert not (tmp_path / "product-only" / name).exists()


def test_native_export_batches_exact_blobs_and_keeps_product_only_exports_narrow(tmp_path, monkeypatch):
    from product.checks import changeset, test_assurance_trials as trials
    from product.checks.assurance_run import export

    repo = tmp_path / "repo"
    repo.mkdir()
    trials.seed(Path(__file__).resolve().parents[2], repo)
    files = {f"fixtures/data/{i}.json": bytes([i, 0, 255]) for i in range(130)}
    files["validation/references/check.sh"] = b"exit 1\n"
    files["docs/THIRD_PARTY_NOTICES.md"] = b"packaged notices\n"
    for name, data in files.items():
        file = repo / name
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_bytes(data)
    (repo / "validation/references/check.sh").chmod(0o755)
    (repo / "fixtures-copy").mkdir()
    (repo / "fixtures-copy/unrelated.json").write_text("unrelated")
    (repo / "docs/THIRD_PARTY_NOTICES.md.tmp").write_text("draft")
    head = trials.commit(repo)
    (repo / "docs/THIRD_PARTY_NOTICES.md").write_text("uncommitted")

    def oid(name):
        return subprocess.check_output(["git", "rev-parse", f"{head}:{name}"], cwd=repo, text=True).strip()

    subprocess.run(["git", "replace", oid("fixtures/data/0.json"), oid("fixtures/data/1.json")],
                   cwd=repo, check=True)
    monkeypatch.setenv("GIT_DIR", str(tmp_path / "missing"))
    original = changeset._blobs
    sizes = []

    def observe(root, ids):
        sizes.append(len(ids))
        return original(root, ids)

    monkeypatch.setattr(changeset, "_blobs", observe)
    stage = tmp_path / "build"
    export(repo, head, stage, native_inputs=True)
    assert len(sizes) >= 3 and max(sizes) <= 64
    assert all((stage / name).read_bytes() == data for name, data in files.items())
    assert (stage / "validation/references/check.sh").stat().st_mode & 0o111
    assert not (stage / "fixtures-copy").exists()
    assert not (stage / "docs/THIRD_PARTY_NOTICES.md.tmp").exists()
    browser = tmp_path / "browser"
    export(repo, head, browser)
    assert not (browser / "docs").exists()
    with pytest.raises(ValueError, match="unexpected export path"):
        export(repo, head, tmp_path / "subset", ["fixtures"])
    with pytest.raises(ValueError, match="full product"):
        export(repo, head, tmp_path / "subset", ["product/crates"], native_inputs=True)


def test_native_walk_cannot_lose_an_aliased_source(tmp_path):
    from product.checks import test_assurance_trials as trials

    trials.seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    lib = unit / "src/lib.rs"
    lib.write_text("pub fn value() -> i32 { 41 }")
    (unit / "tests").mkdir(exist_ok=True)
    (unit / "tests/walk.rs").write_text(r"""
#[test]
fn inspect_callers() {
    assert_eq!(swbpipe_units::value(), 42);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_dir() {
                if !matches!(name, "target" | "node_modules" | "tests" | "execution" |
                                   "fixtures" | ".git" | ".venv" | "dist") {
                    dirs.push(path);
                }
            } else if name.ends_with(".rs") {
                assert!(!std::fs::read_to_string(&path).unwrap().contains("forbidden_call()"),
                        "unapproved caller {}", path.display());
            }
        }
    }
}
""")
    hidden = tmp_path / "fixtures/hidden"
    hidden.mkdir(parents=True)
    (hidden / "caller.rs").write_text("fn check() { forbidden_call() }")
    (tmp_path / "apps").mkdir()
    alias = tmp_path / "apps/alias"
    alias.symlink_to("../fixtures/hidden", target_is_directory=True)
    base = trials.commit(tmp_path)
    lib.write_text("pub fn value() -> i32 { 42 }")
    head = trials.commit(tmp_path)
    live = subprocess.run(["cargo", "test", "--locked", "-p", "swbpipe-units", "--test", "walk"],
                          cwd=tmp_path / "product", capture_output=True)
    assert live.returncode == 101 and b"unapproved caller" in live.stdout and b"apps/alias/caller.rs" in live.stdout
    alias.unlink()
    with pytest.raises(ValueError, match="non-regular workspace entry apps/alias"):
        check.run(tmp_path, "local", base, head)


@pytest.mark.parametrize("name, mode", [
    ("apps/desktop", "120000"), ("core/sub", "160000"), ("apps/sub", "160000"),
    ("product", "120000"), ("product", "160000"), ("product", "100644"),
])
def test_native_walk_rejects_opaque_entries_before_filtering(tmp_path, name, mode):
    from product.checks import test_assurance_trials as trials
    from product.checks.assurance_run import export

    repo = tmp_path / "repo"
    repo.mkdir()
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    (repo / "anchor").write_text("destination")
    initial = trials.commit(repo)
    if mode == "160000":
        subprocess.run(["git", "update-index", "--add", "--cacheinfo", mode, initial, name],
                       cwd=repo, check=True)
        subprocess.run(["git", "-c", "user.name=Trial", "-c", "user.email=test@example.invalid",
                        "-c", "commit.gpgsign=false", "commit", "-qm", "submodule"], cwd=repo, check=True)
        head = "HEAD"
    else:
        target = repo / name
        target.parent.mkdir(exist_ok=True)
        if mode == "120000":
            target.symlink_to("destination", target_is_directory=True)
        else:
            target.write_text("regular file")
        head = trials.commit(repo)
    stage = tmp_path / "stage"
    with pytest.raises(ValueError, match=f"(non-regular workspace entry|unexpected export path) {name}"):
        export(repo, head, stage, native_inputs=True)
    assert not stage.exists()


def test_native_walk_ignores_unrelated_regular_file_at_data_parent(tmp_path):
    from product.checks import test_assurance_trials as trials
    from product.checks.assurance_run import export

    repo = tmp_path / "repo"
    repo.mkdir()
    trials.seed(Path(__file__).resolve().parents[2], repo)
    (repo / "validation").write_text("unrelated")
    head = trials.commit(repo)
    for dest, paths in [("tuple", ("product",)), ("list", ["product"])]:
        stage = tmp_path / dest
        export(repo, head, stage, paths, native_inputs=True)
        assert (stage / "product/Cargo.toml").is_file()
        assert not (stage / "validation").exists()


def test_range_bounds_stay_in_their_real_assignment_or_comparison(tmp_path):
    code = """use std::ops::{RangeTo, RangeToInclusive};
fn assign(r: &mut RangeToInclusive<usize>, n: usize) {
    *r =
        ..=n;
}
fn same(ok: bool, r: RangeToInclusive<usize>, n: usize) -> bool { ok && r == ..=n }
fn compare(r: RangeTo<&&bool>, a: bool) -> bool { r == ..&&a }
fn compare_ref(r: &RangeTo<usize>, n: &usize) -> bool { r == &..*n }
fn borrowed() -> &'static RangeToInclusive<u32> { &..=1 }
fn guarded(ok: bool, r: RangeToInclusive<usize>, n: usize) { assert!(ok && r == ..=n); }
"""
    main = b"""fn main() {
        let mut r = ..=0;
        assign(&mut r, 2);
        assert_eq!(r.end, 2);
        assert!(same(true, r, 2));
        assert!(!same(false, r, 2));
        assert!(!same(true, r, 3));
        assert!(compare(..&&true, true));
        assert!(compare_ref(&(..3), &3));
        assert_eq!(borrowed().end, 1);
        guarded(true, r, 2);
        assert!(std::panic::catch_unwind(|| guarded(false, r, 2)).is_err());
        assert!(std::panic::catch_unwind(|| guarded(true, r, 3)).is_err());
    }"""
    assignment = source(tmp_path, "bounds.rs", code, {3})
    assert [(m.line, m.description(assignment.data)) for m in assignment.mutants] == [(3, "omit assignment")]
    assert b"    ();" in assignment.mutants[0].apply(assignment.data)
    trial = source(tmp_path, "bounds.rs", code)
    assert [(m.line, m.description(trial.data)) for m in trial.mutants if not m.interruption] == [
        (3, "omit assignment"), (6, "&& to ||"), (6, "== to !="), (7, "== to !="),
        (8, "== to !="), (9, "replace scalar with 0"), (10, "&& to ||"), (10, "== to !=")]
    assert [p.line for p in trial.probes if p.kind == "branch"] == [6] * 4 + [10] * 4
    compile_bounds(tmp_path, trial, main)
    assert not check.coverage(trial)


def compile_bounds(tmp_path, trial, main):
    trial.folder.mkdir()
    exe = tmp_path / "ranges"
    for code in [trial.data, trial.instrument()]:
        subprocess.run(["rustc", "--edition=2024", "-", "-o", exe], input=code + main, check=True)
        subprocess.run([exe], check=True, capture_output=True)
    for mutant in trial.mutants:
        code = mutant.apply(trial.data)
        assert code != trial.data
        subprocess.run(["rustc", "--edition=2024", "--emit=metadata", "-", "-o", tmp_path / "test.rmeta"],
                       input=code + main, check=True)


def test_range_prefixes_bind_before_the_real_boolean_decision(tmp_path):
    code = """fn direct(a: &bool, b: bool) -> bool { (..*a && b).end }
fn from(s: bool, a: &bool, b: bool) -> bool { (s..*a || b).end }
fn ordered(n: &usize, limit: usize, ok: bool) -> bool { (..*n < limit && ok).end }
fn negative(n: i32, limit: i32, ok: bool) -> bool { (..-n < limit && ok).end }
fn single(n: u32, limit: u32, ok: bool) -> bool { (..&n == &limit && ok).end }
fn double(n: u32, limit: u32, ok: bool) -> bool { (..&&n == &&limit && ok).end }
fn product(n: &usize, scale: usize, ok: bool) -> bool { (..=*n * scale > scale && ok).end }
"""
    trial = source(tmp_path, "bounds.rs", code)
    assert len([p for p in trial.probes if p.kind == "branch"]) == 28
    assert [m.description(trial.data) for m in trial.mutants] == [
        "&& to ||", "|| to &&", "< to <=", "&& to ||", "- to removed", "< to <=", "&& to ||",
        "== to !=", "&& to ||", "== to !=", "&& to ||", "* to /", "> to >=", "&& to ||"]
    main = b"""fn main() {
        for a in [true, false] {
            for b in [true, false] {
                assert_eq!(direct(&a,b), a && b);
                assert_eq!(from(false,&a,b), a || b);
                assert_eq!(ordered(&(a as usize ^ 1),1,b), a && b);
                assert_eq!(negative(a as i32,0,b), a && b);
                assert_eq!(single(a as u32,1,b), a && b);
                assert_eq!(double(a as u32,1,b), a && b);
                assert_eq!(product(&(a as usize + 1),2,b), a && b);
            }
        }
    }"""
    compile_bounds(tmp_path, trial, main)
    assert not check.coverage(trial)


def test_rust_ranges_with_mutable_borrows_closures_and_qualified_paths(tmp_path):
    code = """fn copy(n: &mut u32) -> u32 { let r = ..&mut *n; *r.end }
fn own(mut n: u32) -> u32 { let r = ..&mut n; *r.end }
fn twice(mut n: u32) -> u32 { let r = ..&&mut n; **r.end }
fn later(a: &mut u32, b: &mut u32) -> u32 { let r = a..&mut *b; *r.end }
fn raw(n: &mut u32) -> *const u32 { (..&raw const *n).end }
fn via(n: &usize) -> usize { let r = &mut ..*n; r.end }
fn close() -> usize { let r = ..|| 3usize; (r.end)() }
fn plus(n: usize) -> usize { let r = ..|x: usize| x + 1; (r.end)(n) }
fn read(a: &[u8]) -> usize { a[..<u8 as B>::N].len() }
fn nested(a: &[u8]) -> usize { a[..<<u8 as A>::T as B>::N].len() }
"""
    trial = source(tmp_path, "bounds.rs", code)
    assert not [p for p in trial.probes if p.kind == "branch"]
    assert all(m.description(trial.data) not in {"* to /", "& to |", "&& to ||", "|| to &&",
                                                 "< to <=", "<< to >>", "> to >="} for m in trial.mutants)
    assert any(m.description(trial.data) == "+ to -" for m in trial.mutants)
    compile_bounds(tmp_path, trial, b"""
        trait B { const N: usize; }
        impl B for u8 { const N: usize = 2; }
        trait A { type T; }
        impl A for u8 { type T = u8; }
        fn main() {
            assert_eq!(copy(&mut 1), 1);
            assert_eq!(own(2), 2);
            assert_eq!(twice(3), 3);
            assert_eq!(later(&mut 3,&mut 4), 4);
            let mut f = 5;
            assert_eq!(raw(&mut f), &f as *const u32);
            assert_eq!(via(&6), 6);
            assert_eq!(close(), 3);
            assert_eq!(plus(7), 8);
            assert_eq!(read(&[0; 8]), 2);
            assert_eq!(nested(&[0; 8]), 2);
        }
    """)


def test_range_probes_keep_original_utf8_byte_columns_and_multiline_comments(tmp_path):
    code = """fn bounds(data: &[u8], n: &usize) -> usize {
    let α = data[..*n].len() + data[..=*n].len();
    let β = data[..
        /* an outer /* nested */ note */
        *n].len();
    α * β
}"""
    trial = source(tmp_path, "bounds.rs", code)
    ordinary = [(m.line, m.column, m.description(trial.data)) for m in trial.mutants if not m.interruption]
    assert ordinary == [(2, code.splitlines()[1].encode().index(b"+") + 1, "+ to -"), (6, 8, "* to /")]
    assert b"data[..*n]" in trial.instrument() and b"data[..=*n]" in trial.instrument()
    compile_bounds(tmp_path, trial, b"fn main() { assert_eq!(bounds(&[0; 5], &2), 10); }")
    assert not check.coverage(trial)
