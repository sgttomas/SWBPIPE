import {assert,click,entered,row,screen,test,trial} from "./trial.js";

test("Show in model emits the original record, even when four records refer to one node",async()=>{
  const records = [row("node","tip"),row("bend","b",{from_node:entered("tip")}),
    row("support","s",{node:entered("tip")}),row("valve","v",{from_node:entered("tip")}),
    row("point_load","pull",{node:entered("tip")})];
  const t = await trial([...records,row("material","m")]);
  for (const {kind,id} of records) {
    click("Select "+kind.replace("_"," ")+" "+id);
    click("Show in model");
    assert.deepEqual(t.selections.slice(-2),[{kind,id},{kind,id}]);
  }
  click("Select material m");
  assert.equal(screen.queryByText("Show in model"),null);
});
