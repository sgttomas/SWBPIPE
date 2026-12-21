import {example,model,node,pipe,trial,assert,fill,press,ready,render,screen,cell,read,button,fireEvent,waitFor,straight} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";

example("the layout enters the two new nodes and the run at once with no model writes while typing",async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  assert.equal(read("Elements"),"0");
  press("Add row");
  for(const label of ["Material","Section","Local Y","Offset X","Element kind","Wind exposure"]) {
    assert.equal(cell(label).value,"");
  }
  straight();
  fill("Element label","West loop");
  assert.equal(t.calls.length,1);
  assert.ok(cell("Offset unit").disabled);
  assert.equal(read("Section source"),"Entered");
  press("Enter row");
  await waitFor(()=>assert.ok(button("Add row")));
  assert.equal(t.calls.length,4);
  const call=t.calls.at(-1)!;
  assert.equal(call.name,"apply_changes");
  assert.equal(call.revision,1);
  const changes=JSON.parse(call.source).changes;
  assert.deepEqual(changes.map((step:{id:string})=>step.id),["a","b","span"]);
  assert.deepEqual(changes[1].arguments.values.x,{value:2,unit:"m"});
  assert.equal(changes[2].arguments.values.name,"West loop");
  assert.deepEqual(t.selected,[{id:"span",kind:"pipe"}]);
});

example("Enter advances the offset coordinates and kind, Escape cancels, and modified Enter commits",async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Add row");
  cell("Offset X").focus();
  for(const modifier of [{altKey:true},{isComposing:true}]) {
    fireEvent.keyDown(cell("Offset X"),{key:"Enter",...modifier});
    assert.ok(document.activeElement===cell("Offset X"));
  }
  for(const name of ["Offset Y","Offset Z","Element kind","Local Y"]) {
    fireEvent.keyDown(document.activeElement!,{key:"Enter"});
    assert.ok(document.activeElement===cell(name));
  }
  fireEvent.keyDown(cell("Local Y"),{key:"Enter",shiftKey:true});
  assert.ok(document.activeElement===cell("Element kind"));
  fireEvent.keyDown(cell("Element kind"),{key:"Tab"});
  fireEvent.keyDown(cell("Element kind"),{key:"Escape"});
  assert.ok(!screen.queryByLabelText("Element kind"));
  assert.equal(t.calls.length,1);
  press("Add row");
  straight();
  fireEvent.keyDown(cell("Local Y"),{key:"Enter",ctrlKey:true});
  await waitFor(()=>assert.equal(t.selected.length,1));
  assert.ok(button("Add row"));
});

example("selection and fit address the exact element, independent of its position and label",async()=>{
  const data=model([node("A","30"),node("B","80"),node("C","12"),node("D","20"),
    pipe("s2","A","B"),pipe("s9","B","C"),pipe("s1","A","D")]);
  const t=trial(data), fitted:unknown[]=[];
  render(<RunSheet {...t.props} selected={{id:"s9",kind:"pipe"}} onFit={k=>fitted.push(k)}/>);
  await ready();
  const rows=screen.getAllByRole("row").slice(1);
  assert.deepEqual(rows.map(r=>r.getAttribute("aria-selected")),["false","true","false"]);
  assert.equal(read("Elements"),"3");
  assert.equal(read("Last element"),"s1");
  press("Fit s1");
  assert.deepEqual(fitted,[{kind:"pipe",id:"s1"}]);
  assert.equal(t.selected.length,0);
  rows[0].focus();
  fireEvent.keyDown(rows[0],{key:"ArrowDown"});
  assert.ok(document.activeElement===rows[1]);
  fireEvent.keyDown(rows[1],{key:"ArrowUp"});
  assert.ok(document.activeElement===rows[0]);
  fireEvent.keyDown(rows[0],{key:"Enter"});
  fireEvent.keyDown(rows[1],{key:" "});
  fireEvent.click(rows[2]);
  assert.deepEqual(t.selected.map(k=>k.id),["s2","s9","s1"]);
  press("Add row");
  assert.equal(cell("From node").value,"D");
  assert.equal(read("From node source"),"Offered");
});
