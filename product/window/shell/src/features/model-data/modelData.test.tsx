import {test, assert, click, enter, row, entered, screen, offers, trial} from "../condition-sets/trial.js";
import lines from "./LinesSection.js";
import {parseTags, rulePackReference, annotationIntent} from "./modelDataIntents.js";
import type {EntryProps} from "../entry/types.js";

test("tags retain first occurrence order and the stored pack must have a stamped checksum", () => {
  assert.deepEqual(parseTags(" one, two\none, , three "),["one","two","three"]);
  assert.throws(() => rulePackReference("Pack","1","wrong","unknown"),/checksum/);
});

test("the catalogue supplies notes and tags on every newly supported identity", () => {
  const kinds = ["project","combination","case","term","envelope","material_point","material_basis","pressure_region","end","support_choice"];
  const records = Object.fromEntries(kinds.map(kind => [kind,["tags","notes"]]));
  const offered: EntryProps["offered"] = new Map([["set_field",{
    description:"Edit",layers:["window"],operation:{action:"modify",records}
  }]]);
  for (const kind of kinds) {
    const current = row(kind,"id",{notes:entered("Old note")});
    assert.deepEqual(annotationIntent(offered,current,"tags",["one"]),
      {operation:"set_field",arguments:{target:"id",record:kind,values:{tags:["one"]}}});
    assert.deepEqual(annotationIntent(offered,current,"notes",null),
      {operation:"set_field",arguments:{target:"id",record:kind,values:{},remove:["notes"]}});
  }
});

test("changing one value's source does not replace its origin, or transfer the note to an equal value", async () => {
  const {calls} = trial(lines,[row("node","a",{x:entered({value:2,unit:"m"},true),y:entered({value:2,unit:"m"})})],
    {offered:offers("set_source_note")});
  enter("Annotation target","a");
  enter("Source field","x");
  enter("Source note","Invented drawing");
  await click("Save source note");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"a",field:"x",note:"Invented drawing"});
  assert.equal(screen.getByLabelText("a · Y").textContent,"2 m");
  assert.ok(screen.getByText(/Pending/));
});

test("a line can be created, renamed and removed without modifying its elements", async () => {
  const pipes = [row("pipe","p"),row("pipe","q")];
  const {calls,publish} = trial(lines,pipes,{offered:offers("create_line","update_line","delete_line")});
  enter("Line id","run");
  enter("New line label","Outlet");
  enter("Ordered elements","q,p");
  await click("Create line");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run",position:2,values:{name:"Outlet",elements:["q","p"]}});
  publish([...pipes,row("line","run",{name:entered("Outlet"),elements:entered(["q","p"])})]);
  enter("Rename run","Return");
  await click("Rename line run");
  assert.deepEqual(calls[1].changes[0].arguments,{target:"run",values:{name:"Return"}});
  await click("Remove line run");
  assert.deepEqual(calls[2].changes[0].arguments,{target:"run"});
});

test("use with this model stores a reference without rule content", async () => {
  const {calls,publish} = trial(lines,[],{offered:offers("add_rule_pack_ref","remove_rule_pack_ref")});
  const checksum = "abc0".repeat(16);
  enter("Pack id","demo");
  enter("Pack name","Invented pack");
  enter("Pack version","2");
  enter("Stamped checksum",checksum);
  enter("Redistribution status","invented_non_engineering_example");
  await click("Use with this model");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"demo",position:0,values:{
    name:"Invented pack",version:"2",checksum,redistribution_status:"invented_non_engineering_example"
  }});
  publish([row("rule_pack_ref","demo",{checksum:entered(checksum)})]);
  await click("Remove reference demo");
  assert.deepEqual(calls[1].changes[0].arguments,{target:"demo"});
});
