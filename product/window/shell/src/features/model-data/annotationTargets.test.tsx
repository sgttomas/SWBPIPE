import {assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import lines from "./LinesSection.js";

const spaced = '"n\\u0020\\u00201"';
const invisible = '"\\ufeff"';
const prompt = "Choose a record…";

// Why: Selecting by the underlying ID would miss two options with the same browser label.
function choose(name: string, label: string, id: string) {
  const field = screen.getByRole<HTMLSelectElement>("combobox",{name});
  const matches = [...field.options].filter(option => option.label === label);
  assert.equal(matches.length,1,name+" · "+label);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
  assert.equal(field.value,id);
}

test("annotation labels distinguish equal values and keep the source note on the chosen node",async () => {
  const nodes = ["n 1","n  1",spaced,"n\r1",'"n\\r1"'].map(id =>
    row("node",id,{x:entered({value:2,unit:"m"},true),y:entered({value:2,unit:"m"})}));
  const {calls,publish} = trial(lines,nodes,{offered:catalogue});
  choose("Annotation target","n 1","n 1");
  choose("Annotation target",JSON.stringify(spaced),spaced);
  choose("Annotation target",'"n\\r1"',"n\r1");
  choose("Annotation target",spaced,"n  1");
  assert.ok(screen.getByRole("group",{name:spaced}));
  assert.equal(screen.getByLabelText(spaced+" · X").textContent,"2 m");
  assert.match(screen.getByLabelText(spaced+" · X source").textContent!,/Pending/);
  choose("Source field","x","x");
  enter("Source note","Survey 9");
  await click("Save source note");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.equal(calls[0].changes[0].operation,"set_source_note");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"n  1",field:"x",note:"Survey 9"});
  publish(nodes.filter(n=>n.id!=="n  1"));
  assert.equal(screen.queryByRole("button",{name:"Save source note"}),null);
  assert.equal(screen.queryByLabelText("Source field"),null);
  assert.equal(calls.length,1);
});

test("the prompt, project and literal annotation labels stay separate through notes edits",async () => {
  const project = row("project",prompt,{notes:entered("Project note")});
  const nodes = ["\ufeff",invisible,JSON.stringify(prompt)].map(id=>row("node",id));
  const {calls} = trial(lines,nodes,{offered:catalogue,project});
  choose("Annotation target",prompt,"");
  assert.equal(screen.queryByRole("button",{name:"Apply notes"}),null);
  choose("Annotation target",JSON.stringify(prompt),prompt);
  assert.equal(screen.getByLabelText(JSON.stringify(prompt)+" · Notes").textContent,"Project note");
  enter("Notes","Revised");
  await click("Apply notes");
  assert.deepEqual(calls[0].changes[0].arguments,{target:prompt,record:"project",values:{notes:"Revised"}});
  choose("Annotation target",JSON.stringify(invisible),invisible);
  enter("Notes","Discard");
  choose("Annotation target",invisible,"\ufeff");
  assert.equal(screen.getByRole<HTMLTextAreaElement>("textbox",{name:"Notes"}).value,"");
  enter("Notes","Node note");
  await click("Apply notes");
  assert.deepEqual(calls[1].changes[0].arguments,{target:"\ufeff",record:"node",values:{notes:"Node note"}});
});
