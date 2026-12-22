import {assert,cases,cell,enter,field,row,submit,test,trial} from "./trial.js";
import {testValueChanges} from "./LoadReferenceStateInputs.js";
import {encode} from "../entry/encoding.js";

test("support participation and friction are explicit per-case choices",async()=>{
  const {sent}=trial([...cases("A"),row("support","s")]);
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Support choice ID","a-s");
  enter("Case support","s");
  assert.equal(field("Behaviour").value,"");
  assert.equal(field("Friction override").value,"");
  await submit("Add support choice");
  assert.equal(sent.length,0);
  enter("Friction override","No");
  await submit("Add support choice");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"a-s",position:2,values:{case:"A",support:"s",friction_override:false}});
});

test("stored support behaviour and its override are separate edits",async()=>{
  const {sent}=trial([...cases("A"),row("support","s"),row("support_choice","C",{
    case:cell("A"),support:cell("s"),behaviour:cell("locked"),friction_override:cell(true)
  })]);
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Behaviour for C","left_out");
  await submit("Change support choice C");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"C",record:"support_choice",values:{behaviour:"left_out"}});
  await submit("Remove support choice C");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"C"});
});

test("no defaults enter a partly authored test state",()=>{
  const changes=testValueChanges([],"A",[{id:"A-P",element:"P",pressure:{value:"9007199254740993",unit:"Pa"}}]);
  assert.equal(encode(changes[0].arguments.values),'{"case":"A","element":"P","pressure":{"value":9007199254740993,"unit":"Pa"}}');
  for (const input of [{},{id:"v",element:"P"},{id:"v",element:"P",pressure:{value:"2"}},{id:"v",element:"P",temperature:{unit:"C"}}]) {
    assert.throws(()=>testValueChanges([],"A",[input]));
  }
});
