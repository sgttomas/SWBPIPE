import {assert,it,props,splitPartsModel,row,wire} from "../geometry-tools/trial.js";
import {buildBulkChangeBatch,planBulkChange,planBlockedReason,type BulkChangeRequest} from "./bulkChange.js";

const model = props([...splitPartsModel(),row("bend","corner",{radius:{value:12,unit:"in"}}),
  row("condition","hot",{name:"Operating"}),row("operating_values","hot-S",{element:"pipe:S",condition:"hot"})]);
const scope = (...ids:string[]) => ids.map(id => model.records.find(row => row.id === id)!);
const plan = (request:BulkChangeRequest,...ids:string[]) => planBulkChange(model.records,scope(...ids),request,model.offered);
const batch = (request:BulkChangeRequest,...ids:string[]) =>
  buildBulkChangeBatch(model,scope(...ids),request,new window.FormData());

it("assigns a shared section and skips unchanged rows",() => {
  assert.deepEqual(batch({kind:"section",sectionId:"other"},"pipe:S"),[
    {operation:"assign_section",arguments:{target:"pipe:S",section:"other"}},
  ]);
  assert.equal(plan({kind:"section",sectionId:"S"},"pipe:S").unchanged.length,1);
});
it("reassigns the material with set_field",() => {
  assert.deepEqual(batch({kind:"material",materialId:"alloy"},"pipe:H"),[
    {operation:"set_field",arguments:{target:"pipe:H",record:"pipe",values:{material:"alloy"}}},
  ]);
});
it("replaces support kind once with entered restraints, including supports reached by pipe and node",() => {
  const change:BulkChangeRequest = {kind:"support-kind",fromFamily:"guide",toFamily:"anchor",restraints:["UX","UY"]};
  assert.deepEqual(batch(change,"support:E","node:E","pipe:H"),[
    {operation:"update_support",arguments:{target:"support:E",record:"support",values:{family:"anchor",restraints:["UX","UY"]}}},
  ]);
  assert.deepEqual(batch({...change,restraints:"keep"},"pipe:H")[0].arguments.values,{family:"anchor"});
  assert.equal(plan({...change,fromFamily:"rest"},"support:E").notMatched.length,1);
  assert.throws(() => batch({...change,restraints:[]},"support:E"),/Tick the restraints/);
});
it("removes a support kind with delete_support",() => {
  assert.deepEqual(batch({kind:"support-remove",family:"guide"},"pipe:H"),[
    {operation:"delete_support",arguments:{target:"support:E"}},
  ]);
});
it("sets an unrealized bend radius with its entered unit",() => {
  const change:BulkChangeRequest = {kind:"bend-radius",value:"350",unit:"mm"};
  assert.deepEqual(wire(batch(change,"corner"))[0].arguments.values,{radius:{value:350,unit:"mm"}});
  assert.throws(() => batch({...change,unit:""},"corner"),/unit/);
});
it("adds a tag using the operation published for each record",() => {
  const changes = batch({kind:"tag",tag:"drain"},"pipe:S","support:E");
  assert.deepEqual(changes.map(item => item.operation),["set_field","rename_support"]);
  assert.deepEqual(changes[1].arguments,{target:"support:E",values:{tags:["drain"]}});
});
it("assigns and removes only the named condition",() => {
  const data = new window.FormData();
  data.set("assignment-0","hot-H");
  data.set("pressure","3.2");
  data.set("pressureUnit","bar");
  const changes = buildBulkChangeBatch(model,scope("pipe:S","pipe:H"),{kind:"condition-set",setId:"hot"},data);
  assert.deepEqual(wire(changes),[{operation:"assign_condition_set",arguments:{
    target:"hot-H",position:model.records.length,values:{condition:"hot",element:"pipe:H",pressure:{value:3.2,unit:"bar"}},
  }}]);
  assert.deepEqual(batch({kind:"condition-set",setId:"hot",clear:true},"pipe:S","pipe:H"),[
    {operation:"assign_condition_set",arguments:{target:"hot-S"}},
  ]);
});
it("refuses mixed scopes, unknown sections and missing materials with no partial change",() => {
  assert.throws(() => batch({kind:"section",sectionId:"other"},"pipe:S","node:B"),/refused/);
  assert.match(planBlockedReason(plan({kind:"section",sectionId:"M"},"pipe:S"))!,/section/);
  assert.throws(() => batch({kind:"material",materialId:"unknown"},"pipe:S"),/material/);
});

it("a rest needs an explicit sense and keeps restraints only when asked",() => {
  const request = {kind:"support-kind",fromFamily:"guide",toFamily:"rest",restraints:"keep"} as const;
  assert.throws(() => batch(request,"support:E"),/how the rest acts/);
  assert.deepEqual(batch({...request,sense:"negative"},"support:E")[0].arguments.values,
    {family:"rest",sense:"negative"});
});
