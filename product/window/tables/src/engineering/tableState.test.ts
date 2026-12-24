import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {fieldLabel,label,rowName,sameRecord,sourceText} from "./tableState.js";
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

test("a pressure is called gauge exactly where the model's definition says so",()=>{
  // Why: The generated types reach the staged window workspace. The Rust catalogue does not.
  const types = readFileSync(new URL("../../../../../app/generated/model/model.d.ts",import.meta.url),"utf8");
  const gauge: string[] = [];
  let checked = 0;
  for (const [,kind,declaration] of types.matchAll(/^export type Record_(\w+) = (.*)$/gm)) {
    for (const [,field,type] of declaration.matchAll(/readonly (\w+)\?: Field_(\w+)/g)) {
      const stated = type==="gauge_pressure";
      assert.equal(fieldLabel(kind,field),stated ? "Gauge pressure" : label(field),kind+"."+field);
      if (stated) gauge.push(kind+"."+field);
      checked++;
    }
  }
  assert.ok(checked>1000);
  assert.deepEqual(gauge.sort(),["operating_values.pressure","pressure_load.pressure","test_values.pressure"]);
});
