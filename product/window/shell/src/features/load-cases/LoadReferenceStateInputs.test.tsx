import {assert,cases,cell,click,enter,field,row,submit,test,trial} from "./trial.js";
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

test("a change of case classification retains the separate inputs, units and pending marks",async()=>{
  const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
  const model=(hydrostatic:boolean,value:number,unit:string)=>[
    row("case","trial",{hydrostatic:cell(hydrostatic,assistant)}),
    row("pipe","span"),
    row("test_values","proof",{
      case:cell("trial"),element:cell("span"),pressure:cell({value,unit},assistant),
      temperature:cell({value:68,unit:"degF"})
    })
  ];
  const {sent,publish}=trial(model(false,180,"psi"));
  function inspect(expected:string,pressure:string) {
    enter("Load task","Edit case");
    enter("Existing case","trial");
    assert.equal(field("Test classification").textContent,expected);
    assert.equal(field("Hydrostatic test").value,"");
    assert.equal(field("trial · Hydrostatic source").textContent,"Pending · Entered · assistant");
    const stored=field("Stored test inputs");
    assert.equal(stored.textContent,"proof");
    assert.ok(stored.closest("details")?.open);
    click("Test input proof");
    assert.equal(field("proof · Pressure").textContent,pressure);
    assert.equal(field("proof · Pressure source").textContent,"Pending · Entered · assistant");
    assert.equal(field("proof · Temperature").textContent,"68 degF");
  }
  inspect("Ordinary case","180 psi");
  enter("Test field","temperature");
  enter("New test value","900");
  publish(model(true,1.5,"MPa"));
  inspect("Hydrostatic test case","1.5 MPa");
  assert.equal(field("Test field").value,"");
  enter("Test field","pressure");
  enter("New test value","15.25");
  await submit("Change test value");
  assert.equal(sent.length,0);
  enter("New test value unit","bar");
  await submit("Change test value");
  assert.equal(sent[0].expected.model,5);
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"set_field",arguments:{
    target:"proof",record:"test_values",values:{pressure:{value:15.25,unit:"bar"}}
  }}]);
  await submit("Remove test input");
  assert.deepEqual(sent[1].changes,[{id:"entry-0",operation:"assign_test_values",arguments:{target:"proof"}}]);
});
