import assert from "node:assert/strict";
import {test} from "node:test";
import {createLine, changeLine, removeLine, referencePack, removeReference, rulePackReference} from "./modelDataIntents.js";
import {encode} from "../entry/encoding.js";

test("emits the exact IF-08 identity, ordered members and stamped pack reference", () => {
  const checksum = "af9b8c8b5603aa936667814797d0ae608997a7acf7eb223542c1dae6e412f6ff";
  const reference = rulePackReference("Invented check","1",checksum,"invented_non_engineering_example");
  const entries = [
    createLine("line",{elements:["p","q"]},2),
    changeLine("line",{name:"Outlet"}),
    removeLine("line"),
    referencePack("example",reference,2),
    removeReference("example")
  ];
  assert.deepEqual(JSON.parse(encode(entries)),[
    {operation:"create_line",arguments:{target:"line",position:2,values:{elements:["p","q"]}}},
    {operation:"update_line",arguments:{target:"line",values:{name:"Outlet"}}},
    {operation:"delete_line",arguments:{target:"line"}},
    {operation:"add_rule_pack_ref",arguments:{target:"example",position:2,values:{
      name:"Invented check",version:"1",checksum,redistribution_status:"invented_non_engineering_example"
    }}},
    {operation:"remove_rule_pack_ref",arguments:{target:"example"}}
  ]);
  assert.deepEqual(entries.slice(3).map(change => change.operation),["add_rule_pack_ref","remove_rule_pack_ref"]);
});
