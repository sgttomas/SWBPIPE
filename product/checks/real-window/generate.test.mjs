import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {createHash} from "node:crypto";
import {checkGeneratedModel,checkGenerateEnvelope,verifyGenerateWindow} from "./generate.mjs";
import {report,registers} from "./report.mjs";

const read=name=>JSON.parse(readFileSync(new URL(name,import.meta.url)));
const file="steps/DEL-05-04/generate.json";
const {setup,steps}=read(file);

test("a refusal leaves the opening values and state intact, including all notes",()=>{
  const source={author:"person",pending:false,origin:{kind:"entered"}};
  const project={kind:"project",id:"project",fields:{},source};
  const records=[];
  for (const {arguments:{target,position,values,field,note}} of setup) {
    if (position!==undefined) records.push({kind:["material","section","node","node","pipe"][position],
      id:target,source,fields:{}});
    const {fields}=records.find(row=>row.id===target);
    for(const [key,value] of Object.entries(values??{})) fields[key]={entered:{value,source}};
    if (field) fields[field].entered.source={...source,note};
  }
  const document={schema_version:"1.0.0",project,records};
  const keys=new Set();
  JSON.stringify(document,(key,value)=>{keys.add(key);return value;});
  const state=createHash("sha256").update(JSON.stringify(document,[...keys].sort())).digest("hex");
  const view={state,revision:2};
  checkGeneratedModel("unchanged",{...view,document});
  delete records[4].fields.offset_x.entered.source.note;
  assert.throws(()=>checkGeneratedModel("unchanged",{...view,document}),/unchanged document/);
  const same={before:view,after:view,visible:view};
  checkGenerateEnvelope("unchanged",same,2);
  for (const key of ["before","after","visible"]) {
    const wrong={...same,[key]:{...view,state:"0".repeat(64)}};
    assert.throws(()=>checkGenerateEnvelope("unchanged",wrong,2),new RegExp("unchanged "+key));
  }
  assert.throws(()=>verifyGenerateWindow({window:"product",launches:[],steps:[]}),/generate launch/);
});

test("generation supplies only its own observations and leaves repeat open",()=>{
  const options={...registers(),prd:readFileSync(new URL("../../../docs/PRD.md",import.meta.url),"utf8"),
    coverage:read("./coverage.json").items};
  const samples=steps.filter(s=>s.items.length).map(s=>{
    const label=s.read.list?"Window "+s.read.list:s.read;
    const value=s.read.list?JSON.stringify(s.expect):s.expect;
    return {...s,file,piece:"DEL-05-04",status:"passed",falsified:"failed",
      observed:[{label,value,expected:value,falsified:"failed"}]};
  });
  function gaps(rows,item) {
    const window="purpose-built";
    const result=report({...options,window,results:{window,steps:rows}});
    return result.unproved.find(r=>r.id==="REQ-092").missing.find(g=>g.item===item).missingParts;
  }
  assert.deepEqual(gaps(samples,"SOW-028"),["repeat joined by panel","repeat joined by tool",
    "repeat apart by panel","repeat apart by tool"]);
  const outstanding=gaps(samples,"SOW-032");
  for (const actor of ["panel","tool"]) for (const phase of ["connections after","undo","redo"]) {
    const part=phase+" generate by "+actor;
    assert.ok(samples.some(s=>s.items.some(i=>i.item==="SOW-032"&&i.part===part)));
    assert.ok(!outstanding.includes(part));
    for(const mode of ["joined","apart"])assert.ok(outstanding.includes(phase+" repeat "+mode+" by "+actor));
  }
  for(const sample of samples){
    const rest=samples.filter(row=>row!==sample);
    const bad=structuredClone(sample);
    bad.observed[0].value="wrong";
    for(const {item,part} of sample.items){
      assert.ok(!gaps(samples,item).includes(part),part);
      assert.ok(gaps(rest,item).includes(part),part);
      assert.ok(gaps([...rest,bad],item).includes(part),part);
    }
  }
});
