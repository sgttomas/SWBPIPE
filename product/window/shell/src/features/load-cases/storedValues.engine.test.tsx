import {assert,cell,enter,row,screen,test,trial} from "./trial.js";
import {readConditionUse,readTestCondition} from "./storedValues.js";

test("absence is distinct from an explicit false choice and from a value the form cannot read",()=>{
  assert.deepEqual(readTestCondition(undefined),{state:"absent"});
  assert.deepEqual(readTestCondition(false),{state:"form",value:false});
  assert.deepEqual(readTestCondition(true),{state:"form",value:true});
  for (const malformed of [null,"yes",[],{hydrostatic:true}]) assert.equal(readTestCondition(malformed).state,"not-form");
  assert.equal(readConditionUse({temperature_condition:"hot",use_added_weight:false}).state,"form");
  for (const malformed of [null,[],{contents_condition:" "},{other:true},{use_added_weight:"yes"}]) {
    assert.equal(readConditionUse(malformed).state,"not-form");
  }
});

test("a malformed stored test is identified and can only be cleared",()=>{
  trial([row("case","trial",{hydrostatic:cell("legacy")})]);
  enter("Load task","Edit case");
  enter("Existing case","trial");
  assert.ok(screen.getAllByText(/Unrecognised test choice/).length);
  assert.equal(screen.queryByLabelText("Hydrostatic test"),null);
  assert.ok(screen.getByRole("button",{name:"Clear test condition"}));
});
