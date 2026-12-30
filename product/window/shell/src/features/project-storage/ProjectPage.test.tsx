import { fileCommand } from "../model-file/modelDocumentSave.js";
import { act,assert,example,read,render,press,screen } from "../model-file/test/window.js";
import { Window } from "../../Window.js";
import { trial,service,view } from "../../test/session.js";
import { states,offered } from "../history/fixture.js";
import history from "../history/HistoryPanel.js";
import project, {projectSavedLine} from "./ProjectPage.js";

example("the project and history are independent menu entries backed by the same native history",async()=>{
  const {session,calls}=await trial(offered,()=>({revision:1,states}));
  render(<Window session={session} additions={[project,history]}/>);
  press("Panels");
  press("Project");
  assert.equal(await read("Open model"),"Revision 1");
  assert.equal(await read("Project states"),"2");
  assert.equal(await read("Project saves"),"2");
  assert.equal(await read("Project solves"),"2");
  assert.equal(await read("Solves not saved"),"1");
  screen.getByText("Recorded in the project without a separate model save.");
  assert.equal(screen.getByText("Storage record").closest("details")?.open,false);
  press("Panels");
  press("History");
  assert.equal(await read("Project history"),"2 model states");
  assert.deepEqual(calls.slice(-2).map(c=>[c.name,JSON.parse(c.source).expected]),[
    ["read_project_history",{model:1}],["read_project_history",{model:1}]]);
  assert.match(projectSavedLine(states[0]),/Last saved in this state/);
  assert.match(projectSavedLine(),/not saved/);
});

example("the project page refuses to report zero solves when history cannot be read",async()=>{
  const {session}=await trial({read_project_history:service("History")},()=>{throw Error("Missing records");});
  render(<project.content session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.match((await screen.findByRole("alert")).textContent!,/Missing records/);
  assert.equal(screen.queryByLabelText("Project solves"),null);
});

example("standalone saves preserve the project receipt, while opening another model clears it",async()=>{
  const {session,emit}=await trial(offered,()=>({revision:2,states}));
  const state="a".repeat(64);
  emit({event:"view",view:{...view(2),state}});
  const file={name:"Rack.swbpipe",state,schema_version:"1",bytes:437,sha256:"b".repeat(64)};
  const receipt={revision:2,file,durability:"synced",replaced:false};
  const command=(opening:boolean,project:boolean,reply:unknown) =>
    fileCommand(opening,project)(session.snapshot).complete(reply);
  command(false,true,receipt);
  const panel=render(<project.content session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.equal(await read("Project file"),file.name);
  assert.equal(await read("File SHA-256"),file.sha256);
  await act(async()=>{command(false,false,{...receipt,file:{...file,name:"Copy.json",sha256:state}});});
  assert.equal(await read("Project file"),file.name);
  assert.equal(await read("File SHA-256"),file.sha256);
  panel.unmount();
  command(true,false,null);
  const reopened=render(<project.content session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.equal(await read("Project file"),file.name);
  reopened.unmount();
  command(true,false,{revision:3,file:{...file,sha256:state,name:"Other.json"}});
  emit({event:"view",view:{...view(3),state},opened_at:3});
  session.send=async()=>({revision:3,states:[]});
  render(<project.content session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.equal(await read("Project states"),"0");
  assert.equal(screen.queryByLabelText("Project file"),null);
});
