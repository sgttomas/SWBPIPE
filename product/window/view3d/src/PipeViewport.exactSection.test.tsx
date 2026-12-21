import {test, enter,open,press } from "./drawingUI.test.js";
import assert from "node:assert/strict";
import { act,fireEvent,screen } from "@testing-library/react";
import { cantilever,readings,record,testHost } from "./fixture.test.js";
import { outsideRadii } from "./diameters.js";
import { entityKey } from "./geometry.js";

const section=record("section","size",{outside_diameter:{value:200,unit:"mm"},
  wall_thickness:{value:10,unit:"mm"},corrosion_allowance:{value:0,unit:"mm"}});
const material=record("material","steel");

test("a drawn pipe references the chosen section without writing or defaulting any of its properties",async()=>{
  const model=cantilever([section,material]);
  const before=structuredClone(model);
  const {host,calls}=testHost(readings(model));
  await open(host,false);
  press("Draw");
  for (const [name,value] of Object.entries({"Element ID":"span","Start node":"a","End node":"b",Material:"steel",
    Section:"size","Local Y":"0 1 0"})) enter("Draw "+name,value);
  assert.ok(screen.queryByLabelText(/corrosion|mill tolerance/i)===null);
  await act(async()=>{ fireEvent.submit(screen.getByRole("form",{name:"Draw in model"})); });
  assert.ok(!screen.queryByRole("form"));
  assert.deepEqual(calls.map(c=>c.name),["read_model","apply_changes"]);
  const changes=calls[1].args.changes as {arguments:{values:Record<string,unknown>}}[];
  assert.equal(changes.length,1);
  assert.deepEqual(changes[0].arguments.values,{from_node:"a",to_node:"b",material:"steel",section:"size",
    local_y_x:{value:0,unit:"1"},local_y_y:{value:1,unit:"1"},local_y_z:{value:0,unit:"1"}});
  assert.deepEqual(model,before);
});

test("outside diameter uses the named section and a native conversion also for an earlier solve",async()=>{
  const model=cantilever([section,record("pipe","ab",{section:"size"})]);
  const {host}=testHost();
  const result=await outsideRadii({...host,async send(name,raw,expected) {
    assert.equal(name,"convert_quantities");
    assert.equal(expected.model,8);
    assert.deepEqual(JSON.parse(raw).items,[{id:"ab",value:200,from_unit:"mm",to_unit:"m",dimension_id:"length"}]);
    return {items:[{id:"ab",unit:"m",value:.2,status:"converted"}]};
  }},model,8);
  assert.equal(result.get(entityKey({type:"pipe",id:"ab"})),.1);
});

test("a bad native diameter reply cannot fabricate a drawable radius",async()=>{
  const model=cantilever([section,record("pipe","ab",{section:"size"})]);
  const {host}=testHost();
  const quantity={id:"ab",unit:"m",status:"converted",value:.2};
  for (const patch of [{id:"other"},{unit:"ft"},{status:"refused"},{value:-1},
    {value:Number.MIN_VALUE},{value:Number.MAX_VALUE},{value:NaN}]) {
    const answer={items:[{...quantity,...patch}]};
    await assert.rejects(outsideRadii({...host,send:async()=>answer},model,4),/diameter of ab/);
  }
  await assert.rejects(outsideRadii({...host,send:async()=>({items:[]})},model,4),/Incomplete diameter/);
  const empty={...model,document:{...model.document,records:[]}};
  await assert.rejects(outsideRadii(host,empty,4),/no pipes/);
  for (const fields of [{},{outside_diameter:{}},{outside_diameter:{entered:{value:{unit:"m",value:Infinity}}}}]) {
    const input=cantilever([{...section,fields:fields as typeof section.fields},record("pipe","ab",{section:"size"})]);
    await assert.rejects(outsideRadii(host,input,4),/Missing outside diameter/);
  }
});

test("diameters accept sub-metre sections only when both the declaration and the unit are valid",async()=>{
  const quantities=(value:unknown,unit:unknown,kind="section")=>cantilever([
    record(kind,"small",{outside_diameter:{value,unit}}),record("pipe","ab",{section:"small"})]);
  const {host}=testHost();
  let calls=0;
  const changed={...host,send:async()=>{
    calls++;
    return {items:[{id:"ab",unit:"m",value:.125,status:"converted"}]};
  }};
  for(const model of [quantities(.125,""),quantities(.125,12),quantities("1","m"),quantities(-1,"m"),
    quantities(.125,"m","material"),cantilever([record("pipe","ab",{section:"missing"})])]) {
    await assert.rejects(outsideRadii(changed,model,4),{message:"Missing outside diameter or unit on ab"});
  }
  assert.equal(calls,0);
  const result=await outsideRadii(changed,quantities(.125,"m"),4);
  assert.equal(result.get(entityKey({type:"pipe",id:"ab"})),.0625);
  assert.equal(calls,1);
  const bad={...host,send:async()=>({items:[{id:"ab",value:0,unit:"m",status:"converted"}]})};
  await assert.rejects(outsideRadii(bad,quantities(.125,"m"),4),{message:"Cannot display the diameter of ab"});
});
