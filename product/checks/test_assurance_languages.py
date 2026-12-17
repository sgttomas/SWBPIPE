"""Exercise compiler-sensitive cases using the original and changed programs."""
from pathlib import Path
import subprocess

from product.checks import assurance
from product.checks.test_assurance_trials import commit, seed


RUST = """pub fn sign(x: i32) -> String { format!("{}", if x > 0 { "+" } else { "-" }) }
pub fn pair(a: i32, b: i32) -> Vec<i32> { vec![a + b, a - b] }
pub fn inc(x: i32) -> i32 { x + 1 }
pub fn total(xs: &[i32]) -> i32 { xs.iter().sum() }
pub fn root(x: f64) -> f64 { x.sqrt() }
pub const fn two() -> i32 { 2 }
pub fn length(xs: &std::sync::Mutex<Vec<String>>) -> Option<usize> { Some(xs.lock().unwrap().first()?.len()) }
pub struct V(pub i32);
impl V { pub fn get(&self) -> i32 { self.0 } }
pub fn first(a: [f64; 3]) -> f64 { a[0] }
pub fn half(x: i32) -> i32 { x / 2 }
pub fn append(a: String, b: &str) -> String { a + b }
pub fn choose(b: bool) -> i32 { match b { true => 1, false => 2 } }
pub fn scale(zero: bool, n: i32) -> i32 { if zero { n * 0 } else { n + 1 } }
pub fn sum(mut it: impl Iterator<Item=i32>) -> i32 {
    let mut y=0;
    while let Some(x)=it.next() { y+=x; }
    y
}
"""

RUST_TEST = """use swbpipe_units::*;
#[test]
fn check() {
    assert_eq!(sign(1), "+"); assert_eq!(sign(0), "-"); assert_eq!(sign(-1), "-");
    assert_eq!(pair(1, 2), [3,-1]); assert_eq!(inc(7), 8);
    assert_eq!(total(&[1,2]), 3); assert_eq!(root(4.), 2.);
    assert_eq!(two(), 2);
    assert_eq!(length(&std::sync::Mutex::new(vec!["xyz".to_string()])), Some(3));
    assert_eq!(length(&std::sync::Mutex::new(vec![])), None);
    assert_eq!(V(7).get(), 7); assert_eq!(first([6.,7.,8.]), 6.); assert_eq!(half(10), 5);
    assert_eq!(choose(true), 1); assert_eq!(choose(false), 2);
    assert_eq!(scale(true, 3), 0); assert_eq!(scale(false, 3), 4);
    assert_eq!(append("a".to_string(),"b"),"ab"); assert_eq!(sum([2,3].into_iter()), 5);
}
"""

TS = """export function access(row?: {v:number}) { return row?.v; }
export function nested(a?: {b?:{c:number}}) { return a?.b?.c; }
export function item(a?: number[]) { return a?.[0]; }
export function via(f: () => {x:number}|undefined) { return f()?.x; }
export function count(xs: number[]) { return xs.length; }
export const KINDS = new Set(["a","b"]);
export function length(x?: number[]) { if (x && x.length > 0) return true; return false; }
export function system(u: "SI"|"US") { return u === "SI"; }
export function guarded(row?: {value:number}) { return row === undefined ? undefined : row.value; }
export function total(xs: number[]) { let sum = 0; for (let i=0; i<xs.length; i++) sum+=xs[i]; return sum; }
export function append(a:string, b:string) { return a + b; }
export const size = (xs: number[]) => xs.length;
export function add(a:number,b:number) { return a + b; }
function init() { return Object.freeze({}); }
export const singleton = init();
export class Box { value: number; constructor(v: number) { this.value = v; } }
export function status(ok:boolean): "solved" | "failed" { return ok ? "solved" : "failed"; }
export function block(n:number) { switch(n) { case 1: { const y=10; return y; } default: return 0; } }
export function cast(n:number) { return (n as 1) + 1; }
"""
TS_TEST = """import { test } from "node:test";
import { strictEqual as eq } from "node:assert";
import * as lib from "./index.js";
test("check", () => {
    eq(lib.access(), undefined); eq(lib.access({v:5}), 5);
    eq(lib.nested(), undefined); eq(lib.nested({}), undefined); eq(lib.nested({b:{c:3}}), 3);
    eq(lib.item(), undefined); eq(lib.item([3,4]), 3);
    eq(lib.via(() => undefined), undefined); eq(lib.via(() => ({x:1})), 1);
    eq(lib.count([1,2]), 2); eq(lib.KINDS.has("a"), true); eq(lib.KINDS.has("b"), true);
    eq(lib.length(), false); eq(lib.length([]), false); eq(lib.length([1]), true);
    eq(lib.system("SI"), true); eq(lib.system("US"), false);
    eq(lib.guarded(), undefined); eq(lib.guarded({value:4}), 4);
    eq(lib.total([3,4,5]), 12); eq(lib.append("a","b"), "ab");
    eq(lib.size([3]), 1);
    eq(Object.isFrozen(lib.singleton), true); eq(new lib.Box(9).value, 9);
    eq(lib.status(false), "failed"); eq(lib.status(true), "solved");
    eq(lib.block(1), 10); eq(lib.block(3), 0); eq(lib.cast(1), 2);
});
test("math", async (t) => {
    await t.test("add", () => eq(lib.add(1,2), 3));
});
"""


def test_typed_sites_and_real_coverage(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    tables = tmp_path / "product/window/tables"
    (unit / "src/lib.rs").write_text(RUST)
    (unit / "tests").mkdir()
    (tables / "index.ts").write_text(TS)
    native = unit / "tests/check.rs"
    window = tables / "check.test.ts"
    native.write_text(RUST_TEST)
    window.write_text(TS_TEST)
    strong = commit(tmp_path)
    report = assurance.run(tmp_path, "push", base, strong)
    assert report["interruptions"] == 0
    assert report["mutants"] == report["killed"] > 0
    actual = {(r["site"].split(":")[0], int(r["site"].split(":")[1]), r["change"])
              for r in report["results"]}
    for row, change in [
        (1, "> to >="), (2, "+ to -"), (2, "- to +"), (4, "replace returned value"),
        (5, "replace returned value"), (9, "replace returned value"), (11, "replace scalar with 1"),
        (12, "extend string concatenation"), (14, "* to +"),
    ]:
        assert ("product/crates/units/src/lib.rs", row, change) in actual
    for row, change in [
        (5, "replace returned value"), (6, "replace string value"), (7, "negate guarded boolean"),
        (8, "swap literal union member"), (9, "alter null guard"), (10, "double update step"),
        (11, "extend string concatenation"), (12, "replace returned value"), (13, "+ to -"),
        (14, "omit object freeze"), (16, "replace assigned value"),
        (17, "use alternate contextual string"),
    ]:
        assert ("product/window/tables/index.ts", row, change) in actual

    native.write_text(RUST_TEST.replace('assert_eq!(sign(0), "-"); assert_eq!(sign(-1), "-");', ""))
    window.write_text(TS_TEST.replace("eq(lib.nested({}), undefined);", ""))
    _, missing = assurance.assess(tmp_path, "pull_request", base, commit(tmp_path))
    assert any("lib.rs:1 if_expression false" in f.site for f in missing)
    assert any("index.ts:2 ?. false" in f.site for f in missing)

    (unit / "src/lib.rs").write_text("\n".join(RUST.splitlines()[1:5]))
    (tables / "index.ts").write_text(TS.splitlines()[4])
    native.write_text("""use swbpipe_units::*;
#[test] fn check(){
    assert_eq!(inc(1),2);
    assert_eq!(pair(1,2).len(),2);
    let _ = total(&[1,2]);
    let _ = root(4.);
}""")
    window.write_text("""import { test } from "node:test";
import { count } from "./index.js";
test("count", () => { count([1,2]); });
""")
    report, issues = assurance.assess(tmp_path, "push", base, commit(tmp_path))
    assert report["interruptions"] == 0
    assert report["mutants"] == 7 and report["killed"] == 2
    assert len(issues) == 5 and all(f.kind == "survivor" for f in issues)
    assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=tmp_path)


def test_nested_propagation_only_counts_reached_operators(tmp_path):
    unit = tmp_path / "product/crates/units"
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    code = """pub fn parse_opt(a: Option<&str>) -> Option<usize> { Some(a?.parse::<usize>().ok()?) }
#[derive(Debug, PartialEq)]
pub enum Fault { Initial, Invalid }
impl From<std::num::ParseIntError> for Fault {
    fn from(_: std::num::ParseIntError) -> Self { Fault::Invalid }
}
pub fn parsed(a: Result<&str,Fault>) -> Result<u32,Fault> { Ok(a?.parse::<u32>()?) }
"""
    (unit / "src/lib.rs").write_text(code)
    (unit / "tests").mkdir()
    tests = unit / "tests/propagate.rs"
    cases = [
        'assert_eq!(parse_opt(None),None);assert_eq!(parsed(Err(Fault::Initial)),Err(Fault::Initial));',
        'assert_eq!(parse_opt(Some("bad")),None);assert_eq!(parsed(Ok("bad")),Err(Fault::Invalid));',
        'assert_eq!(parse_opt(Some("42")),Some(42));assert_eq!(parsed(Ok("42")),Ok(42));',
    ]
    for omitted in [0, 1, 2, None]:
        tests.write_text("use swbpipe_units::*;\n#[test] fn check(){" +
                         "".join(c for i, c in enumerate(cases) if i != omitted) + "}")
        summary, issues = assurance.assess(tmp_path, "pull_request", base, commit(tmp_path))
        assert summary["branches"] == 8
        if omitted is None:
            assert not issues
        else:
            outcome = "continue" if omitted == 2 else "propagate"
            expected = set()
            for row in (1, 7):
                src = code.splitlines()[row - 1]
                column = (src.index("?") if omitted == 0 else src.rindex("?")) + 1
                expected.add(f"product/crates/units/src/lib.rs:{row} ? column {column} {outcome}")
            if omitted == 1:
                expected.update({"product/crates/units/src/lib.rs:5 function",
                                 "product/crates/units/src/lib.rs:5 statement"})
            assert {i.site for i in issues} == expected


def test_optional_receivers_keep_evaluation_order_and_method_binding(tmp_path):
    from product.checks.assurance_source import Source

    body = """function invoke(a, arg) { return a?.b?.c?.(arg()); }
function direct(a, arg) { return a?.b.c?.(arg()); }
const waitFor = async (p) => (await p)?.a?.b;
"""
    evaluation = """import {deepStrictEqual as eq} from "node:assert";
const events=[];
const arg=()=>{events.push("argument");return 3;};
const live = {get b() {events.push("b");return {
  value: 4, get c() {events.push("c"); return function(n){events.push("call");return this.value+n;};}
};}};
for (const call of [invoke,direct]) {
  eq(call(undefined,arg),undefined);
  eq(call({b:{}},arg),undefined);
  eq(call(live,arg),7);
}
eq(events,["b","c","argument","call","b","c","argument","call"]);
eq(await waitFor(Promise.resolve(undefined)),undefined);
eq(await waitFor(Promise.resolve({})),undefined);
eq(await waitFor(Promise.resolve({a:{b:7}})),7);
"""
    sample = Source("optional.mjs", body.encode(), frozenset({1,2,3}), tmp_path / "hits", head="sample")
    sample.folder.mkdir()
    file = tmp_path / "optional.mjs"
    for code in (sample.data, sample.instrument()):
        file.write_bytes(code + evaluation.encode())
        subprocess.run(["node", file], check=True, timeout=10)
    assert assurance.coverage(sample) == [assurance.Issue("branch", "optional.mjs:1 receiver absent")]
    file.write_bytes(sample.instrument() + b"invoke({},()=>{throw Error()});")
    subprocess.run(["node", file], check=True, timeout=10)
    assert not assurance.coverage(sample)


def test_nonboolean_rhs_set_and_discriminant_mutants(tmp_path, monkeypatch):
    run = assurance.Suite.run
    observed = []

    def observe(suite, mode, **options):
        code = (suite.product / "window/tables/index.ts").read_text().splitlines()[6]
        if mode in {"clean", "control"} or " is " in code:
            observed.append((mode, code))
        return run(suite, mode, **options)

    monkeypatch.setattr(assurance.Suite, "run", observe)
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    tables = tmp_path / "product/window/tables"
    (tables / "index.ts").write_text("""export function label(s?:string) { return s || "default"; }
export function maybe(ok:boolean,f:()=>void) { ok && f(); }
export const EMPTY = new Set<string>();
export function find(ok:boolean,o:{a:number}):{a:number}|undefined {if(ok)return o;return undefined;}
type Extract = never;
export type Shape = {kind:"circle";r:number} | {kind:"square";s:number};
export function area(v:Shape) { if (v.kind === "circle") return v.r * v.r; return v.s * v.s; }
export class Holder { items:number[]; constructor(xs:number[]){this.items=xs;} }
export default Date.now();
export function steps(n:number) {let i=0; while(i<n) {i+=1;} return i;}
""")
    tests = tables / "shape.test.ts"
    control = """import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import * as lib from "./index.js";
test("guarded",()=>{
  eq(lib.label("hi"),"hi");eq(lib.label(""),"default");eq(lib.label(),"default");
  let count=0;
  lib.maybe(false,()=>count++);eq(count,0);lib.maybe(true,()=>count++);eq(count,1);
  eq(lib.EMPTY.size,0);
  eq(lib.default>0,true);
  eq(lib.steps(0),0);eq(lib.steps(5),5);
  eq(new lib.Holder([4]).items[0],4);
  const o={a:3};eq(lib.find(true,o),o);eq(lib.find(false,o),undefined);
  let reads=0;
  const circle: lib.Shape={get kind():"circle"{reads++;return "circle";},r:4};
  const square: lib.Shape={get kind():"square"{reads++;return "square";},s:3};
  const a=lib.area(circle);eq(reads,1);
  const b=lib.area(square);eq(reads,2);
  eq(a,16);eq(b,9);
});
"""
    tests.write_text(control)
    strong = assurance.run(tmp_path, "push", base, commit(tmp_path))
    assert strong["mutants"] == strong["killed"] and strong["interruptions"] == 0
    assert any(r["change"] == "seed empty set" for r in strong["results"])
    assert any(r["change"] == "replace module value" for r in strong["results"])
    assert {"double loop step", "triple loop step"} <= {r["change"] for r in strong["results"]}
    tests.write_text(control.replace("eq(a,16);eq(b,9);", "").replace("eq(lib.EMPTY.size,0);", ""))
    weak, issues = assurance.assess(tmp_path, "push", base, commit(tmp_path))
    positions = {r["change"]: r["site"] for r in weak["results"] if "discriminant" in r["change"]}
    row = (tables / "index.ts").read_text().splitlines()[6]
    assert observed[:4] == observed[4:]
    clean, unchanged, inverted, swapped = observed[:4]
    assert clean == ("clean", row)
    assert unchanged[0] == "control" and '.kind==="circle"' in unchanged[1]
    assert inverted == ("mutant", unchanged[1].replace("===", "!=="))
    assert swapped == ("mutant", unchanged[1].replace('.kind==="circle"', '.kind==="square"'))
    assert positions == {
        "invert discriminant operator": f"product/window/tables/index.ts:7:{row.index('===') + 1}",
        "replace discriminant literal": f"product/window/tables/index.ts:7:{row.index(chr(34)) + 1}",
    }
    assert set(positions.values()) <= {r["site"] for r in strong["results"] if r["outcome"] == "killed"}
    assert set(positions.values()) <= {f.site for f in issues if f.kind == "survivor"}
    assert any(r["change"] == "seed empty set" and r["outcome"] == "survivor" for r in weak["results"])


def test_fallbacks_change_the_actual_value_or_preserve_inference(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    (unit / "src/lib.rs").write_text("""pub fn find(xs:&[i32])->Option<i32> {
    if xs.is_empty() {return None;} xs.first().copied()
}
pub fn empty()->String {String::new()}
pub fn abs_sum(xs:&[i32])->i32 {xs.iter().map(|x| x.abs()).sum()}
pub fn greet(a:String,b:&str)->String { let result=a+b; result }
pub fn steps(n:i32)->i32 {let mut i=0; while i<n {i+=1;} i}
""")
    (unit / "tests").mkdir()
    (unit / "tests/values.rs").write_text("""use swbpipe_units::*;
#[test] fn check(){
    assert_eq!(find(&[]),None); assert_eq!(find(&[1]),Some(1));
    assert_eq!(empty(),""); assert_eq!(abs_sum(&[-2,3]),5);
    assert_eq!(greet("hello".into(),"!"),"hello!");
    assert_eq!(steps(0),0); assert_eq!(steps(5),5);
}""")
    result = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert result["mutants"] == result["killed"] == 9
    assert {"double loop step", "triple loop step"} <= {r["change"] for r in result["results"]}
    assert any(r["change"] == "extend string concatenation" for r in result["results"])
    assert result["interruptions"] == result["interrupted"] == 1


def test_named_reexport_is_binding_only_but_mixed_code_still_runs(tmp_path):
    from product.checks.assurance_run import Commands, Suite, export

    repo = tmp_path / "trial"
    repo.mkdir()
    seed(Path(__file__).resolve().parents[2], repo)
    unit = repo / "product/window/tables"
    (unit / "add.ts").write_text("export function add(a:number,b:number){return a+b;}")
    base = commit(repo)
    barrel = unit / "index.ts"
    barrel.write_text('export { add } from "./add.js";\n')
    (unit / "barrel.test.ts").write_text("""import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import {add} from "./index.js";
test("barrel",()=>eq(add(1,2),3));""")
    head = commit(repo)
    report = assurance.run(repo, "push", base, head)
    assert report["mode"] == "not-applicable" and report["mutants"] == 0
    product = export(repo, head, tmp_path / "build")
    suite = Suite(product, Commands(), False, {"window/tables"}, {"window/shell"})
    assert suite.run("clean") == [1]
    barrel.write_text(barrel.read_text() + "export function extra(){return 4;}\nexport default Date.now();\n")
    summary, issues = assurance.assess(repo, "pull_request", base, commit(repo))
    assert summary["coverage"]["product/window/tables/index.ts"]["lines"] == [2, 3]
    assert any(i.kind == "line" and "index.ts:2" in i.site for i in issues)


def test_nonboolean_short_circuit_needs_entry_and_bypass(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    tables = tmp_path / "product/window/tables"
    (tables / "index.ts").write_text("""export function record(ok:boolean, emit:()=>void) { ok && emit(); }
export function text(s:string) { return s || "none"; }
""")
    tests = tables / "logical.test.ts"
    for ok, text, expected in [
        ("true", '""', {"1 && false", "2 || true"}),
        ("false", '"s"', {"1 && true", "1 right entered", "2 || false", "2 right entered"}),
    ]:
        tests.write_text('import {test} from "node:test"; import {record,text} from "./index.js";\n'
                         f'test("logical",()=>{{record({ok},()=>{{}}); text({text});}});')
        report, issues = assurance.assess(tmp_path, "pull_request", base, commit(tmp_path))
        assert report["branches"] == 6
        assert {i.site for i in issues} == {"product/window/tables/index.ts:" + site for site in expected}


def test_collections_results_and_fixed_repeat_lengths(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    (unit / "src/lib.rs").write_text("""pub fn strings(xs:&[String])->Vec<String>{xs.to_vec()}
pub fn abs(x:i32)->Result<i32,&'static str>{Ok(x.abs())}
pub fn zeros()->[f64;3]{[0.0;3]}
pub fn join(mut a:String,b:&str)->String{a+=b;a}
pub fn parent(_x:i32)->Option<i32>{None}
pub fn inc(x:i32)->i32{x+1}
""")
    (unit / "tests").mkdir()
    tests = unit / "tests/check.rs"
    control = """use swbpipe_units::*;
#[test] fn check(){
    assert_eq!(zeros(), [0.,0.,0.]);
    assert_eq!(join("a".into(),"b"),"ab");
    assert_eq!(parent(7),None);
    assert!(inc(7)==8,"error: inc is wrong");
    let words=strings(&["one".into()]);
    let result=abs(-4);
    assert_eq!(words,["one"]);assert_eq!(result,Ok(4));
}"""
    tests.write_text(control)
    strong = assurance.run(tmp_path, "push", base, commit(tmp_path))
    assert strong["interruptions"] == 0 and strong["mutants"] == strong["killed"] == 7
    assert [r["change"] for r in strong["results"] if ":3:" in r["site"]] == ["replace scalar with 1.0"]
    tests.write_text(control.replace('assert_eq!(words,["one"]);assert_eq!(result,Ok(4));', "let _ = (words,result);"))
    weak, issues = assurance.assess(tmp_path, "push", base, commit(tmp_path))
    assert weak["mutants"] == 7 and weak["killed"] == 5 and weak["interruptions"] == 0
    assert {(i.kind, i.site.split(":")[1]) for i in issues} == {("survivor", "1"), ("survivor", "2")}


def test_mixed_const_use_fails_without_evidence(tmp_path):
    import pytest

    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    (unit / "src/lib.rs").write_text("pub const fn two()->i32{2}\npub const TWO:i32=two();")
    (unit / "tests").mkdir()
    (unit / "tests/check.rs").write_text(
        "use swbpipe_units::*; #[test] fn check(){assert_eq!(two(),2);assert_eq!(TWO,2);}")
    with pytest.raises(ValueError, match="runtime probe required in a const context"):
        assurance.run(tmp_path, "pull_request", base, commit(tmp_path))


def test_typed_guards_records_and_module_collections(tmp_path, monkeypatch):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    tables = tmp_path / "product/window/tables"
    (tables / "index.ts").write_text("""export function measure(__subject:string|number){
  return typeof __subject === "string" ? __subject.length : __subject;
}
export function read(row?:{value:number}){if(!row)return undefined;return row.value;}
export function get(o?:{v:number}){return o && o.v;}
export type R={ok:true,value:number}|{ok:false,error:string};
export function make(n:number):R{return {ok:true,value:n};}
export const registry=new Map<string,number>();
""")
    tests = tables / "check.test.ts"
    control = """import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import * as lib from "./index.js";
test("typed",()=>{
  eq(lib.read(),undefined);eq(lib.read({value:3}),3);
  eq(lib.get(),undefined);eq(lib.get({v:0}),0);eq(lib.get({v:7}),7);
  const r=lib.make(3);eq(r.ok,true);if(r.ok)eq(r.value,3);
  eq(lib.registry.size,0);
  let reads=0;
  const subject={get next(){reads++;return reads===1?"abc":7;}};
  const a=lib.measure(subject.next);eq(reads,1);
  const b=lib.measure(subject.next);eq(reads,2);
  eq(a,3);eq(b,7);
});"""
    run = assurance.Suite.run
    observed = []

    def observe(suite, mode, **options):
        code = (suite.product / "window/tables/index.ts").read_text().splitlines()[1]
        if mode in {"clean", "control"} or " is " in code:
            observed.append((mode, code))
        return run(suite, mode, **options)

    monkeypatch.setattr(assurance.Suite, "run", observe)
    tests.write_text(control)
    strong = assurance.run(tmp_path, "push", base, commit(tmp_path))
    assert strong["mutants"] == strong["killed"] == 6 and strong["interruptions"] == 0
    assert {r["change"] for r in strong["results"]} == {
        "invert discriminant operator", "replace discriminant literal", "force missing value",
        "bypass guarded value", "swap tagged record", "seed empty map",
    }
    tests.write_text(control.replace("eq(a,3);eq(b,7);", ""))
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert len(issues) == 2 and weak["killed"] == 4
    assert observed[:4] == observed[4:]
    clean, unchanged, inverted, swapped = observed[:4]
    assert clean[0] == "clean" and " is " not in clean[1]
    assert unchanged[0] == "control" and 'typeof __subject2==="string"' in unchanged[1]
    assert inverted == ("mutant", unchanged[1].replace("===", "!=="))
    assert swapped == ("mutant", unchanged[1].replace('"string"', '"number"'))
    line = clean[1]
    assert {i.site for i in issues if i.kind == "survivor"} == {
        f"product/window/tables/index.ts:2:{line.index(token)+1}" for token in ("===", '"string"')
    }

def test_interruptions_preserve_guarded_uses_and_inferred_record_types(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "index.ts").write_text("""export function deliver(target?: {send():void}) {
  if (target) target.send();
}
export const wrap = (point: {x:number}) => ({point});
export function use(point: {x:number}) { return wrap(point).point.x; }
""")
    trial = unit / "interrupt.test.ts"
    trial.write_text("""import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import {deliver,use} from "./index.js";
test("submit",()=>{
  let calls=0;
  deliver();
  deliver({send:()=>{calls++;}});
  eq(calls,1);
  eq(use({x:3}),3);
});""")
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert report["interruptions"] == report["interrupted"] == 2
    assert report["mutants"] == report["killed"] == 1
    trial.write_text("""import {test} from "node:test";
import {deliver,use} from "./index.js";
test("exercise without checking",()=>{
  for (const target of [undefined,{send(){}}]) {
    try { deliver(target); } catch {}
  }
  try { use({x:3}); } catch {}
});""")
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert weak["interruptions"] == 2 and weak["interrupted"] == 0
    assert sum(i.kind == "interruption-survivor" for i in issues) == 2
    assert weak["mutants"] == 1 and weak["killed"] == 0

def test_nullish_trials_detect_lost_objects_and_still_distinguish_zero_and_false(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "index.ts").write_text("""export function rows(first?:string[],second?:string[]) { return first ?? second ?? []; }
export function name(input?:string) { return input ?? ""; }
export function count(input?:number) { return input ?? 3; }
export function state(input?:boolean) { return input ?? true; }
export function tag(input?:"full"|"partial") { return input ?? "partial"; }
export function anyPresent(input?:{}) { return input ?? "missing"; }
export function preference(a?:number, b?:number) { return a ?? b ?? 2; }
""")
    trial = unit / "nullish.test.ts"
    checks = """import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import {rows,name,count,state,tag,anyPresent,preference} from "./index.js";
test("defaults",()=>{
  const a=["data"], b=["other"];
  eq(rows().length,0); eq(rows(undefined,b),b); eq(rows(a,b),a);
  eq(name("pipe"),"pipe"); eq(name(),"");
  eq(count(),3); eq(count(0),0);
  eq(state(),true); eq(state(false),false);
  eq(tag("full"),"full"); eq(tag(),"partial");
  eq(anyPresent(),"missing"); eq(anyPresent(0),0); eq(anyPresent(false),false); eq(anyPresent(""),"");
  eq(preference(),2); eq(preference(0,4),0); eq(preference(undefined,0),0);
});"""
    trial.write_text(checks)
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    selected = {(entry["site"].split(":")[-2], entry["change"]) for entry in report["results"]}
    assert {("3", "?? to ||"), ("4", "?? to ||"), ("6", "?? to ||")} <= selected
    assert sum(entry["change"] == "?? to ||" and ":7:" in entry["site"] for entry in report["results"]) == 2
    targets = [entry["site"] for entry in report["results"] if entry["change"] == "always use fallback"]
    assert len(targets) == 4 and report["mutants"] == report["killed"]
    trial.write_text(checks.replace('eq(rows(a,b),a);', 'rows(a,b);').replace('eq(count(0),0);','count(0);'))
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert weak["mutants"] == report["mutants"]
    assert {i.site for i in issues if i.kind == "survivor"} == {
        "product/window/tables/index.ts:1:71",
        next(entry["site"] for entry in report["results"] if ":3:" in entry["site"] and entry["change"] == "?? to ||"),
    }


def test_interruptions_keep_single_statement_bodies_valid_with_or_without_a_semicolon(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    path = unit / "index.ts"
    original = """type Destination = {send():void; other():void};
export function deliver(t?:Destination) {
  if(t)
    t.other();
}
export function repeat(items: Destination[]) {
  for(const t of items)
    t.other();
}
export function alternative(active:boolean,t:Destination) {
  if(active) return;
  else
    return t.other();
}
export function automatic(t:Destination,active:boolean) {
  if(active)
    t.other()
}
"""
    path.write_text(original)
    (unit / "single.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {deliver,repeat,alternative,automatic} from "./index.js";
test("invoke",()=>{
  let sent=0;
  const t={send(){sent++},other(){}};
  deliver(); deliver(t); repeat([]); repeat([t]);
  alternative(true,t); alternative(false,t); automatic(t,true); automatic(t,false);
  strictEqual(sent,4);
});""")
    base = commit(tmp_path)
    path.write_text(original.replace("t.other()", "t.send()"))
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert report["interruptions"] == report["interrupted"] == 4
    assert report["mutants"] == 0


def test_coalescing_checks_present_literals_and_keeps_the_zero_bigint_distinction(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "index.ts").write_text("""export function label(x?: string) { return x ?? ``; }
export function digits(x?: 1|2) { return x ?? 3; }
export function enabled(x?: true) { return x ?? false; }
export function positive(other: bigint, x?: 1n|2n) { return x ?? other; }
export function includeZero(other: bigint, x?: 0n|1n) { return x ?? other; }
""")
    (unit / "present.test.ts").write_text("""import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import {label,digits,enabled,positive,includeZero} from "./index.js";
test("choices",()=>{
  eq(label(),""); eq(label("one"),"one");
  eq(digits(),3); eq(digits(1),1);
  eq(enabled(),false); eq(enabled(true),true);
  eq(positive(3n),3n); eq(positive(3n,2n),2n);
  eq(includeZero(3n),3n); eq(includeZero(3n,0n),0n);
});""")
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    choices = {int(row["site"].split(":")[-2]): row["change"] for row in report["results"]
               if row["change"] in ("always use fallback", "?? to ||")}
    assert choices == {1: "always use fallback", 2: "always use fallback", 3: "always use fallback",
                       4: "always use fallback", 5: "?? to ||"}
    assert report["killed"] == report["mutants"] >= 5


def test_fallback_keeps_context_for_literals_discriminants_and_callback_parameters(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "index.ts").write_text("""export type Box = {kind:"a"} | {kind:"b"};
export function pick(ok:boolean):"full"|"partial" {
  return (ok ? "full" : undefined) ?? "partial";
}
export function box(ok:boolean, other:Box):Box {
  return (ok ? {kind:"a"} : undefined) ?? other;
}
export function fn(ok:boolean):(x:number)=>number {
  return (ok ? (x)=>x+1 : undefined) ?? ((x)=>x);
}
export function read(get:()=>Box | undefined, other:Box):Box {
  return get() ?? other;
}
""")
    checks = """import {test} from "node:test";
import {strictEqual as eq} from "node:assert";
import {pick,box,fn,read} from "./index.js";
test("choice",()=>{
  eq(pick(true),"full"); eq(pick(false),"partial");
  eq(box(true,{kind:"b"}).kind,"a"); eq(box(false,{kind:"b"}).kind,"b");
  eq(fn(true)(2),3); eq(fn(false)(2),2);
  let calls=0;
  eq(read(()=>{calls++;return {kind:"a"};},{kind:"b"}).kind,"a");
  eq(read(()=>undefined,{kind:"b"}).kind,"b");
  eq(calls,1);
});"""
    test = unit / "context.test.ts"
    test.write_text(checks)
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert sum(row["change"] == "always use fallback" for row in report["results"]) == 4
    test.write_text(checks.replace('eq(read(()=>{calls++;return {kind:"a"};},{kind:"b"}).kind,"a");',
                                   'read(()=>{calls++;return {kind:"a"};},{kind:"b"});'))
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert [(i.kind, i.site) for i in issues] == [("survivor", "product/window/tables/index.ts:12:16")]
    assert weak["mutants"] == report["mutants"] == weak["killed"] + 1


def test_interrupting_null_does_not_narrow_the_callers_variable_to_never(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    source = unit / "index.ts"
    example = """export const empty = () => null;
export function use() {
  let current = empty();
  current = null;
  return current;
}
"""
    source.write_text(example.replace("() => null", "(): null => null"))
    (unit / "empty.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {use} from "./index.js";
test("empty",()=>strictEqual(use(),null));
""")
    caller = commit(tmp_path)
    source.write_text(example)
    head = commit(tmp_path)
    report = assurance.run(tmp_path, "local", caller, head)
    assert report["interruptions"] == report["interrupted"] == 1
    # Why: Assigning null twice leaves a surviving ordinary edit when the caller also changes.
    both, issues = assurance.assess(tmp_path, "local", base, head)
    assert both["interruptions"] == both["interrupted"] >= 1
    assert [(i.kind, i.site) for i in issues] == [("survivor", "product/window/tables/index.ts:4:11")]


def test_falsy_free_objects_and_literal_defaults_exercise_the_fallback(tmp_path):
    base = seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "index.ts").write_text("""type Tagged = {a:number} & {b:string};
export function obj(a?:object,b?:object) { return a ?? b ?? {}; }
export function pair(a?:Tagged,b?:Tagged) { return a ?? b ?? {a:0,b:""}; }
export function enabled(x?:boolean) { return x ?? false; }
export function name(input?:string) { return input ?? (""); }
export function code(x?:`id-${string}`) { return x ?? "missing"; }
""")
    (unit / "object.test.ts").write_text("""import {test} from "node:test";
import {strictEqual as eq, deepStrictEqual} from "node:assert";
import {obj,pair,enabled,name,code} from "./index.js";
test("defaults",()=>{
  const a={a:1,b:"x"}, b={a:2,b:"y"};
  eq(obj(a,b),a); eq(obj(undefined,b),b); deepStrictEqual(obj(),{});
  eq(pair(a,b),a); eq(pair(undefined,b),b); deepStrictEqual(pair(),{a:0,b:""});
  eq(enabled(),false); eq(enabled(true),true); eq(enabled(false),false);
  eq(name(),""); eq(name("abc"),"abc");
  eq(code(),"missing"); eq(code("id-7"),"id-7");
});""")
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert sum(row["change"] == "always use fallback" for row in report["results"]) == 7
    assert report["mutants"] == report["killed"]


def test_an_import_only_change_must_exercise_the_named_bindings(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("first", "replacement"):
        (unit / f"{name}.ts").write_text("""export type Detail = { id: string; render(): string };
export function size(): number { return 17; }
export function remember(values: string[]): void { values.push("saved"); }
export function rows(): string[] { return ["north"]; }
export function inspect(): Detail { return {id:"valve", render:()=>"valve"}; }
""")
    source = unit / "index.ts"
    original = """import {size as untouched} from "./first.js";
import {
  size as measure, remember, rows, inspect, type Detail
} from "./first.js";
export function view() {
  const seen: string[] = [];
  remember(seen);
  const part: Detail = inspect();
  return [untouched(), measure(), seen, rows(), part.id];
}
"""
    source.write_text(original)
    trial = unit / "bindings.test.ts"
    trial.write_text("""import {test} from "node:test";
import {deepStrictEqual} from "node:assert";
import {view} from "./index.js";
test("values",()=>deepStrictEqual(view(), [17,17,["saved"],["north"],"valve"]));
""")
    base = commit(tmp_path)
    source.write_text(original.replace('} from "./first.js";\nexport', '} from "./replacement.js";\nexport'))
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert report["mutants"] == report["killed"] == 3
    assert report["interruptions"] == report["interrupted"] == 1
    assert len({row["site"] for row in report["results"]}) == 4
    trial.write_text("""import {test} from "node:test";
import {view} from "./index.js";
test("nothing checked",()=>{ try { view(); } catch {} });
""")
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert weak["killed"] == weak["interrupted"] == 0
    assert sorted(issue.kind for issue in issues) == ["interruption-survivor", "survivor", "survivor", "survivor"]


def test_a_different_import_cannot_supply_evidence_for_an_unhandled_site(tmp_path):
    import pytest
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("one", "two"):
        (unit / f"{name}.ts").write_text("export function get():number { return 1; }\n")
    source = unit / "index.ts"
    source.write_text('import {get} from "./one.js";\nexport function value() { return get(); }\n')
    (unit / "binding.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {value} from "./index.js";
test("reading",()=>strictEqual(value(),1));
""")
    base = commit(tmp_path)
    for other in ('import "./one.js";', 'get();'):
        source.write_text(f'import {{get}} from "./two.js"; {other}\nexport function value() {{ return get(); }}\n')
        with pytest.raises(ValueError, match="index.ts: no applicable mutation evidence"):
            assurance.run(tmp_path, "local", base, commit(tmp_path))


def test_an_early_read_does_not_earn_detection_by_failing_module_initialization(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("export function get(): number { return 1; }\n")
    source = unit / "index.ts"
    original = """function early() { return get(); }
export const loaded = early() >= 0;
export const actual = early();
import {get} from "./original.js";
"""
    source.write_text(original)
    test = unit / "early.test.ts"
    test.write_text("""import {test} from "node:test";
test("loads only",async()=>{await import("./index.js");});
""")
    base = commit(tmp_path)
    source.write_text(original.replace("original.js", "next.js"))
    weak, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert weak["mutants"] == 1 and weak["killed"] == weak["interruptions"] == 0
    assert [(i.kind, i.site) for i in issues] == [("survivor", "product/window/tables/index.ts:4:9")]
    test.write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
test("checked value",async()=>strictEqual((await import("./index.js")).actual,1));
""")
    strong = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert strong["killed"] == strong["mutants"] == 1


def test_imported_singleton_returns_are_execution_evidence_only(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("""export function part(): "valve" { return "valve"; }
export function enabled(): true { return true; }
export function absent(): null { return null; }
export function missing(): undefined { return undefined; }
""")
    source = unit / "index.ts"
    original = """import {part, enabled, absent, missing} from "./original.js";
export function details() { return [part(), enabled(), absent(), missing()]; }
"""
    source.write_text(original)
    (unit / "fixed.test.ts").write_text("""import {test} from "node:test";
import {deepStrictEqual} from "node:assert";
import {details} from "./index.js";
test("fixed",()=>deepStrictEqual(details(),["valve",true,null,undefined]));
""")
    base = commit(tmp_path)
    source.write_text(original.replace("original.js", "next.js"))
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert report["interruptions"] == report["interrupted"] == 4
    assert report["mutants"] == 0


def test_a_forwarding_import_that_changes_observed_identity_cannot_establish_detection(tmp_path):
    import pytest
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "original.ts").write_text("export function get(): number { return 1; }\n")
    (unit / "next.ts").write_text('export {get} from "./original.js";\n')
    source = unit / "index.ts"
    original = """import {get} from "./original.js";
export function exposed() { return get; }
"""
    source.write_text(original)
    (unit / "identity.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {get} from "./original.js";
import {exposed} from "./index.js";
test("identity",()=>strictEqual(exposed(),get));
""")
    base = commit(tmp_path)
    source.write_text(original.replace("original.js", "next.js"))
    with pytest.raises(ValueError, match="node control test failed"):
        assurance.assess(tmp_path, "local", base, commit(tmp_path))
