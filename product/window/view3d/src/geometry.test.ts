import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import * as THREE from "three";
import {below,boundsIntersect,entityKey,field,geometry,measure,selectionKeys,unitless} from "./geometry.js";
import {boxSelectEntityKeys,effectiveHiddenEntityKeys,isolateSelectionVisibility,prioritizedLabelKeys,
  spatialEntityKeyGroups} from "./viewportSelection.js";
import {cantilever,fixture,readings,record} from "./fixture.test.js";
import {drawModel,drawResults,referenceGroundFromBounds} from "./layers.js";
import {buildElementAxesView} from "./elementAxes.js";
import {buildReactionOverlay} from "./reactionOverlay.js";
import {buildDeformationOverlay} from "./deformationOverlay.js";
import {instancedSymbols,symbolGeometry} from "./symbols.js";

const zero={x:0,y:0,z:0};

test("each project direction offsets a support along just its signed vertical",()=>{
  const input=cantilever();
  const point={x:12,y:-6,z:7};
  for(const [axis,expected] of [
    ["+X",[10,-6,7]],["-X",[14,-6,7]],["+Y",[12,-8,7]],
    ["-Y",[12,-4,7]],["+Z",[12,-6,5]],["-Z",[12,-6,9]],
  ] as const) {
    const project=record("project","project",{up:axis});
    const index=geometry({...input,document:{...input.document,project}});
    const {x,y,z}=below(point,index.up,2);
    assert.deepEqual([x,y,z],expected,axis);
    assert.deepEqual(index.nodes.map(row=>row.position),[zero,{x:2,y:0,z:0}]);
  }
  assert.deepEqual(geometry(input).up,{x:0,y:1,z:0});
  for (const up of ["up",""]) {
    const project=record("project","project",{up});
    assert.throws(()=>geometry({...input,document:{...input.document,project}}),
      {message:"Unknown project up direction"});
  }
});
const one={x:1,y:1,z:1};
const pipe=entityKey({type:"pipe",id:"ab"});
const fix=entityKey({type:"support",id:"fixed"});
const end=entityKey({type:"node",id:"b"});
const origin=entityKey({type:"node",id:"a"});

test("an incomplete or out of range coordinate never draws a phantom node or a dangling element",()=>{
  const valid=cantilever();
  assert.throws(()=>geometry({...valid,revision:5}),/another model revision/);
  for(const metres of [[null,0,0],[0,null,0],[0,0,null],[0,NaN,0],[0,0,1e80],[1,2],[1,2,3,4]]) {
    const index=geometry({...valid,geometry:{...valid.geometry,
      points:[{id:"a",metres},valid.geometry.points[1]]}});
    assert.deepEqual(index.nodes.map(node=>node.id),["b"]);
    assert.deepEqual([...index.invalidGeometry.keys()],[origin,pipe,fix]);
    assert.equal(index.invalidGeometry.get(pipe),"Incomplete or invalid geometry");
    assert.equal(index.invalidGeometry.get(fix),"Incomplete or invalid geometry");
    assert.deepEqual(index.treeOrder,[end]);
    assert.match(index.invalidGeometry.get(origin)!,metres[2]===1e80?/Float32/:/invalid/);
  }
  const points=new Map([["a",zero]]);
  const partial=fixture(points,[
    {id:"only-a",kind:"pipe",nodes:{from_node:"a"}},
    {id:"only-b",kind:"bend",nodes:{to_node:"a"}},
    {id:"irrelevant",kind:"point_force",nodes:{node:"a"}},
    {id:"hold",kind:"support",nodes:{node:"a"}},
  ]);
  const incomplete=geometry(partial);
  assert.equal(incomplete.invalidGeometry.size,2);
  assert.deepEqual([...incomplete.invalidGeometry.keys()],[
    entityKey({type:"pipe",id:"only-a"}),entityKey({type:"component",id:"only-b"}),
  ]);
  assert.deepEqual(incomplete.supports,[{id:"hold",node:"a",family:"undefined"}]);
  assert.equal(incomplete.components.length+incomplete.members.length,0);
  const absent=geometry({...partial,document:{...partial.document,records:[]}});
  assert.equal(absent.invalidGeometry.size,3);
  assert.equal(absent.supports.length,0);
  assert.equal(field({kind:"member",id:"unknown",fields:{name:{}}},"name"),undefined);
});

test("a replacement removes only its original span, and hiding a branch or isolating a tee follows all three nodes",()=>{
  const view=fixture(new Map([["a",zero],["b",one],["c",{x:1,y:-1,z:2}],["d",{x:2,y:1,z:1}]]),[
    {id:"old",kind:"pipe",nodes:{from_node:"a",to_node:"b"}},
    {id:"joint",kind:"expansion_joint",nodes:{from_node:"a",to_node:"b"}},
    {id:"side",kind:"tee",nodes:{from_node:"a",to_node:"b",branch_node:"c"}},
    {id:"support",kind:"support",nodes:{node:"c"}},
    {id:"far",kind:"support",nodes:{node:"d"}},
  ],[record("expansion_joint","joint",{replaces_span:"old"})]);
  const index=geometry(view);
  const key=(kind:string,id:string)=>selectionKeys(index,{kind,id})[0];
  assert.equal(index.members.length,0);
  assert.deepEqual(index.components.map(item=>item.kind),["expansion_joint","tee"]);
  const tee=key("tee","side");
  const branch=key("node","c");
  const support=key("support","support");
  const hidden=effectiveHiddenEntityKeys(index,new Set([branch]));
  assert.deepEqual(new Set(hidden),new Set([tee,branch,support]));
  const unrelated=new Set([key("support","far"),key("node","d")]);
  assert.deepEqual(isolateSelectionVisibility(index,[tee]),unrelated);
  assert.ok(!isolateSelectionVisibility(index,[support]).has(tee));
  const invalid={...index,invalidGeometry:new Map([[tee,"incomplete"]])};
  const extra={...invalid,spatialChunks:[{bounds:{min:zero,max:one},entityKeys:["missing",tee]}]};
  assert.deepEqual(spatialEntityKeyGroups(extra,"component"),[]);
  assert.deepEqual(prioritizedLabelKeys(index,{primaryKey:"missing",boundaryKeys:[branch],limit:1}),[branch]);
});

test("chunk bounds and projected box selection include touching boundaries and filter hidden entities",()=>{
  const box={min:zero,max:one};
  for (const axis of ["x","y","z"]) {
    const point={...one,[axis]:1.01};
    const outside={min:point,max:point};
    assert.ok(!boundsIntersect(box,outside));
    assert.ok(!boundsIntersect(outside,box));
  }
  assert.ok(boundsIntersect(box,{min:one,max:one}));
  assert.ok(boundsIntersect({min:one,max:one},box));
  const index=geometry(cantilever());
  const camera=new THREE.PerspectiveCamera(50,1,.1,100);
  camera.position.set(1,0,5);
  camera.lookAt(1,0,0);
  const canvas={getBoundingClientRect:()=>({width:600,height:600})} as HTMLCanvasElement;
  const options={camera,canvas,renderOrigin:zero,rect:{left:0,top:0,right:600,bottom:600},
    direction:"left-to-right",filter:"all"} as const;
  assert.deepEqual(boxSelectEntityKeys(index,options),index.treeOrder);
  assert.deepEqual(boxSelectEntityKeys(index,{...options,filter:"nodes",hiddenKeys:new Set([end])}),[origin]);
  const cut={...options,filter:"pipes",rect:{left:288,right:302,top:298,bottom:304}} as const;
  assert.deepEqual(boxSelectEntityKeys(index,cut),[]);
  assert.deepEqual(boxSelectEntityKeys(index,{...cut,direction:"right-to-left"}),[pipe]);
});

test("the layer uses native radii and omits missing, invalid and zero length spans",()=>{
  const index=geometry(cantilever());
  const radii=new Map([[pipe,.25]]);
  const [tube]=drawModel(index,zero,radii);
  const matrix=new THREE.Matrix4();
  tube.getMatrixAt(0,matrix);
  const scale=new THREE.Vector3().setFromMatrixScale(matrix);
  assert.ok(Math.abs(scale.x-.25)<1e-6 && Math.abs(scale.y-2)<1e-6 && Math.abs(scale.z-.25)<1e-6);
  const invalid=new Map([[pipe,"incomplete"],[origin,"missing"],[end,"missing"]]);
  const broken={...index,invalidGeometry:invalid,supports:[]};
  assert.deepEqual(drawModel(broken,zero,radii),[]);
  for (const [from,to] of [["a","missing"],["missing","a"],["a","a"]]) {
    const parts=drawModel({...index,members:[{id:"ab",from,to}]},zero,radii);
    assert.ok(parts.every(p=>p.userData.viewportPaletteRole!=="pipe"));
  }
  const grid=referenceGroundFromBounds(null);
  assert.deepEqual(grid.position.toArray(),[.5,-.02,.5]);
  const deformation=buildDeformationOverlay(index,readings());
  const missing={...deformation,nodePositions:new Map()};
  assert.deepEqual(drawResults(index,zero,radii,{deformation:missing},new Set()),[]);
});

test("a support or fitting with no position produces no symbol and missing symbol definitions are reported",()=>{
  const view=fixture(new Map([["a",zero],["b",one]]),[
    {id:"fit",kind:"flange",nodes:{from_node:"a",to_node:"b"}},
    {id:"rest",kind:"support",nodes:{node:"a"}},
  ]);
  const index=geometry(view);
  assert.deepEqual(instancedSymbols(index,new Map([["b",one]])),[]);
  assert.deepEqual(instancedSymbols(index,new Map([["a",zero]])).map(m=>m.name),["symbol-undefined"]);
  const same=new Map([["a",zero],["b",zero]]);
  assert.equal(instancedSymbols(index,same).length,2);
  const changed={...index,components:[{...index.components[0],kind:"invented"}]};
  assert.throws(()=>instancedSymbols(changed,same),{message:"No symbol for invented"});
  const errors:string[]=[];
  const original=console.error;
  try {
    console.error=(...data)=>{errors.push(data.join(" "));};
    assert.throws(()=>symbolGeometry(()=>[new THREE.BoxGeometry(),new THREE.BufferGeometry()]),/assemble/);
  } finally {console.error=original;}
  assert.ok(errors.some(text=>text.includes("mergeGeometries")));
});

test("an axis triad or load never appears at a missing, invalid or unrelated attachment",()=>{
  const view=cantilever();
  const index=geometry(view);
  const axes=buildElementAxesView(index,view,"global");
  const reactions=buildReactionOverlay(index,readings());
  const run=(data:typeof index)=>drawResults(data,zero,new Map(),{axes,reactions},new Set());
  const visible=run(index);
  assert.equal(visible.filter(m=>m.name.startsWith("viewport-element-axis-")).length,6);
  assert.equal(run({...index,invalidGeometry:new Map([[pipe,"broken"],[fix,"invalid"]])}).length,0);
  assert.equal(run({...index,invalidGeometry:new Map([[pipe,"broken"],[origin,"invalid"]])}).length,0);
  assert.equal(run({...index,nodes:[],invalidGeometry:new Map([[pipe,"broken"]])}).length,0);
  const y={value:1,unit:"1"};
  const x={value:0,unit:"1"};
  for (const fields of [{local_y_x:x},{local_y_x:x,local_y_y:y},{local_y_x:x,local_y_y:y,local_y_z:{unit:"1",value:"0"}}]) {
    const incomplete=cantilever([record("pipe","ab",fields)]);
    assert.equal(buildElementAxesView(index,incomplete,"local").withheld.size,1);
  }
  for(const records of [[],[{kind:"pipe",id:"ab",fields:{local_y_x:{}}}]]) {
    assert.equal(buildElementAxesView(index,{...view,document:{...view.document,records}},"local").withheld.size,1);
  }
});

test("a nonfinite span cannot enter the tube matrices even if its endpoints are individually finite",()=>{
  const index=geometry(cantilever());
  const nodes=index.nodes.map(node=>({...node,position:{...zero,x:node.id==="a"?-Number.MAX_VALUE:Number.MAX_VALUE}}));
  const meshes=drawModel({...index,nodes,supports:[]},zero,new Map());
  assert.ok(meshes.every(mesh=>mesh.userData.viewportPaletteRole!=="pipe"));
});

test("a fitting with an unrelated node property still attaches at its two named ends",()=>{
  const index=geometry(fixture(new Map([["a",zero],["b",one]]),[
    {kind:"tee",id:"piece",nodes:{from_node:"a",to_node:"b"}},
  ]));
  const key=entityKey({type:"component",id:"piece"});
  const entries=new Map(index.entities);
  const value=entries.get(key)!;
  const fitting={...index.components[0],node:{id:"unrelated"}};
  entries.set(key,{...value,record:fitting});
  assert.ok(effectiveHiddenEntityKeys({...index,entities:entries},new Set([end])).has(key));
});

test("every chunk contains its own consecutive points and each anchor is the true three-axis midpoint",()=>{
  const points=new Map(Array.from({length:260},(_,i)=>["P"+i,{x:i+2,y:-i-6,z:4*i+1}] as const));
  const index=geometry(fixture(points,[{id:"ab",kind:"pipe",nodes:{from_node:"P5",to_node:"P9"}}]));
  assert.deepEqual(index.spatialChunks.map(chunk=>chunk.entityKeys.length),[128,128,5]);
  assert.deepEqual(index.spatialChunks.flatMap(chunk=>chunk.entityKeys),index.treeOrder);
  assert.deepEqual(index.entities.get(pipe)?.anchor,{x:9,y:-13,z:29});
  assert.deepEqual(index.spatialChunks[1].bounds,{min:{x:130,y:-261,z:513},max:{x:257,y:-134,z:1021}});
  assert.deepEqual(index.geometryBounds,{min:{x:2,y:-265,z:1},max:{x:261,y:-6,z:1037}});
  assert.equal(field(record("node","point",{value:17}),"value"),undefined);
});

test("an explicitly unrecognised family is never mapped to a known support symbol",()=>{
  const model=cantilever();
  const document={...model.document,records:[...model.document.records.filter(row=>row.kind!=="support"),
    record("support","fixed",{node:"a",family:""})]};
  const data=geometry({...model,document});
  assert.equal(data.supports[0].family,"");
  assert.throws(()=>drawModel(data,zero,new Map()),{message:"No symbol for "});
});

test("measures distinguish zero and a signed dimensionless value from missing data",()=>{
  for(const entry of [null,0,false,"",{}, {unit:"1",value:Infinity}, {unit:"",value:0}, {unit:1,value:2}]) {
    assert.equal(measure(record("node","a",{x:entry}),"x"),undefined);
  }
  const source=record("term","b",{factor:{unit:"1",value:-.5},distance:{unit:"m",value:0}});
  assert.equal(unitless(source,"factor"),-.5);
  assert.equal(unitless(source,"distance"),undefined);
  assert.deepEqual(measure(source,"distance"),{unit:"m",value:0});
});
