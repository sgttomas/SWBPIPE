import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {report,registers} from "./report.mjs";
import {verifyTranslatedCopyWindow} from "./translated-copy.mjs";

const read=name=>JSON.parse(readFileSync(new URL(name,import.meta.url)));
const options={...registers(),prd:readFileSync(new URL("../../../docs/PRD.md",import.meta.url),"utf8"),
  coverage:read("./coverage.json").items};
function samples(name) {
  const file="steps/DEL-05-04/"+name+".json";
  return read(file).steps.filter(s=>s.items.length).map(s=>{
    const label=s.read.list?"Window "+s.read.list:s.read;
    const value=s.read.list?JSON.stringify(s.expect):s.expect;
    return {...s,file,piece:"DEL-05-04",status:"passed",falsified:"failed",
      observed:[{label,value,expected:value,falsified:"failed"}]};
  });
}
const neighbours=["renumber","generate","repeat-joined","repeat-apart","component-copy","copy-mirror",
  "rotate-split","find-kept","find-quantity","find-refusal","find-refusal-tool"].flatMap(samples);
const copy=samples("translated-copy");
function gaps(rows) {
  const window="purpose-built";
  const result=report({...options,window,results:{window,steps:[...neighbours,...rows]}});
  assert.deepEqual(result.coverageProblems,[]);
  const gap=result.unproved.find(r=>r.id==="REQ-092")?.missing.find(g=>g.item==="SOW-032");
  return gap?.missingParts??(gap?[gap.reason]:[]);
}

test("neither the mirrored copy nor the earlier translation can supply the required history",()=>{
  const clauses=["panel","tool"].flatMap(actor=>[
    ["undo copy by "+actor,actor+"-undo",actor+"-undo-history"],
    ["redo copy by "+actor,actor+"-redo",actor+"-redo-history"],
    ["connections after copy by "+actor,actor+"-history"],
  ]);
  assert.deepEqual(gaps([]),clauses.map(([part])=>part));
  assert.deepEqual(gaps(copy),[]);
  assert.deepEqual(copy.flatMap(s=>s.items).map(i=>i.item),Array(10).fill("SOW-032"));
  for(const [part,...ids] of clauses){
    const rows=copy.filter(s=>s.items.some(i=>i.part===part));
    assert.deepEqual(rows.map(s=>s.id),ids);
    for(const row of rows){
      const rest=copy.filter(s=>s!==row);
      assert.deepEqual(gaps(rest),[part]);
      const wrong=structuredClone(row);
      wrong.observed[0].value="wrong";
      assert.deepEqual(gaps([...rest,wrong]),[part]);
      const other=copy.find(s=>s.id===row.id.replace(/^panel|^tool/,id=>id==="panel"?"tool":"panel"));
      assert.ok(other);
      assert.deepEqual(gaps([...rest,other]),[part]);
    }
  }
  const launches=["copy-mirror","component-copy"].map(name=>({file:"steps/DEL-05-04/"+name+".json"}));
  assert.throws(()=>verifyTranslatedCopyWindow({window:"product",steps:copy,launches}),/translated copy launch/);
});
