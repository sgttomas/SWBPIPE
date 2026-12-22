import {act,example,model,node,pipe,row,trial,assert,fill,press,ready,render,screen,cell,read,button,fireEvent,waitFor,straight} from "./test/actions.js";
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

example("loads at a junction appear once on the incoming member and keep their own identities",async()=>{
  const data=model([node("A"),node("B"),node("C"),node("D"),
    pipe("branch","B","D"),pipe("in","A","B"),pipe("out","B","C"),
    row("support","rest",{node:"B",family:"anchor"}),row("point_load","lift",{node:"B"}),
    row("occasional_load","push",{node:"B"}),row("point_load","pull",{node:"A"}),
    row("point_load","mid",{element:"branch"})]);
  const t=trial(data);
  render(<RunSheet {...t.props} selected={{kind:"point_load",id:"lift"}}/>);
  await ready();
  assert.deepEqual(screen.getAllByRole("row").slice(1).map(r=>r.getAttribute("aria-selected")),["false","true","false"]);
  assert.equal(button("Select point load lift on in").getAttribute("aria-pressed"),"true");
  assert.equal(button("Select occasional load push on in").getAttribute("aria-pressed"),"false");
  assert.equal(screen.queryAllByRole("button",{name:/Select .*load .* on /}).length,3);
  press("Select occasional load push on in");
  press("Select point load pull on in");
  assert.deepEqual(t.selected,[{kind:"occasional_load",id:"push"},{kind:"point_load",id:"pull"}]);
});

example("a row opens the host menu at the pointer or row header without selecting or writing",async()=>{
  const data=model([node("A"),node("B"),node("C"),
    pipe("s9","A","B"),{...pipe("turn","B","C"),kind:"bend"}]);
  const t=trial(data);
  type Menu=Parameters<NonNullable<Parameters<typeof RunSheet>[0]["menu"]>>[0];
  const seen: Menu[]=[];
  const mounted=render(<RunSheet {...t.props} menu={m=>seen.push(m)}/>);
  await ready();
  const entries=screen.getAllByRole("row").slice(1) as HTMLTableRowElement[];
  const [straightRow,bend]=entries;
  const before=t.calls.length;
  assert.equal(straightRow.getAttribute("aria-keyshortcuts"),"Shift+F10");
  assert.equal(fireEvent.contextMenu(straightRow.cells[2],{clientX:37,clientY:159}),false);
  const first=seen[0];
  assert.ok(first.request.returnFocus===straightRow);
  assert.deepEqual(first.key,{kind:"pipe",id:"s9"});
  assert.deepEqual(first.request.anchor,{x:37,y:159});
  assert.deepEqual(first.entries.map(item=>[item.kind,item.id,item.label]),[
    ["command","select","Select s9"],["command","details","Show details for s9"],
    ["command","offset","Change offset of s9"],
  ]);
  assert.equal(t.selected.length,0);
  assert.equal(screen.queryAllByLabelText("Inspected element").length,0);
  const header=bend.cells[0];
  header.getBoundingClientRect=()=>new window.DOMRect(13,51,84,30);
  for(const other of [{key:"F10"},{key:"F9",shiftKey:true},{key:"ContextMenu",ctrlKey:true},
    {key:"F10",shiftKey:true,metaKey:true},{key:"F10",shiftKey:true,altKey:true},
    {key:"ContextMenu",isComposing:true}]) assert.equal(fireEvent.keyDown(bend,other),true);
  fireEvent.keyDown(button("Inspect turn"),{key:"ContextMenu"});
  assert.equal(seen.length,1);
  for (const keys of [{key:"ContextMenu"},{key:"F10",shiftKey:true}]) {
    bend.focus();
    assert.equal(fireEvent.keyDown(bend,keys),false);
    const last=seen.at(-1)!;
    assert.ok(last.request.returnFocus===bend);
    assert.deepEqual(last.request.anchor,{x:13,y:81});
    assert.deepEqual(last.key,{kind:"bend",id:"turn"});
    assert.deepEqual(last.entries.map(e=>e.label),["Select turn","Show details for turn"]);
    fireEvent.click(button("Inspect s9"));
    assert.equal(read("Inspected element"),"s9");
    act(()=>last.entries[1].run());
    await waitFor(()=>assert.equal(read("Inspected element"),"turn"));
    fireEvent.contextMenu(bend);
    const hidden=seen.at(-1)!.entries[1];
    assert.equal(hidden.label,"Hide details for turn");
    act(()=>hidden.run());
    await waitFor(()=>assert.equal(screen.queryAllByLabelText("Inspected element").length,0));
    act(()=>last.entries[0].run());
  }
  assert.deepEqual(t.selected,[{kind:"bend",id:"turn"},{kind:"bend",id:"turn"}]);
  mounted.rerender(<RunSheet {...t.props}/>);
  const count=seen.length;
  assert.equal(straightRow.hasAttribute("aria-keyshortcuts"),false);
  assert.equal(fireEvent.contextMenu(straightRow),true);
  assert.equal(fireEvent.keyDown(bend,{key:"ContextMenu"}),true);
  assert.equal(seen.length,count);
  assert.equal(t.calls.length,before);
});
