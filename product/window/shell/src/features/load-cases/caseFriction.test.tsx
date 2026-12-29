import {assert,cell,click,enter,field,row,screen,submit,test,trial} from "./trial.js";
import {catalogue} from "../entry/catalogue.js";
import {newCaseFriction} from "./CaseFriction.js";

const slides=[
  row("support","guide",{family:cell("guide"),node:cell("a")}),
  row("support","west",{family:cell("friction"),node:cell("b"),name:cell("Shoe")}),
  row("support","spring",{family:cell("linear_spring"),node:cell("b")}),
  row("support","east",{family:cell("friction"),node:cell("c"),name:cell("Shoe")})
];
const pending={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const text=(label:string)=>field(label).textContent;
function newCase() {
  enter("Load task","New case");
  enter("Case ID","flood");
  enter("Initial loads","Start empty");
  enter("Pressure regions","No pressure regions");
}

for (const [answer,values] of [["Acts",{friction_active:true}],["Does not act",{friction_active:false}],["",{}]] as const) {
  test("new case friction "+(answer || "left open")+" previews exactly the two slides and commits only on request",async()=>{
    const {sent}=trial(slides);
    newCase();
    assert.equal(field("Case friction").value,"");
    assert.deepEqual(screen.getAllByLabelText(/ · Friction preview$/).map(o=>o.textContent),["Not entered","Not entered"]);
    enter("Case friction","Acts");
    enter("Case friction",answer);
    for (const id of ["west","east"]) assert.equal(text(id+" · Friction preview"),answer || "Not entered");
    assert.equal(sent.length,0);
    await submit("Create case");
    assert.deepEqual(sent.map(event=>event.changes),[[{id:"entry-0",operation:"create_load_case",arguments:{
      target:"flood",position:slides.length,values:{loads:[],pressure_regions:[],...values}
    }}]]);
  });
}

test("replacing a draft or losing its creation capability cannot carry over a friction choice",async()=>{
  const {sent,publish}=trial(slides);
  newCase();
  enter("Case friction","Does not act");
  publish(slides.slice(0,1));
  newCase();
  assert.ok(!screen.queryByLabelText("Case friction"));
  await submit("Create case");
  assert.deepEqual(sent[0].changes[0].arguments.values,{loads:[],pressure_regions:[]});
  const data=new window.FormData();
  data.set("friction","other");
  assert.throws(()=>newCaseFriction(data),/whether friction acts/);
});

test("no friction input appears when the installed case operation does not offer it",()=>{
  const offered=new Map(catalogue);
  offered.set("create_load_case",{...catalogue.get("create_load_case")!,operation:{
    action:"create",record:"case",fields:["loads","pressure_regions"]
  }});
  trial(slides,{offered});
  newCase();
  assert.ok(!screen.queryByLabelText("Case friction"));
});

test("case friction, exceptions and assistant provenance remain independent through hydrostatic group review",async()=>{
  const records=[...slides,
    row("support","hanger",{family:cell("constant_effort_support"),node:cell("c")}),
    row("case","run",{friction_active:cell(true)}),row("case","test",{hydrostatic:cell(true),friction_active:cell(false,pending)}),
    row("case","blank",{}),
    row("support_choice","stop",{case:cell("run"),support:cell("east"),friction_override:cell(false,pending)}),
    row("support_choice","start",{case:cell("test"),support:cell("west"),friction_override:cell(true)}),
    row("support_choice","held",{case:cell("test"),support:cell("spring"),behaviour:{offered:"as_designed"}})
  ];
  const {sent,publish}=trial(records);
  enter("Load task","Edit case");
  enter("Existing case","run");
  assert.equal(text("Case friction"),"Acts · Entered · person");
  assert.equal(text("east · Friction in case"),"Individual choice · Pending · Does not act · Entered · assistant");
  assert.equal(text("west · Friction in case"),"Follows case · Acts · Entered · person");
  assert.ok(!screen.queryByText("Remove support choice stop"));
  enter("Existing case","blank");
  assert.equal(text("Case friction"),"Not entered");
  assert.equal(text("east · Friction in case"),"No case choice");
  enter("Existing case","test");
  assert.equal(text("Test classification"),"Hydrostatic test case");
  assert.equal(text("Case friction"),"Pending · Does not act · Entered · assistant");
  assert.equal(text("east · Friction in case"),"Follows case · Pending · Does not act · Entered · assistant");
  assert.equal(text("west · Friction in case"),"Individual choice · Acts · Entered · person");
  click("Choose for several supports");
  assert.ok(!screen.queryByLabelText("Apply to west"));
  enter("Group behaviour","locked");
  enter("Apply to spring","Use group choice");
  enter("Apply to hanger","left_out");
  enter("Choice ID for hanger","lift");
  click("Review support choices");
  assert.equal(text("Group review"),"2 changes");
  assert.match(text("Change choice held")!,/spring.*Locked/);
  assert.match(text("Add choice lift")!,/hanger.*Left out/);
  publish(records);
  assert.ok(!screen.queryByText("Confirm support choices"));
  assert.equal(sent.length,0);
});

const mixed=[...slides,
  row("case","run",{friction_active:cell(false)}),
  row("case","test",{hydrostatic:cell(true),friction_active:cell(true,pending)}),
  row("support_choice","on-run",{case:cell("run"),support:cell("west"),friction_override:cell(true)}),
  row("support_choice","on-test",{case:cell("test"),support:cell("east"),friction_override:cell(false,pending),
    behaviour:cell("locked",pending),notes:cell("Keep this")})
];

function editTest() {
  enter("Load task","Edit case");
  enter("Existing case","test");
}

test("one review distinguishes an unchanged pending override from an equal case setting",async()=>{
  const {sent}=trial(mixed);
  editTest();
  assert.ok(screen.getByText(/solver cannot yet use case friction/));
  for (const label of ["New case friction","Friction for west","Friction for east"]) assert.equal(field(label).value,"");
  assert.ok(!screen.queryByLabelText("Friction for guide"));
  click("Review friction");
  assert.match(screen.getByRole("alert").textContent!,/Choose a change/);
  enter("New case friction","Does not act");
  click("Review friction");
  assert.equal(text("Case friction preview"),"Does not act");
  assert.equal(text("west · Friction preview"),"Follows case · Does not act");
  assert.equal(text("east · Friction preview"),"Individual choice · Pending · Does not act · Entered · assistant");
  enter("Friction for east","Follow case");
  assert.ok(!screen.queryByText("Confirm friction"));
  click("Review friction");
  assert.equal(text("east · Friction preview"),"Follows case · Does not act");
  assert.equal(sent.length,0);
  await submit("Confirm friction");
  assert.deepEqual(sent.map(({expected,changes})=>({expected,changes})),[{expected:{model:4},changes:[
    {id:"entry-0",operation:"set_case_friction",arguments:{record:"case",target:"test",values:{friction_active:false}}},
    {id:"entry-1",operation:"set_case_friction",arguments:{record:"support_choice",target:"on-test",values:{},remove:["friction_override"]}}
  ]}]);
});

test("a cleared association is reused and a new override can be explicit even without a case answer",async()=>{
  const {sent}=trial([...mixed.slice(0,-1),row("support_choice","kept",{
    case:cell("test"),support:cell("east"),notes:cell("retain"),behaviour:cell("locked",pending)})]);
  editTest();
  enter("New case friction","Leave unanswered");
  enter("Friction for east","Acts");
  assert.ok(!screen.queryByLabelText("Override ID for east"));
  click("Review friction");
  assert.equal(text("Case friction preview"),"Not entered");
  assert.equal(text("west · Friction preview"),"No case choice");
  assert.equal(text("east · Friction preview"),"Individual choice · Acts");
  await submit("Confirm friction");
  assert.deepEqual(sent[0].changes.map(change=>change.arguments),[
    {record:"case",target:"test",values:{},remove:["friction_active"]},
    {record:"support_choice",target:"kept",values:{friction_override:true}}
  ]);
});

test("new overrides need distinct IDs and review expires on an ID change, a case switch or a new revision",async()=>{
  const {sent,publish}=trial(mixed.slice(0,-1));
  editTest();
  enter("Friction for west","Acts");
  enter("Friction for east","Does not act");
  enter("Override ID for west","first");
  for (const id of ["study","on-run","first","   "]) {
    enter("Override ID for east",id);
    click("Review friction");
    assert.match(screen.getByRole("alert").textContent!,/unique choice ID for east/);
    assert.ok(!screen.queryByText("Confirm friction"));
  }
  enter("Override ID for east","second");
  click("Review friction");
  enter("Override ID for east","last");
  assert.ok(!screen.queryByText("Confirm friction"));
  click("Review friction");
  enter("Existing case","run");
  assert.ok(!screen.queryByText("Confirm friction"));
  enter("Friction for west","Follow case");
  click("Review friction");
  publish();
  assert.ok(!screen.queryByText("Confirm friction"));
  assert.equal(sent.length,0);
  editTest();
  for (const id of ["west","east"]) {
    enter("Friction for "+id,"Acts");
    enter("Override ID for "+id,"slide-"+id);
  }
  click("Review friction");
  assert.equal(text("Case friction preview"),"Pending · Acts · Entered · assistant");
  await submit("Confirm friction");
  assert.deepEqual(sent[0].changes,["west","east"].map((support,i)=>({
    id:"entry-"+i,operation:"create_friction_override",arguments:{target:"slide-"+support,
      position:mixed.length-1+i,values:{case:"test",support,friction_override:true}}
  })));
});

test("friction permissions are independent of support behaviour and creation",()=>{
  const offered=new Map(catalogue);
  offered.delete("set_case_friction");
  trial(mixed,{offered});
  editTest();
  assert.ok(!screen.queryByLabelText("New case friction"));
  assert.ok(!screen.queryByLabelText("Friction for east"));
  assert.equal(field("Friction for west").value,"");
  assert.ok(!screen.queryByText("Remove support choice on-test"));
  offered.delete("create_friction_override");
  enter("Existing case","run");
  assert.ok(!screen.queryByText("Review friction"));
  assert.equal(text("west · Friction in case"),"Individual choice · Acts · Entered · person");
});
