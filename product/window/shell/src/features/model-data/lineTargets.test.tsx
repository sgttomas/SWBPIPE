import {test, assert, click, enter, row, entered, screen, offers, trial} from "../condition-sets/trial.js";
import lines from "./LinesSection.js";
import {identityLabel, orderedTargets} from "./OrderedTargets.js";

test("Add selected pipe appends its exact identity after other elements and never duplicates it", async () => {
  const selected = row("pipe","a, b");
  const records = [row("pipe","a"),row("pipe","b"),selected,row("valve","v")];
  const {calls,publish} = trial(lines,records,{selected,offered:offers("create_line")});
  enter("Line id","run");
  enter("Ordered elements","v");
  await click("Add selected pipe a, b");
  assert.equal(screen.getByLabelText("Selected line elements").textContent,"2");
  assert.equal(screen.queryByRole("button",{name:"Add selected pipe a, b"}),null);
  await click("Create line");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run",position:4,values:{elements:["v","a, b"]}});
  publish([...records,row("line","run",{elements:entered(["v","a, b"],true)})]);
  assert.equal(screen.getByLabelText("run · Element count").textContent,"2");
  assert.equal(screen.getByLabelText("run · Element 2").textContent,"a, b");
  assert.match(screen.getByLabelText("run · Elements source").textContent!,/Pending/);
  assert.match(screen.getByTestId("line-create-conflict").textContent!,/a, b belongs to run/);
});

test("all element kinds remain selectable with distinguishable labels and unchanged form values", async () => {
  const kinds = ["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
    "rigid","olet","instrument","cap","unclassified"];
  const ids = ["x y","x  y","x\u00a0y","x\u2028y","x\u2029y","x\u200by","x\ty","x\ny",
    '"x\\u2028y"','"x y"',"Choose…","x\ufeffy","x\u200dy"];
  const records = kinds.map((kind,i) => row(kind,ids[i]));
  const {calls} = trial(lines,[...records,row("support","fixed")],{offered:offers("create_line")});
  const options = [...(screen.getByLabelText("Ordered elements") as HTMLSelectElement).options];
  assert.deepEqual(options.map(option => option.value),["",...ids]);
  assert.equal(new Set(options.map(option => option.text)).size,ids.length+1);
  assert.equal(identityLabel(ids[3]),'"x\\u2028y"');
  assert.equal(identityLabel(ids[5]),'"x\\u200by"');
  enter("Line id","run");
  enter("Ordered elements",ids[4]);
  await click("Add line element");
  enter("Ordered elements 2",ids[3]);
  await click("Add line element");
  enter("Ordered elements 3",ids[8]);
  await click("Remove line element 1");
  await click("Create line");
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:[ids[3],ids[8]]});
});

test("missing, empty and duplicate rows cannot shorten a list", () => {
  for (const values of [[],[""],["a",""],["","b"],["a","a"]]) {
    const data = new window.FormData();
    values.forEach(id => data.append("elements",id));
    assert.throws(() => orderedTargets(data,"elements"),/Choose/);
  }
});
