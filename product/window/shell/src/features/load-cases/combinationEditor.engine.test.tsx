import {assert,cases,click,combo,fireEvent,enter,field,screen,submit,term,test,trial} from "./trial.js";
import {differenceTerms} from "./operatingDifferenceTemplate.js";

test("typed operands preserve their factors and order as one edit",async()=>{
  const {sent}=trial([...cases("A"),combo("D")]);
  enter("Load task","New combination");
  enter("Combination ID","total");
  assert.equal(field("Combination method").value,"");
  enter("Combination method","srss");
  await submit("Create combination");
  assert.equal(sent.length,0);
  click("Add term");
  assert.equal(field("Operand 1").value,"");
  assert.equal(field("Factor 1 (dimensionless)").value,"");
  enter("Operand 1","A");
  enter("Factor 1 (dimensionless)","2.5");
  click("Add term");
  enter("Operand 2","D");
  enter("Factor 2 (dimensionless)","-3");
  fireEvent.click(screen.getAllByRole("button",{name:"Move up"})[1]);
  await submit("Create combination");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].changes.map(c=>c.arguments.values),[
    {method:"srss"},{combination:"total",operand:"D",factor:{value:-3,unit:"1"}},
    {combination:"total",operand:"A",factor:{value:2.5,unit:"1"}}
  ]);
});

test("a cycle-closing term displays its path without applying",async()=>{
  const {sent}=trial([combo("A"),combo("B"),term("child","B","A",1)]);
  enter("Load task","Edit combination");
  enter("Existing combination","A");
  enter("Term ID","loop");
  enter("Operand 1","B");
  enter("Factor 1 (dimensionless)","3");
  await submit("Create term");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/B → A → B/);
});

test("an operating difference requires both coefficients exactly as entered and distinct complete cases",()=>{
  assert.throws(()=>differenceTerms("A","B","+1","-1.0000000000000000001"));
  assert.throws(()=>differenceTerms("A","A","+1","-1"));
  assert.deepEqual(differenceTerms("A","B","+1","-1").map(t=>t.factor),["+1","-1"]);
});

test("editing a factor keeps the operand and the other terms out of the change",async()=>{
  const {sent}=trial([...cases("C"),combo("A"),term("T","A","C",2)]);
  enter("Load task","Edit combination");
  enter("Existing combination","A");
  enter("Change term T field","factor");
  enter("New factor","-2.5");
  enter("New factor unit","1");
  await submit("Change Factor");
  assert.deepEqual(sent[0].changes[0].arguments,{record:"term",target:"T",values:{factor:{value:-2.5,unit:"1"}}});
});
