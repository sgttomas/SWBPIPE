import { example,assert,client,model,render,read,screen,press,act,file,hash } from "./test/window.js";
import { fireEvent, within } from "@testing-library/react";
import panel from "./ModelDocumentSaveDialog.js";
import { fileCommand } from "./modelDocumentSave.js";
import { recordedCount } from "./recordedSolves.js";
import { Window } from "../../Window.js";

const study = {...file, name:"Study.swbpipe", sha256:"c".repeat(64)};
const kept = {revision:1, file:study, replaced:true, durability:"synced"};
const reopened = {revision:2, file:{...study, sha256:null}, missing:[], solves:2};
const HISTORY = "The file lists 2 recorded solves. Open History to inspect the results.";

async function command(name:string) {
  press("Commands");
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name}));});
}

async function open(replies:unknown[]) {
  let current = model();
  const started = await client(name=>{
    if (name==="read_model") return current;
    const reply = replies.shift();
    if (reply instanceof Error) throw reply;
    if (name==="open_project" && reply) {
      current = model(2);
      started.send(current);
    }
    return reply;
  });
  render(<Window session={started.session} additions={[panel]}/>);
  const toolbar = within(screen.getByRole("banner"));
  return {...started, toolbar, status:toolbar.getByRole("status")};
}

example("saving a project names the file, and cancelling says so",async()=>{
  const {status,calls,toolbar}=await open([null,kept,null]);
  await command("Save project");
  assert.equal(status.textContent,"Save cancelled");
  await command("Save project");
  assert.equal(status.textContent,"Saved project, revision 1 · Study.swbpipe");
  assert.equal(toolbar.queryByRole("alert"),null);
  press("Panels");
  press("Model file");
  assert.equal(await read("File action"),"Saved project, revision 1");
  assert.equal(await read("File SHA-256"),study.sha256);
  assert.equal(screen.queryByLabelText("Recorded solves"),null);
  await command("Save project");
  assert.equal(status.textContent,"Save cancelled");
  assert.equal(await read("Last successful action"),"Saved project, revision 1");
  const sent=calls.filter(c=>c.name==="save_project");
  assert.equal(sent.length,3);
  for(const call of sent)assert.deepEqual([call.args.arguments,call.args.expected],[{},{model:1}]);
});

example("an uncertain folder sync is a warning beside a successful save",async()=>{
  const {toolbar,status}=await open([{...kept,durability:"uncertain"}]);
  await command("Save project");
  assert.ok(status.textContent?.startsWith("Saved project, revision 1 · Study.swbpipe"));
  assert.equal(toolbar.getByRole("alert").textContent,"Saved. The folder sync is unconfirmed.");
});

example("opening a project reports the file’s declared solve count before History has checked it",async()=>{
  const {status,send}=await open([null,reopened]);
  await command("Open project");
  assert.equal(status.textContent,"Open cancelled");
  await command("Open project");
  assert.equal(status.textContent,"Opened project, revision 2 · Study.swbpipe"+HISTORY);
  press("Panels");
  press("Model file");
  assert.equal(await read("Recorded solves"),HISTORY);
  // Why: Only a save reads every byte, so an opened project has no file hash to show.
  assert.equal(screen.queryByLabelText("File SHA-256"),null);
  assert.equal(await read("Model state"),hash);
  await act(async()=>send(model(3)));
  assert.ok(status.textContent?.includes("Revision 3 has the same model as this file."));
  await act(async()=>send(model(4,"d".repeat(64))));
  assert.ok(status.textContent?.includes("Revision 4 differs from this file."));
});

example("a project without recorded solves does not mention them",async()=>{
  const {status}=await open([{...reopened,solves:0}]);
  await command("Open project");
  assert.equal(status.textContent,"Opened project, revision 2 · Study.swbpipe");
});

example("one recorded solve reads as one, and lost records are a warning",async()=>{
  const lost="The last solve records of this project are missing.";
  const {status,toolbar}=await open([{...reopened,solves:1,missing:[lost]}]);
  await command("Open project");
  assert.ok(status.textContent?.includes("The file lists 1 recorded solve. Open History to inspect the results."));
  assert.equal(toolbar.getByRole("alert").textContent,lost);
  press("Panels");
  press("Model file");
  assert.equal(await read("Recorded solves"),"The file lists 1 recorded solve. Open History to inspect the results.");
  assert.deepEqual(screen.getAllByRole("alert").map(alert=>alert.textContent),[lost,lost]);
});

example("a refused open shows the reason and claims no success",async()=>{
  const {status,toolbar}=await open([Error("This file is empty.\nThe open work is unchanged.")]);
  await command("Open project");
  assert.match(toolbar.getByRole("alert").textContent!,/This file is empty\.\s+The open work is unchanged\./);
  assert.equal(status.textContent,"");
});

example("an incomplete project receipt is never reported as a success",async()=>{
  const {view,session}=await client(()=>model());
  const complete=(opening:boolean,reply:unknown)=>{
    const action=fileCommand(opening,true)(()=>({...session.snapshot(),view}));
    try { return action.complete(reply); } finally { action.fail("end"); }
  };
  assert.equal(complete(true,reopened).message,"Opened project, revision 2");
  for(const change of [{solves:undefined},{solves:-1},{solves:0.5},{missing:undefined},{missing:[""]},{missing:"none"}]){
    assert.throws(()=>complete(true,{...reopened,...change}),/does not describe this project's history/);
  }
  assert.throws(()=>complete(true,{...reopened,revision:1}),/out of date/);
  assert.equal(complete(false,kept).message,"Saved project, revision 1");
  for(const change of [{revision:2},{replaced:1},{durability:"lost"},{file:{...study,state:"b".repeat(64)}}]){
    assert.throws(()=>complete(false,{...kept,...change}),/does not confirm this project/);
  }
  // Why: A save has read every byte, so a missing hash there means the receipt is wrong.
  assert.throws(()=>complete(false,{...kept,file:{...study,sha256:null}}),/Incomplete file identity/);
});

example("a history without its solves is refused rather than counted as none",async()=>{
  const states=[{solves:[{saved:true},{saved:false}]},{solves:[]},{solves:[{saved:true}]}];
  assert.deepEqual(recordedCount({revision:2,states},2),{solves:3,unsaved:1});
  for(const reply of [null,{},{states:null},{states:[{}]},{states:[null]},{states:[{solves:[{}]}]},{states:[{solves:[null]}]}]){
    assert.throws(()=>recordedCount(reply,2),/Incomplete project history/);
  }
});

example("a refusal in the panel is still there when the person opens the panel again",async()=>{
  const reason="A solve started while you were choosing a file. Choose it again.\nThe open work is unchanged.";
  await open([Error(reason)]);
  press("Panels");
  press("Model file");
  await read("Up axis");
  await act(async()=>{press("Open model");});
  press("Close panel");
  assert.equal(screen.queryByRole("alert"),null);
  press("Panels");
  press("Model file");
  assert.deepEqual([...screen.getByRole("alert").children].map(item=>item.textContent),reason.split("\n"));
});
