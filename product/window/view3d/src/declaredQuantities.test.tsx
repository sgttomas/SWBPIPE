import "./dom.test.js";
import assert from "node:assert/strict";
import {readdirSync,readFileSync} from "node:fs";
import {screen,waitFor} from "@testing-library/react";
import type {ViewArray,ViewQuantity} from "@swbpipe/app";
import {reactionKind} from "./arraySource.js";
import {enter,open,show,test} from "./drawingUI.test.js";
import {array,basis,fixture,reading,record,testHost} from "./fixture.test.js";

type Declaration=Omit<ViewQuantity,"basis"|"quantity"|"count"> & {label:string};
const folder="../../crates/results/kinds/";
const declarations=readdirSync(folder).filter(name=>name.endsWith(".json"))
  .map(name=>JSON.parse(readFileSync(folder+name,"utf8")) as Declaration);
const places:Record<string,string>={node:"b",support:"fixed",member:"elbow",connector:"joint",case:"solver"};

test("every declared result can be chosen in the drawing and each one with a place is coloured there",async()=>{
  const view=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}],["c",{x:4,y:2,z:0}]]),[
    {kind:"expansion_joint",id:"joint",nodes:{from_node:"a",to_node:"b"}},
    {kind:"bend",id:"elbow",nodes:{from_node:"b",to_node:"c"}},
    {kind:"support",id:"fixed",nodes:{node:"a"}},
  ],[record("support","fixed",{family:"anchor",node:"a"})]);
  const arrays=new Map<string,ViewArray>();
  const quantities=declarations.map((d):ViewQuantity=>{
    const {kind,label,units,place,combine,sign,axes,section}=d;
    assert.ok(Object.hasOwn(places,place),"No drawing place for "+kind+" at a "+place);
    const [unit]=Object.keys(units);
    const entry=reading("row-"+kind,kind,places[place],1,unit,{component:kind===reactionKind ? "Fy" : "value",coordinate_system:axes,
      location:kind==="curved_bend_macro_element_review" ? places.member : "midspan",basis:"solved",sign_convention:sign});
    arrays.set(kind,{...array(place,[entry],label),combine,sign});
    return {basis,kind,quantity:label,units,place,axes,section,sign,combine,count:1};
  });
  const {host}=testHost({view:{...view,quantities},basis,arrays});
  await open(host);
  await show();
  const offered=Array.from((screen.getByLabelText("Colour by") as HTMLSelectElement).options,o=>o.value).filter(Boolean);
  assert.deepEqual(offered.sort(),declarations.map(d=>d.kind).sort());
  for (const {kind,place} of declarations) {
    enter("Colour by",kind);
    await waitFor(()=>{
      assert.equal(screen.queryByRole("alert")?.textContent,undefined,kind);
      assert.equal(document.querySelector(".drawing-key")?.getAttribute("data-id"),"row-"+kind,kind);
    });
    assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision",kind);
    assert.equal(screen.getByLabelText("Drawing entity").textContent,places[place],kind);
    const painted=document.querySelector(".drawing-key :is(.colour-scale,.support-states)");
    assert.equal(!!painted,place!=="case",kind);
  }
});
