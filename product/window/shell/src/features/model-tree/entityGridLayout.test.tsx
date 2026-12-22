import {assert,click,fireEvent,row,screen,test,trial} from "./trial.js";

test("the keyboard stays on the selected row while its inspector changes",async()=>{
  const t = await trial([row("node","A"),row("node","B")]);
  const first = screen.getByRole("button",{name:"Select node A"});
  first.focus();
  click("Select node A");
  fireEvent.keyDown(first,{key:"ArrowDown"});
  const second = screen.getByRole("button",{name:"Select node B"});
  assert.equal(document.activeElement,second);
  assert.equal(second.tabIndex,0);
  assert.equal(first.tabIndex,-1);
  screen.getByText("Node · B");
  assert.deepEqual(t.selections,[{kind:"node",id:"A"},{kind:"node",id:"B"}]);
});
