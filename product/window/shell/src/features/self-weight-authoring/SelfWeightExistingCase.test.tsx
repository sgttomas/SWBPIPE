import {act, test, assert, enter, entered, click, row, trial, offers, screen} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import weight from "./SelfWeightPlanPanel.js";

test("an existing case diagnostic returns verbatim without applying a load", async () => {
  const {calls} = trial(weight,[row("case","old")],{offered:offers("generate_self_weight_operation_plan"),
    read:async () => ({status:"blocked",diagnostics:[{code:"EXISTING",message:"Case already exists",remediation:"Choose another id"}]})});
  screen.getByText("Inspect native pipe weight evidence").click();
  enter("Plan case ID","old");
  enter("Plan case label","Invented");
  enter("Plan pipes","p");
  enter("Plan gravity","9.8");
  enter("Plan gravity unit","m/s^2");
  enter("Self-weight provenance","Invented");
  await click("Generate self-weight plan");
  assert.match(screen.getByRole("alert").textContent!,/EXISTING: Case already exists Choose another id/);
  assert.equal(calls.length,0);
});

const records=[
  row("case","first",{name:entered("Run")}),
  row("case","working, 2",{name:entered("Run"),loads:entered(["tip"],true)}),
  row("point_load","tip"),
  row("pipe","inlet",{bare_basis:entered("imported"),imported_weight:entered({value:115,unit:"N/m"}),
    conversion_basis:entered("force_per_length")}),
  row("pipe","outlet, B",{entered_weight:entered({value:5,unit:"lb/ft"},true),bare_basis:entered("entered"),
    conversion_basis:entered("mass_per_length"),conversion_gravity:entered({value:9.75,unit:"m/s^2"}),
    lining_density:entered({value:880,unit:"kg/m^3"},true)}),
  row("valve","gate")
];
const field=(label:string)=>screen.getByLabelText<HTMLInputElement|HTMLSelectElement>(label);
const options=(label:string)=>Array.from(screen.getByLabelText<HTMLSelectElement>(label).options,o=>o.value);
const submit=()=>click("Add self-weight");
const mode="Self-weight action";
const caseLabel="Existing load case";
const id="Weight load ID";
const member="Weight member 1";
const part="Weight part 1";
const gravity="Load gravity";
const unit="Load gravity unit";
const draft=[
  [caseLabel,"working, 2"],[id,"new, weight"],[member,"outlet, B"],[part,"lining"],[gravity,"9.630"],[unit,"m/s^2"]
];

function prepare(skip?:string) {
  enter(mode,"attach");
  for (const [label,value] of draft) if (label!==skip) enter(label,value);
}

test("adding weight requires the installed weight variant of create_primitive_load",()=>{
  const offered=new Map(catalogue);
  offered.set("create_primitive_load",{...offered.get("create_primitive_load")!,
    operation:{action:"create",record:{default:"point_load",alternatives:["wind_load"]}}});
  trial(weight,records,{offered});
  assert.deepEqual(options(mode),["","create","refresh"]);
});

test("adding to a case uses stable IDs, original units, explicit parts and one operation",async()=>{
  const {calls}=trial(weight,records,{offered:catalogue,selected:{kind:"pipe",id:"inlet"}});
  enter(mode,"attach");
  for (const [label] of draft) assert.equal(field(label).value,"",label);
  assert.deepEqual(options(caseLabel),["","first","working, 2"]);
  assert.deepEqual(options(member),["","inlet","outlet, B","gate"]);
  assert.deepEqual(options(part),["","pipe","contents","insulation","lining","coating","components"]);
  assert.equal(screen.queryByLabelText("Self-weight case ID"),null);
  assert.equal(screen.queryByLabelText("Self-weight pipes"),null);
  prepare();
  assert.equal(field("working, 2 · Loads").textContent,"tip");
  assert.equal(field("Load gravity direction").textContent,"-Z");
  assert.match(field("working, 2 · Loads source").textContent!,/Pending.*assistant/);
  assert.equal(field("outlet, B · Conversion gravity").textContent,"9.75 m/s^2");
  assert.equal(field("outlet, B · Entered weight").textContent,"5 lb/ft");
  assert.equal(field("outlet, B · Lining thickness").textContent,"Not entered");
  assert.match(field("outlet, B · Lining density source").textContent!,/Pending.*assistant/);
  await click("Add weight member");
  assert.deepEqual(options("Weight member 2"),["","inlet","gate"]);
  await submit();
  enter("Weight member 2","inlet");
  assert.ok(screen.getByText(/Force per length needs no gravity conversion/));
  await click("Add weight part");
  assert.ok(!options("Weight part 2").includes("lining"));
  await submit();
  enter("Weight part 2","coating");
  assert.equal(calls.length,0);
  await submit();
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"create_primitive_load",arguments:{
    record:"weight_load",case:"working, 2",target:"new, weight",position:6,values:{
      elements:["outlet, B","inlet"],parts:["lining","coating"],gravity:{value:9.63,unit:"m/s^2"}
    }}}]);
  assert.match(calls[0].text,/"value":9\.630,/);
});

for (const [missing] of draft) test("no self-weight submission without "+missing,async()=>{
  const {calls}=trial(weight,records,{offered:catalogue});
  prepare(missing);
  await submit();
  assert.equal(calls.length,0);
});

test("choosing the first explicit case last preserves the draft and never adopts a project gravity",async()=>{
  const {calls}=trial(weight,records,{offered:catalogue,
    project:row("project","site",{up:entered("-X"),gravity:entered({value:9.8,unit:"m/s^2"})})});
  enter(mode,"attach");
  assert.equal(field("Load gravity direction").textContent,"+X");
  assert.equal(field(gravity).value,"");
  prepare(caseLabel);
  enter(caseLabel,"working, 2");
  await submit();
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes[0].arguments.values,{
    elements:["outlet, B"],parts:["lining"],gravity:{value:9.63,unit:"m/s^2"}
  });
});

test("discarding rows, changing case or abandoning a draft cannot silently reuse a selection",async()=>{
  const {calls}=trial(weight,records,{offered:catalogue,project:row("project","site")});
  prepare();
  assert.equal(field("site · Up").textContent,"Not entered");
  assert.match(field("Load gravity direction").textContent!,/Set the signed up/);
  await click("Add weight member");
  enter("Weight member 2","gate");
  assert.equal(field("gate · Bare basis").textContent,"Not entered");
  await click("Remove last weight member");
  assert.equal(screen.queryByLabelText("gate · Bare basis"),null);
  await click("Add weight part");
  enter("Weight part 2","pipe");
  await click("Remove last weight part");
  assert.ok(options(part).includes("pipe"));
  enter(caseLabel,"first");
  for (const [label] of draft.slice(1)) assert.equal(field(label).value,"",label);
  enter(mode,"refresh");
  assert.equal(screen.queryByLabelText(caseLabel),null);
  enter(mode,"attach");
  assert.equal(field(caseLabel).value,"");
  await submit();
  assert.equal(calls.length,0);
});

test("nonfinite gravity and a changed revision both leave the weight request unsent",async()=>{
  const {calls,publish}=trial(weight,records,{offered:catalogue});
  prepare();
  enter(gravity,"1e999");
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/finite/);
  enter(gravity,"9.61");
  await act(async()=>{
    fireEvent.click(screen.getByRole("button",{name:"Add self-weight"}));
    publish(records);
  });
  assert.equal(calls.length,0);
  assert.equal(field(mode).value,"");
});
