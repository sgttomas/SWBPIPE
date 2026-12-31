import {test,enter,open,press,show} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import {act,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {Viewport} from "./View.js";
import {array,cantilever,fixture,reading,readings,record,testHost} from "./fixture.test.js";
import {rotationKinds} from "./arraySource.js";

test("nested definitions keep repeated factors, even without a traceable result row",async()=>{
  const term=(id:string,combination:string,operand:string,value:number)=>
    record("term",id,{combination,operand,factor:{unit:"1",value}});
  const data=readings(cantilever([
    record("envelope","limits",{operands:["rss","tip-load"]}),
    record("combination","rss",{method:"srss"}),
    term("second","rss","delta",0),
    term("first","rss","delta",-1.5),
    record("combination","delta",{method:"algebraic"}),
    term("nested","delta","tip-load",3),
    term("missing","delta","unknown",2),
    record("combination","unrelated",{method:"absolute"}),
  ]));
  const {host}=testHost(data);
  await open({...host,async send(name,raw,expected){
    if (name!=="read_view_array") return host.send(name,raw,expected);
    const {kind,basis}=JSON.parse(raw);
    const input=data.arrays.get(kind)!;
    return {...input,entries:input.entries.map(entry=>({...entry,row:{...entry.row,basis_ref:basis,
      metadata:{...entry.row.metadata!,basis:"explicit_user_range_envelope",sign_convention:"signed maximum"}}}))};
  }});
  await show();
  const definitions=[...document.querySelectorAll(".view-legend details fieldset")];
  assert.deepEqual(definitions.map(group=>group.querySelector("legend")?.textContent),["limits","rss","delta"]);
  const group=definitions[1];
  assert.deepEqual([...group.querySelectorAll("p")].map(p=>p.textContent).slice(-2),["0 × delta","-1.5 × delta"]);
  assert.ok(screen.getByText("3 × tip-load"));
  assert.ok(screen.getByText("unknown · Definition unavailable"));
  assert.ok(!screen.queryByText("Absolute sum"));
  assert.ok(screen.getAllByText("Governing source unavailable").length>0);
  assert.ok(!screen.queryByText("Reported envelope source"));
});

test("a range published under a combination lists candidates without choosing a winner",async()=>{
  const data=readings(cantilever([record("combination","range")]));
  const {host}=testHost(data);
  await open({...host,async send(name,raw,expected){
    if (name!=="read_view_array") return host.send(name,raw,expected);
    const {kind,basis}=JSON.parse(raw);
    const input=data.arrays.get(kind)!;
    return {...input,entries:input.entries.map(entry=>{
      const {row}=entry;
      const metadata={...row.metadata!,basis:"explicit_user_range_envelope",
        sign_convention:"value is the max mode-selected source result across explicit user range-envelope operands and keeps that source result sign convention"};
      return {...entry,row:{...row,basis_ref:basis,metadata,source_result_refs:["z/"+row.id,"a/"+row.id]}};
    })};
  }});
  await show();
  const source=screen.getByText("fixed-Fy").closest("li")!;
  assert.match(source.textContent!,/Candidate rows · Governing source unavailable/);
  assert.deepEqual([...source.querySelectorAll("code")].map(item=>item.textContent),["fixed-Fy","z/fixed-Fy","a/fixed-Fy"]);
  assert.ok(screen.getByText(/Force has no complete signed vector/));
  assert.ok(!screen.queryByText("Reported envelope source"));
});

test("the source, axis, sign and body for each arrow and the peak reference are visible together",async()=>{
  const data=readings();
  const arrays=new Map(data.arrays);
  for (const [i,kind] of rotationKinds.entries()) {
    const axis="xyz"[i];
    arrays.set(kind,array("node",[reading("turn-"+axis,kind,"b",i/10,"rad",{
      coordinate_system:"global",location:"node",component:"nodal_rotation_"+axis,
      basis:"solved_from_global_linear_system",
      sign_convention:"positive value follows the right-hand-rule rotation about the global cartesian "+axis.toUpperCase()+" axis",
    })]));
  }
  await open(testHost({...data,arrays}).host);
  await show();
  const selector = screen.getByLabelText("Drawing solve") as HTMLSelectElement;
  assert.equal(selector.selectedOptions[0].label, "Revision 4 · preview-1");
  assert.equal(screen.getByLabelText("3D UX").textContent,"0 mm");
  assert.ok(screen.getByText("Support on pipe · global axes"));
  assert.ok(screen.getByText("Single arrow for force · Double arrow for moment"));
  assert.ok(screen.getByText("Nodal displacement Y · signed component · 2 readings"));
  assert.ok(screen.getByText("Absolute values on the original geometry · peak at each place"));
  assert.ok(!screen.queryByText(/Gaps between stations/));
  const panel=screen.getByText("Displacement · global axes").parentElement!;
  assert.ok(panel.textContent!.endsWith(Array(3).fill("Positive along the model axis").join(" ")));
  const source=screen.getByText("fixed-Mz").closest("li")!;
  assert.equal(source.querySelector("strong")?.textContent,"Mz");
  assert.ok(source.textContent!.startsWith("Mz · -2000 N*m"));
  assert.match(source.textContent!,/fixed · load_case:tip-load/);
  assert.ok(source.querySelector("p")?.textContent?.startsWith("node · global · recovered_from_assembled_support_law"));
  assert.match(source.querySelector("p")!.textContent!,/support-on-pipe/);
  assert.ok(!screen.queryByLabelText("Show stations"));
  const turns=screen.getByLabelText("Nodal rotations") as HTMLInputElement;
  assert.equal(turns.checked,false);
  fireEvent.click(turns);
  await waitFor(()=>assert.equal(screen.getByLabelText("3D RZ").textContent,"0.2 rad"));
  assert.equal(turns.checked,true);
  assert.equal(screen.getAllByLabelText("Drawing node").length,1);
  const displaced=screen.getByLabelText("Displaced shape") as HTMLInputElement;
  assert.ok(displaced.checked);
  fireEvent.click(displaced);
  assert.equal(displaced.checked,false);
  assert.ok(screen.queryByLabelText("Deflection fraction")===null);
  assert.equal(screen.getByLabelText("3D RZ").textContent,"0.2 rad");
  fireEvent.click(displaced);
  assert.ok(screen.getByLabelText("Deflection fraction"));
});

test("the last node is the initial focus and absent data retains its source without a vector",async()=>{
  const view=fixture(new Map([["n1",{x:0,y:0,z:0}],["n2",{x:1,y:0,z:0}],["n3",{x:2,y:0,z:0}]]),
    [{kind:"support",id:"fixed",nodes:{node:"n1"}}]);
  const source=readings(view,{n1:[0,0,0],n2:[0,1,0],n3:[0,null,0]},[]);
  await open(testHost(source).host);
  await show();
  assert.equal((screen.getByLabelText("Drawing node") as HTMLSelectElement).value,"n3");
  assert.equal(screen.getByText("n3-y").closest("li")!.textContent!.split("n3 ·")[0],"nodal_displacement_y · Unavailable");
  assert.ok(screen.getByText("Force has no complete signed vector · Moment has no complete signed vector"));
  assert.equal(screen.queryAllByRole("button",{name:"Fit load arrows"}).length,0);
  assert.ok(screen.getByRole("button",{name:"Larger magnification factor"}).matches(":disabled"));
  assert.ok(screen.getByRole("button",{name:"Smaller magnification factor"}).matches(":disabled"));
  enter("Drawing node","n2");
  assert.equal(screen.getByLabelText("3D UY").textContent,"1 mm");
});

test("the drawing identifies an unnamed preview by its job ID", async () => {
  const {host} = testHost();
  render(<Viewport revision={4} host={host} previews={[{revision:4,solve:"preview-1",name:""}]}
    onSelect={()=>{}}/>);
  await screen.findByRole("button",{name:"Draw"});
  await show();
  const picker = screen.getByLabelText("Drawing solve") as HTMLSelectElement;
  assert.equal(picker.selectedOptions[0].label, "Revision 4 · preview-1");
});

test("pending preview selection states its revision and cannot accept drawing input",async()=>{
  const {host}=testHost();
  let deliver!:(model:unknown)=>void;
  const pending=new Promise<unknown>(resolve=>{deliver=resolve;});
  const openHost={...host,async send(name:string,raw:string,expected:{model:number}){
    if(name==="read_solved_view") return pending;
    return host.send(name,raw,expected);
  }};
  render(<Viewport revision={4} host={openHost} previews={[
    {revision:4,solve:"preview-1",name:"Solve 2"}, {revision:2,solve:"earlier",name:"Solve 1"}]}
    onSelect={()=>{}}/>);
  await screen.findByRole("button",{name:"Draw"});
  press("Show results on model");
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Loading");
  assert.ok(screen.getByRole("button",{name:"Draw"}).matches(":disabled"));
  const options=(screen.getByLabelText("Drawing solve") as HTMLSelectElement).options;
  assert.deepEqual(Array.from(options,o=>[o.value,o.textContent]),[
    ["preview-1","Revision 4 · Solve 2"],["earlier","Revision 2 · Solve 1"],
  ]);
  await act(async()=>deliver(readings().view));
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision");
  enter("Deflection fraction","0");
  assert.ok(screen.getByText("load_case:tip-load · ×0"));
  press("Return to model");
  await show();
  assert.equal((screen.getByLabelText("Deflection fraction") as HTMLInputElement).value,"24");
});

test("signed colours put negative displacement below the fixed end without another solve",async()=>{
  const {host,calls}=testHost(readings());
  await open(host);
  await show();
  enter("Colour by","global_nodal_displacement_z");
  const before=calls.length;
  const scale=screen.getByLabelText("Colour scale") as HTMLSelectElement;
  assert.equal(scale.value,"absolute");
  assert.equal(screen.getByLabelText("Colour peak at").textContent,"b");
  enter("Colour scale","maximum");
  assert.equal(screen.getByLabelText("Colour minimum").textContent,"-0.1 mm");
  assert.equal(screen.getByLabelText("Colour maximum").textContent,"0 mm");
  assert.equal(screen.getByLabelText("Colour minimum at").textContent,"b");
  assert.equal(screen.getByLabelText("Colour maximum at").textContent,"a");
  assert.equal(screen.getByLabelText("3D UZ").textContent,"-0.1 mm");
  assert.ok(document.querySelector(".drawing-key .colour-scale:not(.uniform)"));
  assert.ok(screen.getByText("Signed values"));
  enter("Colour by","global_nodal_displacement_y");
  assert.equal(screen.getByLabelText("Colour minimum at").textContent,"a");
  assert.equal(screen.getByLabelText("Colour maximum at").textContent,"b");
  assert.equal(screen.getByLabelText("Colour maximum").textContent,"0.4 mm");
  enter("Colour scale","absolute");
  assert.ok(screen.queryByLabelText("Colour maximum")===null);
  assert.ok(screen.getByText("|0.4 mm|"));
  assert.equal(calls.length,before);
});

test("an unsigned result has no signed range and a rejected member array has no station control",async()=>{
  const source=readings();
  const arrays=new Map(source.arrays);
  const kind="element_local_bending_moment_z";
  const data=array("member",[reading("row",kind,"ab",10,"N*m")],"Moment scale");
  arrays.set(kind,{...data,combine:"magnitude"});
  const bad="element_local_bending_moment_y";
  arrays.set(bad,array("member",[reading("unknown",bad,"absent",2,"N*m")]));
  await open(testHost({...source,arrays}).host);
  await show();
  enter("Colour scale","maximum");
  enter("Colour by",kind);
  await screen.findByText("Moment scale · load_case:tip-load");
  assert.ok(screen.queryByLabelText("Colour scale")===null);
  assert.ok(screen.getByLabelText("Show stations"));
  assert.ok(screen.getByText("|10 N*m|"));
  enter("Colour by",bad);
  await screen.findByText("Unknown drawing position for unknown");
  assert.ok(screen.queryByLabelText("Show stations")===null);
  assert.ok(screen.queryByLabelText("Colour scale")===null);
});

test("member extremes name the signed row, keep uniform colours flat and restore the station choice",async()=>{
  const source=readings();
  const arrays=new Map(source.arrays);
  const kind="element_local_bending_moment_y";
  arrays.set(kind,array("member",[reading("negative",kind,"ab",-11,"N*m"),
    reading("positive",kind,"ab",2,"N*m")],"Bending moment Y"));
  const {host,calls}=testHost({...source,arrays});
  await open(host);
  await show();
  enter("Colour by",kind);
  await screen.findByText("Bending moment Y · load_case:tip-load");
  const before=calls.length;
  fireEvent.click(screen.getByLabelText("Show stations"));
  const select=screen.getByLabelText("Colour scale") as HTMLSelectElement;
  assert.deepEqual(Array.from(select.options,o=>o.text),["Absolute values","Highest per member","Lowest per member"]);
  for(const [scale,value,id] of [["maximum","2 N*m","positive"],["minimum","-11 N*m","negative"]]) {
    enter("Colour scale",scale);
    assert.ok(screen.queryByLabelText("Show stations")===null);
    assert.equal(screen.getByLabelText("Colour minimum").textContent,value);
    assert.equal(screen.getByLabelText("Colour maximum").textContent,value);
    assert.ok(document.querySelector(".colour-scale.uniform"));
    assert.equal(screen.getAllByText(id,{selector:"code"}).length,1);
  }
  enter("Colour scale","absolute");
  assert.ok((screen.getByLabelText("Show stations") as HTMLInputElement).checked);
  assert.ok(screen.getByText("|-11 N*m|"));
  assert.equal(calls.length,before);
});
