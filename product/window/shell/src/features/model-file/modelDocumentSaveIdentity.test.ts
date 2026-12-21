import {test} from "node:test";
import assert from "node:assert/strict";
import {client,file,saved,opened} from "./test/model.js";
import {chooseModel} from "./modelDocumentSave.js";
import {confirmed} from "./storedDocumentExport.js";

test("the file name, schema, hashes and exact byte count must be present",()=>{
  assert.equal(confirmed({...saved,file:{...file,bytes:1}}).bytes,1);
  for (const change of [{name:" "},{schema_version:" "},{bytes:0},{bytes:0.5},{bytes:2**53},
    {state:"b".repeat(63)},{sha256:"z".repeat(64)},{sha256:""},{state:""}]){
    assert.throws(()=>confirmed({...saved,file:{...file,...change}}),/Incomplete file identity/);
  }
});

test("a successful save names this model, its exact revision and its durability",async()=>{
  for (const change of [{revision:0},{revision:2},{replaced:1},{durability:undefined},{durability:""},
    {durability:"refused"},{file:{...file,sha256:"2".repeat(64)}},
    {file:{...file,state:"3".repeat(64),sha256:"3".repeat(64)}}]){
    const {session,view}=await client(()=>({...saved,...change}));
    await assert.rejects(chooseModel(session,view,false),/save receipt does not confirm/);
  }
  for(const revision of [0,1,3]) {
    const {session,view}=await client(()=>({...opened,revision}));
    await assert.rejects(chooseModel(session,view,true),/opened revision is out of date/);
  }
});
