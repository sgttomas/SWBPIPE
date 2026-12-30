import {assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent, within} from "@testing-library/react";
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

test("pipe annotation references identify the actual records without rewriting equal text or source data",async () => {
  const pipe = row("pipe","p  1",{
    from_node:entered("n  1",true),to_node:entered("n 1"),material:entered(prompt),section:entered("\ufeff"),
    line:entered(spaced),ends:entered(["end, A","end\rB"]),
    name:entered("n  1"),notes:entered(spaced),tags:entered(["n  1",prompt]),offset_x:entered({value:12,unit:"mm"})
  });
  const rows = [pipe,row("pipe","p 1"),row("node","n 1"),row("node","n  1"),row("material",prompt),
    row("section","\ufeff"),row("line",spaced),row("end","end, A"),row("end","end\rB")];
  const original = structuredClone(rows);
  const {calls,publish} = trial(lines,rows,{offered:catalogue});
  const title = '"p\\u0020\\u00201"';
  choose("Annotation target",title,pipe.id);
  const display = (field:string) => screen.getByLabelText(title+" · "+field).textContent;
  assert.equal(display("From node"),spaced);
  assert.equal(display("To node"),"n 1");
  assert.equal(display("From node source"),"Pending · Entered · assistant");
  assert.equal(display("Material"),JSON.stringify(prompt));
  assert.equal(display("Section"),invisible);
  assert.equal(display("Line"),JSON.stringify(spaced));
  assert.equal(display("Ends"),'"end, A", "end\\rB"');
  assert.equal(display("Name"),"n  1");
  assert.equal(display("Notes"),spaced);
  assert.equal(display("Tags"),"n  1, "+prompt);
  assert.equal(display("Offset X"),"12 mm");
  choose("Source field","from_node","from_node");
  enter("Source note","Node review");
  await click("Save source note");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"p  1",field:"from_node",note:"Node review"});
  assert.deepEqual(rows,original);
  publish(rows.slice(1));
  assert.equal(screen.queryByLabelText("Source field"),null);
});

test("the annotation view keeps a line's comma-bearing element distinct from two elements",() => {
  const ids = ["p, q","p","q","p  1"];
  trial(lines,[row("line","L",{elements:entered(ids)}),...ids.map(id=>row("pipe",id))]);
  choose("Annotation target","L","L");
  const group = within(screen.getByRole("group",{name:"L"}));
  assert.equal(group.getByLabelText("L · Elements").textContent,'"p, q", p, q, "p\\u0020\\u00201"');
});

test("case annotation distinguishes offered and entered load references in their own order",() => {
  const ids = ["n 1","n  1"];
  trial(lines,[row("case","C",{loads:entered(ids),resisted_loads:{...entered([...ids].reverse(),true),offered:ids}}),
    ...ids.map(id=>row("occasional_load",id))]);
  choose("Annotation target","C","C");
  assert.ok(screen.getByText("Offered · n 1, "+spaced));
  assert.equal(screen.getByLabelText("C · Loads").textContent,"n 1, "+spaced);
  assert.equal(screen.getByLabelText("C · Resisted loads").textContent,spaced+", n 1");
  assert.equal(screen.getByLabelText("C · Resisted loads source").textContent,"Pending · Entered · assistant");
});

test("operating and test annotations distinguish the condition, case and element from ordinary contents",async () => {
  const operating = row("operating_values","operating",{
    condition:entered("c  1"),element:entered("p  1"),contents_name:entered("c  1"),pressure:entered({value:2,unit:"bar"})
  });
  const proof = row("test_values","proof",{case:entered("t\r1"),element:entered("p  1"),contents_name:entered("p  1")});
  const {calls} = trial(lines,[operating,proof,row("condition","c  1"),row("condition","c 1"),
    row("case","t\r1"),row("pipe","p  1"),row("pipe","p 1")],{offered:catalogue});
  choose("Annotation target","operating","operating");
  assert.equal(screen.getByLabelText("operating · Condition").textContent,'"c\\u0020\\u00201"');
  assert.equal(screen.getByLabelText("operating · Element").textContent,'"p\\u0020\\u00201"');
  assert.equal(screen.getByLabelText("operating · Contents name").textContent,"c  1");
  assert.equal(screen.getByLabelText("operating · Gauge pressure").textContent,"2 bar");
  choose("Annotation target","proof","proof");
  assert.equal(screen.getByLabelText("proof · Case").textContent,'"t\\r1"');
  assert.equal(screen.getByLabelText("proof · Element").textContent,'"p\\u0020\\u00201"');
  assert.equal(screen.getByLabelText("proof · Contents name").textContent,"p  1");
  choose("Source field","element","element");
  enter("Source note","Hydrotest");
  await click("Save source note");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"proof",field:"element",note:"Hydrotest"});
});
