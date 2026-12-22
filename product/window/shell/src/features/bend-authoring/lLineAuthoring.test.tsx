/** Invented L line. The form previews and commits an identical native corner operation.
 * No pressure standing or earlier result policy is carried into the window. */
import {assert,it,trial,props,pipe,node,enter,click,input,screen} from "../geometry-tools/trial.js";
import {BendAuthoringForms} from "./BendAuthoringForms.js";

function corner() {
  const result = trial(BendAuthoringForms,props([node("node:X",10,0,0),node("node:A",0,0,0),node("node:D",10,8,0),
    pipe("pipe:S1","node:A","node:X"),pipe("pipe:S2","node:X","node:D")]));
  enter("Corner node","node:X");
  assert.equal(input("Corner bend flexibility in plane").value,"");
  enter("Incoming pipe","pipe:S1"); enter("Outgoing pipe","pipe:S2");
  enter("Bend radius R","250"); enter("Bend radius R unit","mm");
  enter("Corner bend flexibility in plane","2");
  enter("Corner bend flexibility out of plane","1.5");
  enter("Corner bend source of k","invented user values");
  enter("Bend start node ID","node:B"); enter("Bend end node ID","node:C");
  enter("Bend component ID","component:bend-1");
  enter("Geometry source reference","inserted at the corner by the user");
  return result;
}
it("previews the L line from its corner with exact typed factors and commits on a separate act",async () => {
  const {calls} = corner();
  await click("Insert bend at corner");
  assert.deepEqual(calls.map(call => call.name),["check_changes"]);
  assert.deepEqual(calls[0].changes[0].arguments,{
    target:"component:bend-1",corner:{
      node:"node:X",incoming:"pipe:S1",outgoing:"pipe:S2",mode:"new",
      tangent_in:"node:B",tangent_out:"node:C",radius:{value:250,unit:"mm"},
      flexibility_in_plane:{value:2,unit:"1"},flexibility_out_of_plane:{value:1.5,unit:"1"},
      modifier_source:"invented user values",geometry_source:"inserted at the corner by the user",
    },
  });
  await click("Commit Insert bend at corner");
  assert.deepEqual(calls.map(call => call.name),["check_changes","apply_changes"]);
  assert.equal(calls[0].args,calls[1].args);
});
it("a changed radius, failed check, or changed revision cannot reuse the earlier preview",async () => {
  const {calls,state} = corner();
  await click("Insert bend at corner");
  enter("Bend radius R","300");
  state.refusal = "The requested radius consumes a straight leg";
  await click("Insert bend at corner");
  assert.match(screen.getByRole("alert").textContent!,/straight leg/);
  assert.equal(screen.queryByRole("button",{name:"Commit Insert bend at corner"}),null);
  state.refusal = "";
  await click("Insert bend at corner");
  state.revision++;
  await click("Commit Insert bend at corner");
  assert.deepEqual(calls.map(call => call.name),["check_changes","check_changes","check_changes"]);
});
