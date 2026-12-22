import {act,assert,click,row,screen,test,trial,view} from "./trial.js";

test("a late view cannot displace a newer revision, and mismatched reads are refused",async()=>{
  const t = await trial([row("node","start")]);
  let finish:(view:unknown)=>void;
  t.actions.read=()=>new Promise(resolve=>{finish=resolve;});
  await t.publish([row("node","old")]);
  assert.ok(!screen.queryByRole("button",{name:"Select node start"}));
  t.actions.read=()=>view([row("node","tip")],6);
  await t.publish([row("node","tip")]);
  await act(async()=>finish(view([row("node","old")],5)));
  click("Select node tip");
  await t.publish([row("node","new")]);
  assert.match(screen.getByRole("alert").textContent!,/changed/);
  t.actions.read=()=>view([row("node","new")],7);
  await act(async()=>{click("Retry");});
  click("Select node new");
  assert.deepEqual(t.selections.map(key=>key.id),["tip","new"]);
});
