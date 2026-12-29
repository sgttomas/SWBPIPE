import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import { InstancedMesh, Matrix4, PerspectiveCamera, Raycaster, Vector2, Vector3 } from "three";
import { fixture, readings, record } from "./fixture.test.js";
import { entityKey, geometry } from "./geometry.js";
import { buildDeformationOverlay } from "./deformationOverlay.js";
import { drawModel, drawResults } from "./layers.js";
import { standardViewPose } from "./viewportCameraRule.js";
import { pickPointPrimitive, pointPickPrimitives } from "./viewportSelection.js";

const origin={x:0,y:0,z:0};
const canvas={getBoundingClientRect:()=>({left:0,top:0,width:600,height:600})} as HTMLCanvasElement;

test("an anchor hit beats the pipe's six-pixel margin without losing nearby picks",()=>{
  const view=fixture(new Map([["n",origin],["end",{x:10,y:0,z:0}]]),[
    {kind:"pipe",id:"run",nodes:{from_node:"n",to_node:"end"}},
    {kind:"support",id:"fixed",nodes:{node:"n"}},
  ],[record("support","fixed",{family:"anchor",node:"n"})]);
  const index=geometry(view);
  const camera=new PerspectiveCamera(42,1,.001,100);
  camera.position.z=32;
  camera.updateMatrixWorld();
  const options={index,camera,canvas,renderOrigin:origin,clientX:300,clientY:305};
  const targets=pointPickPrimitives(index,origin);
  const anchor={type:"support",id:"fixed"} as const, pipe={type:"pipe",id:"run"} as const;
  const large=new Map([[entityKey(pipe),.4]]);
  // Why: Raycast the displayed triangles independently of the pick volumes and their tolerances.
  function surfaces(x:number,radii=new Map<string,number>()) {
    const ray=new Raycaster();
    ray.setFromCamera(new Vector2(x/300-1,1-options.clientY/300),camera);
    const meshes=drawModel(index,origin,radii);
    for (const mesh of meshes) mesh.updateMatrixWorld();
    return ray.intersectObjects(meshes).filter(hit=>Math.abs(hit.point.clone().project(camera).z)<1)
      .map(hit=>hit.object.userData.viewportPaletteRole);
  }
  assert.deepEqual(surfaces(300),["support"]);
  // Why: One pixel along the span avoids casting exactly along the cylinder's end plane.
  assert.deepEqual(surfaces(301,large),["pipe","support"]);
  const clipped=camera.clone();
  clipped.far=31.5;
  clipped.updateProjectionMatrix();
  for (const order of [targets,[...targets].reverse()]) {
    assert.deepEqual(pickPointPrimitive(order,options),anchor);
    const occluded={...options,clientX:301,actualOdRadiusByPipe:large};
    assert.deepEqual(pickPointPrimitive(order,occluded),pipe);
    assert.deepEqual(pickPointPrimitive(order,{...occluded,hiddenKeys:new Set([entityKey(pipe)])}),anchor);
    assert.equal(pickPointPrimitive(order,{...options,camera:clipped}),null);
    assert.deepEqual(pickPointPrimitive(order,{...options,clientY:300}),{type:"node",id:"n"});
    assert.deepEqual(pickPointPrimitive(order,{...options,clientX:350}),pipe);
    assert.equal(pickPointPrimitive(order,{...options,clientX:350,clientY:307}),null);
  }
});

for (const [axis,xyz] of [
  ["+Z",[0,0,1]],["-X",[-1,0,0]],["-Z",[0,0,-1]],["+X",[1,0,0]],["-Y",[0,-1,0]],["+Y",[0,1,0]],
] as const) {
  test(axis+" frames an empty project from its own front, side, top and isometric directions",()=>{
    const up=new Vector3(...xyz);
    const right=up.x ? new Vector3(0,1,0) : new Vector3(1,0,0);
    const front=new Vector3().crossVectors(right,up);
    const top=up.clone().addScaledVector(front,up.y===1 ? 0 : 1e-6);
    for(const [view,eye] of [
      ["front",front],["side",right],["top",top],["iso",right.clone().add(up).add(front).normalize()],
    ] as const) {
      const pose=standardViewPose(view,null,42,1.5,up);
      assert.deepEqual(new Vector3().copy(pose.target).toArray(),[0,0,0]);
      assert.ok(new Vector3().copy(pose.position).distanceTo(eye.clone().multiplyScalar(7.2))<1e-12,view);
      assert.deepEqual([pose.near,pose.far],[.001,1000]);
    }
  });

  test(axis+" keeps a translated model centred and preserves the azimuth of the top view",()=>{
    const up=new Vector3(...xyz), target=new Vector3(-3,7,13);
    const right=up.x ? new Vector3(0,1,0) : new Vector3(1,0,0);
    const front=right.clone().cross(up);
    const bounds={min:target.clone().addScalar(-2),max:target.clone().addScalar(2)};
    const pose=standardViewPose("top",bounds,42,1.5,up);
    assert.ok(new Vector3().copy(pose.target).equals(target));
    const offset=new Vector3().copy(pose.position).sub(target);
    assert.ok(offset.dot(up)>4);
    assert.ok(Math.abs(offset.dot(front)/offset.dot(up)-(up.y===1?0:1e-6))<1e-12);
    assert.ok(Math.abs(offset.dot(right))<1e-12);
  });

  test(axis+" orients the foot, pick target and clearance without rotating a signed reaction",()=>{
    const up=new Vector3(...xyz);
    const input=fixture(new Map([["a",origin]]),[{kind:"support",id:"s",nodes:{node:"a"}}],
      [record("support","s",{family:"variable_spring_hanger",node:"a"})]);
    const index=geometry({...input,document:{...input.document,project:record("project","p",{up:axis})}});
    const model=drawModel(index,origin,new Map());
    const pose=new Matrix4();
    model.find(m=>m.name==="symbol-variable_spring_hanger")!.getMatrixAt(0,pose);
    assert.ok(new Vector3(0,1,0).transformDirection(pose).distanceTo(up)<1e-6);
    const picks=pointPickPrimitives(index,origin);
    const center=up.clone().multiplyScalar(-.26);
    assert.ok(center.distanceTo(picks.find(p=>p.kind==="support")!.center)<1e-10);
    const camera=new PerspectiveCamera(40,1,.01,10);
    camera.up.copy(up);
    camera.position.copy(center).add(up.z ? new Vector3(0,2,0) : new Vector3(0,0,2));
    camera.lookAt(center);
    const pick=(clientX:number,clientY:number)=>pickPointPrimitive(picks,{
      index,renderOrigin:origin,camera,canvas,clientX,clientY,
    });
    assert.deepEqual(pick(300,300),{type:"support",id:"s"});
    // Why: A cone pointing the other way catches the wide edge on the wrong side.
    assert.deepEqual(pick(350,350),{type:"support",id:"s"});
    assert.equal(pick(350,250),null);
    // Why: End the ray just inside the flat base, before it can leave through the cone's side.
    camera.position.copy(up).multiplyScalar(-2);
    camera.up.copy(up.x ? new Vector3(0,1,0) : new Vector3(1,0,0));
    camera.lookAt(center);
    const baseDepth=2-.26-.17;
    camera.far=baseDepth+.00005;
    camera.updateProjectionMatrix();
    const radialPick=(radius:number)=>{
      const offset=300*radius/(Math.SQRT2*baseDepth*Math.tan(Math.PI/9));
      return pick(300+offset,300+offset);
    };
    assert.deepEqual(radialPick(0),{type:"support",id:"s"});
    assert.deepEqual(radialPick(.1799),{type:"support",id:"s"});
    assert.equal(radialPick(.1801),null);
    camera.far=baseDepth-.00005;
    camera.updateProjectionMatrix();
    assert.equal(radialPick(.1),null);
    const vector=(direction:Vector3)=>({supportId:"s",nodeId:"a",components:direction,direction,displayLength:.75});
    for (const sign of [1,-1]) {
      const force=vector(up.clone().multiplyScalar(sign)), moment=vector(up.clone().multiplyScalar(-sign));
      const reactions={readings:new Map(),forces:new Map([["s",force]]),moments:new Map([["s",moment]])};
      const drawing=drawResults(index,origin,new Map(),{reactions},new Set());
      assert.equal(drawing.length,4);
      for(const mesh of drawing){
        assert.ok(mesh instanceof InstancedMesh);
        const expected=mesh.name.includes("force") ? force : moment;
        const distances:number[]=[];
        for(let n=0;n<mesh.count;n++){
          mesh.getMatrixAt(n,pose);
          assert.ok(new Vector3(0,1,0).transformDirection(pose).distanceTo(expected.direction)<1e-6);
          for(const end of [-.5,.5]) {
            const distance=new Vector3(0,end,0).applyMatrix4(pose).dot(up);
            distances.push(Math.abs(distance));
            if(sign>0) assert.ok(distance<-.54);
            else assert.ok(distance>.1 && distance<1);
          }
        }
        const near=sign>0 ? .77 : .22;
        if(mesh.name.endsWith("force-head") || mesh.name.endsWith("moment-shaft")) {
          assert.ok(Math.abs(Math.min(...distances)-near)<1e-6,mesh.name);
        }
      }
    }
  });
}

for(const length of [.2,2*.17/Math.SQRT2]) test("a short bend has only its symbol and nodes at "+length,()=>{
  const input=fixture(new Map([["a",origin],["b",{x:length,y:0,z:0}]]),[
    {kind:"bend",id:"short",nodes:{from_node:"a",to_node:"b"}},
  ]);
  const model=drawModel(geometry(input),origin,new Map());
  assert.deepEqual(model.map(mesh=>[mesh.userData.viewportPaletteRole,mesh.count]),[
    ["node",2],["componentRigid",1],
  ]);
  assert.equal(model[1].name,"symbol-bend");
  const matrix=new Matrix4();
  for (const [mesh,i,x] of [[model[0],0,0],[model[0],1,length],[model[1],0,length/2]] as const) {
    mesh.getMatrixAt(i,matrix);
    assert.ok(new Vector3().setFromMatrixPosition(matrix).distanceTo(new Vector3(x,0,0))<1e-7);
  }
});

test("the bend opens between two ends and the capped run terminates at the dome",()=>{
  const input=fixture(new Map([["a",origin],["b",{x:2,y:0,z:0}],["c",{x:4,y:0,z:0}]]),[
    {kind:"bend",id:"elbow",nodes:{from_node:"a",to_node:"b"}},
    {kind:"cap",id:"end",nodes:{from_node:"b",to_node:"c"}},
  ]);
  const [spans,,bend]=drawModel(geometry(input),origin,new Map());
  const symbol=new Matrix4();
  bend.getMatrixAt(0,symbol);
  const first=new Vector3(-.09,.08,0).applyMatrix4(symbol);
  const second=new Vector3(.08,-.09,0).applyMatrix4(symbol);
  assert.ok(new Vector3().subVectors(second,first).distanceTo(new Vector3(.17*Math.SQRT2,0,0))<1e-6);
  assert.ok(first.y<0 && Math.abs(first.y)<.01);
  const ranges=[];
  for(let i=0;i<spans.count;i++){
    const matrix=new Matrix4();
    spans.getMatrixAt(i,matrix);
    ranges.push([-.5,.5].map(end=>new Vector3(0,end,0).applyMatrix4(matrix).x));
  }
  assert.equal(ranges.length,3);
  const [[start,left],[right,knee],[from,stopped]]=ranges;
  assert.ok(Math.abs(start)<1e-6 && left>.85 && left<.9 && right>1.1 && right<1.15);
  assert.ok(Math.abs(left-first.x)<1e-6 && Math.abs(right-second.x)<1e-6);
  assert.ok(Math.abs(knee-2)<1e-6 && Math.abs(from-2)<1e-6 && Math.abs(stopped-3)<1e-6);
  const deflected=readings(input,{a:[0,0,0],b:[0,1,0],c:[0,2,0]},[]);
  const index=geometry(input);
  const deformation=buildDeformationOverlay(index,deflected,1000);
  const [line]=drawResults(index,origin,new Map(),{deformation},new Set());
  assert.ok(line instanceof InstancedMesh);
  assert.equal(line.count,2);
  for (const i of [0,1]) {
    const matrix=new Matrix4();
    line.getMatrixAt(i,matrix);
    for(const end of [0,1]) {
      const actual=new Vector3(0,end-.5,0).applyMatrix4(matrix);
      assert.ok(actual.distanceTo(new Vector3(2*(i+end),i+end,0))<1e-6);
    }
  }
});
