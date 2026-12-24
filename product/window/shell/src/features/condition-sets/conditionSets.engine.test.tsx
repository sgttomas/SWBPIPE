import {test, assert, click, enter, row, entered, screen, offers, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";

test("the connecting path creates a named set and applies only edited members", async () => {
  const {calls,publish} = trial(conditions,[],{offered:offers("create_condition_set","update_condition_set","delete_condition_set")});
  enter("Condition set id","hot");
  enter("Condition set label","Hot run");
  await click("Create condition set");
  assert.deepEqual(calls[0].changes[0],{id:"entry-0",operation:"create_condition_set",
    arguments:{target:"hot",position:0,values:{name:"Hot run"}}});
  publish([row("condition","hot",{name:entered("Hot run"),notes:entered("Held note")})]);
  enter("Rename hot","Hot run");
  await click("Rename condition hot");
  assert.match(screen.getByRole("alert").textContent!,/different label/);
  enter("Rename hot","Warm run");
  await click("Rename condition hot");
  assert.deepEqual(calls[1].changes[0].arguments,{target:"hot",values:{name:"Warm run"}});
  await click("Remove condition hot");
  assert.deepEqual(calls[2].changes[0],{id:"entry-0",operation:"delete_condition_set",arguments:{target:"hot"}});
});

test("partial quantities fail explicitly and unchanged fields and origin are not echoed", async () => {
  const current = row("operating_values","op",{pressure:entered({value:25,unit:"bar"},true)});
  const {calls} = trial(conditions,[current],{offered:offers("update_condition_set")});
  enter("op Temperature","9007199254740993");
  await click("Update assignment op");
  assert.match(screen.getByRole("alert").textContent!,/unit/i);
  assert.equal(calls.length,0);
  enter("op Temperature unit","K");
  await click("Update assignment op");
  assert.match(calls[0].text,/"value":9007199254740993/);
  assert.doesNotMatch(calls[0].text,/pressure|origin/);
  assert.equal(screen.getByLabelText("op · Gauge pressure").textContent,"25 bar");
  assert.ok(screen.getByText(/Pending/));
});

test("native refusals are shown in place without installing the submitted value", async () => {
  const {calls,reply} = trial(conditions,[row("condition","hot",{name:entered("Hot run")})],
    {offered:offers("delete_condition_set")});
  reply.send = async () => {throw Error("Condition hot still used by p");};
  await click("Remove condition hot");
  assert.equal(calls[0].name,"apply_changes");
  assert.match(screen.getByRole("alert").textContent!,/Condition hot still used by p/);
  assert.equal(screen.getByLabelText("hot · Name").textContent,"Hot run");
});
