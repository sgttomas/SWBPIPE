import {example,model,node,trial,assert,fill,press,ready,render,screen,cell,read,button,fireEvent,waitFor,straight} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";

example("Enter and shift-Enter follow the enabled cells, including the last field and action buttons",async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  screen.getByText("Add the first element to start a run.");
  press("Add row");
  screen.getByText("New element");
  screen.getByText("Enter offsets from the chosen node. Give quantities with their unit.");
  const from=cell("From node");
  from.focus();
  fireEvent.keyDown(from,{key:"Enter",shiftKey:true});
  assert.ok(document.activeElement===from);
  fireEvent.keyDown(from,{key:"Enter"});
  assert.ok(document.activeElement===cell("Start node ID"));
  const options=(key:string)=>[...(cell(key) as HTMLSelectElement).options].map(o=>o.label);
  assert.deepEqual(options("Offset unit"),["Choose…","m","mm","in","ft"]);
  assert.deepEqual(options("Start unit"),options("Offset unit"));
  assert.deepEqual(options("Element kind"),["Choose…","Straight pipe","Bend","Tee","Branch","Reducer","Valve",
    "Flange","Expansion joint","Rigid element"]);
  assert.equal(cell("Local Y").getAttribute("placeholder"),"x, y, z");
  assert.equal(cell("Coating thickness").getAttribute("placeholder"),"Value and unit");
  assert.equal(cell("Start unit").disabled,false);
  straight();
  assert.equal(cell("Offset unit").disabled,true);
  cell("Offset X").focus();
  fireEvent.keyDown(cell("Offset X"),{key:"Enter",shiftKey:true});
  assert.ok(document.activeElement===cell("Start Z"));
  cell("Local Y").focus();
  fireEvent.keyDown(cell("Local Y"),{key:"Enter"});
  assert.ok(document.activeElement===cell("End number"));
  const last=cell("Coating density");
  last.focus();
  fireEvent.keyDown(last,{key:"Enter"});
  assert.ok(document.activeElement===button("Enter row"));
  assert.equal(fireEvent.keyDown(button("Cancel"),{key:"Enter"}),true);
  assert.equal(t.calls.length,1);
  fireEvent.keyDown(last,{key:"Enter",metaKey:true});
  await waitFor(()=>assert.equal(t.selected.length,1));
  assert.deepEqual(t.selected,[{id:"span",kind:"pipe"}]);
});

example("the support identity follows a changed node only while it is an offer",async()=>{
  const t=trial(model([node("node:x"),node("node:y")]));
  render(<RunSheet {...t.props} selected={{kind:"pipe",id:"unrelated"}}/>);
  await ready();
  press("Add support");
  screen.getByText("New support");
  screen.getByText("Restraints accept UX, UY, UZ, RX, RY, RZ or * for all six. Use - for none.");
  assert.equal(cell("Restraints").getAttribute("placeholder"),"UX, UY, …");
  assert.equal(cell("Support node").value,"");
  assert.equal(cell("Support ID").value,"");
  assert.deepEqual([...(cell("Support kind") as HTMLSelectElement).options].map(o=>o.label),
    ["Choose…","Anchor","Guide","Line stop","Rest with lift-off","Gap","Friction support","Linear spring",
      "Variable spring","Constant-effort hanger","Snubber"]);
  fill("Support node","node:x");
  assert.equal(cell("Support ID").value,"support:x");
  assert.equal(read("Support ID source"),"Offered");
  fill("Support node","node:y");
  assert.equal(cell("Support ID").value,"support:y");
  fill("Support node","");
  assert.equal(cell("Support ID").value,"");
  fill("Support node","node:x");
  fill("Support ID","north");
  fill("Support node","node:y");
  assert.equal(cell("Support ID").value,"north");
  assert.equal(read("Support ID source"),"Entered");
  fill("Support kind","gap");
  assert.deepEqual([...(cell("Sense") as HTMLSelectElement).options].map(o=>o.label),["Choose…","positive","negative","both"]);
  assert.equal(cell("Clearance").getAttribute("placeholder"),"Value and unit");
  press("Cancel");
  press("Add support");
  assert.equal(cell("Support ID").value,"");
  assert.equal(t.calls.length,1);
});
