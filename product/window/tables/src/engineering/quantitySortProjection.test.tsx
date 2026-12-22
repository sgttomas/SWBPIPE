import {test} from "node:test";
import assert from "node:assert/strict";
import {entry,shown,sortedGroups} from "./quantitySortProjection.js";
import {row,source} from "./trial.js";

test("sort by natural labels preserves file order and pending quantity units",()=>{
  const pending = {...source,pending:true,author:"assistant"};
  const records = [row("node","n1",{number:{entered:{value:"100",source}}}),
    row("node","n2",{number:{entered:{value:"12",source}},x:{entered:{value:{unit:"mm",value:-0},source:pending}}})];
  assert.deepEqual(sortedGroups(records)[0][1].map(item=>item.row.id),["n2","n1"]);
  assert.deepEqual(records.map(item=>item.id),["n1","n2"]);
  assert.equal(entry(records[1]).pending[0].text,"X -0 mm");
  assert.equal(shown(false),"No");
  assert.equal(shown([]),"Empty list");
});
