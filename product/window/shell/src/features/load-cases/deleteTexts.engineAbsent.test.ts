import {assert,combo,row,term,test} from "./trial.js";
import {buildDeleteCombinationIntent,buildDeleteCombinationTermIntent} from "./combinationDelete.js";

test("native IF-08 deletions need no browser number service, stale before display or reconstructed value",()=>{
  assert.deepEqual(buildDeleteCombinationIntent(combo("group")).arguments,{target:"group"});
  assert.deepEqual(buildDeleteCombinationTermIntent(term("item","group","A",1e25)).arguments,{target:"item"});
  assert.throws(()=>buildDeleteCombinationTermIntent(combo("group")));
  assert.throws(()=>buildDeleteCombinationIntent(row("node","n")));
});
