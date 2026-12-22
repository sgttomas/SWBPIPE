import {act,assert,click,edit,input,quantity,row,screen,test,trial} from "./trial.js";

test("refusal preserves the correction and a second submission waits for the first",async()=>{
  const support = row("support","s",{gap:quantity(4,"mm")});
  const t = await trial([support],support);
  t.actions.apply=()=>{throw Error("Refused by model");};
  await edit("Gap","-10");
  assert.match(screen.getByRole("alert").textContent!,/Refused by model/);
  assert.equal(input("Gap").value,"-10");
  click("Cancel");
  screen.getByText("4 mm");
  let finish:()=>void;
  t.actions.apply=()=>new Promise<void>(resolve=>{finish=resolve;});
  await edit("Gap","10");
  click("Apply");
  assert.equal(t.edits.length,2);
  await act(async()=>finish());
  assert.deepEqual(t.edits[1].args,{record:"support",target:"s",values:{gap:{value:10,unit:"mm"}}});
});

test("an unavailable Undo does not remove the current record list",async()=>{
  const t = await trial([row("node","n")]);
  t.actions.apply=()=>{throw Error("Nothing to undo");};
  await act(async()=>{click("Undo");});
  assert.match(screen.getByRole("alert").textContent!,/Nothing to undo/);
  click("Select node n");
  screen.getByText("Node · n");
});
