import { assert, example, act, screen, read, press } from "../model-file/test/window.js";
import { pendingReply, mount, states, result } from "./fixture.js";
import { outcome, view } from "../../test/session.js";
import { fileCommand } from "../model-file/modelDocumentSave.js";

example("save and recording refresh history even at the same revision, progress does not change the page",async()=>{
  let revision=1;
  const {sent,again,session,emit}=await mount(()=>({revision,states}),args=>result(args,revision));
  await read("Project history");
  press("Inspect solve 1.2");
  await read("Recorded rows");
  press("Next");
  assert.equal(await read("Recorded rows"),"9–10 of 10");
  emit({event:"progress",revision:1,solve:"new",state:"running"});
  again();
  assert.deepEqual(sent.map(call=>call.name),["read_project_history","read_project_warnings","read_project_page","read_project_page"]);
  emit({event:"outcome",revision:1,current:true,report:outcome("new")});
  again();
  assert.equal(await read("Recorded rows"),"9–10 of 10");
  const state="c".repeat(64);
  revision=2;
  emit({event:"view",view:{...view(2),state}});
  again();
  assert.equal(await read("Recorded rows"),"9–10 of 10");
  await act(async()=>{
    const command=fileCommand(false,true)(session.snapshot);
    command.complete({file:{state,name:"Test.swbpipe",schema_version:"1",bytes:4,sha256:state},
      revision:2,replaced:false,durability:"synced"});
  });
  assert.equal(await read("Recorded rows"),"9–10 of 10");
  assert.equal(sent.at(-1)?.args.solve,"job-2");
  assert.equal(sent.at(-1)?.args.revision,1);
  assert.equal(sent.at(-1)?.revision,2);
  assert.equal(sent.filter(call=>call.name==="read_project_history").length,4);
});

example("opening another file retires the answer even when the old read finishes last",async()=>{
  const wait=pendingReply();
  let next=false;
  const {emit,again}=await mount(()=>next?{revision:2,states:[]}:wait.promise);
  next=true;
  emit({event:"view",view:view(2),opened_at:2});
  again();
  assert.equal(await read("Project history"),"0 model states");
  await act(async()=>wait.resolve({revision:1,states}));
  assert.equal(screen.queryByText("job-1"),null);
});
