import {test,enter,open,press} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import {act,screen,waitFor} from "@testing-library/react";
import {cantilever,readings,record,testHost} from "./fixture.test.js";

test("starting a second draft is unavailable while the native session is deciding the first change",async()=>{
  const {host}=testHost();
  let resolve!:(response:{model:number})=>void;
  const applied=new Promise<{model:number}>(finish=>{resolve=finish;});
  let count=0;
  await open({...host,async send(name,raw,expected){
    if (name!=="apply_changes") return host.send(name,raw,expected);
    count++;
    return applied;
  }});
  press("Draw");
  enter("Draw kind","guide");
  enter("Draw Support ID","retained");
  enter("Draw Start node","a");
  enter("Draw Restraints","UX");
  press("Place support");
  const draw=screen.getByRole("button",{name:"Draw"});
  press("Draw");
  assert.equal((screen.queryByLabelText("Draw Support ID") as HTMLInputElement|null)?.value,"retained");
  assert.ok(draw.matches(":disabled"));
  assert.equal(count,1);
  await act(async()=>resolve({model:5}));
  assert.ok(!screen.queryByRole("form"));
  assert.ok(!draw.matches(":disabled"));
});

test("the form exposes routing constraints and only the properties of the chosen element",async()=>{
  const {host,calls}=testHost();
  await open(host);
  press("Draw");
  const planes=screen.getByLabelText("Drawing plane") as HTMLSelectElement;
  assert.deepEqual(Array.from(planes.options,o=>o.value),["XY","XZ","YZ"]);
  enter("Drawing plane","YZ");
  enter("Drawing axis","Z");
  assert.equal((screen.getByLabelText("Drawing axis") as HTMLSelectElement).value,"Z");
  enter("Drawing plane","XY");
  assert.equal((screen.getByLabelText("Drawing axis") as HTMLSelectElement).value,"Free");
  enter("Draw kind","tee");
  enter("Draw Branch node","b");
  assert.equal((screen.getByLabelText("Draw Branch node") as HTMLSelectElement).value,"b");
  enter("Draw kind","valve");
  assert.ok(!screen.queryByLabelText("Draw Branch node"));
  enter("Draw Use pipe section","false");
  enter("Draw Component weight","50 N");
  enter("Draw kind","expansion_joint");
  assert.ok(!screen.queryByLabelText("Draw Component weight"));
  enter("Draw Element ID","joint");
  enter("Draw Replaced span ID","span");
  enter("Draw Start node","a");
  enter("Draw End node","b");
  enter("Draw Local Y","0 1 0");
  enter("Draw Includes pressure dependent tangent","false");
  enter("Draw Motion basis","symmetric_midpoint_small_rotation_v1");
  enter("Draw Work tx tx","30 N*m");
  press("Draw element");
  await waitFor(()=>assert.ok(!screen.queryByRole("form")));
  const [run,joint]=calls.at(-1)!.args.changes as {id:string;arguments:{values:Record<string,unknown>}}[];
  assert.equal(run.id,"span");
  assert.equal(joint.id,"joint");
  assert.equal(joint.arguments.values.replaces_span,"span");
  assert.equal(joint.arguments.values.includes_pressure_dependent_tangent,false);
  assert.equal(joint.arguments.values.motion_basis,"symmetric_midpoint_small_rotation_v1");
  assert.deepEqual(joint.arguments.values.work_tx_tx,{value:30,unit:"N*m"});
  assert.ok(!("component_weight" in joint.arguments.values));
});

test("the two absolute point forms pass their exact IDs, coordinates, units and property choices to the session",async()=>{
  const view=cantilever([record("material","test-metal"),record("material","x"),record("section","test-section")]);
  const {host,calls}=testHost(readings(view));
  await open(host,false);
  press("Draw");
  const input=(name:string)=>screen.getByLabelText("Draw "+name) as HTMLInputElement;
  const choices=(name:string)=>[...(screen.getByLabelText("Draw "+name) as HTMLSelectElement).options];
  const pick=(name:string)=>screen.getByRole("button",{name:"Pick "+name}).getAttribute("aria-pressed");
  assert.equal(pick("start"),"true");
  assert.equal(pick("end"),"false");
  assert.equal(input("Local Y").placeholder,"x y z");
  assert.deepEqual(choices("Material").map(o=>o.textContent),["Choose…","test-metal","x"]);
  assert.equal(input("Material").value,"");
  assert.deepEqual(choices("Section").map(o=>o.value),["","test-section"]);
  enter("Draw Start node","a");
  assert.equal(pick("end"),"true");
  assert.ok(!screen.queryByLabelText("Draw Start ID"));
  assert.ok(screen.queryByLabelText("Draw End ID"));
  press("Pick start");
  enter("Draw Start node","");
  assert.equal(pick("start"),"true");
  for (const [label,id,x,y,z,unit] of [
    ["Start","base","-1.1","2.2","-3.3","in"], ["End","tip","4.4","-5.5","6.6","mm"],
  ]) {
    assert.equal(choices(label+" node")[0].textContent,"New point");
    assert.deepEqual(choices(label+" unit").map(o=>o.value),["","m","mm","in","ft"]);
    for(const [suffix,value] of [["ID",id],["X",x],["Y",y],["Z",z],["unit",unit]]) {
      assert.equal(input(label+" "+suffix).value,"");
      enter("Draw "+label+" "+suffix,value);
    }
  }
  enter("Draw Material","test-metal");
  enter("Draw Section","test-section");
  enter("Draw Local Y","0 1 0");
  enter("Draw Element ID","new");
  press("Draw element");
  await waitFor(()=>assert.ok(!screen.queryByRole("form")));
  const edits=calls.at(-1)!.args.changes as {id:string;arguments:{values:Record<string,unknown>}}[];
  assert.deepEqual(edits.map(e=>e.id),["base","tip","new"]);
  const [start,end,member]=edits.map(e=>e.arguments.values);
  assert.deepEqual(start,{x:{value:-1.1,unit:"in"},y:{value:2.2,unit:"in"},z:{value:-3.3,unit:"in"}});
  assert.deepEqual(end,{x:{value:4.4,unit:"mm"},y:{value:-5.5,unit:"mm"},z:{value:6.6,unit:"mm"}});
  assert.deepEqual([member.from_node,member.to_node,member.material,member.section],["base","tip","test-metal","test-section"]);
});

test("branch and component choices have the appropriate labels, units and Boolean values",async()=>{
  const {host,calls}=testHost();
  await open(host,false);
  press("Draw");
  enter("Draw kind","branch");
  const branch=screen.getByLabelText("Draw Branch node") as HTMLSelectElement;
  assert.deepEqual(Array.from(branch.options,option=>option.value),["","a","b"]);
  assert.equal((screen.getByLabelText("Draw Run size") as HTMLInputElement).placeholder,"value unit");
  assert.equal((screen.getByLabelText("Draw Geometry source") as HTMLInputElement).placeholder,"");
  for (const [kind,use] of [["valve","true"],["flange","false"]]) {
    enter("Draw kind",kind);
    const options=screen.getByLabelText("Draw Use pipe section") as HTMLSelectElement;
    assert.deepEqual(Array.from(options.options,o=>o.value),["","true","false"]);
    enter("Draw Use pipe section",use);
    enter("Draw Element ID",kind+"-one");
    enter("Draw Start node","a");
    enter("Draw End node","b");
    press("Draw element");
    await waitFor(()=>assert.ok(!screen.queryByRole("form")));
    const edits=calls.at(-1)!.args.changes as {arguments:{values:Record<string,unknown>}}[];
    assert.equal(edits[0].arguments.values.use_pipe_section,use==="true");
    press("Draw");
  }
  enter("Draw kind","anchor");
  const axes=screen.getByLabelText("Draw Restraints") as HTMLInputElement;
  assert.equal(axes.placeholder,"UX UY UZ RX RY RZ");
  assert.ok(!screen.queryByLabelText("Draw End node"));
  enter("Draw Restraints","UX");
  enter("Draw Start node","b");
  assert.equal(screen.getByRole("button",{name:"Pick start"}).getAttribute("aria-pressed"),"true");
  enter("Drawing axis","X");
  press("Cancel drawing");
  press("Draw");
  assert.equal((screen.getByLabelText("Drawing axis") as HTMLSelectElement).value,"Free");
});
