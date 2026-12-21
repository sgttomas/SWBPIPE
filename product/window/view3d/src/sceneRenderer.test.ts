import "./dom.test.js";
import { test } from "node:test";
import { registerHooks } from "node:module";
import assert from "node:assert/strict";
import * as THREE from "three";
export * from "three";

export async function loadDisplay() {
  const resource=new URL("./viewportResource.js",import.meta.url).href;
  const observer=import.meta.url;
  const hook=registerHooks({resolve(id,context,next){
    if (id==="three" && context.parentURL===resource) return {url:observer,shortCircuit:true};
    return next(id,context);
  }});
  try {
    return await import("./display.js");
  } finally {
    hook.deregister();
  }
}

// Why: Node can run the real scene, camera, controls and picker but has no GPU-backed canvas.
export class WebGLRenderer {
  static last: WebGLRenderer;
  readonly domElement=document.createElement("canvas");
  readonly info={memory:{},render:{}};
  readonly renderLists={dispose:()=>{this.retired=true;}};
  retired=false;
  disposed=false;
  lost=false;
  autoClear=true;
  submitted=0;
  axes=0;
  camera?:THREE.PerspectiveCamera;
  scene?:THREE.Scene;
  private scale=1;
  private clipped=false;
  private viewport=new THREE.Vector4();
  private scissor=new THREE.Vector4();
  constructor() {
    WebGLRenderer.last=this;
    this.domElement.setPointerCapture=()=>{};
    this.domElement.releasePointerCapture=()=>{};
    this.domElement.getBoundingClientRect=()=>new DOMRect(0,0,this.domElement.width,this.domElement.height);
  }
  setSize(width:number,height:number) {
    this.domElement.width=width;
    this.domElement.height=height;
  }
  getDrawingBufferSize(value:THREE.Vector2) {
    return value.set(this.domElement.width*this.scale,this.domElement.height*this.scale);
  }
  getPixelRatio(){return this.scale;}
  setPixelRatio(ratio:number){this.scale=ratio;}
  getScissorTest(){return this.clipped;}
  setScissorTest(value:boolean){this.clipped=value;}
  getViewport(value:THREE.Vector4){return value.copy(this.viewport);}
  getScissor(value:THREE.Vector4){return value.copy(this.scissor);}
  setViewport(a:THREE.Vector4|number,b:number,c:number,d:number){
    if (typeof a==="number") this.viewport.set(a,b,c,d);
    else this.viewport.copy(a);
  }
  setScissor(a:THREE.Vector4|number,b:number,c:number,d:number){
    if (typeof a==="number") this.scissor.set(a,b,c,d);
    else this.scissor.copy(a);
  }
  clearDepth(){assert.ok(this.clipped);}
  render(scene:THREE.Scene,camera:THREE.PerspectiveCamera) {
    assert.ok(!this.disposed && !this.lost);
    camera.updateMatrixWorld();
    scene.updateMatrixWorld();
    if (this.clipped) {
      this.axes++;
      return;
    }
    this.scene=scene;
    this.camera=camera;
    this.submitted++;
  }
  dispose(){this.disposed=true;}
  forceContextLoss(){this.lost=true;}
}

if (import.meta.main) test("the scene observer distinguishes the main camera from the inset",()=>{
  const renderer=new WebGLRenderer();
  const camera=new THREE.PerspectiveCamera();
  camera.position.z=4;
  renderer.render(new THREE.Scene(),camera);
  renderer.setScissorTest(true);
  renderer.render(new THREE.Scene(),new THREE.PerspectiveCamera());
  assert.equal(renderer.camera,camera);
  assert.equal(renderer.submitted,1);
  assert.equal(renderer.axes,1);
  assert.equal(camera.matrixWorld.elements[14],4);
});
