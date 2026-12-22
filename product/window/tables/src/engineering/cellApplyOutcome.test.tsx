import {test} from "node:test";
import assert from "node:assert/strict";
import {decimal, fieldEdit} from "./modelTableAdapter.js";
import {row} from "./trial.js";

test("preserves signed zero and entered digits through native validation and refuses invalid numbers",()=>{
  const route = {action:"modify",command:"change"} as const;
  const apply = (text:string, unit="kN") => fieldEdit(row("point_load","p"),"force_x",route,text,unit);
  assert.match(apply("-0"),/"value":-0,/);
  assert.match(apply("+001234567890123456789.0"),/"value":1234567890123456789.0,/);
  for (const raw of ["","  ","NaN","0x10","2 N","1e999","1e-999","-4,0"]) assert.throws(()=>apply(raw));
  assert.throws(()=>apply("1","kPa"),/unit/);
  assert.equal(decimal("  +.52e-3 "),"0.52e-3");
  assert.equal(decimal("1."),"1");
});
