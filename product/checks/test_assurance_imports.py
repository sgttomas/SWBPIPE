"""Exercise changes to TypeScript imports through the regular compiler and Node test runner."""
from pathlib import Path

import pytest

from product.checks import assurance, changeset, policy, structure
from product.checks.test_assurance_trials import commit, seed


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


@pytest.mark.parametrize("other", [
    'outside, {get}',
    '{scale, get}',
    '{generic, get}',
    '{indexed, get}',
    '{\n  generic,\n  get\n}',
])
def test_an_unsupported_binding_cannot_hide_beside_a_checked_function(tmp_path, other):
    root = Path(__file__).resolve().parents[2]
    seed(root, tmp_path)
    record = tmp_path / structure.RECORD
    record.write_text(record.read_text().replace("`product/window/tables/` | planned",
                                                  "`product/window/tables/` | built"))
    (tmp_path / policy.MAP).write_bytes((root / policy.MAP).read_bytes())
    unit = tmp_path / "product/window/tables"
    sources = unit / "src"
    sources.mkdir(exist_ok=True)
    for name in ("original", "next"):
        (sources / f"{name}.ts").write_text("""export default function outside(): number { return 8; }
export const scale = 77;
export function generic<T>(v:T):T { return v; }
export const indexed = (()=>1) as unknown as {():number; [key:string]:number};
export function get(): number { return 1; }
""")
    source = sources / "widget.ts"
    code = 'import ' + other + ' from "./original.js";\nexport function value() { return get(); }\n'
    source.write_text(code)
    (sources / "widget.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {value} from "./widget.js";
test("only the ordinary function",()=>strictEqual(value(),1));
""")
    base = commit(tmp_path)
    source.write_text(code.replace("original.js", "next.js"))
    head = commit(tmp_path)
    raw = changeset.between(tmp_path, base, head)
    assert policy.evaluate(tmp_path, base, head, raw, target=base)["ordinary_candidate"] == {
        "module": "MOD-24", "implementation": ["product/window/tables/src/widget.ts"], "new_tests": []}
    summary, _ = assurance.assess(tmp_path, "pull_request", base, head)
    assert summary["ordinary_review_gate"] is None
    with pytest.raises(ValueError, match="widget.ts: no applicable mutation evidence"):
        assurance.run(tmp_path, "local", base, head)


def test_a_function_import_with_a_merged_type_or_namespace_keeps_its_type_meaning(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("""export type Foo = {x:number};
export function Foo():number { return 7; }
export function Box():number { return 3; }
export namespace Box { export type Cell = {y:number}; }
""")
    source = unit / "index.ts"
    code = """import {Foo as Name, Box} from "./original.js";
export function use(left:Name, right:Box.Cell) { return Name()+left.x+Box()+right.y; }
"""
    source.write_text(code)
    (unit / "names.test.ts").write_text("""import {test} from "node:test";
import {strictEqual} from "node:assert";
import {use} from "./index.js";
test("merged names",()=>strictEqual(use({x:4},{y:6}),20));
""")
    base = commit(tmp_path)
    source.write_text(code.replace("original.js", "next.js"))
    result = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert result["killed"] == result["mutants"] == 2


def test_imported_private_constructible_symbol_and_enum_results_cannot_be_plain_objects(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("""class Box<T> {private mark=1; constructor(readonly item:T) {} }
class Modern<T> {#key=1; constructor(readonly item:T) {} }
export function make(): Box<number> { return new Box(3); }
export function modern(): Modern<number> { return new Modern(4); }
export function ctor(): {new(): {x:number};id:number} {return class {x=5;static id=6;};}
export const SYM = Symbol("id");
export function symbolResult(): {[SYM]:number;id:number} { return {[SYM]:12,id:8}; }
export enum Mode {Fast="fast",Slow="slow"}
export function mode(): Mode {return Mode.Slow;}
""")
    source = unit / "index.ts"
    code = """import {make, modern, ctor, symbolResult, mode} from "./original.js";
export function collect() {return [make().item,modern().item,ctor().id,symbolResult().id,mode()];}
"""
    source.write_text(code)
    (unit / "forms.test.ts").write_text("""import {test} from "node:test";
import {deepStrictEqual} from "node:assert";
import {collect} from "./index.js";
test("return types",()=>deepStrictEqual(collect(),[3,4,6,8,"slow"]));
""")
    base = commit(tmp_path)
    source.write_text(code.replace("original.js", "next.js"))
    report = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert report["interruptions"] == report["interrupted"] == 5
    assert report["mutants"] == 0


def test_a_mapped_symbol_is_not_a_literal_key_and_a_fixed_record_has_no_other_value(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    (unit / "keys.ts").write_text('export const SYM = Symbol("id");\n')
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("""import {SYM} from "./keys.js";
export function mapped(): Record<typeof SYM,number> { return {[SYM]:4}; }
export function fixed(): {ok:true} { return {ok:true}; }
export function literal(): Record<"__@label"|"__#17",number> {return {"__@label":8,"__#17":6};}
""")
    source = unit / "index.ts"
    code = """import {SYM} from "./keys.js";
import {mapped,fixed,literal} from "./original.js";
export function read() {return [mapped()[SYM], fixed().ok, literal()["__@label"]];}
"""
    source.write_text(code)
    (unit / "keys.test.ts").write_text("""import {test} from "node:test";
import {deepStrictEqual} from "node:assert";
import {read} from "./index.js";
test("keys",()=>deepStrictEqual(read(),[4,true,8]));
""")
    base = commit(tmp_path)
    source.write_text(code.replace("original.js", "next.js"))
    result = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert result["mutants"] == result["killed"] == 1
    assert result["interruptions"] == result["interrupted"] == 2
    assert [(row["site"].split(":")[-1], row["outcome"]) for row in result["results"]] == [
        ("9", "interrupted"), ("16", "interrupted"), ("22", "killed")]


def test_boolean_union_replacements_must_belong_to_the_declared_type(tmp_path):
    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/window/tables"
    for name in ("original", "next"):
        (unit / f"{name}.ts").write_text("""export function check():true | {x:number} {return {x:7};}
export function status():true | "ok" {return "ok";}
export function nested():{a:true | {x:number}; n:number} {return {a:{x:3},n:9};}
export function other():false | {x:number} {return {x:12};}
export function tagged():Record<typeof Symbol.toStringTag,string> {return {[Symbol.toStringTag]:"box"};}
""")
    source = unit / "index.ts"
    code = """import {check,status,nested,other,tagged} from "./original.js";
export function read() {return [check(),status(),nested(),other(),tagged()[Symbol.toStringTag]];}
"""
    source.write_text(code)
    (unit / "union.test.ts").write_text("""import {test} from "node:test";
import {deepStrictEqual} from "node:assert";
import {read} from "./index.js";
test("union",()=>deepStrictEqual(read(),[{x:7},"ok",{a:{x:3},n:9},{x:12},"box"]));
""")
    base = commit(tmp_path)
    source.write_text(code.replace("original.js", "next.js"))
    result = assurance.run(tmp_path, "local", base, commit(tmp_path))
    assert result["killed"] == result["mutants"] == 4
    assert result["interrupted"] == result["interruptions"] == 1
