import assert from "node:assert/strict";
import {test} from "node:test";
import {writeFileSync} from "node:fs";
import {join} from "node:path";

function open(work, fixture, doc) {
  writeFileSync(join(work,fixture),JSON.stringify(doc),{flag:"wx"});
  return [
    {id:"panels",click:"Panels",read:"Revision",expect:"1"},
    {id:"files",click:"Model file",read:"Model records",expect:"0"},
    {id:"open",click:"Open model",choose:{fixture},read:"File name",expect:fixture},
    {id:"count",read:"Model records",expect:String(doc.records.length)},
    {id:"opened",click:"Panels",read:"Revision",expect:"2"},
    {id:"enumerate",click:"Model browser",read:"Kind",expect:"All kinds ("+doc.records.length+")"},
  ];
}

export function inventory(work, schema, project) {
  const records=Object.keys(schema.records).filter(k=>k!=="project").flatMap(kind=>
    [7,3].map(i=>({kind,id:kind+"-"+i,fields:{},source:project.source})));
  const steps=open(work,"Inventory.json",{schema_version:schema.version,project,records});
  const expected={enumerate:records};
  for (const name of ["Bends","Supports","Valves","Materials","Sections","Lines","Loads"]) {
    const id="only-"+name;
    const kind=name.slice(0,-1).toLowerCase();
    expected[id]=records.filter(row=>name==="Loads" ?
      schema.records[row.kind].groups?.includes("loading") : row.kind===kind);
    const text=name+" ("+expected[id].length+")";
    steps.push({id,read:"Kind",expect:text,select:{label:"Kind",text}});
  }
  return {steps,expected};
}

const distantControls=[[91,.45,0],[97,.45,0],[98.45,0,0],[92,.45,0]];

if (import.meta.main) test("unselected nodes clear the whole fitting span in the front view", () => {
  // Why: The highlight reaches the ends of the fitting even when its centre is far from the sampled node.
  for (const [x,y] of distantControls) {
    const nearest=Math.max(90,Math.min(98,x));
    assert.ok(Math.hypot(x-nearest,y)>.3, `Control at ${x},${y} intersects the fitting bounds`);
  }
});

export function distant(work, model) {
  const {project,records}=structuredClone(model);
  const {source}=project;
  const row=(kind,id,fields)=>({kind,id,source,fields:Object.fromEntries(Object.entries(fields)
    .map(([key,value])=>[key,{entered:{value,source}}]))});
  const m=value=>({unit:"m",value});
  const node=(id,x,y=0)=>row("node",id,{x:m(x),y:m(y),z:m(0)});
  for(const r of records) if(r.kind==="node") r.fields.x.entered.value.value+=90;
  const sites=Array.from({length:45},(_,i)=>node("s"+i,2*i));
  const pipes=sites.map(({id},i)=>row("pipe","lead"+i,{from_node:id,to_node:sites[i+1]?.id ?? "n0",
    material:"M",section:"S"}));
  const controls=distantControls;
  records.splice(4,0,...sites,...controls.map(([x,y],i)=>node("beside"+i,x,y)),...pipes);
  const steps=open(work,"Long line.json",{...model,records});
  steps.push({id:"front",click:"Front",read:"Drawing revision",expect:"2"});
  const targets={};
  for (const [kind,id,line,point] of [
    ["bend","elbow0","elbow0",[91,0,0]],["valve","gate1","gate1",[97,0,0]],
    ["support","fix1","gate1",[98,-.26,0]],["point_load","thrust0","elbow0",[92,0,0]],
  ]) {
    const start="home-"+id, end="far-"+id;
    const label=kind.replaceAll("_"," ");
    steps.push({id:start,click:"Select node s0",read:"Selected",expect:"node · s0"},
      {id:end,click:"Select "+label+" "+id,read:"Selected",expect:label+" · "+id});
    targets[start]={before:line,point};
    targets[end]={point,controls,kind,id,line,browser:true};
  }
  return {steps,targets};
}

export function pairs() {
  const steps=[{id:"panels",click:"Panels",read:"Revision",expect:"1"}];
  const targets={};
  for (const [i,order] of ["ab","ba"].entries()) {
    steps.push({id:"open-"+i,click:i?"Reverse order":"Equal values",read:"First row",expect:order[0]});
    for (const id of order) {
      const tag=i+"-"+id;
      steps.push({id:"find-"+tag,click:"Find "+id,read:"Selected",expect:"node · "+id},
        {id:"number-"+tag,scroll:"Table reading",read:"Table reading",expect:"4.25000 mm"},
        {id:"node-"+tag,scroll:"Drawing node",read:"Drawing node",expect:id},
        {id:"colour-"+tag,scroll:"Drawing value",read:"Drawing value",expect:"4.25000 mm"},
        {id:"source-"+tag,scroll:"Drawing entity",read:"Drawing entity",expect:id},
        {id:"map-"+tag,scroll:"Colour by",read:"Colour by",expect:"Trial displacement"});
      targets["node-"+tag]={kind:"node",id,line:"span",point:[id==="a"?0:2,0,0],controls:[[0,0,0],[2,0,0]]};
    }
  }
  steps.push({id:"more",click:"Panels",read:"Revision",expect:"1"},
    {id:"results",click:"Results",read:"Table status",expect:"Current revision"},
    {id:"find",enter:{label:"Search results",text:"trial-row-b"},read:"Result rows",expect:"1–1 of 1"},
    {id:"standard",click:"Show in model",read:"Shown value",expect:"4.25000 mm"},
    {id:"also-b",scroll:"Drawing node",read:"Drawing node",expect:"b"});
  targets["also-b"]=targets["node-0-b"];
  return {steps,targets,supplied:"cantilever"};
}

if (import.meta.main) test("each legend reading in the equal-value trial scrolls to itself", () => {
  // Why: The legend keeps its scroll position between selections, so a reading cannot rely on the last one.
  const legend=["Table reading","Drawing node","Drawing value","Drawing entity","Colour by"];
  const readings=pairs().steps.filter(step=>legend.includes(step.read));
  assert.equal(readings.length,21);
  for (const step of readings) assert.equal(step.scroll,step.read,step.id);
});

export function junction() {
  const targets={};
  for (const source of ["layout","browser","drawing"]) {
    for (const [kind,id,line,point] of [
      ["node","apex","bend2",[0,0,0]],["pipe","z9","z9",[0,1.5,0]],
      ["valve","valve1","valve1",[-3,0,0]],["bend","bend1","bend1",[3,-2,0]],
      ["support","fixed","bend2",[0,-.26,0]],
    ]) {
      targets[source+"-"+kind]={kind,id,line,point,browser:true,
        controls:[[-1,0,0],[1,0,0],[2,-1,0],[-4,1.5,0],[0,2.7,0]]};
    }
  }
  return targets;
}

export function places() {
  const controls=[[0,0,0],[2,0,0],[4,0,0],[6,0,0],[8,0,0]];
  const targets={};
  for (const [kind,id,line,point] of [
    ["bend","elbow0","elbow0",[1,0,0]],["valve","gate1","gate1",[7,0,0]],
    ["support","fix1","gate1",[8,-.26,0]],["point_load","thrust0","elbow0",[2,0,0]],
  ]) targets[kind.replace("_","-")+"-locate"]={kind,id,line,point,controls,browser:true};
  return targets;
}

export function results() {
  const controls=[[0,0,0],[.36,.48,.8],[1.16,1.08,.8],[1.16,1.88,1.4],[1.76,1.88,2.2],[2.56,1.28,2.2]];
  const node=controls[0], member=[.18,.24,.4], clamp=[0,0,-.26];
  const next=[controls[1],[.76,.78,.8]];
  const support={kind:"support",id:"clamp",line:"p1",point:clamp,controls,clear:[node,member,...next]};
  const earlier={...support,line:"p5"};
  const load={kind:"point_load",id:"out-force",line:"p5",point:[2.56,1.28,2.2],controls};
  return {
    "read-n0":{kind:"node",id:"n0",line:"p1",point:node,controls,clear:[member,clamp,...next]},
    "read-p1":{kind:"pipe",id:"p1",line:"p1",point:member,controls,clear:[clamp,next[1]],ends:[[node,"n0"],[controls[1],"n1"]]},
    "force-at-end":{kind:"pipe",id:"p5",line:"p5",point:[2.16,1.58,2.2],controls,ends:[[controls[5],"n5"],[controls[4],"n4"]]},
    "signed-reaction":support,
    "earlier-place":{kind:"node",id:"n2",line:"p5",point:[1.16,1.08,.8],controls},
    "read-signed-moved":earlier,"read-signed-removed":earlier,
    "load-from-case":load,"other-load-at-tip":{...load,id:"back-moment"},
  };
}

if (import.meta.main) test("equal readings retain their own endpoint in both sort orders", () => {
  const {steps,targets}=pairs();
  const picks=steps.filter(step=>step.id.startsWith("node-"));
  assert.deepEqual(picks.map(step=>step.expect),["a","b","b","a"]);
  assert.deepEqual(picks.map(step=>targets[step.id].point[0]),[0,2,2,0]);
  assert.equal(targets["also-b"].id,"b");
});
