import {act,assert,click,row,screen,test,trial,view} from "./trial.js";
import {render} from "@testing-library/react";
import {trial as open} from "../../test/session.js";
import {ModelTree} from "./ModelTree.js";

test("opening the browser stays busy until the first native record list or refusal arrives",async()=>{
  const {session}=await open();
  const snapshot=session.snapshot();
  let finish:(reply:unknown)=>void;
  const delayed={...session,send:()=>new Promise(resolve=>{finish=resolve;})};
  const panel=render(<ModelTree session={delayed} snapshot={snapshot} close={()=>{}}/>);
  const busy=()=>!!panel.container.querySelector('[aria-busy="true"]');
  assert.ok(!screen.queryByLabelText("Kind"));
  assert.ok(busy(),"the window cannot settle before Kind is present");
  await act(async()=>finish(view([],2)));
  assert.match(screen.getByRole("alert").textContent!,/changed/);
  assert.ok(!busy());
  click("Retry");
  assert.ok(busy());
  await act(async()=>finish({...view([row("node","tip")],1),state:snapshot.view!.state}));
  assert.equal(screen.getByLabelText("Kind").querySelector("option")?.textContent,"All kinds (1)");
  assert.ok(!busy());
});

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
