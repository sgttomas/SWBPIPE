import {assert,edit,entered,row,test,trial} from "./trial.js";

test("line tags pass as typed entries and keep commas inside a tag",async()=>{
  const line = row("line","L",{tags:entered(["Process","East"])});
  const t = await trial([line],line);
  await edit("Tags","A, B\nArea 3");
  assert.equal(t.edits[0].name,"label_line");
  assert.deepEqual(t.edits[0].args,{target:"L",values:{tags:["A, B","Area 3"]}});
});
