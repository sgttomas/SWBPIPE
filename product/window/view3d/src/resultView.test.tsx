import "./dom.test.js";
import assert from "node:assert/strict";
import {act,fireEvent,renderHook,screen,waitFor} from "@testing-library/react";
import {test,open,enter,press,show} from "./drawingUI.test.js";
import {array,basis,cantilever,components,identity,reading,readings,record,testHost} from "./fixture.test.js";
import {displacementKinds,reactionKind,rotationKinds,type ViewHost} from "./arraySource.js";
import {useResultView} from "./resultView.js";

const previews=[{solve:identity.solve,revision:4}];
const moment="element_local_bending_moment_y";
const linear="positive value follows explicit user linear combination of matching source result sign conventions";

function loaded(host:ViewHost) {
  const {result,unmount}=renderHook(()=>useResultView(host,4,previews));
  const begin=()=>act(()=>result.current.show(identity.solve));
  const close=()=>act(()=>result.current.close());
  const ready=async()=>waitFor(()=>assert.equal(result.current.pending,false));
  return {result,begin,close,ready,unmount};
}

function combinationHost() {
  const view=cantilever([
    record("case","other"),
    record("combination","mix",{method:"algebraic"}),
    record("term","input",{combination:"mix",operand:"tip-load",factor:{unit:"1",value:1}}),
    record("combination","total",{method:"absolute"}),
    record("term","a",{combination:"total",operand:"tip-load",factor:{unit:"1",value:-2}}),
    record("term","b2",{combination:"total",operand:"other",factor:{unit:"1",value:.75}}),
    record("combination","roots",{method:"srss"}),
    record("term","r",{combination:"roots",operand:"other",factor:{unit:"1",value:0}}),
    record("combination","no-terms",{method:"srss"}),
    record("combination","unfinished"),
    record("term","no-factor",{combination:"unfinished",operand:"tip-load"}),
    record("term","no-case",{combination:"unfinished",factor:{unit:"1",value:2}}),
    record("term","blank-case",{combination:"unfinished",operand:"",factor:{unit:"1",value:-1}}),
    record("envelope","unsigned",{operands:["tip-load","other"]}),
  ]);
  const {host}=testHost(readings(view));
  const requests:string[]=[];
  const combined:ViewHost={...host,async send(name,raw,expected) {
    if(name!=="read_view_array") return host.send(name,raw,expected);
    const {kind,basis}=JSON.parse(raw);
    requests.push(basis.ref_id+"/"+kind);
    const marked=basis.ref_type!=="load_case";
    const data=kind===moment ? array("member",["end_i","end_j"].map((where,i)=>
      reading("m"+i,kind,"ab",i?-9:5,"N*m",{location:where,component:"My",basis:"computed",
        coordinate_system:"local",sign_convention:"j-side section action"})),"End moments")
      : readings(view).arrays.get(kind)!;
    const entries=data.entries.map(entry=>{
      const row=entry.row;
      const meta=row.metadata!;
      return {...entry,row:{...row,basis_ref:basis,id:basis.ref_id+"-"+row.id,
        metadata:marked ? {...meta,basis:"explicit_user_linear_combination",sign_convention:linear} : meta,
        source_result_refs:marked ? ["tip-load-"+row.id] : undefined}};
    });
    return {...data,entries};
  }};
  return {host:combined,requests};
}

test("switching case or combination replaces the source rows, signs and factors in the legend",async()=>{
  const {host,requests}=combinationHost();
  await open(host);
  await show();
  const visible=()=>screen.getByLabelText("Drawing results").textContent;
  assert.equal((screen.getByLabelText("Drawing case") as HTMLSelectElement).value,"load_case:other");
  enter("Colour by",moment);
  await screen.findByText("End moments · load_case:other");
  fireEvent.click(screen.getByLabelText("Show stations"));
  assert.ok(screen.getByText("Gaps between stations of opposing or uncertain sign"));
  enter("Drawing case","combination:mix");
  await screen.findByText("End moments · combination:mix");
  assert.equal(visible(),"Current revision");
  assert.ok(screen.getByText("1 × tip-load"));
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  assert.ok(screen.getByText("tip-load-fixed-Mz"));
  assert.ok(screen.getByText("mix-fixed-Mz"));
  assert.ok(requests.includes("mix/"+moment) && requests.includes("tip-load/"+moment));
  enter("Drawing case","envelope:unsigned");
  await screen.findByText("End moments · envelope:unsigned");
  assert.ok(screen.getAllByText(/No simultaneous signed displacement/).length>0);
  assert.ok(screen.getByText(/Force has no complete signed vector/));
  assert.equal(screen.getByLabelText("3D Mz").textContent,"-2000 N*m");
  assert.ok(screen.queryByText("1 × tip-load")===null);
});

test("a drawing lists the method and the entered factors even without a signed vector",async()=>{
  await open(combinationHost().host);
  await show();
  assert.ok(!screen.queryByText("Linear combination"));
  const choose=async(id:string,label:string)=>{
    enter("Drawing case",id);
    await screen.findByText(label);
  };
  await choose("combination:mix","Linear combination");
  assert.ok(screen.getByText("1 × tip-load"));
  await choose("combination:total","Absolute sum");
  assert.ok(screen.getByText("-2 × tip-load"));
  assert.ok(screen.getByText("0.75 × other"));
  assert.ok(screen.getByText("Nodal displacement Y · 2 readings"));
  assert.ok(!screen.queryByText(/· signed component ·/));
  assert.ok(screen.getByText("Component values"));
  assert.ok(!screen.queryByText("1 × tip-load"));
  assert.ok(screen.getByText(/Force has no complete signed vector/));
  await choose("combination:roots","Square root of the sum of squares (SRSS)");
  assert.ok(screen.getByText("0 × other"));
  assert.ok(!screen.queryByText(/· signed component ·/));
  assert.ok(!screen.queryByText("0.75 × other"));
  assert.ok(screen.getAllByText(/No simultaneous signed displacement/).length>0);
  await choose("combination:no-terms","No terms supplied");
  assert.ok(!screen.queryByText("0 × other"));
  await choose("combination:unfinished","Combination method unavailable");
  assert.ok(screen.getByText("Factor unavailable × tip-load"));
  assert.ok(screen.getByText("2 × Operand unavailable"));
  assert.ok(screen.getByText("-1 × Operand unavailable"));
  await choose("envelope:unsigned","Envelope");
  assert.ok(screen.getByText("Different cases can govern each component."));
  assert.ok(!screen.queryByText(/· signed component ·/));
  assert.ok(!screen.queryByText("2 × Operand unavailable"));
});

test("a failed lookup never appears as a successful solve or a stale shape",async()=>{
  const {host}=testHost();
  for(const bad of ["denied",Error("solve missing")]) {
    const trial=loaded({...host,async send(){throw bad;}});
    act(()=>{
      trial.result.current.selectCase("load_case:other");
      trial.result.current.rotate(true);
      trial.result.current.colour(moment);
    });
    assert.equal(trial.result.current.choice,undefined);
    trial.begin();
    await trial.ready();
    assert.equal(trial.result.current.problem,bad instanceof Error?bad.message:bad);
    assert.deepEqual(trial.result.current.overlays,{});
    assert.equal(trial.result.current.source,undefined);
    trial.unmount();
  }
  const trial=loaded(host);
  trial.begin();
  await trial.ready();
  act(()=>trial.result.current.selectCase("load_case:absent"));
  await trial.ready();
  assert.equal(trial.result.current.problem,"This solve has no selected case.");
  assert.equal(trial.result.current.source,undefined);
  assert.deepEqual(trial.result.current.overlays,{});
});

test("extra quantities never change the selected solve and failures do not leave the previous colour in place",async()=>{
  const {host}=testHost();
  for(const bad of [Error("no member readings"),"no member readings"]) {
    const trial=loaded({...host,async send(name,raw,expected) {
      if (JSON.parse(raw).kind===moment) throw bad;
      return host.send(name,raw,expected);
    }});
    trial.begin();
    await trial.ready();
    const first=trial.result.current;
    assert.equal(first.overlays.colours?.state,"available");
    act(()=>first.colour(moment));
    await trial.ready();
    const refused=trial.result.current;
    assert.equal(refused.problem,"no member readings");
    assert.equal(refused.overlays.colours,undefined);
    assert.equal(refused.view,first.view);
    act(()=>trial.result.current.colour(displacementKinds[2]));
    await trial.ready();
    assert.equal(trial.result.current.problem,undefined);
    assert.equal(trial.result.current.overlays.colours?.highest?.shown,"-0.1 mm");
    trial.unmount();
  }
});

test("late reads and refusals cannot restore overlays after the preview is closed",async()=>{
  for (const extra of [false,true]) for(const refuse of [false,true]) {
    const {host}=testHost();
    let release!:(value:unknown)=>void;
    let reject!:(reason:Error)=>void;
    const pending=new Promise<unknown>((resolve,fail)=>{release=resolve;reject=fail;});
    let requests=0;
    const trial=loaded({...host,async send(name,raw,expected) {
      if (extra?JSON.parse(raw).kind===moment:name==="read_solved_view") {
        requests++;
        return pending;
      }
      return host.send(name,raw,expected);
    }});
    trial.begin();
    if (extra) {
      await trial.ready();
      act(()=>trial.result.current.colour(moment));
    }
    assert.equal(trial.result.current.pending,true);
    assert.equal(requests,1);
    trial.close();
    await act(async()=>{
      if(refuse) reject(Error("late"));
      else release(extra?array("member",[]):cantilever());
    });
    assert.equal(trial.result.current.problem,undefined);
    assert.equal(trial.result.current.source,undefined);
    assert.equal(trial.result.current.active,false);
    assert.deepEqual(trial.result.current.overlays,{});
    trial.unmount();
  }
});

test("the legend distinguishes a locked reaction, a missing axis, a true zero and a left-out support",async()=>{
  const initial=cantilever([
    record("support_choice","first",{case:basis.ref_id,support:"fixed",behaviour:"locked"}),
    record("support_choice","other",{case:basis.ref_id,support:"away",behaviour:"left_out"}),
    record("support","away",{node:"b",family:"guide"}),
  ]);
  const view={...initial,geometry:{...initial.geometry,connections:[...initial.geometry.connections,
    {kind:"support",id:"away",nodes:{node:"b"}}]}};
  const source=readings(view,{a:[0,0,0],b:[0,null,-.2]},components("fixed",[0,0,0,0,0,0]));
  const {host}=testHost(source);
  await open(host);
  await show();
  assert.ok(screen.getByText("Locked in this case"));
  assert.ok(screen.getByText(/Force is zero · Moment is zero/));
  assert.equal(screen.getByLabelText("3D UY").textContent,"Unavailable");
  enter("Drawing support","away");
  assert.ok(screen.getByText("Left out of this case"));
  assert.ok(screen.queryByLabelText("3D Fx")===null);
  assert.equal(screen.getByLabelText("Reaction node").textContent,"b");
  enter("Drawing support","fixed");
  assert.equal(screen.getByLabelText("3D Fx").textContent,"0 N");
});

test("wrong result locations stop all dependent overlays until a sound array is chosen",async()=>{
  const source=readings(), arrays=new Map(source.arrays);
  arrays.set(reactionKind,{...arrays.get(reactionKind)!,place:"node"});
  const {host}=testHost({...source,arrays});
  await open({...host,async send(name,raw,expected){
    if (name==="read_view_array" && rotationKinds.includes(JSON.parse(raw).kind)) return array("node",[]);
    return host.send(name,raw,expected);
  }});
  press("Show results on model");
  await screen.findByText("Expected support results at supports.");
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Unavailable");
  assert.ok(screen.queryByLabelText("3D UY")===null);
  fireEvent.click(screen.getByLabelText("Support loads"));
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  fireEvent.click(screen.getByLabelText("Nodal rotations"));
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  assert.equal(screen.getByLabelText("3D RX").textContent,"Unavailable");
  fireEvent.click(screen.getByLabelText("Displaced shape"));
  assert.ok(screen.queryByLabelText("3D UY")===null);
  assert.ok(rotationKinds.every(kind=>!arrays.has(kind)));
});

test("loading a new quantity cannot overwrite the source of an already displayed combination",async()=>{
  const {host}=combinationHost();
  const changed:ViewHost={...host,async send(name,raw,expected) {
    const answer=await host.send(name,raw,expected);
    const args=JSON.parse(raw);
    if(name!=="read_view_array" || args.kind!==moment || args.basis.ref_type!=="load_case") return answer;
    const data=answer as ReturnType<typeof array>;
    const entries=data.entries.map((value,i)=>i===0?
      {...value,row:{...value.row,id:"tip-load-b-y"}}:value);
    return {...data,entries};
  }};
  const trial=loaded(changed);
  trial.begin();
  await trial.ready();
  act(()=>trial.result.current.selectCase("combination:mix"));
  await trial.ready();
  const before=trial.result.current;
  assert.equal(before.overlays.deformation?.state,"available");
  const original=before.source?.operands?.[0].rows.get("tip-load-b-y");
  assert.equal(original?.row.kind,displacementKinds[1]);
  act(()=>before.colour(moment));
  await trial.ready();
  assert.match(trial.result.current.problem ?? "",/Ambiguous operand source tip-load-b-y/);
  assert.equal(trial.result.current.overlays.deformation?.state,"available");
  assert.equal(trial.result.current.source?.operands?.[0].rows.get("tip-load-b-y"),original);
  assert.equal(trial.result.current.overlays.colours,undefined);
});

test("moving to a different preview binds each request to that solve and ignores unrelated selection keys",async()=>{
  const source=readings();
  const {host}=testHost(source);
  const {render}=await import("@testing-library/react");
  const {Viewport}=await import("./View.js");
  const observed:string[]=[];
  const requester:ViewHost={...host,async send(name,raw,expected){
    const {solve}=JSON.parse(raw);
    if (name==="read_model") return source.view;
    observed.push(solve);
    if (name==="read_solved_view") return {...source.view,solve};
    const response=await host.send(name,raw,expected) as ReturnType<typeof array>;
    return {...response,identity:{...identity,solve}};
  }};
  const choose=(kind:string)=><Viewport revision={4} selected={{kind,id:"absent"}}
    host={requester} previews={[...previews,{revision:4,solve:"alternate"}]} onSelect={()=>{}}/>;
  const ui=render(choose("node"));
  await screen.findByRole("button",{name:"Show results on model"});
  await show();
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  ui.rerender(choose("support"));
  assert.equal(screen.getByLabelText("3D Mz").textContent,"-2000 N*m");
  enter("Drawing solve","alternate");
  await screen.findByText("Revision 4 · alternate");
  assert.deepEqual(observed,[...Array(5).fill("preview-1"),...Array(5).fill("alternate")]);
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision");
});

test("a partial projection keeps individual readings without attributing a missing sign convention",async()=>{
  const {render}=await import("@testing-library/react");
  const {ResultOverlayLegend}=await import("./ResultOverlayLegend.js");
  const trial=loaded(testHost().host);
  trial.begin();
  await trial.ready();
  const valid=trial.result.current;
  const source={...valid.source!,arrays:new Map()};
  const partial={...valid,source};
  render(<ResultOverlayLegend view={partial} previews={previews} ghost={false} onGhost={()=>{}} select={()=>{}}/>);
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  assert.equal(screen.getByLabelText("3D Fy").textContent,"-1000 N");
  assert.ok(!screen.queryByText(/Positive along the model axis/));
});

test("choosing a member quantity with rotation enabled does not borrow a nodal colour",async()=>{
  const value=readings();
  const arrays=new Map(value.arrays);
  for (const kind of rotationKinds) arrays.set(kind,array("node",[]));
  const {host}=testHost({...value,arrays});
  const trial=loaded(host);
  trial.begin();
  await trial.ready();
  act(()=>trial.result.current.rotate(true));
  await trial.ready();
  act(()=>trial.result.current.colour(moment));
  await trial.ready();
  const current=trial.result.current;
  assert.equal(current.problem,undefined);
  assert.ok(rotationKinds.every(kind=>current.source?.arrays.has(kind)));
  assert.equal(current.source?.arrays.get(moment)?.place,"member");
  assert.equal(current.overlays.colours?.state,"unavailable");
  assert.equal(current.overlays.colours?.resolution,"member");
  act(()=>current.setStations(true));
  assert.equal(trial.result.current.overlays.colours?.resolution,"station");
  act(()=>trial.result.current.setStations(false));
  assert.equal(trial.result.current.overlays.colours?.resolution,"member");
});

test("a late preview or member array cannot displace the solution that arrived after switching",async()=>{
  for(const extra of [true,false]) for(const refuse of [true,false]) {
    const {host}=testHost();
    let release!:(value:unknown)=>void;
    let reject!:(error:Error)=>void;
    const pending=new Promise<unknown>((resolve,fail)=>{release=resolve;reject=fail;});
    let requests=0;
    const delayed:ViewHost={...host,async send(name,raw,expected){
      const request=JSON.parse(raw);
      if (extra ? request.kind===moment : request.solve===identity.solve && name==="read_solved_view") {
        requests++;
        return pending;
      }
      if (name==="read_solved_view") return {...cantilever(),solve:request.solve};
      const result=await host.send(name,raw,expected) as ReturnType<typeof array>;
      return {...result,identity:{...identity,solve:request.solve}};
    }};
    const {result,unmount}=renderHook(()=>useResultView(delayed,4,[...previews,{solve:"second",revision:4}]));
    act(()=>result.current.show(identity.solve));
    if(extra) {
      await waitFor(()=>assert.equal(result.current.pending,false));
      act(()=>result.current.colour(moment));
      assert.equal(result.current.pending,true);
      act(()=>result.current.colour("element_local_bending_moment_z"));
    } else {
      assert.equal(result.current.pending,true);
      act(()=>result.current.show("second"));
    }
    await waitFor(()=>assert.equal(result.current.pending,false));
    assert.equal(requests,1);
    const fresh=result.current.source!;
    assert.equal(fresh.view.solve,extra ? identity.solve : "second");
    if (extra) assert.ok(fresh.arrays.has("element_local_bending_moment_z"));
    await act(async()=>{
      if (refuse) reject(Error("lost connection"));
      else release(extra ? array("member",[]) : cantilever());
    });
    assert.equal(result.current.source,fresh);
    assert.equal(result.current.pending,false);
    assert.equal(result.current.problem,undefined);
    unmount();
  }
});

test("a new model with the same revision and selection waits for its own member readings",async()=>{
  let release!:(value:unknown)=>void;
  const pending=new Promise<unknown>(done=>{release=done;});
  const {host}=testHost();
  const other={...identity,state:"second-model"};
  const next:ViewHost={...host,async send(name,raw,expected){
    if(name==="read_solved_view") return {...cantilever(),...other};
    if(JSON.parse(raw).kind===moment) return pending;
    const data=await host.send(name,raw,expected) as ReturnType<typeof array>;
    return {...data,identity:other};
  }};
  const {result,rerender}=renderHook((target:ViewHost)=>useResultView(target,4,previews),{initialProps:host});
  act(()=>result.current.show(identity.solve));
  await waitFor(()=>assert.equal(result.current.pending,false));
  act(()=>result.current.colour(moment));
  await waitFor(()=>assert.ok(result.current.source?.arrays.has(moment)));
  rerender(next);
  await waitFor(()=>assert.equal(result.current.view?.state,other.state));
  assert.equal(result.current.pending,true);
  assert.equal(result.current.source?.view.state,other.state);
  assert.ok(!result.current.source?.arrays.has(moment));
  await act(async()=>release({...array("member",[]),identity:other}));
  assert.equal(result.current.pending,false);
  assert.equal(result.current.source?.arrays.get(moment)?.identity.state,other.state);
});

test("a refused read with an empty explanation never appears to have supplied results",async()=>{
  for(const extra of [false,true]) for(const refusal of ["",Error("   ")]) {
    const {host}=testHost();
    const trial=loaded({...host,async send(name,raw,expected) {
      if (extra ? JSON.parse(raw).kind===moment : name==="read_solved_view") throw refusal;
      return host.send(name,raw,expected);
    }});
    trial.begin();
    await trial.ready();
    if(extra) {
      act(()=>trial.result.current.colour(moment));
      await trial.ready();
    }
    assert.equal(trial.result.current.problem,"Could not read the selected results.");
    assert.equal(trial.result.current.overlays.colours,undefined);
    trial.unmount();
  }
});

test("switching solves immediately retires all components until the selected source arrives",async()=>{
  const {host}=testHost();
  let release!:(view:unknown)=>void;
  const pending=new Promise<unknown>(done=>{release=done;});
  const next={...identity,solve:"second",state:"different-state"};
  const delayed:ViewHost={...host,async send(name,raw,expected){
    if(JSON.parse(raw).solve!==next.solve) return host.send(name,raw,expected);
    if (name==="read_solved_view") return pending;
    const values=await host.send(name,raw,expected) as ReturnType<typeof array>;
    return {...values,identity:next};
  }};
  const {result}=renderHook(()=>useResultView(delayed,4,[...previews,{solve:next.solve,revision:4}]));
  act(()=>result.current.show(identity.solve));
  await waitFor(()=>assert.equal(result.current.view?.solve,identity.solve));
  assert.equal(result.current.overlays.deformation?.state,"available");
  act(()=>result.current.show(next.solve));
  const waiting=result.current;
  assert.equal(waiting.pending,true);
  assert.equal(waiting.choice?.solve,next.solve);
  assert.ok(!waiting.view && !waiting.source && !waiting.index);
  assert.deepEqual(waiting.overlays,{});
  await act(async()=>release({...cantilever(),...next}));
  assert.equal(result.current.pending,false);
  assert.equal(result.current.source?.view.solve,next.solve);
  assert.equal(result.current.source?.view.state,next.state);
});

test("only a fresh request retries a refused solve and an older request cannot replace the retry",async()=>{
  const {host}=testHost();
  const place={key:{kind:"node",id:"b"},source:identity,basis};
  let attempts=0, release!:(value:unknown)=>void;
  const earlier=new Promise(resolve=>{release=resolve;});
  const delayed:ViewHost={...host,async send(name,raw,expected) {
    if (name==="read_solved_view") {
      attempts++;
      if (attempts===1) throw Error("Busy");
      if (attempts===2) return earlier;
    }
    return host.send(name,raw,expected);
  }};
  const initialProps:{request?:typeof place}={request:place};
  const {result,rerender}=renderHook(({request}:typeof initialProps)=>
    useResultView(delayed,4,previews,request,identity.state),{initialProps});
  await waitFor(()=>assert.equal(result.current.problem,"Busy"));
  rerender({request:place});
  assert.equal(attempts,1);
  rerender({request:{...place}});
  assert.equal(result.current.pending,true);
  rerender({request:{...place}});
  await waitFor(()=>assert.equal(result.current.source?.view.state,identity.state));
  assert.equal(attempts,3);
  await act(async()=>release({...cantilever(),state:"other"}));
  assert.equal(result.current.problem,undefined);
  const shown=result.current.source;
  rerender({request:undefined});
  assert.equal(result.current.source,shown);
  assert.equal(attempts,3);
});
