import {act,assert,cases,cell,click,enter,field,row,screen,submit,test,trial} from "./trial.js";
import {catalogue} from "../entry/catalogue.js";
import {testValueChanges} from "./LoadReferenceStateInputs.js";
import {encode} from "../entry/encoding.js";

test("per-case support participation needs an explicit choice",async()=>{
  const {sent}=trial([...cases("A"),row("support","s")]);
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Support choice ID","a-s");
  enter("Case support","s");
  assert.equal(field("Behaviour").value,"");
  await submit("Add support choice");
  assert.equal(sent.length,0);
  enter("Behaviour","as_designed");
  await submit("Add support choice");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"a-s",position:2,values:{case:"A",support:"s",behaviour:"as_designed"}});
});

test("changing stored support behaviour sends only the chosen field",async()=>{
  const {sent}=trial([...cases("A"),row("support","s"),row("support_choice","C",{
    case:cell("A"),support:cell("s"),behaviour:cell("locked")
  })]);
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Behaviour for C","left_out");
  await submit("Change support choice C");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"C",record:"support_choice",values:{behaviour:"left_out"}});
  await submit("Remove support choice C");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"C"});
});

function supports() {
  return [
    ...cases("run"),row("case","test",{hydrostatic:cell(true)}),row("node","tip"),
    ...["linear_spring","linear_spring","spring_hanger","variable_spring_hanger","constant_effort_support",
      "anchor","rest","friction","snubber","undefined"].map((family,i)=>row("support","s"+i,{
        family:cell(family),node:cell("tip"),name:cell("East")
      }))
  ];
}

function editCase(id:string) {
  enter("Load task","Edit case");
  enter("Existing case",id);
}

function withoutChoiceActions(...actions:string[]) {
  return new Map([...catalogue].filter(([,description])=>{
    const op=description.operation as {action:string;record?:string;records?:Record<string,string[]>}|undefined;
    return !op || !actions.includes(op.action) || !(op.record==="support_choice" ||
      op.records?.support_choice?.includes("behaviour") || op.action==="offer");
  }));
}

const options=(title:string)=>[...screen.getByLabelText<HTMLSelectElement>(title).options].map(o=>o.value);

const answers=["","as_designed","locked","left_out"];

test("only explicit individual creation can keep a spring or hanger unanswered",async()=>{
  const records=[...supports(),row("support","draft"),row("support_choice","other",{
    case:cell("run"),support:cell("s0"),behaviour:cell("left_out")
  })];
  const {sent,publish}=trial(records,{selected:{kind:"support",id:"s0"}});
  editCase("test");
  assert.equal(field("Support choice ID").value,"");
  assert.equal(field("Case support").value,"");
  enter("Case support","draft");
  assert.deepEqual(options("Behaviour"),answers);
  enter("Support choice ID","for-draft");
  injectUnansweredOption("Behaviour");
  await submit("Add support choice");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Choose behaviour for draft/);
  for (const [index,support] of ["s0","s1","s2","s3","s4"].entries()) {
    enter("Case support",support);
    assert.deepEqual(options("Behaviour"),[...answers,"Keep unanswered"]);
    assert.equal(field("Behaviour").value,"");
    enter("Behaviour","Keep unanswered");
    assert.match(field("Choice to add").textContent!,new RegExp(
      "^Case test · .*East \\("+support+"\\) · Node tip · Keep unanswered · As designed remains the default offer \\(not entered\\)$"));
    enter("Support choice ID","other");
    await submit("Add support choice");
    assert.match(screen.getByRole("alert").textContent!,/unique ID/);
    enter("Support choice ID","for-"+support);
    assert.equal(sent.length,index);
    await submit("Add support choice");
    assert.equal(sent.length,index+1);
    assert.deepEqual(sent[index].expected,{model:4});
    assert.equal(sent[index].changes.length,1);
    assert.equal(sent[index].changes[0].operation,"create_support_choice");
    assert.deepEqual(sent[index].changes[0].arguments,{
      target:"for-"+support,position:records.length,values:{case:"test",support},unanswered:"behaviour"
    });
  }
  publish([...records,row("support_choice","for-s4",{
    case:cell("test"),support:cell("s4"),behaviour:{offered:"as_designed"}
  })]);
  editCase("test");
  assert.deepEqual(options("Behaviour for for-s4"),answers);
  click("Choose for several supports");
  assert.deepEqual(options("Group behaviour"),answers);
  for (const support of ["s0","s4"]) assert.deepEqual(options("Apply to "+support),["","Use group choice",...answers.slice(1)]);
  assert.equal(sent.length,5);
});

test("an abandoned, retargeted or stale unanswered draft cannot create an association",async()=>{
  const {sent,publish}=trial(supports());
  editCase("test");
  enter("Case support","s0");
  enter("Behaviour","Keep unanswered");
  await submit("Add support choice");
  enter("Support choice ID","new");
  enter("Case support","s1");
  await submit("Add support choice");
  assert.equal(field("Behaviour").value,"");
  enter("Behaviour","Keep unanswered");
  click("Choose for several supports");
  click("Cancel group choices");
  assert.equal(field("Case support").value,"");
  assert.equal(field("Support choice ID").value,"");
  enter("Case support","s2");
  enter("Behaviour","Keep unanswered");
  enter("Existing case","run");
  assert.equal(field("Case support").value,"");
  enter("Case support","s3");
  enter("Support choice ID","last");
  enter("Behaviour","Keep unanswered");
  await act(async()=>{
    click("Add support choice");
    publish();
  });
  assert.equal(sent.length,0);
  editCase("run");
  assert.equal(field("Case support").value,"");
});

function injectUnansweredOption(label:string) {
  const select=screen.getByLabelText<HTMLSelectElement>(label);
  select.add(new window.Option("Keep unanswered","Keep unanswered"));
  select.value="Keep unanswered";
}

test("a submitted unanswered value cannot clear a stored choice or enter a group",async()=>{
  const {sent}=trial(twoOffers());
  editCase("run");
  injectUnansweredOption("Behaviour for for-s0");
  await submit("Change support choice for-s0");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Choose behaviour for s0/);
  click("Choose for several supports");
  enter("Apply to s0","locked");
  enter("Apply to s2","left_out");
  enter("Choice ID for s2","next");
  injectUnansweredOption("Apply to s2");
  click("Review support choices");
  assert.ok(!screen.queryByText("Confirm support choices"));
  assert.match(screen.getByRole("alert").textContent!,/Choose behaviour for s2/);
  assert.equal(sent.length,0);
});

test("without the create marker the three answers and a stored offer remain available",async()=>{
  const offered=structuredClone(catalogue);
  const creators=[...offered].filter(([, {operation}])=>{
    const op=operation as {action?:string;record?:string;fields?:string[]}|undefined;
    return op?.action==="create" && op.record==="support_choice" && op.fields?.includes("behaviour");
  });
  assert.deepEqual(creators.map(([name])=>name),["create_support_choice"]);
  const creation=creators[0][1].operation as {unanswered?:string};
  assert.equal(creation.unanswered,"behaviour");
  delete creation.unanswered;
  const {sent}=trial(twoOffers(),{offered});
  editCase("run");
  enter("Case support","s2");
  assert.deepEqual(options("Behaviour"),answers);
  enter("Support choice ID","new");
  injectUnansweredOption("Behaviour");
  await submit("Add support choice");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Choose behaviour for s2/);
  enter("Behaviour","as_designed");
  await submit("Add support choice");
  assert.deepEqual(sent[0].changes[0].arguments,{
    target:"new",position:twoOffers().length,values:{case:"run",support:"s2",behaviour:"as_designed"}
  });
  enter("Behaviour for for-s0","as_designed");
  await submit("Change support choice for-s0");
  assert.equal(sent[1].changes[0].operation,"use_offered_value");
  assert.deepEqual(sent[1].changes[0].arguments,{target:"for-s0",field:"behaviour"});
});

test("cancelling group entry cannot revive an individual target behind a blank support field",async()=>{
  const {sent}=trial(supports());
  editCase("test");
  enter("Support choice ID","original");
  enter("Case support","s0");
  enter("Behaviour","locked");
  click("Choose for several supports");
  click("Cancel group choices");
  assert.equal(field("Support choice ID").value,"");
  assert.equal(field("Case support").value,"");
  assert.ok(!screen.queryByLabelText("Behaviour"));
  assert.ok(!screen.queryByLabelText("Choice to add"));
  enter("Case support","s0");
  assert.equal(field("Behaviour").value,"");
  enter("Support choice ID","new");
  await submit("Add support choice");
  assert.equal(sent.length,0);
});

test("changing the support discards the first behaviour before a hydrostatic case can be edited",async()=>{
  const records=supports();
  const {sent}=trial(records,{selected:{kind:"support",id:"s0"}});
  editCase("test");
  assert.equal(field("Case support").value,"");
  enter("Support choice ID","second");
  enter("Case support","s0");
  enter("Behaviour","locked");
  enter("Case support","s1");
  await submit("Add support choice");
  assert.equal(sent.length,0);
  assert.equal(field("Behaviour").value,"");
  assert.deepEqual([...screen.getByLabelText<HTMLSelectElement>("Case support").options].map(o=>o.value),
    ["","s0","s1","s2","s3","s4"]);
  enter("Behaviour","as_designed");
  assert.equal(field("Choice to add").textContent,"Case test · Linear spring · East (s1) · Node tip · As designed");
  assert.equal(field("s1 · Case behaviour").textContent,"Default offer · As designed (not entered)");
  assert.equal(sent.length,0);
  await submit("Add support choice");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].expected,{model:4});
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"create_support_choice",arguments:{
    target:"second",position:records.length,values:{case:"test",support:"s1",behaviour:"as_designed"}
  }}]);
});

test("the case shows each unanswered spring and hanger apart from stored answers, including a stored offer",async()=>{
  const records=[...supports(),
    row("support_choice","other",{case:cell("run"),support:cell("s4"),behaviour:cell("locked")}),
    row("support_choice","offer",{case:cell("test"),support:cell("s4"),behaviour:{offered:"as_designed"}}),
    row("support_choice","active",{case:cell("test"),support:cell("s3"),behaviour:{
      ...cell("as_designed",{author:"assistant",origin:{kind:"entered_by_assistant"},pending:true}),offered:"as_designed"
    }})
  ];
  const {sent,publish}=trial(records);
  editCase("test");
  for (const id of ["s0","s1","s2"]) {
    assert.equal(field(id+" · Case behaviour").textContent,"Default offer · As designed (not entered)");
  }
  assert.equal(field("s4 · Case behaviour").textContent,"Stored default · As designed (not entered)");
  assert.equal(field("s3 · Case behaviour").textContent,"Pending · Entered · As designed");
  assert.equal(field("active · Behaviour source").textContent,"Pending · Entered · assistant");
  enter("Behaviour for active","as_designed");
  assert.match(field("Change to active").textContent!,/As designed \(already entered\)$/);
  await submit("Change support choice active");
  assert.equal(sent.length,0);
  assert.equal(field("s3 · Case behaviour").textContent,"Pending · Entered · As designed");
  assert.equal(field("Behaviour for offer").value,"");
  assert.deepEqual([...screen.getByLabelText<HTMLSelectElement>("Case support").options].map(o=>o.value),
    ["","s0","s1","s2"]);
  enter("Behaviour for offer","left_out");
  assert.equal(field("Change to offer").textContent,"Case test · Constant-effort hanger · East (s4) · Node tip · Left out");
  enter("Existing case","run");
  assert.equal(field("s4 · Case behaviour").textContent,"Entered · Locked");
  assert.equal(field("Behaviour for other").value,"");
  enter("Existing case","test");
  assert.equal(field("Behaviour for offer").value,"");
  enter("Behaviour for offer","locked");
  publish();
  editCase("test");
  await submit("Change support choice offer");
  assert.equal(sent.length,0);
  enter("Behaviour for offer","as_designed");
  await submit("Change support choice offer");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].expected,{model:5});
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"use_offered_value",arguments:{
    target:"offer",field:"behaviour"
  }}]);
});

test("a reviewed group commits only named changes in one request and discards superseded reviews",async()=>{
  const records=[...supports(),
    row("support_choice","one",{case:cell("test"),support:cell("s0"),behaviour:cell("left_out")}),
    row("support_choice","keep",{case:cell("test"),support:cell("s2"),behaviour:cell("left_out")}),
    row("support_choice","held",{case:cell("test"),support:cell("s3"),behaviour:{offered:"as_designed"}}),
    row("support_choice","sibling",{case:cell("run"),support:cell("s1"),behaviour:cell("locked")})
  ];
  const {sent,publish}=trial(records);
  function prepare() {
    editCase("test");
    click("Choose for several supports");
    assert.ok(!screen.queryByText("Add support choice"));
    assert.ok(!screen.queryByText("Remove support choice one"));
    assert.ok(!screen.queryByLabelText("Behaviour for one"));
    assert.equal(field("one · Behaviour").textContent,"left_out");
    assert.equal(field("Group behaviour").value,"");
    assert.equal(field("Apply to s0").value,"");
    enter("Group behaviour","locked");
    enter("Apply to s0","Use group choice");
    enter("Apply to s1","Use group choice");
    enter("Choice ID for s1","two");
    click("Review support choices");
    assert.equal(field("Group review").textContent,"2 changes");
    assert.equal(field("Change choice one").textContent,"Case test · Linear spring · East (s0) · Node tip · Locked");
    assert.equal(field("Add choice two").textContent,"Case test · Linear spring · East (s1) · Node tip · Locked");
  }
  prepare();
  click("Cancel group choices");
  assert.ok(!screen.queryByText("Confirm support choices"));
  assert.equal(field("Behaviour for one").value,"");
  prepare();
  enter("Existing case","run");
  assert.ok(!screen.queryByText("Confirm support choices"));
  prepare();
  publish();
  assert.ok(!screen.queryByText("Confirm support choices"));
  prepare();
  enter("Apply to s1","as_designed");
  assert.ok(!screen.queryByText("Confirm support choices"));
  enter("Apply to s3","as_designed");
  enter("Apply to s4","left_out");
  enter("Choice ID for s4","two");
  click("Review support choices");
  assert.match(screen.getByRole("alert").textContent!,/unique ID/);
  assert.ok(!screen.queryByText("Confirm support choices"));
  enter("Choice ID for s4","four");
  click("Review support choices");
  assert.equal(field("Group review").textContent,"4 changes");
  assert.ok(!screen.queryByLabelText("Change choice keep"));
  assert.match(field("Change choice held").textContent!,/As designed \(accept stored offer\)/);
  assert.match(field("Add choice two").textContent!,/s1\).*As designed/);
  assert.match(field("Add choice four").textContent!,/s4\).*Left out/);
  assert.equal(sent.length,0);
  await submit("Confirm support choices");
  assert.equal(sent.length,1);
  assert.equal(sent[0].name,"apply_changes");
  assert.deepEqual(sent[0].expected,{model:5});
  assert.deepEqual(sent[0].changes,[
    {id:"entry-0",operation:"set_field",arguments:{record:"support_choice",target:"one",values:{behaviour:"locked"}}},
    {id:"entry-1",operation:"create_support_choice",arguments:{target:"two",position:records.length,
      values:{case:"test",support:"s1",behaviour:"as_designed"}}},
    {id:"entry-2",operation:"use_offered_value",arguments:{target:"held",field:"behaviour"}},
    {id:"entry-3",operation:"create_support_choice",arguments:{target:"four",position:records.length+1,
      values:{case:"test",support:"s4",behaviour:"left_out"}}}
  ]);
});

test("a blank group member keeps its stored answer and attribution out of the review and request",async()=>{
  const pending={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true,note:"Leave this hanger out"};
  const records=[...supports(),
    row("support_choice","one",{case:cell("test"),support:cell("s0"),behaviour:cell("left_out")}),
    row("support_choice","keep",{case:cell("test"),support:cell("s2"),behaviour:cell("left_out",pending)}),
    row("support_choice","other",{case:cell("run"),support:cell("s1"),behaviour:cell("locked")})
  ];
  const original=structuredClone(records);
  const {sent}=trial(records);
  editCase("test");
  const kept=()=>{
    assert.equal(field("keep · Behaviour").textContent,"left_out");
    assert.equal(field("keep · Behaviour source").textContent,"Pending · Entered · assistant · Leave this hanger out");
    assert.equal(field("s2 · Case behaviour").textContent,"Pending · Entered · Left out");
  };
  kept();
  click("Choose for several supports");
  enter("Group behaviour","locked");
  enter("Apply to s0","Use group choice");
  enter("Apply to s1","as_designed");
  enter("Choice ID for s1","two");
  assert.equal(field("Apply to s2").value,"");
  click("Review support choices");
  const review=screen.getByRole("button",{name:"Confirm support choices"}).closest("form")!;
  assert.equal(review.querySelectorAll("output").length,2);
  assert.equal(field("Change choice one").textContent,"Case test · Linear spring · East (s0) · Node tip · Locked");
  assert.equal(field("Add choice two").textContent,"Case test · Linear spring · East (s1) · Node tip · As designed");
  assert.equal(sent.length,0);
  await submit("Confirm support choices");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].changes,[
    {id:"entry-0",operation:"set_field",arguments:{record:"support_choice",target:"one",values:{behaviour:"locked"}}},
    {id:"entry-1",operation:"create_support_choice",arguments:{target:"two",position:records.length,
      values:{case:"test",support:"s1",behaviour:"as_designed"}}}
  ]);
  kept();
  assert.deepEqual(records,original);
  enter("Existing case","run");
  assert.equal(field("other · Behaviour").textContent,"locked");
});

test("explicit group overrides need no common value and missing inputs identify their supports",()=>{
  trial(supports());
  editCase("test");
  click("Choose for several supports");
  enter("Apply to s2","Use group choice");
  enter("Choice ID for s2","old");
  enter("Apply to s3","locked");
  enter("Choice ID for s3","  ");
  click("Review support choices");
  assert.match(screen.getByRole("alert").textContent!,/group behaviour for s2/);
  enter("Apply to s2","left_out");
  click("Review support choices");
  assert.match(screen.getByRole("alert").textContent!,/unique ID.*s3/);
  enter("Choice ID for s3","new");
  click("Review support choices");
  assert.equal(field("Group behaviour").value,"");
  assert.equal(field("Group review").textContent,"2 changes");
  assert.match(field("Add choice old").textContent!,/· Spring hanger ·/);
  assert.match(field("Add choice new").textContent!,/· Variable spring hanger ·/);
});

test("held exceptions and other case settings stay visible without a destructive or inapplicable edit",async()=>{
  const {sent}=trial([...supports().slice(1),row("case","run",{
    friction_active:cell(false),snubbers_active:cell(true),resisted_loads:cell([]),omit_lifted_in:cell("test")
  }),row("support_choice","exception",{case:cell("run"),support:cell("s7"),friction_override:cell(false)}),
  row("support_choice","mixed",{case:cell("run"),support:cell("s0"),friction_override:cell(false),behaviour:cell("locked")})]);
  editCase("run");
  assert.equal(field("run · Friction active").textContent,"No");
  assert.equal(field("run · Snubbers active").textContent,"Yes");
  assert.equal(field("run · Resisted loads").textContent,"Empty list");
  assert.equal(field("run · Omit lifted in").textContent,"test");
  assert.equal(field("exception · Friction override").textContent,"No");
  assert.ok(!screen.queryByLabelText("Behaviour for exception"));
  for (const id of ["exception","mixed"]) assert.ok(!screen.queryByText("Remove support choice "+id));
  enter("Behaviour for mixed","locked");
  await submit("Change support choice mixed");
  assert.equal(sent.length,0);
  enter("Behaviour for mixed","left_out");
  await submit("Change support choice mixed");
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"set_field",arguments:{
    record:"support_choice",target:"mixed",values:{behaviour:"left_out"}
  }}]);
});

test("a newer model arriving during confirmation cannot receive an old change",async()=>{
  const {sent,publish}=trial(supports());
  editCase("test");
  click("Choose for several supports");
  enter("Group behaviour","as_designed");
  for (const id of ["s0","s1"]) {
    enter("Apply to "+id,"Use group choice");
    enter("Choice ID for "+id,"new-"+id);
  }
  click("Review support choices");
  await act(async()=>{
    click("Confirm support choices");
    publish();
  });
  assert.equal(sent.length,0);
  assert.ok(!screen.queryByText("Confirm support choices"));
  editCase("test");
  assert.equal(field("Case support").value,"");
});

test("existing identities cannot be reused to add a choice and missing commands leave readings visible",async()=>{
  const offered=withoutChoiceActions("modify","delete");
  const {sent}=trial([...supports(),row("support_choice","first",{
    case:cell("run"),support:cell("s0"),behaviour:cell("left_out")
  })],{offered});
  editCase("run");
  assert.equal(field("first · Behaviour").textContent,"left_out");
  assert.ok(!screen.queryByLabelText("Behaviour for first"));
  assert.ok(!screen.queryByText("Remove support choice first"));
  enter("Case support","s2");
  enter("Behaviour","as_designed");
  for (const id of ["first","study","tip"]) {
    enter("Support choice ID",id);
    await submit("Add support choice");
    assert.match(screen.getByRole("alert").textContent!,/unique ID/);
    assert.equal(sent.length,0);
  }
});

function twoOffers() {
  return [...supports(),...["s0","s1"].map(id=>row("support_choice","for-"+id,{
    case:cell("run"),support:cell(id),behaviour:{offered:"as_designed"}
  }))];
}

test("stored offers can be used without allowing creation or ordinary edits",async()=>{
  const {sent}=trial(twoOffers(),{offered:withoutChoiceActions("create","modify")});
  editCase("run");
  assert.ok(!screen.queryByLabelText("Case support"));
  assert.deepEqual(options("Behaviour for for-s0"),["","as_designed"]);
  enter("Behaviour for for-s0","as_designed");
  await submit("Change support choice for-s0");
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"use_offered_value",arguments:{
    target:"for-s0",field:"behaviour"
  }}]);
  click("Choose for several supports");
  assert.deepEqual(options("Group behaviour"),["","as_designed"]);
  enter("Group behaviour","as_designed");
  assert.deepEqual(options("Apply to s1"),["","Use group choice","as_designed"]);
  assert.ok(!screen.queryByLabelText("Apply to s2"));
});

test("a missing offer command leaves explicit alternatives on that record and fresh answers on other supports",async()=>{
  const {sent}=trial(twoOffers(),{offered:withoutChoiceActions("offer")});
  editCase("run");
  assert.deepEqual(options("Behaviour for for-s0"),["","locked","left_out"]);
  enter("Behaviour for for-s0","locked");
  await submit("Change support choice for-s0");
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"set_field",arguments:{
    record:"support_choice",target:"for-s0",values:{behaviour:"locked"}
  }}]);
  click("Choose for several supports");
  enter("Group behaviour","locked");
  enter("Apply to s1","Use group choice");
  enter("Group behaviour","as_designed");
  assert.equal(field("Apply to s1").value,"");
  assert.deepEqual(options("Apply to s1"),["","locked","left_out"]);
  assert.ok(options("Apply to s2").includes("Use group choice"));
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
    assert.equal(field("proof · Gauge pressure").textContent,pressure);
    assert.equal(field("proof · Gauge pressure source").textContent,"Pending · Entered · assistant");
    assert.equal(field("proof · Temperature").textContent,"68 degF");
  }
  inspect("Ordinary case","180 psi");
  enter("Test field","temperature");
  enter("New test value","900");
  publish(model(true,1.5,"MPa"));
  inspect("Hydrostatic test case","1.5 MPa");
  assert.equal(field("Test field").value,"");
  enter("Test field","pressure");
  enter("New gauge pressure","15.25");
  await submit("Change test value");
  assert.equal(sent.length,0);
  enter("New gauge pressure unit","bar");
  await submit("Change test value");
  assert.equal(sent[0].expected.model,5);
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"set_field",arguments:{
    target:"proof",record:"test_values",values:{pressure:{value:15.25,unit:"bar"}}
  }}]);
  await submit("Remove test input");
  assert.deepEqual(sent[1].changes,[{id:"entry-0",operation:"assign_test_values",arguments:{target:"proof"}}]);
});
