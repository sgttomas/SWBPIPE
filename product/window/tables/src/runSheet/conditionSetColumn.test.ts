import assert from "node:assert/strict";
import {test} from "node:test";
import {cell,columns,offers,reached} from "./runSheetLedger.js";
import {buildRunSheetBatch} from "./runSheetBatch.js";
import {row,pipe,node,fields,q,proposed,model,trial} from "./test/trial.js";

test("an entry carries the actual values of each condition independently from the row ending at the node", async()=>{
  const up=pipe("left","a","b"), down=pipe("right","b","c");
  const rows=[node("a"),node("b"),node("c"),up,down,row("condition","hot"),row("condition","cold"),
    row("operating_values","h",{condition:"hot",element:"left",temperature:q(24,"degC"),
      pressure:q(17,"bar"),contents_name:"water",contents_density:q(1001,"kg/m^3")}),
    row("operating_values","c1",{element:"left",condition:"cold",pressure:q(12,"psi")}),
    row("operating_values","h2",{condition:"hot",element:"right",temperature:q(59,"degC")})];
  const above=offers(rows,"b");
  assert.equal(cell({},above,"hot.temperature").text,"24 degC");
  assert.deepEqual(cell({},above,"cold.pressure"),{text:"12 psi",mark:"Carried from c1"});
  assert.deepEqual(cell({"cold.pressure":""},above,"cold.pressure"),{text:"",mark:"Cleared"});
  assert.deepEqual(cell({"hot.pressure":"17 bar"},above,"hot.pressure"),{text:"17 bar",mark:"Entered"});
  assert.deepEqual(cell({},above,"cold.contents_name"),{text:"",mark:""});
  const data=model(rows);
  const {changes}=await buildRunSheetBatch(trial().host,data,{...proposed,from:"b",
    "hot.temperature":"308 K","hot.pressure":"","hot.contents_name":"process water"});
  const [hot,cold]=changes.slice(2);
  assert.deepEqual(hot.arguments,{target:"segment.hot",position:rows.length+2,values:{element:"segment",condition:"hot",
    temperature:q(308,"K"),contents_name:"process water"},carried:["contents_density"]});
  assert.equal(hot.operation,"loading");
  assert.deepEqual(cold.arguments,{target:"segment.cold",position:rows.length+3,values:{element:"segment",condition:"cold"},
    carried:["pressure"]});
});

test("a root offers only matching quantities with identical units and signed bits on every incident element",()=>{
  const a=pipe("one","a","b");
  const b=row("tee","two",{branch_node:"a",section:"S",material:"M"});
  const c=row("olet","three",{run_node:"a",section:"S",material:"M"});
  const key="lining_density";
  a.fields[key]={entered:fields(q(-0,"kg/m^3"))};
  b.fields[key]={entered:fields(q(0,"kg/m^3"))};
  assert.ok(!offers([a,b],"a").has(key));
  b.fields[key]={entered:fields(q(-0,"lb/ft^3"))};
  assert.ok(!offers([a,b],"a").has(key));
  b.fields[key]=a.fields[key];
  assert.equal(offers([a,b],"a").get(key)?.record,"one");
  c.fields.section={entered:fields("different")};
  assert.deepEqual([...offers([a,b,c],"a").keys()],["material"]);
  assert.equal(offers([a,b,c],"unknown").size,0);
  assert.equal(offers([a],"").size,0);
  a.fields.material={entered:fields("M",undefined,undefined,true)};
  assert.deepEqual(cell({},offers([a],"b"),"material"),{text:"M",mark:"Carried from one · assistant, pending"});
});

test("trace a value by its native source chain without including equal typed values or following cycles twice",()=>{
  const rows=Array.from({length:8},(_,index)=>pipe("p"+index,"n"+index,"n"+(index+1)));
  for(const i of [1,2,4,5,7])rows[i].fields.material={entered:fields("M","p"+(i-1),"material")};
  rows[0].fields.material={entered:fields("M","p2","material")};
  const material=columns(rows).find(c=>c.key==="material")!;
  assert.deepEqual([...reached(rows,rows[0],material)],["p1","p2"]);
  assert.deepEqual([...reached(rows,rows[3],material)],["p4","p5"]);
  assert.deepEqual([...reached(rows,rows[6],material)],["p7"]);
  const state=row("condition","warm");
  const pressure=columns([state]).find(c=>c.field==="pressure")!;
  assert.equal(reached(rows,rows[0],pressure).size,0);
  rows.push(state,row("operating_values","a",{condition:"warm",element:"p4",pressure:q(2,"bar")}));
  const ref=row("operating_values","b",{condition:"warm",element:"p5"});
  ref.fields.pressure={entered:fields(q(2,"bar"),"a","pressure")};
  rows.push(ref);
  assert.deepEqual([...reached(rows,rows[4],pressure)],["p5"]);
});

test("a condition belongs to its element and a root cannot offer a value missing from any connection",()=>{
  const first=pipe("left","root","end");
  const second=pipe("right","root","other");
  const one=row("operating_values","left.warm",{element:"left",condition:"warm",pressure:q(3,"bar")});
  const other=row("operating_values","right.warm",{element:"right",condition:"warm",pressure:q(3,"bar")});
  const data=[row("condition","warm"),row("condition","cold"),first,second];
  for (const record of [one,other]) {
    assert.equal(offers([...data,record],"root").has("warm.pressure"),false);
  }
  assert.equal(offers([...data,one,other],"root").get("warm.pressure")?.record,"left.warm");
  first.fields.coating_thickness={entered:fields(q(1,"mm"))};
  second.fields.coating_thickness={entered:fields("1 mm")};
  assert.equal(offers(data,"root").has("coating_thickness"),false);
});

test("tracing follows the field identity and the carried origin through every actual branch",()=>{
  const source=pipe("supplied","A","B");
  const list=[source];
  for(const [kind,field] of [["carried","material"],["carried","section"],["imported","material"]]) {
    const child=pipe(kind+field,"B","C");
    child.fields.material={entered:{value:"M",source:{author:"person",pending:false,origin:{
      kind,record:source.id,field,
    }}}};
    list.push(child);
  }
  assert.deepEqual([...reached(list,source,columns(list)[0])],["carriedmaterial"]);
});

test("the complete set of thermal, pressure, contents and layer columns keeps units and sources",async()=>{
  const first=pipe("first","a","b");
  const values: Record<string, ReturnType<typeof q> | boolean>={
    installation_temperature:q(293,"K"),exposed_to_wind:false,
    insulation_thickness:q(12,"mm"),insulation_density:q(55,"kg/m^3"),
    lining_thickness:q(1,"mm"),lining_density:q(905,"kg/m^3"),
    coating_thickness:q(2,"mm"),coating_density:q(830,"kg/m^3"),
  };
  for(const [key,v] of Object.entries(values))first.fields[key]={entered:fields(v)};
  const data=[node("a"),node("b"),first,row("condition","H"),row("operating_values","first.H",
    {element:"first",condition:"H",temperature:q(120,"degC"),pressure:q(1.5,"MPa"),contents_name:"Water",
      contents_density:q(950,"kg/m^3")})];
  const labels=columns(data).map(c=>[c.label,c.key,c.field,c.condition,c.quantity,c.choices]);
  const expected:[string,string,string,string|undefined,boolean|undefined,string[]|undefined][]=[
    ["Material","material","material",undefined,undefined,[]],["Section","section","section",undefined,undefined,[]],
    ["Installation temperature","installation_temperature","installation_temperature",undefined,true,undefined],
    ["Wind exposure","exposed_to_wind","exposed_to_wind",undefined,undefined,["true","false"]],
  ];
  for(const label of ["Insulation thickness","Insulation density","Lining thickness","Lining density","Coating thickness","Coating density"]) {
    const name=label.toLowerCase().replace(" ","_");
    expected.push([label,name,name,undefined,true,undefined]);
  }
  for(const [key,label] of [["temperature","Temperature"],["pressure","Gauge pressure"],["contents_name","Contents"],["contents_density","Contents density"]]){
    expected.push([label+" · H","H."+key,key,"H",key!=="contents_name",undefined]);
  }
  assert.deepEqual(labels,expected);
  const offered=offers(data,"b");
  assert.deepEqual(cell({},offered,"installation_temperature"),{text:"293 K",mark:"Carried from first"});
  assert.deepEqual(cell({},offered,"exposed_to_wind"),{text:"false",mark:"Carried from first"});
  assert.deepEqual(cell({},offered,"H.temperature"),{text:"120 degC",mark:"Carried from first.H"});
  const input={...proposed,from:"b"};
  const {changes}=await buildRunSheetBatch(trial().host,model(data),input);
  assert.deepEqual(changes[1].arguments.carried,Object.keys(values));
  assert.deepEqual(changes[2].arguments.carried,["temperature","pressure","contents_name","contents_density"]);
});

test("the active expansion joint carries into the next row without exposing its replaced pipe", async()=>{
  const first=pipe("supply","root","a");
  const span=pipe("hidden","a","b");
  const joint=row("expansion_joint","joint",{replaces_span:"hidden",from_node:"a",to_node:"b",
    section:"S",material:"M",exposed_to_wind:false,insulation_thickness:q(7,"mm")});
  for (const member of [span,joint]) member.fields.material={entered:fields("M","supply","material")};
  const warm=row("operating_values","joint.warm",{condition:"warm",element:"joint",pressure:q(3,"bar")});
  const children=pipe("after","b","c");
  children.fields.material={entered:fields("M","joint","material")};
  const data=[node("a"),node("b"),node("c"),row("condition","warm"),first,span,joint,warm,children];
  const next=offers(data,"b");
  assert.deepEqual(cell({},next,"material"),{text:"M",mark:"Carried from joint"});
  assert.deepEqual(cell({},next,"exposed_to_wind"),{text:"false",mark:"Carried from joint"});
  assert.deepEqual(cell({},next,"insulation_thickness"),{text:"7 mm",mark:"Carried from joint"});
  assert.deepEqual(cell({},next,"warm.pressure"),{text:"3 bar",mark:"Carried from joint.warm"});
  assert.deepEqual([...reached(data,first,columns(data)[0])],["joint","after"]);
  const {changes}=await buildRunSheetBatch(trial().host,model(data),{
    ...proposed,from:"b",nodeId:"tail",pipeId:"branch",
  });
  assert.deepEqual(changes[1].arguments.carried,["exposed_to_wind","insulation_thickness"]);
  assert.deepEqual(changes[2].arguments.carried,["pressure"]);
  const other=pipe("other","root","b");
  other.fields.material={entered:fields("M2")};
  assert.equal(offers([...data,other],"b").has("material"),false);
  assert.equal(offers([...data,other],"b").has("insulation_thickness"),false);
});
