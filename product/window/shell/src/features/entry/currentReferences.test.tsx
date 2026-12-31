import {assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {render, fireEvent} from "@testing-library/react";
import {openSession} from "../../session.js";
import {view} from "../../test/session.js";
import display from "../display-units/index.js";
import lines from "../model-data/LinesSection.js";
import {catalogue} from "./catalogue.js";
import {EntryHost} from "./EntryHost.js";

test("support annotations distinguish the node from identical prose and preserve the source edit", async () => {
  const id = "n  1";
  const label = '"n\\u0020\\u00201"';
  const support = row("support","clamp",{
    node:entered(id,true), name:entered(id), notes:entered("Choose a record…"), tags:entered([id,"a, b"])
  });
  const records = [support,...[id,"n 1",label].map(key => row("node",key))];
  const original = structuredClone(records);
  const {calls} = trial(lines,records,{selected:support,offered:catalogue});
  const read = (field:string) => screen.getByLabelText("clamp · "+field).textContent;
  assert.equal(read("Node"),label);
  assert.equal(read("Node source"),"Pending · Entered · assistant");
  assert.equal(read("Name"),id);
  assert.equal(read("Notes"),"Choose a record…");
  assert.equal(read("Tags"),"n  1, a, b");
  fireEvent.change(screen.getByLabelText("Source field"),{target:{value:"node"}});
  enter("Source note","Raw  review");
  await click("Save source note");
  assert.deepEqual(calls.map(call => call.changes),[[{
    operation:"set_source_note",id:"entry-0",arguments:{target:"clamp",field:"node",note:"Raw  review"}
  }]]);
  assert.deepEqual(records,original);
});

for (const both of [false,true]) {
  test("display units and expanded selection distinguish offered case loads "+(both?"with an entry":"on their own"),async () => {
    const ids = ["shake  1","shock, B","shock","B"];
    const loads = ids.map((id,i) => row(i===0?"seismic_load":"occasional_load",id));
    const selected = row("case","C",{
      loads:entered(ids), resisted_loads:{offered:ids,...(both ? entered([ids[0]],true) : {})}
    });
    const reading = {...view(4),document:{project:row("project","study"),records:[selected,...loads]}};
    const original = structuredClone(reading);
    const session = await openSession(async name => {
      if (name==="read_capabilities") return Object.fromEntries(catalogue);
      if (name==="read_model") return reading;
      assert.equal(name,"read_pack");
      return {revision:1};
    },async () => () => {});
    render(<EntryHost session={session} snapshot={session.snapshot()} entry={display} selected={selected}/>);
    await screen.findByLabelText("Display record");
    await click("Selection · C");
    const group = '"shake\\u0020\\u00201", "shock, B", shock, B';
    for (const prefix of ["C · ","Selected C · "]) {
      const label = prefix+"Resisted loads";
      const output = screen.getByLabelText(label);
      assert.equal(output.parentElement!.lastElementChild!.textContent,"Offered · "+group);
      assert.equal(output.textContent,both ? '"shake\\u0020\\u00201"' : "Not entered");
      assert.equal(screen.queryByLabelText(label+" source")?.textContent,both ? "Pending · Entered · assistant" : undefined);
      assert.equal(screen.getByLabelText(prefix+"Loads").textContent,group);
    }
    assert.deepEqual(reading,original);
    session.close();
  });
}
