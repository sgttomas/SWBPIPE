import {example,assert,client,opened,file,hash} from "./test/window.js";
import {chooseModel} from "./modelDocumentSave.js";

example("a file can have a different hash from the model when its formatting differs",async()=>{
  const original={...file,sha256:"a".repeat(64)};
  const {session,view,calls}=await client(()=>({...opened,file:original}));
  assert.deepEqual(await chooseModel(session,view,true),{summary:"Opened revision 2",revision:2,file:original});
  assert.equal(original.state,hash);
  assert.deepEqual(calls.at(-1)?.args.arguments,{});
});
