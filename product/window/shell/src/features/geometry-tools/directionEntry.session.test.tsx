import {assert,it,enter,trial,screen,input,fireEvent,click,waitFor,node,pipe,props} from "./trial.js";

it("reconnect to a new point from the fixed end normalizes −0 and checks the whole group before applying",async () => {
  const {calls} = trial(undefined,props([node("a",-0,2,-0),node("b",10,2,0),pipe("P","a","b")]));
  enter("Geometry tool","reconnect");
  enter("Source pipe run","P");
  enter("Reconnect end","to");
  fireEvent.click(screen.getByRole("button",{name:"To a new point"}));
  enter("New node ID","C");
  enter("New point unit","ft");
  enter("Reconnect point: Entry method","vector");
  enter("Reconnect point: Length along the element","6");
  enter("Reconnect point: Length unit","ft");
  for (const [axis,value] of [["X","-0"],["Y","1"],["Z","0"]]) enter("Reconnect point: Direction "+axis,value);
  const use = screen.getByRole("button",{name:"Use these coordinates for the reconnect point"}) as HTMLButtonElement;
  await waitFor(() => assert.equal(use.disabled,false));
  fireEvent.click(use);
  await click("Reconnect pipe");
  assert.deepEqual(calls[0].changes.map(change => change.operation),["create_node","reconnect_pipe_run"]);
  assert.deepEqual(calls[0].changes[0].arguments.values,{x:{value:0,unit:"ft"},y:{value:8,unit:"ft"},z:{value:0,unit:"ft"}});
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(item => item.name),["check_changes","apply_changes"]);
  assert.equal(calls[1].args,calls[0].args);
});
