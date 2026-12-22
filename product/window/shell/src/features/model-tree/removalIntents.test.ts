import {test} from "node:test";
import assert from "node:assert/strict";
import {clearField} from "./removalIntents.js";

test("clear sends the single existing editable field and no replacement",()=>{
  const source = {author:"person",origin:{kind:"entered"},pending:false};
  const row = {id:"s",kind:"support",source,fields:{notes:{entered:{value:"label",source}}}};
  const route = {action:"modify",command:"change"} as const;
  assert.deepEqual(JSON.parse(clearField(row,"notes",route)),{target:"s",record:"support",values:{},remove:["notes"]});
  assert.throws(()=>clearField(row,"kept",route));
  assert.throws(()=>clearField(row,"notes",{...route,action:"enter"}));
});
