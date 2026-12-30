import {assert, click, enter, entered, offers, row, screen, test, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";

const spaced = '"c\\u0020\\u00201"';
const hidden = '"\\ufeff"';
const ids = ["c 1","c  1",spaced,"\ufeff",hidden,"c\r1",'"c\\r1"',"None"];
const labels = ["c 1",spaced,JSON.stringify(spaced),hidden,JSON.stringify(hidden),'"c\\r1"',JSON.stringify('"c\\r1"'),'"None"'];
const sets = ids.map((id,i)=>row("condition",id,{name:entered("Set "+i,i===1)}));

test("condition rename controls identify the same row as its name and pending mark",async () => {
  const {calls} = trial(conditions,sets,{offered:offers("update_condition_set")});
  for (const [i,label] of labels.entries()) {
    assert.ok(screen.getByRole("button",{name:"Rename condition "+label}));
    assert.ok(screen.getByRole("textbox",{name:"Rename "+label}));
    assert.equal(screen.getByLabelText(label+" · Name").textContent,"Set "+i);
  }
  assert.match(screen.getByLabelText(spaced+" · Name source").textContent!,/Pending/);
  enter("Rename "+spaced,"Set 1");
  await click("Rename condition "+spaced);
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/different label/);
  enter("Rename "+spaced,"New label");
  await click("Rename condition "+spaced);
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes[0].arguments,{target:"c  1",values:{name:"New label"}});
});

test("each condition remove action keeps the original identity, including literal escape twins",async () => {
  const {calls} = trial(conditions,sets,{offered:offers("delete_condition_set")});
  for (const [i,label] of labels.entries()) {
    await click("Remove condition "+label);
    assert.equal(calls[i].changes[0].operation,"delete_condition_set");
    assert.deepEqual(calls[i].changes[0].arguments,{target:ids[i]});
  }
});

test("condition summaries distinguish stored identities and users from empty lists",() => {
  trial(conditions,[...sets,
    row("operating_values","a  1",{element:entered("p  1"),condition:entered("c  1")}),
    row("case","s\r1",{temperature_condition:entered("c  1")})
  ]);
  assert.equal(screen.getByLabelText("Condition identities").textContent,labels.join(", "));
  assert.equal(screen.getByLabelText("Assignment identities").textContent,'"a\\u0020\\u00201"');
  assert.ok(screen.getByRole("note").textContent!.includes('In use by "p\\u0020\\u00201", "s\\r1".'));
});
