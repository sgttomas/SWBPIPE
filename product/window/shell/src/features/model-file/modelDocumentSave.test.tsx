import { example,assert,client,model,render,read,screen,press,act,saved,hash } from "./test/window.js";
import { fireEvent, within } from "@testing-library/react";
import panel, { ModelDocumentSaveDialog } from "./ModelDocumentSaveDialog.js";
import { Window } from "../../Window.js";
import { openSession } from "../../session.js";
import { service } from "../../test/session.js";

example("each save has its own path-free request, outcome and file identity",async()=>{
  let pass!:(response:unknown)=>void;
  let fail!:(response:unknown)=>void;
  const {props,calls}=await client(name=>name==="read_model"?model():new Promise((ok,bad)=>{pass=ok;fail=bad;}));
  render(<ModelDocumentSaveDialog {...props()}/>);
  await read("Up axis");
  const button=screen.getByRole("button",{name:"Save model as…"});
  const open=screen.getByRole("button",{name:"Open model"});
  assert.ok(!button.hasAttribute("disabled")&&!open.hasAttribute("disabled"));
  assert.equal(button.closest("[aria-busy]")?.getAttribute("aria-busy"),"false");
  press("Save model as…");
  assert.ok(button.hasAttribute("disabled")&&open.hasAttribute("disabled"));
  assert.equal(button.closest("[aria-busy]")?.getAttribute("aria-busy"),"true");
  press("Open model");
  assert.equal(calls.length,3);
  assert.equal(calls.at(-1)?.name,"save_model");
  assert.deepEqual(calls.at(-1)?.args.arguments,{});
  assert.deepEqual(calls.at(-1)?.args.expected,{model:1});
  await act(async()=>pass(null));
  assert.equal(await read("File action"),"Save cancelled");
  press("Save model as…");
  assert.ok(screen.queryByLabelText("File action")===null);
  await act(async()=>fail(new Error("Sync failed\nKept the old file")));
  assert.equal(screen.getByRole("alert").children.length,2);
  assert.equal(screen.getByRole("alert").textContent,"Sync failedKept the old file");
  assert.ok(!button.hasAttribute("disabled"));
  press("Save model as…");
  assert.ok(screen.queryByRole("alert")===null);
  await act(async()=>pass(saved));
  assert.equal(await read("File action"),"Saved revision 1");
  assert.equal(await read("File name"),"Line 14.json");
  assert.equal(await read("File version"),"1.0.0");
  assert.equal(await read("Bytes"),"3451");
  assert.equal(await read("File SHA-256"),hash);
  assert.equal(await read("Model state"),hash);
  assert.ok(screen.queryByRole("alert")===null);
  press("Save model as…");
  assert.ok(screen.queryByLabelText("File name")===null);
  await act(async()=>pass({...saved,durability:"uncertain"}));
  assert.equal(await read("File action"),"Saved revision 1");
  assert.equal(screen.getByRole("alert").textContent,"Saved. The folder sync is unconfirmed.");
});

example("a click during dispatch cannot ask twice",async()=>{
  let first=true;
  const {props,calls}=await client(name=>{
    if(name==="read_model")return model();
    if(first){first=false;button.click();}
    return saved;
  });
  render(<ModelDocumentSaveDialog {...props()}/>);
  await read("Up axis");
  const button=screen.getByRole("button",{name:"Save model as…"});
  press("Save model as…");
  assert.equal(await read("File action"),"Saved revision 1");
  assert.equal(calls.length,3);
});

example("a late save stays with its snapshot when the panel closes and the model changes",async()=>{
  let finish!:(answer:unknown)=>void;
  let current=model();
  const {session,send,calls}=await client(name=>name==="read_model"?current:new Promise(ok=>{finish=ok;}));
  render(<Window session={session} additions={[panel]}/>);
  const show=()=>{press("Panels");press("Model file");};
  show();
  await read("Up axis");
  press("Save model as…");
  press("Close panel");
  current=model(2,"b".repeat(64),[]);
  await act(async()=>send(current));
  show();
  assert.equal(await read("Model records"),"0");
  for (const name of ["Open model","Save model as…"]) {
    assert.ok(screen.getByRole("button",{name}).hasAttribute("disabled"));
    press(name);
  }
  assert.deepEqual(calls.filter(c=>c.name!=="read_model").map(c=>c.name),["save_model"]);
  await act(async()=>finish({...saved,durability:"uncertain"}));
  assert.equal(await read("File action"),"Saved revision 1");
  assert.equal(await read("Model state"),hash);
  assert.equal(await read("File comparison"),"Revision 2 differs from this file.");
  assert.equal(screen.getByRole("alert").textContent,"Saved. The folder sync is unconfirmed.");
  press("Close panel");
  show();
  assert.equal(await read("File name"),saved.file.name);
  assert.equal(await read("File comparison"),"Revision 2 differs from this file.");
  current=model(3);
  await act(async()=>send(current));
  assert.equal(await read("File comparison"),"Revision 3 has the same contents as this file.");
  assert.equal(await read("Model records"),"2");
});

async function command(name:string) {
  press("Commands");
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name}));});
}

example("the file commands report the actual receipt, cancellation and refusal with the panel closed",async()=>{
  const name="North " + "Δ".repeat(100) + ".json";
  const file={...saved.file,name};
  let current=model();
  const saves=[{...saved,revision:2,file,durability:"uncertain"},null];
  const {session,calls,send}=await client(action=>{
    if(action==="read_model")return current;
    if(action==="open_model"){
      current=model(2);
      send(current);
      return {revision:2,file:{...file,sha256:"e".repeat(64)}};
    }
    if(saves.length)return saves.shift();
    throw Error("File sync failed");
  });
  render(<Window session={session} additions={[panel]}/>);
  const toolbar=within(screen.getByRole("banner"));
  const status=toolbar.getByRole("status");
  await command("Open model");
  assert.ok(status.textContent?.includes("Opened revision 2"));
  assert.equal(within(status).getByTitle(name).textContent,name);
  assert.equal(screen.queryByRole("complementary"),null);
  await command("Save model");
  assert.ok(status.textContent?.includes("Saved revision 2"));
  assert.equal(within(status).getByTitle(name).textContent,name);
  assert.equal(toolbar.getByRole("alert").textContent,"Saved. The folder sync is unconfirmed.");
  await command("Save model");
  assert.equal(status.textContent,"Save cancelled");
  await command("Save model");
  assert.match(toolbar.getByRole("alert").textContent!,/File sync failed/);
  assert.equal(status.textContent,"");
  assert.equal(screen.queryByRole("complementary"),null);
  assert.deepEqual(calls.map(c=>c.name),["read_model","open_model","save_model","save_model","save_model"]);
  assert.deepEqual(calls.slice(1).map(c=>c.args.expected),[{model:1},{model:2},{model:2},{model:2}]);
  for(const call of calls.slice(1))assert.deepEqual(call.args.arguments,{});
  press("Dismiss");
  press("Commands");
  press("Panels");
  press("Model file");
  assert.equal(await read("Last successful action"),"Saved revision 2");
  assert.equal(await read("File name"),name);
  assert.equal(await read("File SHA-256"),hash);
  assert.ok(screen.getByText("Saved. The folder sync is unconfirmed."));
});

example("menu and panel share one chooser and retire the old toolbar receipt on the next action",async()=>{
  let finish!:(reply:unknown)=>void;
  let current=model();
  const {session,send,calls}=await client(name=>name==="read_model"?current:new Promise(ok=>{finish=ok;}));
  render(<Window session={session} additions={[panel]}/>);
  const status=within(screen.getByRole("banner")).getByRole("status");
  await command("Save model");
  press("Panels");
  press("Model file");
  await read("Up axis");
  assert.ok(screen.getByRole("button",{name:"Open model"}).hasAttribute("disabled"));
  press("Open model");
  current=model(2,"c".repeat(64),[]);
  await act(async()=>send(current));
  await act(async()=>finish(saved));
  assert.ok(status.textContent?.includes("Saved revision 1"));
  assert.ok(status.textContent?.includes("Revision 2 differs from this file."));
  assert.equal(await read("File name"),saved.file.name);
  press("Open model");
  assert.equal(status.textContent,"");
  await command("Save model");
  assert.deepEqual(calls.filter(c=>c.name!=="read_model").map(c=>c.name),["save_model","open_model"]);
  assert.match(within(screen.getByRole("banner")).getByRole("alert").textContent!,/file choice is already in progress/);
  assert.equal(status.textContent,"");
  press("Dismiss");
  await act(async()=>finish(null));
  assert.equal(status.textContent,"");
  assert.equal(await read("File action"),"Open cancelled");
});

example("the menu waits for the opened revision and checks the model identity as it arrives",async()=>{
  const {session,send,calls}=await client(()=>({revision:2,file:saved.file}));
  render(<Window session={session} additions={[panel]}/>);
  const status=screen.getByRole("status");
  await command("Open model");
  assert.ok(status.textContent?.includes("Waiting for the opened model."));
  assert.deepEqual(calls.map(c=>c.name),["read_model","open_model"]);
  await act(async()=>send(model(2,"b".repeat(64))));
  assert.equal(screen.getByRole("alert").textContent,"The model shown does not match the file for this revision.");
  await act(async()=>send(model(3)));
  assert.equal(screen.queryByRole("alert"),null);
  assert.ok(status.textContent?.includes("Revision 3 has the same contents as this file."));
});

example("the menu refuses another file action until the opened revision is visible",async()=>{
  const {session,calls}=await client(()=>({revision:2,file:saved.file}));
  render(<Window session={session} additions={[panel]}/>);
  await command("Open model");
  await command("Save model");
  assert.deepEqual(calls.map(c=>c.name),["read_model","open_model"]);
  assert.match(screen.getByRole("alert").textContent!,/Waiting for the opened model/);
  assert.ok(!screen.getByRole("status").textContent?.includes("Saved"));
  press("Dismiss");
});

example("an invalid menu receipt releases the panel and never reports a successful save",async()=>{
  let valid=false;
  const {session,calls}=await client(name=>name==="read_model"?model():valid?saved:{...saved,revision:2});
  render(<Window session={session} additions={[panel]}/>);
  press("Panels");
  press("Model file");
  await read("Up axis");
  await command("Save model");
  const toolbar=within(screen.getByRole("banner"));
  assert.match(toolbar.getByRole("alert").textContent!,/save receipt does not confirm/);
  assert.equal(toolbar.getByRole("status").textContent,"");
  assert.match(within(screen.getByRole("complementary")).getByRole("alert").textContent!,/save receipt does not confirm/);
  assert.equal(screen.queryByLabelText("File action"),null);
  press("Dismiss");
  press("Commands");
  valid=true;
  press("Save model as…");
  assert.equal(await read("File action"),"Saved revision 1");
  assert.equal(screen.queryByRole("alert"),null);
  assert.equal(calls.filter(c=>c.name==="save_model").length,2);
});

example("the menu refuses a malformed open receipt even if its hash converts to valid text",async()=>{
  const {session}=await client(()=>({revision:2,file:{...saved.file,sha256:[hash]}}));
  render(<Window session={session} additions={[panel]}/>);
  await command("Open model");
  assert.match(screen.getByRole("alert").textContent!,/Incomplete file identity/);
  assert.equal(screen.getByRole("status").textContent,"");
});

example("a menu choice without an open view cannot dispatch a file command",async()=>{
  const calls:string[]=[];
  const session=await openSession(async name=>{
    calls.push(name);
    return {save_model:service("Save")};
  },async()=>()=>{});
  render(<Window session={session} additions={[panel]}/>);
  await command("Save model");
  assert.match(screen.getByRole("alert").textContent!,/Waiting for the native model/);
  assert.deepEqual(calls,["read_capabilities"]);
});

example("Save As finds both new-name choices and keeps the refusal until the person retries",async()=>{
  let taken=true;
  const {session,calls}=await client(name=>{
    if(name==="read_model") return model();
    if(name==="save_model" && taken){
      taken=false;
      throw Error("That name is taken. Choose a new name.");
    }
    if(name==="save_model")return saved;
    return null;
  });
  render(<Window session={session} additions={[panel]}/>);
  press("Commands");
  fireEvent.change(screen.getByRole("searchbox",{name:"Find a command"}),{target:{value:"save as"}});
  assert.deepEqual(screen.getAllByRole("menuitem").map(item=>item.getAttribute("aria-label")).sort(),
    ["Save model","Save project"]);
  for(const name of ["Save model","Save project"]){
    const item=screen.getByRole("menuitem",{name});
    const hint=document.getElementById(item.getAttribute("aria-describedby")!);
    assert.match(hint!.textContent!,/Choose a new name\. Existing files cannot be replaced\./);
  }
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name:"Save model"}));});
  assert.match(screen.getByRole("alert").textContent!,/That name is taken\. Choose a new name\./);
  assert.match(screen.getByRole("alert").textContent!,/choose Save model again/);
  press("Dismiss");
  assert.equal(screen.queryByRole("alert"),null);
  assert.equal(screen.getByRole("searchbox").getAttribute("value"),"save as");
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name:"Save model"}));});
  assert.match(within(screen.getByRole("banner")).getByRole("status").textContent!,/Saved revision 1/);
  await command("Save project");
  assert.equal(within(screen.getByRole("banner")).getByRole("status").textContent,"Save cancelled");
  assert.deepEqual(calls.filter(c=>c.name.startsWith("save_")).map(c=>c.name),["save_model","save_model","save_project"]);
});
