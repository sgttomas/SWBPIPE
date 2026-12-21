import { test } from "node:test";
import assert from "node:assert/strict";
import { array,cantilever,reading } from "./fixture.test.js";
import { geometry } from "./geometry.js";
import { buildResultColourOverlay, sectionSignFactor, stationFraction } from "./resultColourOverlay.js";
import { contourValueLabels,interpolateStations } from "./resultContour.js";

const element=geometry(cantilever());
const section="positive value follows the j-side section action";
const end="positive value follows the element-local DOF at the i-end force vector";
function row(id:string,location:string,value:number|null,sign_convention=section) {
  return reading(id,"element_local_axial_force","ab",value,"N",{
    location,sign_convention,basis:"recovered",component:"axial",coordinate_system:"element_local"});
}

test("a station keeps its controlling row and every contributing source in physical order",()=>{
  const rows=[row("j","end_j",8),row("m","midspan",-9),row("i","end_i",3,end),row("m2","midspan",-1)];
  const result=buildResultColourOverlay(element,array("member",rows),"station");
  const member=result.members.get("ab")!;
  assert.equal(member.rowId,"m");
  assert.equal(member.value,9);
  assert.deepEqual(member.stations.map(s=>[s.fraction,s.value,s.sign]),[[0,3,-1],[.5,9,-1],[1,8,1]]);
  assert.deepEqual(member.stations[1].rowIds,["m","m2"]);
  assert.equal(interpolateStations(member.stations,.25),6);
  assert.equal(interpolateStations(member.stations,.75),null);
  assert.equal(result.signGapIntervalCount,1);
  assert.equal(contourValueLabels(result).labels[0].rowId,"m");
  assert.equal(buildResultColourOverlay(element,array("member",rows),"member").members.get("ab")?.stations.length,0);
});

test("missing, unsigned, opposite and unknown section signs cannot yield a misleading blend",()=>{
  for (const entry of [row("u","midspan",null),row("u","midspan",2,"unknown"),row("u","midspan",-2)]) {
    const rows=[row("i","end_i",1),entry,row("j","end_j",3)];
    const group=buildResultColourOverlay(element,array("member",rows),"station").members.get("ab")!;
    assert.equal(interpolateStations(group.stations,.25),null);
    assert.equal(interpolateStations(group.stations,.75),null);
  }
  const rows=[row("start","end_i",0),row("unknown","governing",5)];
  assert.equal(buildResultColourOverlay(element,array("member",rows),"station").members.get("ab")?.stations.length,0);
  assert.equal(sectionSignFactor(end,"end_j"),null);
  assert.equal(sectionSignFactor(end,"end_i"),-1);
  assert.equal(stationFraction("__proto__"),null);
  assert.equal(stationFraction("quarter_3"),.75);
});
