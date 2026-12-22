import {test} from "node:test";
import assert from "node:assert/strict";
import {label,rowName,sameRecord,sourceText} from "./tableState.js";
import {row,source} from "./trial.js";

test("record numbers remain distinct from identities and origins from confirmation",()=>{
  const node = row("node","n",{number:{entered:{source,value:"15"}},name:{entered:{source,value:"Outlet"}}});
  assert.equal(rowName(node),"15 · Outlet");
  assert.ok(sameRecord(node,{kind:"node",id:"n"}));
  assert.ok(!sameRecord(node,{kind:"end",id:"n"}));
  assert.equal(label("force_x"),"Force X");
  assert.equal(sourceText({author:"assistant",origin:{kind:"proposed",proposal:"A"},
    pending:false,confirmation:{by:"person",change:"C"}}),"Proposed · assistant · A · Confirmed by person");
});
