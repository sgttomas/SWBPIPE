import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {checkMovementModel,verifyRotateSplitWindow} from "./rotate-split.mjs";

test("the joined mirror cannot stand in for rotation or split",()=>{
  const file="steps/DEL-05-04/component-copy.json";
  assert.throws(()=>verifyRotateSplitWindow({window:"product",launches:[{file}],steps:[]}),/rotation and split launch/);
});

function fixture(revision,edit,actor) {
  const {setup}=JSON.parse(readFileSync(new URL("./steps/DEL-05-04/rotate-split.json",import.meta.url)));
  const person={author:"person",origin:{kind:"entered"},pending:false};
  const source=actor==="panel"?person:{author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
  const project={kind:"project",id:"project",fields:{},source:person};
  const kinds=["material","section","node","node","node","pipe","reducer","node","node","pipe","pipe"];
  const records=setup.map(({arguments:{target:id,position,values}})=>{
    const fields=Object.fromEntries(Object.entries(values).map(([k,value])=>[k,{entered:{value,source:person}}]));
    return {kind:kinds[position],id,source:person,fields};
  });
  const at=id=>records.find(r=>r.id===id);
  function write(row,key,value) {
    row.fields[key]={entered:{value,source}};
  }
  const metres=value=>({value,unit:"m"});
  if (edit==="rotate") {
    const pivot=at("a").fields.x.entered.value.value;
    for (const id of ["b","c"]) {
      const x=at(id).fields.x.entered.value.value;
      write(at(id),"x",metres(pivot));
      write(at(id),"y",metres(x-pivot));
    }
    for (const name of ["centre_of_gravity","eccentric_offset"]) {
      const body=at("body");
      const x=body.fields[name+"_x"].entered.value.value;
      const y=body.fields[name+"_y"].entered.value.value;
      const c=Math.cos(Math.PI/2);
      write(body,name+"_x",metres(x*c-y));
      write(body,name+"_y",metres(y*c+x));
    }
  } else if (edit==="split") {
    const tail={...structuredClone(at("run")),source,id:"tail"};
    const join={kind:"node",id:"join",source,fields:{}};
    for (const key of ["x","y","z"]) {
      const coord=id=>at(id).fields[key].entered.value.value;
      write(join,key,metres((3*coord("a")+coord("b"))/4));
    }
    write(at("run"),"to_node","join");
    write(tail,"from_node","join");
    records.push(join,tail);
  }
  const points=[],connections=[];
  for (const {kind,id,fields} of records) {
    if (kind==="node") points.push({id,metres:["x","y","z"].map(k=>fields[k].entered.value.value)});
    if (fields.from_node) connections.push({kind,id,nodes:{
      from_node:fields.from_node.entered.value,to_node:fields.to_node.entered.value,
    }});
  }
  const document={schema_version:"1.0.0",project,records};
  const keys=new Set();
  JSON.stringify(document,(k,v)=>{keys.add(k);return v;});
  const state=createHash("sha256").update(JSON.stringify(document,[...keys].sort())).digest("hex");
  return {document,state,revision,geometry:{revision,points,connections,ends:[]}};
}

test("each movement preserves both neighbouring joints, the split junction and the exact sources",()=>{
  for (const [revision,edit,actor] of [[2], [3,"rotate","panel"], [9,"rotate","tool"], [11,"split","panel"], [17,"split","tool"]]) {
    const sample=fixture(revision,edit,actor);
    const check=value=>checkMovementModel(value,revision,edit,actor);
    check(sample);
    assert.throws(()=>check({...sample,state:"0".repeat(64)}),/state at/);
    for (const id of ["feed","drain","body","run",...(edit==="split"?["tail"]:[])]) {
      const wrong=structuredClone(sample);
      wrong.geometry.connections.find(c=>c.id===id).nodes.from_node="down";
      assert.throws(()=>check(wrong),/connections at/);
    }
    const bad=structuredClone(sample);
    if (edit==="rotate") bad.document.records[6].fields.centre_of_gravity_y.entered.value.value=1;
    else if (edit==="split") bad.document.records[12].fields.to_node.entered.source.pending=true;
    else bad.document.records.pop();
    assert.throws(()=>check(bad),/document at/);
  }
});
