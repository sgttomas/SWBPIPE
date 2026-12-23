import {test} from "node:test";
import assert from "node:assert/strict";
import {fieldEdit, fieldType, routes} from "./modelTableAdapter.js";
import {row} from "./trial.js";

test("catalogue determines the command and whether it takes a record kind",()=>{
  const offered = new Map<string,{operation?:object}>([
    ["rename",{operation:{action:"enter",record:"node",fields:["name"]}}],
    ["revise",{operation:{action:"modify",records:{node:["name","x"],valve:["number"]}}}],
    ["label",{operation:{action:"enter",record:"support",fields:["name"]}}],
    ["other",{operation:{action:"create",record:"node"}}],
  ]);
  const table = routes(offered,"node").fields;
  assert.deepEqual([...table.keys()],["name","x"]);
  assert.equal(table.get("name")!.command,"revise");
  const value = 'a "quoted" name';
  assert.deepEqual(JSON.parse(fieldEdit(row("node","n"),"name",table.get("name")!,value,"")),
    {record:"node",target:"n",values:{name:value}});
  assert.deepEqual(JSON.parse(fieldEdit(row("support","s"),"name",routes(offered,"support").fields.get("name")!,value,"")),
    {target:"s",values:{name:value}});
  assert.equal(routes(offered,"section").fields.size,0);
});

for (const kind of ["point_load","distributed_load"]) test(`an ordinary ${kind} can be marked as a weight`,()=>{
  const load = row(kind,"pull");
  assert.deepEqual(fieldType(load,"is_weight"),{type:"switch"});
  const offered = new Map([["update_load",{operation:{action:"modify",records:{[kind]:["is_weight"]}}}]]);
  const route = routes(offered,kind).fields.get("is_weight")!;
  for (const [entry,value] of [["true",true],["false",false]] as const) {
    assert.deepEqual(JSON.parse(fieldEdit(load,"is_weight",route,entry,"")),{target:"pull",record:kind,values:{is_weight:value}});
  }
});
