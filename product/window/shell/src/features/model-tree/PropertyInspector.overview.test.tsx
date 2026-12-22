import {act,assert,click,entered,row,screen,test,trial} from "./trial.js";

test("pending library values remain distinct from personal confirmation across selection and undo",async()=>{
  const source = {origin:{kind:"library",file:"Factory",record:"B",version:"4"},author:"assistant",pending:true};
  const valve = row("valve","v",{component_weight:entered({value:2,unit:"kg"},source)});
  const other = row("node","n");
  const t = await trial([valve,other],valve);
  click("Select node n");
  click("Select valve v");
  screen.getByText("Pending · Component weight 2 kg");
  screen.getByText("Library · assistant · Factory · 4 · B");
  await act(async()=>{click("Confirm Component weight");});
  assert.equal(t.edits[0].name,"check_value");
  assert.deepEqual(t.edits[0].args,{target:"v",field:"component_weight"});
  const confirmed = {...source,pending:false,confirmation:{by:"person",change:"1"}};
  await t.publish([row("valve","v",{component_weight:entered({value:2,unit:"kg"},confirmed)}),other]);
  screen.getByText("Library · assistant · Factory · 4 · B · Confirmed by person");
  assert.equal(screen.queryByText(/Pending/),null);
  await act(async()=>{click("Undo");});
  await t.publish([valve,other]);
  screen.getByText("Pending · Component weight 2 kg");
});
