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
