import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {checkMirrorModel,verifyJoinedMirrorWindow} from "./joined-mirror.mjs";

test("a different block edit cannot supply the joined mirror",()=>{
  const file="steps/DEL-05-04/copy-mirror.json";
  assert.throws(()=>verifyJoinedMirrorWindow({window:"product",launches:[{file}],steps:[]}),/joined mirror launch/);
});

function fixture(revision,writer) {
  const {setup}=JSON.parse(readFileSync(new URL("./steps/DEL-05-04/component-copy.json",import.meta.url)));
  const source={author:"person",pending:false,origin:{kind:"entered"}};
  const project={kind:"project",id:"project",fields:{},source};
  const records=setup.map(({arguments:{target:id,values,record}})=>{
    const fields=Object.fromEntries(Object.entries(values).map(([key,value])=>[key,{entered:{value,source}}]));
    return {kind:record ?? "node",id,fields,source};
  });
  if (writer) {
    const credit=writer==="person"?source:{author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
    function copy(position,id) {
      const row=structuredClone(records[position]);
      row.id=id;
      row.source=credit;
      for (const field of Object.values(row.fields)) field.entered.source=credit;
      records.push(row);
      return row.fields;
    }
    const node=copy(1,"new-end");
    node.x.entered.value.value=2-node.x.entered.value.value;
    const body=copy(3,"copy");
    body.from_node.entered.value="b";
    body.to_node.entered.value="new-end";
    body.centre_of_gravity_x.entered.value.value*=-1;
  }
  const document={schema_version:"1.0.0",project,records};
  const keys=new Set();
  JSON.stringify(document,(key,value)=>{keys.add(key);return value;});
  const state=createHash("sha256").update(JSON.stringify(document,[...keys].sort())).digest("hex");
  const points=records.filter(r=>r.kind==="node").map(({id,fields})=>({id,metres:[fields.x.entered.value.value,0,0]}));
  const connections=records.filter(r=>r.kind==="reducer").map(({kind,id,fields})=>({kind,id,nodes:{
    from_node:fields.from_node.entered.value,to_node:fields.to_node.entered.value,
  }}));
  return {document,state,revision,geometry:{points,connections,ends:[],revision}};
}

test("a joined mirror uses one chosen joint and a distinct coincident endpoint across both histories",()=>{
  for (const [id,rev,writer] of [
    ["before",2],["panel-count",3,"person"],["after-panel-undo",4],["panel-restored-count",5,"person"],
    ["before-engine",6],["engine-count",7,"assistant"],["after-engine-undo",8],["redo-count",9,"assistant"],
  ]) {
    const sample=fixture(rev,writer);
    checkMirrorModel(id,sample);
    assert.throws(()=>checkMirrorModel(id,{...sample,state:"0".repeat(64)}),new RegExp(id+" state"));
    const wrong=structuredClone(sample);
    wrong.geometry.connections[0].nodes.to_node="spare";
    assert.throws(()=>checkMirrorModel(id,wrong),new RegExp(id+" geometry"));
    if (writer) {
      for (const alter of [
        r=>r.from_node.entered.value="spare",
        r=>r.to_node.entered.value="a",
        r=>r.eccentric_offset_y.entered.value.value=-0.125,
        r=>r.component_weight.entered.value.unit="lb",
        r=>r.centre_of_gravity_x.entered.source={...r.centre_of_gravity_x.entered.source,pending:writer==="person"},
      ]) {
        const bad=structuredClone(sample);
        alter(bad.document.records[5].fields);
        assert.throws(()=>checkMirrorModel(id,bad),new RegExp(id+" document"));
      }
    }
  }
});
