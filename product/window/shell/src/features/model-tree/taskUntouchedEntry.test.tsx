import {assert,click,input,quantity,row,screen,test,trial,type} from "./trial.js";

test("a replacement revision retires the prior editor even when identity is reused",async()=>{
  const item = row("node","n",{x:quantity(2,"m")});
  const t = await trial([item],item);
  click("Edit X");
  type("X","9");
  await t.publish([row("node","n",{x:quantity(20,"mm")})]);
  assert.equal(screen.queryByText("Apply"),null);
  click("Edit X");
  assert.equal(input("X").value,"20");
  assert.equal(input("X unit").value,"mm");
  assert.deepEqual(t.edits,[]);
});
