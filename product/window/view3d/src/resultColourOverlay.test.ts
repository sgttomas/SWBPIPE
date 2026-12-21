import assert from "node:assert/strict";
import { testWithPalette as test } from "./renderer.test.js";
import { array,cantilever,fixture,reading } from "./fixture.test.js";
import { geometry,entityKey } from "./geometry.js";
import { buildResultColourOverlay, colourTable,quantities } from "./resultColourOverlay.js";
import { resultScaleHex,resultNoValueHex } from "./viewportPalette.js";

const model=geometry(cantilever());

test("signed nodal ranges keep unequal negative values, zero and missing data apart",()=>{
  const ids=["a","b","c","d","e"];
  const index=geometry(fixture(new Map(ids.map((id,x)=>[id,{x,y:0,z:0}])),[]));
  const kind="global_nodal_displacement_y";
  const rows=[-6,2,-4,0,null].map((n,i)=>reading(ids[i],kind,ids[i],n,"mm"));
  const data=array("node",rows);
  const before=structuredClone(data);
  const signed=buildResultColourOverlay(index,data,"member","maximum");
  assert.equal(signed.lowest!.shown,"-6 mm");
  assert.equal(signed.highest!.shown,"2 mm");
  const fromMemberMinimum=buildResultColourOverlay(index,data,"member","minimum");
  assert.deepEqual(fromMemberMinimum,signed);
  const empty=buildResultColourOverlay(index,array("node",[]),"member","maximum");
  assert.equal(empty.state,"unavailable");
  assert.equal(empty.lowest,undefined);
  assert.equal(empty.maximum,null);
  const table=colourTable(signed);
  for (const [i,position] of [0,1,.25,.75,null].entries()) {
    const key=entityKey({type:"node",id:ids[i]});
    for (const theme of ["light","dark"] as const) {
      assert.equal(table.get(key)![theme],position===null ? resultNoValueHex(theme) : resultScaleHex(theme,position));
    }
  }
  assert.deepEqual(data,before);
});

test("signed member ranges select actual source rows at each member and keep the absolute contours separate",()=>{
  const index=geometry(fixture(new Map(["a","b","c"].map((id,x)=>[id,{x,y:0,z:0}])),[
    {id:"ab",kind:"pipe",nodes:{from_node:"a",to_node:"b"}},
    {id:"bc",kind:"pipe",nodes:{from_node:"b",to_node:"c"}},
  ]));
  const moment=(id:string,place:string,n:number|null)=>reading(id,"element_local_bending_moment_y",place,n,"N*m");
  const rows=[moment("low","ab",-55),moment("high","ab",9),moment("tied","ab",9),
    moment("gap","bc",null),moment("negative","bc",-1),moment("other","bc",-14)];
  const data=array("member",rows);
  const greatest=buildResultColourOverlay(index,data,"station","maximum");
  assert.equal(greatest.scale,"maximum");
  assert.equal(greatest.resolution,"member");
  assert.equal(greatest.lowest?.row.id,"negative");
  assert.equal(greatest.highest?.row.id,"high");
  assert.deepEqual(greatest.members.get("ab"),{value:9,position:1,rowId:"high",stations:[]});
  assert.deepEqual(greatest.members.get("bc"),{value:-1,position:0,rowId:"negative",stations:[]});
  const least=buildResultColourOverlay(index,data,"member","minimum");
  assert.equal(least.lowest?.row.id,"low");
  assert.equal(least.highest?.row.id,"other");
  assert.deepEqual(least.members.get("ab"),{value:-55,position:0,rowId:"low",stations:[]});
  assert.deepEqual(least.members.get("bc"),{value:-14,position:1,rowId:"other",stations:[]});
  const absolute=buildResultColourOverlay(index,data,"member");
  assert.equal(absolute.members.get("ab")?.value,55);
  assert.equal(absolute.members.get("bc")?.value,14);
  assert.equal(buildResultColourOverlay(index,{...data,combine:"magnitude"},"member","maximum").scale,"absolute");
});

test("signed colour positions cover constant values and the full finite range",()=>{
  const span=(a:number,b:number)=>buildResultColourOverlay(model,
    array("node",[reading("1","y","a",a,"mm"),reading("2","y","b",b,"mm")]),"member","maximum");
  const flat=span(-4,-4);
  assert.equal(flat.highest?.row.id,"1");
  assert.equal(flat.lowest?.row.id,"1");
  assert.equal(flat.members.get("b")?.position,0);
  for (const result of [span(-Number.MAX_VALUE,Number.MAX_VALUE),span(Number.MIN_VALUE,2*Number.MIN_VALUE)]) {
    assert.equal(result.members.get("a")?.position,0);
    assert.equal(result.members.get("b")?.position,1);
  }
});

test("each listed node and member quantity colours exactly its own places from the selected rows",()=>{
  for (const [kind,label] of quantities) {
    const node=kind.startsWith("global_nodal_");
    const unit=kind.includes("displacement")?"mm":kind.includes("rotation")?"rad":
      kind.includes("stress")?"MPa":kind.includes("moment")?"N*m":"N";
    const rows=[reading("low",kind,node?"a":"ab",1,unit),reading("negative",kind,node?"b":"ab",-4,unit)];
    const input=array(node?"node":"member",rows,label);
    const before=structuredClone(input);
    const output=buildResultColourOverlay(model,input,"member");
    assert.equal(output.highest!.shown,"-4 "+unit);
    assert.equal(output.label,label);
    assert.equal(output.unit,unit);
    const colours=colourTable(output);
    assert.equal(colours.size,node?2:1);
    const key=entityKey(node ? {type:"node",id:"b"} : {type:"pipe",id:"ab"});
    for (const theme of ["light","dark"] as const) {
      assert.equal(colours.get(key)?.[theme],resultScaleHex(theme,1));
      if (node) assert.equal(colours.get(entityKey({type:"node",id:"a"}))![theme],resultScaleHex(theme,.25));
    }
    assert.deepEqual(input,before);
  }
});

test("unavailable locations have no magnitude, and a real zero is still coloured",()=>{
  const rows=[reading("first","global_nodal_displacement_x","a",0,"mm"),
    reading("second","global_nodal_displacement_x","b",null,"mm")];
  const output=buildResultColourOverlay(model,array("node",rows),"member");
  assert.equal(output.maximum,0);
  const table=colourTable(output);
  assert.equal(table.get(entityKey({type:"node",id:"a"}))?.light,resultScaleHex("light",0));
  assert.equal(table.get(entityKey({type:"node",id:"b"}))?.light,resultNoValueHex("light"));
  assert.equal(buildResultColourOverlay(model,array("node",[]),"member").state,"unavailable");
  assert.throws(()=>buildResultColourOverlay(model,array("node",[rows[0],rows[0]]),"member"),/Ambiguous/);
  assert.throws(()=>buildResultColourOverlay(model,array("node",[rows[0],reading("second","kind","b",2,"in")]),"member"),/common unit/);
  assert.throws(()=>buildResultColourOverlay(model,array("member",rows),"member"),/Unknown drawing/);
});

test("opposing, ambiguous and unsigned stations never invent an interpolated sign",()=>{
  const kind="element_local_axial_force";
  function at(id:string,value:number,location:string,sign_convention="j-side section action") {
    return reading(id,kind,"ab",value,"N",{location,sign_convention,basis:"case",component:"Fx",coordinate_system:"local"});
  }
  const rows=[at("start",12,"end_i"),at("near",7,"quarter_1"),at("also-near",-4,"quarter_1"),
    at("unknown",9,"midspan","unstated"),at("zero",0,"quarter_3"),at("end",-8,"end_j")];
  const data=array("member",rows);
  const signed=buildResultColourOverlay(model,data,"station");
  assert.deepEqual(signed.members.get("ab")?.stations.map(s=>s.sign),[1,null,null,0,-1]);
  assert.equal(signed.signGapIntervalCount,3);
  const unsigned=buildResultColourOverlay(model,{...data,combine:"magnitude"},"station");
  assert.equal(unsigned.signGapIntervalCount,0);
  assert.ok(unsigned.members.get("ab")?.stations.every(s=>!s.signed && s.sign===null));
  assert.throws(()=>buildResultColourOverlay(model,{...data,place:"support"},"member"),/node or member/);
  const fitting=geometry({...cantilever(),geometry:{...cantilever().geometry,
    connections:[{kind:"flange",id:"ab",nodes:{from_node:"a",to_node:"b"}}]}});
  assert.equal(buildResultColourOverlay(fitting,data,"member").members.get("ab")?.value,12);
});

test("a row without a station keeps its member maximum but cannot supply a position",()=>{
  for(const metadata of [undefined,{component:"Axial",location:"governing",basis:"case",
    coordinate_system:"local",sign_convention:"j-side section action"}]) {
    const value=reading("peak","element_local_axial_force","ab",-33,"N",metadata);
    const result=buildResultColourOverlay(model,array("member",[value]),"station");
    assert.equal(result.members.get("ab")?.value,33);
    assert.deepEqual(result.members.get("ab")?.stations,[]);
  }
});

test("colour choices retain each user-facing quantity and its native array key",()=>{
  assert.deepEqual(Object.fromEntries(quantities.map(([key,label])=>[label,key])),{
    "Displacement X":"global_nodal_displacement_x", "Displacement Y":"global_nodal_displacement_y",
    "Displacement Z":"global_nodal_displacement_z", "Rotation X":"global_nodal_rotation_x",
    "Rotation Y":"global_nodal_rotation_y","Rotation Z":"global_nodal_rotation_z",
    "Axial force":"element_local_axial_force","Shear force Y":"element_local_shear_force_y",
    "Shear force Z":"element_local_shear_force_z","Bending moment Y":"element_local_bending_moment_y",
    "Bending moment Z":"element_local_bending_moment_z","Torsional moment":"element_local_torsional_moment",
    "Extreme normal stress":"element_local_normal_stress_extreme","Axial stress":"element_local_axial_normal_stress",
    "Bending stress Y":"element_local_bending_normal_stress_y","Bending stress Z":"element_local_bending_normal_stress_z",
    "Torsional shear stress":"element_local_torsional_shear_stress",
  });
  assert.equal(quantities.length,17);
});

test("station labels are ordered along the run, with stable governing row identity at tied magnitudes",()=>{
  const kind="element_local_axial_force";
  function point(id:string,value:number|null,location:string) {
    return reading(id,kind,"ab",value,"N",{location,coordinate_system:"local",component:"Fx",
      basis:"case",sign_convention:"positive value follows the j-side section action"});
  }
  const input=array("member",[point("end",-9,"end_j"),point("start",1,"end_i"),
    point("other",9,"end_j"),point("unavailable",null,"midspan")]);
  const output=buildResultColourOverlay(model,input,"station");
  const member=output.members.get("ab")!;
  assert.equal(member.rowId,"end");
  assert.deepEqual(member.stations.map(s=>[s.fraction,s.value,s.sign,s.rowId,s.rowIds]),[
    [0,1,1,"start",["start"]],[.5,null,0,null,["unavailable"]],[1,9,null,"end",["end","other"]],
  ]);
  assert.equal(buildResultColourOverlay(model,input,"member").members.get("ab")!.stations.length,0);
  const first=reading("one",kind,"a",0,"N"),last=reading("two",kind,"b",0,"N");
  const nodal=buildResultColourOverlay(model,array("node",[first,last]),"station");
  assert.equal(nodal.lowest?.row.id,"one");
  assert.equal(nodal.highest?.row.id,"one");
  assert.equal(nodal.resolution,"member");
  const high=reading("high",kind,"a",27,"N");
  assert.equal(buildResultColourOverlay(model,array("node",[high,last]),"member").lowest?.row.id,"two");
  assert.equal(buildResultColourOverlay(model,array("member",[]),"station").unit,"");
  assert.throws(()=>buildResultColourOverlay(model,array("node",[first,first]),"member"),
    {message:"Ambiguous nodal colour at a"});
  assert.throws(()=>buildResultColourOverlay(model,array("member",[first]),"member"),
    {message:"Unknown drawing position for one"});
});
