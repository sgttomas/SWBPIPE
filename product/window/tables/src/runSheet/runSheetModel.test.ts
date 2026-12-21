import {test} from "node:test";
import assert from "node:assert/strict";
import {buildRunSheetBatch,commitRow} from "./runSheetBatch.js";
import {convertLengths, display, endpoint, isQuantity, nodePosition, number, parseNumber, quantity} from "./runSheetModel.js";
import {model,node,properties,proposed,q,trial} from "./test/trial.js";

test("the typed increments pass through native conversion, followed by one addition to the stored position",async()=>{
  const data=model([...properties,node("up"),node("other")],32);
  const {host,calls}=trial(data);
  for (const [unit,typed,m] of [["in","5000",127],["ft","1250",381],["mm","127000",127]] as const) {
    const input={...proposed,from:"other",dx:typed,dy:"-1",dz:"2",dunit:unit};
    const result=await buildRunSheetBatch(host,data,input);
    assert.equal(result.changes.length,2);
    const end=result.changes[0].arguments;
    assert.equal(end.target,"tip");
    assert.deepEqual(end.values.x,q(m+1,"m"));
    assert.equal(result.changes[1].arguments.values.from_node,"other");
    const sent=calls.at(-1)!;
    assert.deepEqual(JSON.parse(sent.source),{items:["x","y","z"].map((id,i)=>({
      id,from_unit:unit,to_unit:"m",dimension_id:"length",value:[Number(typed),-1,2][i],
    }))});
    assert.equal(sent.revision,32);
  }
});

test("a nonzero offset cannot disappear during parsing, conversion or addition on just one axis",async()=>{
  const data=model(properties);
  const {host,calls}=trial(data);
  const enter=(startx:string,dx:string)=>commitRow(host,data,{...proposed,startx,dx,dy:"1000",dz:"500",dunit:"mm"},false);
  await assert.rejects(enter("0","-1e-400"),/Offset X/);
  await assert.rejects(enter("0","5e-324"),/x in metres/);
  await assert.rejects(enter("10","1e-30"),/Offset X/);
  assert.ok(!calls.some(call=>call.name==="apply_changes"));
  await enter("10","0.00e-400");
  assert.equal(calls.at(-1)!.name,"apply_changes");
});

test("a first row enters its start, end and pipe in one native edit",async()=>{
  const data=model(properties,7);
  const {host,calls}=trial(data);
  assert.deepEqual(await commitRow(host,data,proposed,false),{kind:"pipe",id:"segment"});
  assert.deepEqual(calls.map(c=>[c.name,c.revision]),[["convert_quantities",7],["convert_quantities",7],["apply_changes",7]]);
  assert.deepEqual(JSON.parse(calls.at(-1)!.source),{changes:[
    {id:"root",operation:"place",arguments:{target:"root",position:3,values:{x:q(0,"m"),y:q(0,"m"),z:q(0,"m")}}},
    {id:"tip",operation:"place",arguments:{target:"tip",position:4,values:{number:"10",x:q(2,"m"),y:q(0,"m"),z:q(0,"m")}}},
    {id:"segment",operation:"connect",arguments:{target:"segment",position:5,values:{
      from_node:"root",to_node:"tip",section:"S",material:"M",
      local_y_x:q(0,"1"),local_y_y:q(1,"1"),local_y_z:q(0,"1"),
    }}},
  ]});
});

test("the native conversion must return the requested sequence, dimension and three finite lengths",async()=>{
  const {host,services}=trial();
  const vector={x:1,y:2,z:3};
  const valid=["x","y","z"].map((id,i)=>({id,status:"converted",unit:"m",value:i+1}));
  services.set("convert_quantities",()=>({items:valid.slice(1)}));
  await assert.rejects(convertLengths(host,4,vector,"m"),{message:"Expected one converted length per requested axis."});
  for(const fault of [{id:"y"},{unit:"in"},{status:"unavailable"},{value:NaN}]){
    services.set("convert_quantities",()=>({items:[{...valid[0],...fault}, ...valid.slice(1)]}));
    await assert.rejects(convertLengths(host,4,vector,"m"),{message:"Cannot express x in metres."});
  }
});

test("coordinates, units, negative zero and refusal of unusable lengths",()=>{
  for(const [source,result] of [[".52",0.52],["-.7e+2",-70],["+2.",2],[" 1e-9 ",1e-9],["-0",-0]] as const) {
    assert.equal(parseNumber(source),result);
  }
  assert.equal(parseNumber(undefined),null);
  for(const invalid of ["","0xff","1 2","1.0.0","NaN","1e309"]) {
    assert.equal(parseNumber(invalid),null);
    assert.throws(()=>number(invalid,"distance"),{message:"Enter a finite number for distance."});
  }
  for(const raw of ["4","4 N extra"]) assert.throws(()=>quantity(raw,"weight"),{message:"Enter a value and unit for weight."});
  assert.deepEqual(quantity(" -5.25  ft ","length"),q(-5.25,"ft"));
  assert.equal(display(q(-0,"N")),"-0 N");
  assert.equal(isQuantity(["UX","UY"]),false);
  assert.equal(isQuantity(q(5,"N")),true);
  assert.equal(display(["UX","UY"]),"UX, UY");
  assert.equal(display(false),"false");
  assert.deepEqual(endpoint({x:1,y:2,z:3},{x:4,y:5,z:6}),{x:5,y:7,z:9});
  assert.throws(()=>endpoint({x:0,y:0,z:0},{x:0,y:0,z:0}),/distinct/);
  assert.throws(()=>endpoint({x:1e308,y:0,z:0},{x:1e308,y:0,z:0}),/numeric range/);
  const open=model([node("draft")]);
  assert.throws(()=>nodePosition(open,"absent"),{message:"Unknown start node absent"});
  for(const metres of [[null,1,2],[1,null,2],[1,2,null]]) {
    const incomplete={...open,geometry:{...open.geometry,points:[{id:"draft",metres}]}};
    assert.throws(()=>nodePosition(incomplete,"draft"),{message:"Complete all coordinates of draft."});
  }
});
