import {assert,cases,cell,combo,enter,field,row,screen,term,test,trial} from "./trial.js";
import {combinationTermsText} from "./combinationOperands.js";

test("the editor shows each operand as stored and distinguishes missing terms from zero",()=>{
  const total=combo("S","srss");
  const records=[...cases("A"),combo("D"),total,term("first","S","A",0),term("other","S","D",1)];
  assert.equal(combinationTermsText(total,records),"A × 0 1 + combination D × 1 1");
  assert.equal(combinationTermsText(records[1],records),null);
  trial(records);
  enter("Load task","Edit combination");
  enter("Existing combination","S");
  assert.ok(screen.getByText("A × 0 1 + combination D × 1 1"));
  assert.equal(field("other · Operand").textContent,"D");
});

test("a missing factor is shown as missing even when its cell holds an offer",()=>{
  const total=combo("sum");
  const records=[...cases("A"),total,row("term","T",{operand:cell("A"),combination:cell("sum"),factor:{offered:{value:1,unit:"1"}}})];
  assert.equal(combinationTermsText(total,records),"A × factor not entered");
});
