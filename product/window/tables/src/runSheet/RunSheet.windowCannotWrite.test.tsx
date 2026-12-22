import {example,trial,assert,press,ready,render,screen,cell,waitFor,straight,model,act,button,fireEvent} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";

example("an unavailable native view or mismatched geometry cannot supply a row",async()=>{
  for(const mode of ["missing","revision","geometry"]) {
    const t=trial();
    t.services.set("read_model",()=>{
      if(mode==="missing")throw Error("Model unavailable");
      return mode==="revision" ? model([],7) : {...model(),geometry:{revision:8, points:[]}};
    });
    const root=render(<RunSheet {...t.props}/>);
    assert.match((await screen.findByRole("alert")).textContent!,mode==="missing"?/unavailable/:/revisions differ/);
    assert.ok(!screen.queryByRole("button",{name:"Add row"}));
    root.unmount();
  }
});

example("the native refusal or failed conversion keeps the inputs and cannot report an edit",async()=>{
  for(const blocked of ["apply_changes","convert_quantities"]) {
    const t=trial();
    t.services.set(blocked,()=>{throw Error("Refused");});
    const root=render(<RunSheet {...t.props}/>);
    await ready();
    press("Add row");straight();press("Enter row");
    assert.match((await screen.findByRole("alert")).textContent!,/Refused/);
    assert.equal(screen.queryByLabelText("Layout entry")?.textContent,blocked==="apply_changes" ? "Refused" : undefined);
    assert.equal(cell("End node ID").value,"b");
    assert.equal(t.calls.filter(c=>c.name==="apply_changes").length,Number(blocked==="apply_changes"));
    assert.deepEqual(t.selected,[]);
    press("Cancel");root.unmount();
  }
});

example("concurrent submission leaves only one request in flight",async()=>{
  const t=trial();
  let finish!:(value:unknown)=>void;
  t.services.set("apply_changes",()=>new Promise(ok=>{finish=ok;}));
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Add row");straight();press("Enter row");
  await waitFor(()=>assert.equal(typeof finish,"function"));
  assert.ok(button("Enter row").disabled && button("Cancel").disabled);
  fireEvent.submit(document.querySelector("form")!);
  assert.equal(t.calls.length,4);
  await act(async()=>finish({model:2}));
  assert.deepEqual(t.selected,[{id:"span",kind:"pipe"}]);
});
