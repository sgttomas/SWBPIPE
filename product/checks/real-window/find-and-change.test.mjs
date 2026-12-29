import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {checkFindModel,verifyFindWindow} from "./find-and-change.mjs";

test("other block edits do not demonstrate find and change",()=>{
  const file="steps/DEL-05-04/renumber.json";
  assert.throws(()=>verifyFindWindow({window:"product",launches:[{file}],steps:[]}),/find-kept\.json/);
});

test("an unchanged file retains raw attributes, individual notes, pending marks and attachment points",()=>{
  const document=JSON.parse(readFileSync(new URL("../../app/tests/fixtures/block-edits.json",import.meta.url)));
  const points=[],connections=[];
  for (const {id,kind,fields} of document.records) {
    const value=k=>fields[k]?.entered.value;
    if (kind==="node") points.push({id,metres:["x","y","z"].map(k=>value(k).value)});
    if (value("node")) connections.push({id,kind,nodes:{node:value("node")}});
    if (value("from_node")) connections.push({id,kind,nodes:{from_node:value("from_node"),to_node:value("to_node")}});
  }
  const opened={document,revision:2,geometry:{revision:2,points,connections,ends:[]},
    state:"419084a5f4797142e29c522bb67250d2e5cffe903b8039cf8528d687ee88e409"};
  checkFindModel("opened",opened,2);
  for(const [id,change] of [
    ["leg",r=>r.kept[0].bytes.shift()],
    ["gate",r=>r.fields.name.entered.source.pending=false],
    ["stop",r=>r.fields.node.entered.value="far"],
    ["leg",r=>delete r.fields.name.entered.source.note],
    ["outside",r=>r.fields.force_y.entered.value.unit="N"],
  ]) {
    const bad=structuredClone(opened);
    change(bad.document.records.find(r=>r.id===id));
    assert.throws(()=>checkFindModel("opened",bad,2),/opened document/);
  }
  assert.throws(()=>checkFindModel("opened",{...opened,state:"0".repeat(64)},2),/opened state/);
  connections.find(r=>r.id==="gate").nodes.from_node="end";
  assert.throws(()=>checkFindModel("opened",opened,2),/opened geometry/);
});
