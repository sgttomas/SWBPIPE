import {act,assert,click,edit,quantity,row,screen,test,trial} from "./trial.js";

test("a bend edit, undo and redo follow native revisions, with no speculative local value",async()=>{
  const original = row("bend","B",{radius:quantity(120,"mm")});
  const updated = row("bend","B",{radius:quantity(160,"mm")});
  const t = await trial([original],original);
  await edit("Radius","160");
  screen.getByText("120 mm");
  assert.deepEqual(t.edits[0].args,{target:"B",record:"bend",values:{radius:{value:160,unit:"mm"}}});
  await t.publish([updated]);
  screen.getByText("160 mm");
  await act(async()=>{click("Undo");});
  await t.publish([original]);
  screen.getByText("120 mm");
  await act(async()=>{click("Redo");});
  await t.publish([updated]);
  screen.getByText("160 mm");
  assert.deepEqual(t.edits.map(edit=>[edit.name,edit.expected]),[
    ["revise",{model:4}],["undo",{model:5,pack:7}],["redo",{model:6,pack:7}]]);
});
