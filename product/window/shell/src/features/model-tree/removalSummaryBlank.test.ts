import {test} from "node:test";
import assert from "node:assert/strict";
import {rowName} from "@swbpipe/tables";

test("blank labels keep the identity visible for inspection and clearing",()=>{
  const source = {author:"person",origin:{kind:"entered"},pending:false};
  for (const kind of ["pipe","node","support"]) {
    const row = {kind,id:"north",source,fields:{name:{entered:{value:"  ",source}}}};
    assert.equal(rowName(row),"north");
  }
});
