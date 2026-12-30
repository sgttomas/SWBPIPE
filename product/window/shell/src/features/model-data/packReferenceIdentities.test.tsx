import {assert, click, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {catalogue} from "../entry/catalogue.js";
import lines from "./LinesSection.js";

const spaced = '"p\\u0020\\u00201"';
const carriage = '"p\\r1"';
const hidden = '"\\ufeff"';
const choices = [
  ["p 1","p 1"], ["p  1",spaced], [spaced,JSON.stringify(spaced)],
  ["p\r1",carriage], [carriage,JSON.stringify(carriage)],
  ["\ufeff",hidden], [hidden,JSON.stringify(hidden)], ["None",'"None"']
];
const references = choices.map(([id],i) => row("rule_pack_ref",id,{name:entered("Pack "+i,i===1)}));

test("each visible Remove reference button addresses exactly its own stored identity",async () => {
  const {calls} = trial(lines,references,{offered:catalogue});
  for (const [i,[target,label]] of choices.entries()) {
    await click("Remove reference "+label);
    assert.equal(calls[i].name,"apply_changes");
    assert.deepEqual(calls[i].expected,{model:4});
    assert.equal(calls[i].changes.length,1);
    assert.equal(calls[i].changes[0].operation,"remove_rule_pack_ref");
    assert.deepEqual(calls[i].changes[0].arguments,{target});
  }
  assert.equal(calls.length,choices.length);
});

test("a refused removal keeps both references visible",async () => {
  const {reply,calls} = trial(lines,references,{offered:catalogue});
  reply.send = async () => {throw Error("Stale revision");};
  await click("Remove reference "+spaced);
  assert.match(screen.getByRole("alert").textContent!,/Stale revision/);
  assert.equal(calls.length,1);
  assert.equal(screen.getByLabelText(spaced+" · Name").textContent,"Pack 1");
  assert.equal(screen.getByLabelText("p 1 · Name").textContent,"Pack 0");
  assert.match(screen.getByLabelText(spaced+" · Name source").textContent!,/Pending/);
});

test("reference headings, current values and sources identify the same pack as the action",() => {
  trial(lines,references);
  for (const [i,[,label]] of choices.entries()) {
    const value = screen.getByRole("status",{name:label+" · Name"});
    assert.equal(value.textContent,"Pack "+i);
    assert.equal(value.closest("article")?.querySelector("strong")?.textContent,label);
    assert.equal(value.closest("article"),screen.getByRole("button",{name:"Remove reference "+label}).closest("article"));
  }
  assert.match(screen.getByLabelText(spaced+" · Name source").textContent!,/Pending/);
});

test("the pack summary distinguishes a single comma-bearing ID from two references",() => {
  const {publish} = trial(lines,[row("rule_pack_ref","a, b")]);
  const summary = () => screen.getByLabelText("Referenced pack identities").textContent;
  assert.equal(summary(),'"a, b"');
  publish([row("rule_pack_ref","a"),row("rule_pack_ref","b")]);
  assert.equal(summary(),"a, b");
});

test("None as a pack ID stays distinct from the empty list",() => {
  const {publish} = trial(lines,[row("rule_pack_ref","None")]);
  assert.equal(screen.getByLabelText("Referenced pack identities").textContent,'"None"');
  publish([]);
  assert.equal(screen.getByLabelText("Referenced pack identities").textContent,"None");
  publish(references);
  assert.equal(screen.getByLabelText("Referenced pack identities").textContent,choices.map(([,label]) => label).join(", "));
});
