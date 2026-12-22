import {assert,click,screen,test,trial,row,entered,type} from "./trial.js";
import panel from "./ModelTree.js";

test("the panel follows the shell selection through search, filtering and document changes",async()=>{
  assert.equal(panel.title,"Model browser");
  assert.equal(panel.id,"model-tree");
  const records = [row("node","n"),row("bend","b",{name:entered("North bend")}),row("line","s")];
  const t = await trial(records);
  type("Kind","line");
  type("Find records","s");
  click("Select line s");
  assert.deepEqual(t.selections,[{kind:"line",id:"s"}]);
  t.select({kind:"bend",id:"b"});
  assert.equal(screen.getByRole("button",{name:"Select bend b"}).getAttribute("aria-pressed"),"true");
  screen.getByText("Bend · North bend");
  await t.publish([records[0]]);
  assert.ok(!screen.queryByRole("region",{name:"Record details"}));
  assert.equal(t.selections.length,1);
  assert.deepEqual(t.edits,[]);
});
