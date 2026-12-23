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
  const catalogue = new URL("../../../../../crates/model-records/schemas/records.json",import.meta.url);
  const {types,groups,records} = JSON.parse(readFileSync(catalogue,"utf8")) as {
    types:Record<string,{basis?:string}>; groups:Record<string,Record<string,string>>;
    records:Record<string,{groups:string[];fields:Record<string,string>}>;
  };
  const gauge: string[] = [];
  for (const [kind,record] of Object.entries(records)) {
    const fields = Object.assign({},...record.groups.map(name=>groups[name]),record.fields) as Record<string,string>;
    for (const [field,type] of Object.entries(fields)) {
      const stated = types[type].basis==="gauge";
      assert.equal(fieldLabel(kind,field),stated ? "Gauge pressure" : label(field),kind+"."+field);
      if (stated) gauge.push(kind);
    }
  }
  assert.deepEqual(gauge.sort(),["operating_values","pressure_load","test_values"]);
});
