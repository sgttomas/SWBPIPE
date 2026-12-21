import assert from "node:assert/strict";
import { withCleanup } from "./dom.test.js";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { SelectionKey } from "@swbpipe/app";
import type { Drawing } from "./display.js";
import { useDrawingTools } from "./DrawTools.js";
import { cantilever, testHost } from "./fixture.test.js";
import { geometry, type Vec3 } from "./geometry.js";
import type { ViewHost } from "./arraySource.js";

const test=withCleanup(cleanup);

const cursor = {clientX: 88, clientY: 43};
const hit = {x: 5, y: 7, z: -8};
type Item = {id:string; value:number; from_unit:string; to_unit:string; dimension_id:string};

function placement(send?: ViewHost["send"]) {
  const view = cantilever();
  const index = geometry(view);
  const projections: {point:typeof cursor; normal:Vec3; fixed:number}[] = [];
  const calls: Item[][] = [];
  const complete: SelectionKey[] = [];
  const project = {
    projectToAuthoredPlane(point:typeof cursor, normal:Vec3, fixed:number):Vec3|null {
      projections.push({point, normal, fixed});
      return hit;
    }
  };
  const drawing = {current: {resource:project} as unknown as Drawing|null};
  const units: Record<string,number> = {mm:.001, m:1, ft:.3048, in:.0254};
  const convert: ViewHost["send"] = async (name, raw, expected) => {
    assert.equal(name, "convert_quantities");
    assert.deepEqual(expected, {model:4});
    const items:Item[] = JSON.parse(raw).items;
    calls.push(items);
    return {items:items.map(q=>({id:q.id, status:"converted", unit:q.to_unit,
      value:q.value * units[q.from_unit] / units[q.to_unit]}))};
  };
  const host = {...testHost().host, send:send ?? convert};
  const {result, rerender, unmount} = renderHook(({revision}) =>
    useDrawingTools(host, {...view,revision}, index, drawing, key=>{complete.push(key);}),
    {initialProps:{revision:4}});
  assert.equal(result.current.problem,"");
  assert.equal(result.current.busy,false);
  assert.equal(result.current.axis,"Free");
  assert.equal(result.current.placing,"start");
  act(()=>result.current.begin());
  function edit(key:string, value:string) {
    act(()=>result.current.edit(key,value));
  }
  function start(unit:string, values:string[]) {
    edit("start_unit",unit);
    values.forEach((value,i)=>edit(["start_x","start_y","start_z"][i],value));
    act(()=>result.current.place("end"));
  }
  async function pick(key?:SelectionKey) {
    await act(async()=>{await result.current.point(cursor,key);});
  }
  return {result, start, edit, pick, projections, project, calls, complete, drawing, rerender, unmount};
}

test("a constrained end is projected from the entered millimetre start, then shown in inches", async()=>{
  const p=placement();
  p.start("mm",["750","-1250","2250"]);
  p.edit("end_unit","in");
  act(()=>p.result.current.changeAxis("X"));
  await p.pick();
  assert.deepEqual(p.projections,[{point:cursor,normal:{x:0,y:0,z:1},fixed:2.25}]);
  assert.deepEqual(p.calls.map(batch=>batch.map(q=>[q.from_unit,q.value,q.to_unit])),[
    [["mm",750,"m"],["mm",-1250,"m"],["mm",2250,"m"]],
    [["m",5,"in"],["m",-1.25,"in"],["m",2.25,"in"]],
  ]);
  const draft=p.result.current.draft!;
  assert.equal(draft.end_unit,"in");
  assert.deepEqual([draft.end_x,draft.end_y,draft.end_z].map(text=>Number(text)*.0254),[5,-1.25,2.25]);
  assert.equal(draft.start_y,"-1250");
  assert.equal(p.result.current.problem,"");
});

test("bad or partial coordinates do not select a plane through the origin", async()=>{
  const p=placement();
  p.start("ft",["1","4"]);
  await p.pick();
  assert.match(p.result.current.problem,/Start z/);
  p.edit("start_z","0x10");
  await p.pick();
  assert.match(p.result.current.problem,/finite number/);
  assert.deepEqual(p.projections,[]);
  assert.deepEqual(p.calls,[]);
  assert.equal(p.result.current.draft?.end_unit,undefined);
});

test("picking a node reuses its metre position, and starting on the plane uses its fixed coordinate",async()=>{
  const p=placement();
  await p.pick({kind:"node",id:"b"});
  assert.equal(p.result.current.placing,"end");
  assert.deepEqual(p.projections,[]);
  act(()=>p.result.current.changePlane("YZ"));
  act(()=>p.result.current.changeAxis("Z"));
  await p.pick();
  assert.deepEqual(p.projections,[{point:cursor,normal:{x:1,y:0,z:0},fixed:2}]);
  assert.deepEqual(p.calls[0].map(q=>q.value),[2,0,-8]);
  await p.pick({kind:"node",id:"a"});
  assert.equal(p.result.current.draft?.end,"a");
  assert.equal(p.calls.length,1);
  p.edit("kind","guide");
  assert.equal(p.result.current.placing,"start");
  await p.pick({kind:"pipe",id:"ab"});
  assert.equal(p.result.current.placing,"start");
  assert.deepEqual(p.calls[1].map(q=>q.value),[0,0,-8]);
  assert.equal(p.result.current.draft?.start_unit,"m");
  p.edit("kind","pipe");
  act(()=>p.result.current.changePlane("XZ"));
  await p.pick();
  assert.equal(p.result.current.placing,"end");
  assert.equal(p.result.current.axis,"Free");
  assert.equal(p.result.current.draft?.start_y,"0");
  await p.pick();
  assert.equal(p.result.current.draft?.end_z,"-8");
  assert.equal(p.calls.length,4);
});

test("unavailable geometry, missing conversions and edge-on planes never supply an end",async()=>{
  const p=placement();
  p.edit("start","missing");
  await p.pick();
  assert.equal(p.result.current.problem,"Error: No position for node missing.");
  assert.equal(p.projections.length,0);
  p.edit("start","a");
  p.project.projectToAuthoredPlane=()=>null;
  await p.pick();
  assert.match(p.result.current.problem,/plane facing the camera/);
  assert.deepEqual(p.calls,[]);
  p.drawing.current=null;
  p.edit("start","b");
  await p.pick();
  assert.equal(p.result.current.problem,"");
  const refused=placement(async()=>({items:[]}));
  refused.start("ft",["1","2","3"]);
  await refused.pick();
  assert.match(refused.result.current.problem,/could not be converted/);
  assert.deepEqual(refused.projections,[]);
});

test("moving the plane, changing revision or replacing the scene cancels a pending conversion",async()=>{
  for (const when of ["before projection","after projection"]) {
    for (const action of ["edit","plane","axis","revision","scene","cancel","refusal"]) {
      let release!:(value:unknown)=>void;
      let reject!:(reason:Error)=>void;
      const waiting=new Promise<unknown>((resolve,fail)=>{release=resolve;reject=fail;});
      let called!:()=>void;
      const requested=new Promise<void>(resolve=>{called=resolve;});
      const p=placement(async()=>{called();return waiting;});
      if (when==="before projection") p.start("mm",["100","200","300"]);
      const done=p.result.current.point(cursor);
      await Promise.race([requested,done.then(()=>{throw Error("Pick ended before the unit request");})]);
      if (action==="scene") p.drawing.current=null;
      if (action==="revision") p.rerender({revision:5});
      if (action==="edit" || action==="refusal") p.edit("start_x","-75");
      if (action==="axis") act(()=>p.result.current.changeAxis("X"));
      if (action==="plane") act(()=>p.result.current.changePlane("YZ"));
      if (action==="cancel") act(()=>p.result.current.close());
      const before=p.result.current.draft;
      await act(async()=>{
        if (action==="refusal") reject(Error("late refusal"));
        else release({items:["x","y","z"].map(axis=>({id:"viewport-routing-"+axis,
          value:8,unit:"m",status:"converted"}))});
        await done;
      });
      assert.equal(p.result.current.draft,before,action);
      assert.equal(p.result.current.problem,"",action);
      assert.equal(p.projections.length,when==="before projection"?0:1,action);
      p.unmount();
    }
  }
});

test("a closed or committing draft refuses picks, edits and repeated commits even during a delayed write",async()=>{
  let sendCount=0;
  let refuse!:(reason:string)=>void;
  const response=new Promise<never>((_,reject)=>{refuse=reject;});
  const trial=placement(async name=>{
    assert.equal(name,"apply_changes");
    sendCount++;
    return response;
  });
  const control=()=>trial.result.current;
  act(()=>control().close());
  trial.edit("id","ignored");
  await trial.pick();
  await act(()=>control().commit());
  assert.equal(control().draft,undefined);
  assert.equal(sendCount,0);
  act(()=>control().begin());
  for (const [key,value] of Object.entries({kind:"guide",start:"a",id:"entry",restraints:"UX"})) {
    trial.edit(key,value);
  }
  let pending!:Promise<void>;
  act(()=>{pending=control().commit();});
  assert.equal(control().busy,true);
  assert.equal(control().problem,"");
  trial.edit("id","ignore-late-edit");
  await trial.pick({kind:"node",id:"b"});
  await act(()=>control().commit());
  assert.equal(sendCount,1);
  assert.equal(control().draft!.id,"entry");
  assert.equal(control().draft!.start,"a");
  await act(async()=>{refuse("service unavailable");await pending;});
  assert.equal(control().busy,false);
  assert.equal(control().problem,"service unavailable");
  assert.deepEqual(trial.complete,[]);
});

test("a late conversion failure cannot set an error on a replacement drawing",async()=>{
  let reject!:(reason:Error)=>void;
  const delayed=new Promise<never>((_,fail)=>{reject=fail;});
  let calls=0;
  const trial=placement(async()=>{calls++;return delayed;});
  trial.start("ft",["1","2","3"]);
  const operation=trial.result.current.point(cursor);
  assert.equal(calls,1);
  trial.drawing.current=null;
  await act(async()=>{reject(Error("from an old drawing"));await operation;});
  assert.equal(trial.result.current.problem,"");
  assert.deepEqual(trial.projections,[]);
});

test("a bare pick starts at zero height in the XY plane",async()=>{
  const p=placement();
  await p.pick();
  assert.deepEqual(p.projections,[{point:cursor,normal:{x:0,y:0,z:1},fixed:0}]);
  const draft=p.result.current.draft!;
  assert.deepEqual([draft.start_x,draft.start_y,draft.start_z,draft.start_unit],["5","7","0","m"]);
  assert.equal(p.result.current.placing,"end");
});
