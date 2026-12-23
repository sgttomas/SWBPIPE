import { test } from "node:test";
import assert from "node:assert/strict";
import { openSession } from "../../session.js";
import { service } from "../../test/session.js";
import { apply, inventory, type Inventory } from "./entry.js";

const view = {revision: 82, state: "bound", geometry: {revision: 82,
  points: ["alpha", "tip"].map(id => ({id, metres: [0, 1, 2]})), connections: []}};
const document = {records: [
  {kind:"node", id:"alpha"}, {kind:"node", id:"tip"},
  {kind:"case", id:"tug", fields:{loads:{entered:{value:["a","b"]}}}},
  {kind:"case", id:"empty", fields:{loads:{offered:[]}}},
]};
const model: Inventory = {revision:82, position:4, nodes:["alpha","tip"], loadKinds:new Map(),
  cases:[{id:"tug",loads:["a","b"],points:[]},{id:"empty",loads:undefined,points:[]}]};
const create = (record:unknown) => ({...service("new"), operation:{action:"create", record}});
const commands = {
  define: create("case"), put: create({default:"point_load"}),
  change: {...service("change"), operation:{action:"assign",record:"case"}},
  unrelated: create("node"), optional: create({default:"other",alternatives:["point_load"]}),
};
const entry: Record<string,string> = {"Case ID": "c", Category:'Field "A"', "Initial loads":"Start empty",
  "Pressure regions":"No pressure regions"};
const load: Record<string,string> = {"Load ID":"M", "Load case":"tug", "Target node":"tip", Action:"Moment", Axes:"Model",
  X:"-1.1", "X unit":"kN*m", Y:"0", "Y unit":"N*m", Z:"2", "Z unit":"lbf*ft"};
const fields = (data: Record<string,string>) => (name: string) => data[name] ?? "";

async function fixture(list: object=commands) {
  const calls: {name:string; source:string}[]=[];
  const session = await openSession(async (name,bytes) => {
    if (name==="read_capabilities") return {read_model:service("read"), ...list};
    calls.push({name, source:new TextDecoder().decode(bytes)});
    if (name==="read_model") return {...view, document};
    return {};
  }, async () => () => {});
  calls.length=0;
  return {session,calls};
}

test("read the current cases and geometry without retaining the model or accepting an older revision",async()=>{
  const {session,calls}=await fixture();
  assert.deepEqual(await inventory(session,view),model);
  assert.deepEqual(calls.map(call=>[call.name, JSON.parse(call.source).expected]), [["read_model",{model:82}]]);
  for(const change of [{state:"wrong"},{revision:83}]) {
    await assert.rejects(inventory(session,{...view, ...change}),/model changed/);
  }
});

test("only an unambiguous modifier for this nodal component can receive a correction",async()=>{
  const entered=(value: unknown)=>({entered:{value,source:{pending:false}}});
  const field = {node:entered("tip"),axes:entered("model"),force_z:entered({value:0,unit:"N"})};
  const point=(id:string,fields:object,kind="point_load")=>({id,kind,fields});
  const rows=[
    point("valid",field),
    point("station",{...field,element:entered("span")}),
    point("distance",{...field,distance:entered({value:1,unit:"m"})}),
    ...["x","y","z"].map(axis=>point("offset-"+axis,{...field,["eccentricity_"+axis]:entered({value:1,unit:"mm"})})),
    point("not-node",{...field,node:entered(2)}),
    point("no-node",{...field,node:undefined}),
    point("offered-node",{...field,node:{offered:["tip"]}}),
    point("local",{...field,axes:entered("local")}),
    point("no-frame",{...field,axes:undefined}),
    point("offered-axis",{...field,axes:{offered:["model"]}}),
    point("not-entered",{...field,force_z:{offered:[{value:5,unit:"N"}]}}),
    point("other",field,"occasional_load"),
  ];
  const group=point("day",{loads:entered(rows.map(row=>row.id))},"case");
  const valid={action:"modify",default_record:"point_load",records:{point_load:["force_z"]}};
  const list = {
    wrongAction:{...valid,action:"assign"},wrongDefault:{...valid,default_record:"case"},
    noRecords:{...valid,records:undefined},noPoint:{...valid,records:{}},
    wrongAxis:{...valid,records:{point_load:["force_y"]}},
  };
  const offers = Object.fromEntries(Object.entries(list).map(([name,operation])=>[name,{...service(name),operation}]));
  const session=await openSession(async name=>{
    if (name==="read_capabilities") return {...offers,read_model:service("Read")};
    if (name==="read_model") return {...view,document:{records:[...rows,group]}};
    throw Error("Unexpected write");
  },async()=>()=>{});
  const model=await inventory(session,view);
  const points=model.cases[0].points;
  assert.deepEqual(points.map(row=>row.id),["valid"]);
  const [reading]=points[0].readings;
  assert.deepEqual(reading,{load:"valid",key:"force_z",label:"valid · Force Z",shown:"0 N",
    choices:["N","kN","lbf"],pending:false,command:undefined});
  await assert.rejects(apply(session,model,false,fields({}),reading),{message:"This component is read only."});
  const item={...reading,command:"wrongAction"};
  const edit=(value:string,unit:string)=>apply(session,model,false,fields({"New value":value,"New unit":unit}),item);
  await assert.rejects(edit("12","N*m"),{message:"Choose a unit for valid · Force Z."});
  await assert.rejects(edit("","N"),{message:"Complete New value."});
  await assert.rejects(edit("12",""),{message:"Complete New unit."});
  await assert.rejects(edit("5+3","N"),{message:"Enter a number for valid · Force Z."});
});

test("one advertised command per entry, preserving the model, target and case identities and chosen units",async()=>{
  const {session,calls}=await fixture();
  await apply(session,model,false,fields(entry));
  await apply(session,model,true,fields(load));
  await apply(session,model,true,fields({...load,Action:"Force", X:"", "X unit":"",Y:"-555","Y unit":"lbf",Z:"20","Z unit":"N"}));
  assert.deepEqual(calls.map(item=>item.name),["define","put","put"]);
  for(const item of calls) assert.deepEqual(JSON.parse(item.source).expected,{model:82});
  assert.deepEqual(calls.map(item=>JSON.parse(item.source).arguments),[
    {position:4, target:"c",values:{category:'Field "A"',loads:[],pressure_regions:[]}},
    {position:4,target:"M",case:"tug",values:{node:"tip",axes:"model",moment_x:{value:-1.1,unit:"kN*m"},
      moment_y:{value:0,unit:"N*m"},moment_z:{value:2,unit:"lbf*ft"}}},
    {position:4,target:"M",case:"tug",values:{node:"tip",axes:"model",force_y:{value:-555,unit:"lbf"},force_z:{value:20,unit:"N"}}},
  ]);
  for (const list of [{}, {invalid:create(undefined)}, {...commands, and:create("case")},
    {private:{...commands.define,layers:["assistant"]}}]){
    const trial=await fixture(list);
    await assert.rejects(apply(trial.session,model,false,fields(entry)),
      {message:"A unique creation command is unavailable for case."});
    assert.deepEqual(trial.calls,[]);
  }
});

test("typed decimal digits reach the native parser intact with only the needed JSON syntax", async()=>{
  const {session,calls}=await fixture();
  for(const [text, token] of [["+1","1"],["-0","-0"],["0.50","0.50"],["0001.","1"],["-.50e+05","-0.50e+05"],
      ["  1E-320  ","1E-320"],["9007199254740993","9007199254740993"],["1.0000000000000000222","1.0000000000000000222"]]){
    await apply(session,model,true,fields({...load, X:text}));
    assert.ok(calls.at(-1)!.source.includes('"moment_x":{"value":'+token+',"unit":"kN*m"}'),text);
  }
  const before=calls.length;
  for (const X of ["1,2", "NaN","+",".","e3","∞","1e","1 2","3.4.5",'0,"unit":"N"}']){
    await assert.rejects(apply(session,model,true,fields({...load,X})), {message:"Enter a number for X."});
  }
  assert.equal(calls.length,before);
});

test("untouched or inconsistent input cannot enter a value, load or pressure declaration",async()=>{
  const {session,calls}=await fixture();
  for(const [data,isLoad] of [[entry,false],[load,true]] as const){
    for(const name of Object.keys(data)){
      const result=apply(session,model,isLoad,fields({...data,[name]:""}));
      if(name==="Initial loads") await assert.rejects(result,/Choose the initial loads/);
      else if(name==="Pressure regions") await assert.rejects(result,/State whether there are pressure regions/);
      else if(name[0]==="X" || name[0]==="Y" || name[0]==="Z") {
        await assert.rejects(result,{message:"Enter both the value and unit for "+name[0]+"."});
      } else await assert.rejects(result,{message:"Complete "+name+"."});
    }
  }
  await assert.rejects(apply(session,model,false,fields({...entry,"Case ID":"  "})), /Complete Case ID/);
  for (const name of ["Initial loads","Pressure regions"]) {
    await assert.rejects(apply(session,model,false,fields({...entry,[name]:"omitted"})));
  }
  await assert.rejects(apply(session,model,true,fields({...load,Action:"Not an action"})),/Choose a force or moment/);
  await assert.rejects(apply(session,model,true,fields({...load,"Z unit":"N"})),{message:"Choose a moment unit for Z."});
  const none={...load,X:"",Y:"",Z:"","X unit":"","Y unit":"","Z unit":""};
  await assert.rejects(apply(session,model,true,fields(none)),/at least one component/);
  assert.deepEqual(calls,[]);
});
