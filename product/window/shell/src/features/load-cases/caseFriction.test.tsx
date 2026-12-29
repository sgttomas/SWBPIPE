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
