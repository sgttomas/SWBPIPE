import {assert,cell,enter,field,row,screen,test,trial} from "./trial.js";
test("a revision change updates the native reading and attribution without altering its source",()=>{
  const pending={author:"assistant",origin:{kind:"library",version:"v7"},pending:true};
  const first=row("point_load","force",{force_y:cell({value:-25,unit:"lbf"},pending)});
  const original=JSON.stringify(first);
  Object.freeze(first);
  const {publish}=trial([first]);
  enter("Load task","Edit load");
  enter("Existing load","force");
  assert.equal(field("force · Force Y").textContent,"-25 lbf");
  assert.ok(screen.getByText(/Pending/));
  assert.ok(screen.getByText(/v7/));
  publish([row("point_load","force",{force_y:cell({value:14,unit:"N"})})]);
  enter("Load task","Edit load");
  enter("Existing load","force");
  assert.equal(field("force · Force Y").textContent,"14 N");
  assert.equal(screen.queryByText(/Pending/),null);
  assert.equal(JSON.stringify(first),original);
});
