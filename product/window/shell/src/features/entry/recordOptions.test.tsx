import {assert, cleanup, click, enter, entered, offers, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import supports from "../support-configuration/SupportConfigurationForm.js";
import display from "../display-units/index.js";
import bulk from "../bulk-change/BulkChangePanel.js";
import components from "../component-creation/RigidDraftFields.js";
import materials from "../material-temperature/MaterialTemperatureForm.js";
import settings from "../model-settings/ModelSettingsSection.js";
import conditions from "../condition-sets/ConditionSetsSection.js";
import pressure from "../pressure-authoring/PressureAuthoringPanel.js";
import boundaries from "../boundary-authoring/BoundaryAuthoringPanel.js";
import {DOFS} from "../boundary-authoring/boundaryDraft.js";
import {identityValue} from "../model-data/OrderedTargets.js";
import {text} from "./controls.js";
import {listIdentityLabel} from "./recordOptions.js";

const escaped = '"n\\u0020\\u00201"';
const invisible = '"\\ufeff"';
const ids = ["n 1","n  1","\ufeff","n\r1",escaped,'"n\\r1"',invisible,"n\t1","n\n1"];
const records = (kind:string) => ids.map(id => row(kind,id));
const select = (label:string) => screen.getByLabelText(label) as HTMLSelectElement;

// Why: The installed driver selects by option label. Assigning the desired value would miss ambiguous labels.
function choose(label:string, text:string) {
  const field = select(label);
  const matches = [...field.options].filter(o => o.label === text);
  assert.equal(matches.length,1,label+" "+text);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

function options(label:string, values = ids, prompt = "Choose…") {
  const field = select(label);
  const choices = [...field.options];
  assert.equal(field.value,"");
  assert.equal(choices[0].label,prompt);
  assert.deepEqual(choices.map(o => o.getAttribute("value")),["",...values],label);
  assert.equal(new Set(choices.map(o => o.label)).size,choices.length,label);
  const shown = (id:string) => choices[values.indexOf(id)+1].label;
  assert.equal(shown("n 1"),"n 1");
  assert.equal(shown("n  1"),escaped);
  assert.equal(shown("n\r1"),'"n\\r1"');
  assert.equal(shown("\ufeff"),invisible);
  assert.equal(shown(escaped),JSON.stringify(escaped));
}

test("the display label, value and read-only record distinguish twins and literal escape text", () => {
  const prompt = "Choose a record…";
  const keys = [...ids,prompt,JSON.stringify(prompt)];
  const {calls} = trial(display,keys.map((id,i) => row("node",id,{x:entered({value:i+1,unit:"m"})})));
  options("Display record",["study",...keys],prompt);
  for (const [index,id] of keys.entries()) {
    const label = select("Display record").options[index+2].label;
    choose("Display record",label);
    assert.equal(select("Display record").value,id);
    assert.equal(screen.getByLabelText(label+" · X").textContent,(index+1)+" m");
  }
  assert.equal(calls.length,0);
});

test("support selection and the submitted node keep separate identities",async () => {
  const prompt = "Create a new support";
  const supportIds = [...ids.map(id=>"s"+id),prompt,JSON.stringify(prompt)];
  const list = supportIds.map((id,i)=>row("support",id,{name:entered("Seat "+i),node:entered("n  1")}));
  const {calls} = trial(supports,[...records("node"),...list],{offered:offers("update_support")});
  const field = select("Support to edit");
  assert.deepEqual([...field.options].map(o=>o.value),["",...supportIds]);
  assert.equal(new Set([...field.options].map(o=>o.label)).size,supportIds.length+1);
  assert.equal(screen.getByLabelText("Support count").textContent,String(list.length));
  const target = '"sn\\u0020\\u00201"';
  choose("Support to edit",target);
  assert.equal(screen.getByLabelText(target+" · Name").textContent,"Seat 1");
  assert.equal(screen.getByLabelText(target+" · Node").textContent,escaped);
  options("Support node");
  await click("Apply support configuration");
  assert.equal(calls.length,0);
  for (const [text,id] of [[escaped,"n  1"],[invisible,"\ufeff"],['"n\\r1"',"n\r1"]]) {
    choose("Support node",text);
    await click("Apply support configuration");
    assert.deepEqual(calls.at(-1)?.changes,[{id:"entry-0",operation:"update_support",arguments:{
      target:"sn  1",record:"support",values:{node:id}
    }}]);
  }
});

test("bulk addition and removal use exact identities and retain the requested order",async () => {
  const prompt = "Choose a record";
  const {calls} = trial(bulk,[...records("pipe"),row("pipe",prompt),row("material","M")],
    {selected:{kind:"pipe",id:"n  1"},offered:offers("set_field")});
  options("Add target",[...ids,prompt,"M"],prompt);
  choose("Add target",escaped);
  await click("Add selected record");
  assert.equal(screen.getByTestId("bulk-change-scope").textContent,"1 selected entity.");
  assert.ok(![...select("Add target").options].some(o=>o.value==="n  1"));
  choose("Add target","n 1");
  assert.equal(screen.getByTestId("bulk-change-scope").textContent,"2 selected entities.");
  await click("Remove "+escaped+" from selection");
  assert.equal(screen.getByTestId("bulk-change-scope").textContent,"1 selected entity.");
  choose("Add target",escaped);
  choose("Change","Reassign the material");
  choose("Material","M");
  assert.deepEqual([...screen.getByTestId("bulk-change-affected").querySelectorAll("tbody tr")].map(tr=>tr.firstChild?.textContent),["n 1",escaped]);
  await click("Apply bulk change");
  assert.deepEqual(calls[0].changes.map(c=>c.arguments.target),["n 1","n  1"]);
});

test("component inspection, node ends, span and bare pipe selectors distinguish all choices", () => {
  trial(components,records("node"));
  choose("Component kind","tee");
  for (const label of ["From node","To node","Branch node"]) options(label);
  cleanup();
  trial(components,records("tee"));
  options("Inspect component");
  cleanup();
  trial(components,records("pipe"));
  choose("Component kind","expansion joint");
  options("Span to replace");
  cleanup();
  trial(settings,records("pipe"));
  options("Weight pipe");
});

test("case and temperature edits keep the selected record, including a carriage return",async () => {
  const prompt = "Choose a case…";
  const {calls} = trial(conditions,[...records("case"),row("case",prompt)],{offered:offers("set_load_case_condition_use")});
  options("Condition case",[...ids,prompt],prompt);
  choose("Condition case",'"n\\r1"');
  choose("Added weight from condition sets","Yes");
  await click("Apply condition use");
  assert.equal(calls[0].changes[0].arguments.target,"n\r1");
  cleanup();
  trial(materials,records("material"));
  options("Material");
  cleanup();
  const points = ids.map(id=>row("material_point",id,{material:entered("steel")}));
  const temp = trial(materials,[row("material","steel"),...points],{offered:offers("delete_material_point")});
  choose("Material","steel");
  options("Temperature point",ids,"Add a temperature point");
  choose("Temperature point",escaped);
  await click("Remove temperature point");
  assert.equal(temp.calls[0].changes[0].arguments.target,"n  1");
});

test("pressure case, region, joint and both existing terminals keep exact IDs",async () => {
  const project = row("project","project",{pressure_treatment:entered("exact_pressure_v3")});
  trial(pressure,records("expansion_joint"),{project});
  options("Expansion joint");
  cleanup();
  trial(pressure,records("case"));
  options("Pressure case");
  cleanup();
  trial(pressure,[row("case","load"),...records("pressure_region")]);
  choose("Pressure case","load");
  options("Pressure region to edit",ids,"Add a pressure region to this case");
  cleanup();
  const {calls} = trial(pressure,[row("case","load"),row("pressure_region","region"),...records("end")],
    {offered:offers("set_field")});
  choose("Pressure case","load");
  choose("Pressure region to edit","region");
  fireEvent.click(screen.getByLabelText("Replace terminals"));
  options("Terminal 1");
  options("Terminal 2");
  choose("Terminal 1",invisible);
  choose("Terminal 2",escaped);
  await click("Apply pressure region");
  assert.deepEqual(calls[0].changes[0].arguments.values,{terminals:["\ufeff","n  1"]});
});

test("bulk condition assignment transfers a FEFF-only pipe unchanged",async () => {
  const {calls} = trial(bulk,[row("condition","set"),row("pipe","\ufeff")],{offered:offers("assign_condition_set")});
  choose("Add target",invisible);
  choose("Change","Assign condition set");
  choose("Condition set","set");
  enter("Assignment ID for "+invisible,"assignment");
  enter("Contents name","Water");
  await click("Apply bulk change");
  assert.deepEqual(calls[0].changes[0].arguments.values,{element:"\ufeff",condition:"set",contents_name:"Water"});
});

test("boundary members use the exact chosen node even beside its trimmed twin",async () => {
  const {calls} = trial(boundaries,[...records("node"),row("node","\ufeffn 1")],{offered:offers("create_support")});
  options("Boundary node",[...ids,"\ufeffn 1"]);
  enter("Boundary ID","B");
  enter("Boundary label","Pump");
  choose("Boundary kind","equipment");
  enter("Equipment reference","P");
  enter("Boundary provenance","Test");
  choose("Boundary coordinate system","global");
  for (const dof of DOFS) choose(dof+" mode",dof==="UX"?"rigid":"free");
  for (const [label,node] of [['"\\ufeffn\\u00201"',"\ufeffn 1"],[invisible,"\ufeff"]]) {
    choose("Boundary node",label);
    await click("Create boundary");
    const values = calls.at(-1)!.changes[0].arguments.values as {node:string};
    assert.equal(values.node,node);
  }
});

test("a new support may select an invisible node without submitting an empty choice",async () => {
  const {calls} = trial(supports,records("node"),{offered:offers("create_support")});
  enter("Support ID","new");
  choose("Support family","Guide");
  await click("Restrain UY");
  assert.ok(!select("Support node").checkValidity());
  choose("Support node",invisible);
  await click("Create support");
  assert.deepEqual(calls[0].changes[0].arguments.values,{node:"\ufeff",family:"guide",restraints:["UY"]});
});

test("the existing condition assignment selector transfers the exact condition ID",async () => {
  const {calls} = trial(conditions,[row("condition","\ufeff"),row("pipe","pipe")],{offered:offers("assign_condition_set")});
  enter("Assignment id","item");
  choose("Condition set",invisible);
  choose("Assigned pipe","pipe");
  enter("Contents name","Water");
  await click("Assign condition set");
  assert.deepEqual(calls[0].changes[0].arguments.values,{element:"pipe",condition:"\ufeff",contents_name:"Water"});
});

test("blank and padded IDs fail while ordinary typed fields keep their own validation", () => {
  for (const id of [""," "," n","n ","n\n","\u0085n"]) assert.throws(()=>identityValue(id),/Choose/);
  const data = new window.FormData();
  data.set("assignment","\ufeff");
  assert.throws(()=>text(data,"assignment"),/Enter/);
  data.set("assignment","  typed  ");
  assert.equal(text(data,"assignment"),"  typed  ");
});

const basisIds = [...ids,"Choose…",'"Choose…"'];
const bases = basisIds.map((id,i) => row("material_basis",id,{name:entered("Basis "+i)}));

test("a point can be created using only the chosen invisible basis",async () => {
  const {calls} = trial(materials,[row("material","steel"),...bases],{offered:offers("create_material_point")});
  choose("Material","steel");
  options("Point basis",basisIds);
  enter("Temperature point ID","hot");
  choose("Point basis",invisible);
  await click("Add temperature point");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes[0].arguments,{
    target:"hot",position:bases.length+1,values:{material:"steel",basis:"\ufeff"}
  });
});

test("a point shows the stored basis and refuses simultaneous replacement and removal",async () => {
  const point = row("material_point","hot",{material:entered("steel"),basis:entered("n  1"),notes:entered("prior")});
  const {calls} = trial(materials,[row("material","steel"),...bases,point],{offered:offers("set_field")});
  choose("Material","steel");
  choose("Temperature point","hot");
  assert.equal(screen.getByLabelText("hot · Basis").textContent,escaped);
  choose("Point basis",invisible);
  enter("Point provenance","checked");
  fireEvent.click(screen.getByText("Clear individual fields"));
  const remove = screen.getByRole("checkbox",{name:"Remove basis"});
  fireEvent.click(remove);
  await click("Apply temperature point");
  assert.match(screen.getByRole("alert").textContent!,/either removal or a replacement/);
  assert.equal(calls.length,0);
  fireEvent.click(remove);
  await click("Apply temperature point");
  assert.deepEqual(calls[0].changes[0].arguments,{
    target:"hot",record:"material_point",values:{basis:"\ufeff",notes:"checked"}
  });
  choose("Point basis","Choose…");
  enter("Point provenance","");
  fireEvent.click(remove);
  await click("Apply temperature point");
  assert.deepEqual(calls[1].changes[0].arguments,{
    target:"hot",record:"material_point",values:{},remove:["basis"]
  });
});

test("basis headings, details and delete buttons identify the same exact record",async () => {
  const {calls} = trial(materials,bases,{offered:offers("delete_material_basis")});
  for (const [label,id] of [["n 1","n 1"],[escaped,"n  1"],[invisible,"\ufeff"],['"n\\r1"',"n\r1"],
    [JSON.stringify(escaped),escaped],['"Choose…"',"Choose…"]]) {
    await click("Delete material basis "+label);
    assert.deepEqual(calls.at(-1)?.changes[0].arguments,{target:id});
    assert.ok(screen.getByRole("heading",{name:label}));
    assert.equal(screen.getByLabelText(label+" · Name").textContent,"Basis "+basisIds.indexOf(id));
  }
});

test("format controls and literal escapes select distinct records without changing their IDs", () => {
  const bmp = '"a\\ufff9b"';
  const supplementary = '"a\\ud80d\\udc30b"';
  const pairs = [
    ["ab","ab"],["a\ufff9b",bmp],["a\u{13430}b",supplementary],
    [bmp,JSON.stringify(bmp)],[supplementary,JSON.stringify(supplementary)],
    ["a\\ufff9b",'"a\\\\ufff9b"'],["a\\ud80d\\udc30b",'"a\\\\ud80d\\\\udc30b"'],
    ["Choose a load…","Choose a load…"],["Not supplied","Not supplied"],
    ["Choose a wind load…",'"Choose\\u0020a\\u0020wind\\u0020load…"'],["Café 2","Café 2"]
  ];
  const {calls} = trial(display,pairs.map(([id],i) => row("node",id,{x:entered({value:i+1,unit:"m"})})));
  for (const [i,[id,label]] of pairs.entries()) {
    choose("Display record",label);
    assert.equal(select("Display record").value,id);
    assert.equal(screen.getByLabelText(label+" · X").textContent,(i+1)+" m");
  }
  assert.equal(calls.length,0);
});

test("a list distinguishes a comma-bearing identity, separate entries and a literal sentinel", () => {
  const list = (values:string[]) => values.map(id => listIdentityLabel(id,"none")).join(", ") || "none";
  assert.equal(list(["a, b"]),'"a, b"');
  assert.equal(list(["a","b"]),"a, b");
  assert.equal(list(['"a, b"']), '"\\"a,\\u0020b\\""');
  assert.equal(list([]),"none");
  assert.equal(list(["none"]),'"none"');
  assert.equal(list(['"none"']), '"\\"none\\""');
  assert.equal(listIdentityLabel("none"),"none");
  assert.equal(listIdentityLabel("a,  b"),'"a,\\u0020\\u0020b"');
  assert.equal(listIdentityLabel("a\ufff9b"),'"a\\ufff9b"');
  assert.equal(listIdentityLabel("a\\ufff9b"),'"a\\\\ufff9b"');
});
