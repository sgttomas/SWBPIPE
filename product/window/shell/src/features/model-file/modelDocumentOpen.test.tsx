import { example,assert,client,model,render,read,screen,press,act,saved,opened,file } from "./test/window.js";
import { ModelDocumentSaveDialog } from "./ModelDocumentSaveDialog.js";

example("opening is a native choice bound to the visible revision",async()=>{
  const answers=[null,opened];
  const {props,calls}=await client(name=>name==="read_model"?model():answers.shift());
  render(<ModelDocumentSaveDialog {...props()}/>);
  assert.equal(await read("Model records"),"2");
  assert.ok(screen.queryByLabelText("File name")===null);
  assert.ok(screen.queryByLabelText("File action")===null);
  assert.ok(screen.queryByRole("alert")===null);
  press("Open model");
  assert.equal(await read("File action"),"Open cancelled");
  press("Open model");
  assert.equal(await read("File name"),file.name);
  assert.equal(await read("File action"),"Opened revision 2");
  const call=calls.at(-1)!;
  assert.equal(call.name,"open_model");
  assert.deepEqual(call.args.arguments,{});
  assert.deepEqual(call.args.expected,{model:1});
});

example("missing file capabilities or an unopened session cannot create file actions",async()=>{
  const {props}=await client(()=>model(),model(),false);
  const panel=render(<ModelDocumentSaveDialog {...props()} snapshot={{runs:[]}}/>);
  assert.ok(screen.getByText("Waiting for the native model."));
  panel.rerender(<ModelDocumentSaveDialog {...props()}/>);
  assert.equal(await read("Model records"),"2");
  assert.ok(screen.queryByRole("button")===null);
});

example("a refused or cancelled open preserves the last file until a replacement succeeds",async()=>{
  const next={...file,name:"Other.json",state:"a".repeat(64)};
  let current=model();
  let attempt=0;
  const {props,send}=await client(name=>{
    if(name==="read_model")return current;
    if(name==="save_model")return saved;
    if(++attempt===1)throw Error("Malformed model");
    return attempt===2?null:{...opened,file:next};
  });
  const panel=render(<ModelDocumentSaveDialog {...props()}/>);
  await read("Up axis");
  press("Save model as…");
  assert.equal(await read("File name"),file.name);
  press("Open model");
  assert.equal((await screen.findByRole("alert")).textContent,"Malformed model");
  assert.equal(await read("Last successful action"),"Saved revision 1");
  assert.equal(await read("File name"),file.name);
  press("Open model");
  assert.equal(await read("File action"),"Open cancelled");
  assert.equal(await read("Model state"),file.state);
  assert.equal(await read("Model records"),"2");
  press("Open model");
  assert.equal(await read("File action"),"Opened revision 2");
  assert.equal(await read("File name"),next.name);
  assert.equal(screen.queryByLabelText("Model records"),null);
  assert.ok(screen.getByRole("button",{name:"Save model as…"}).hasAttribute("disabled"));
  current=model(2,next.state,[]);
  await act(async()=>{send(current);panel.rerender(<ModelDocumentSaveDialog {...props()}/>);});
  assert.equal(await read("Model records"),"0");
  assert.equal(await read("File SHA-256"),file.sha256);
  assert.equal(await read("Model state"),next.state);
  assert.equal(screen.queryByLabelText("Last successful action"),null);
  assert.ok(!screen.getByRole("button",{name:"Save model as…"}).hasAttribute("disabled"));
});

example("an open receipt must match the announced model, even when the revision agrees",async()=>{
  let current=model();
  const {props,send}=await client(name=>name==="read_model"?current:opened);
  const panel=render(<ModelDocumentSaveDialog {...props()}/>);
  await read("Up axis");
  press("Open model");
  current=model(2,"c".repeat(64),[]);
  send(current);
  panel.rerender(<ModelDocumentSaveDialog {...props()}/>);
  assert.equal((await screen.findByRole("alert")).textContent,"The model shown does not match the file for this revision.");
  assert.equal(await read("Model records"),"0");
  assert.equal(await read("Model state"),file.state);
});
