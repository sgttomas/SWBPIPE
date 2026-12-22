import type { SelectionKey } from "@swbpipe/app";
import * as THREE from "three";
import { entityKey, selectionKeys, type Bounds3, type EntityKey, type GeometryIndex, type Vec3 } from "./geometry.js";
import { drawModel, drawResults, referenceGroundFromBounds, type Overlays } from "./layers.js";
import { reactionLeaders } from "./reactionLeaders.js";
import { authoredToLocal, createRenderTransform, fitSelectionPlan, localBounds, pointPickPrimitives } from "./viewportSelection.js";
import { viewFrame } from "./viewFrame.js";
import { alongViewPose, fitApplied, initialCameraRuleState, personMovedCamera, refitForCanvas, standardViewApplied,
  standardViewPose, type CameraPose, type StandardView } from "./viewportCameraRule.js";
import { applyColours, VIEWPORT_PALETTE_THEMES, type ViewportPaletteTheme } from "./viewportPalette.js";
import { ViewportResource, type ViewportContextStatus, type ViewportResourceOptions } from "./viewportResource.js";
import { SelectionPresentationBinding } from "./selectionPresentationBinding.js";
import { colourTable } from "./resultColourOverlay.js";
import { deriveViewportVisibility } from "./viewportVisibility.js";
import type { ViewportSizeWatch } from "./viewportSizeWatch.js";

export type ViewOptions = Readonly<{
  grid: boolean;
  ghost: boolean;
  hidden: ReadonlySet<EntityKey>;
  isolate: ReadonlySet<EntityKey> | null;
  radii: ReadonlyMap<EntityKey,number>;
}>;

function registerThemes(host: HTMLElement) {
  const sheets = Array.from(host.ownerDocument.styleSheets);
  for (const theme of VIEWPORT_PALETTE_THEMES) {
    const selector = `[data-theme="${theme}"]`;
    const rule = sheets.flatMap(sheet => Array.from(sheet.cssRules)).find((rule):rule is CSSStyleRule =>
      rule instanceof CSSStyleRule && rule.selectorText.includes(selector));
    if (!rule) throw Error("Missing " + theme + " drawing colours.");
    applyColours(rule.style, theme);
  }
}

function applyCameraPose(resource: ViewportResource, pose: CameraPose) {
  resource.cancelNavigation();
  resource.camera.position.set(pose.position.x, pose.position.y, pose.position.z);
  resource.controls.target.set(pose.target.x, pose.target.y, pose.target.z);
  resource.camera.near = pose.near;
  resource.camera.far = pose.far;
  resource.camera.lookAt(pose.target.x, pose.target.y, pose.target.z);
  resource.camera.updateProjectionMatrix();
  resource.controls.update();
  resource.markCameraProjectionChanged();
  resource.scheduler.invalidate();
}

export class Drawing {
  private readonly binding = new SelectionPresentationBinding();
  private rule = initialCameraRuleState();
  private bounds: Bounds3 | null = null;
  private index?: GeometryIndex;
  private generation = 0;
  private pendingLocation?:readonly EntityKey[];
  private hadSelection=false;
  private appliedRadii: ViewOptions["radii"] = new Map();
  private hidden: ReadonlySet<EntityKey> = new Set();
  private dimmed: ReadonlySet<EntityKey> = new Set();
  private ghost: ReadonlySet<EntityKey> = new Set();
  private leaders?: THREE.Group;
  private readonly paint = () => {
    const explicit = document.documentElement.dataset.theme;
    const theme:ViewportPaletteTheme = explicit === "dark" || (!explicit && this.dark.matches) ? "dark" : "light";
    applyColours(getComputedStyle(this.resource.host),theme);
    this.resource.setThemePresentation(theme);
  };

  private constructor(readonly resource:ViewportResource, private readonly watch:ViewportSizeWatch,
    private readonly dark:MediaQueryList, private readonly themeChange:MutationObserver) {}

  static open(host:HTMLDivElement, watch:ViewportSizeWatch,
    status:(state:ViewportContextStatus)=>void, rendered:(revision:number)=>void, up?:Vec3):Drawing {
    registerThemes(host);
    const dark=window.matchMedia("(prefers-color-scheme: dark)");
    const changes=new MutationObserver(()=>drawing.paint());
    const events:ViewportResourceOptions={onContextStatus:status,up};
    const drawing=new Drawing(new ViewportResource(host,events),watch,dark,changes);
    try {
      drawing.connect(events,rendered);
      return drawing;
    } catch (error) {
      drawing.dispose();
      throw error;
    }
  }

  private connect(events:ViewportResourceOptions,rendered:(revision:number)=>void) {
    let shown = 0;
    const listeners:ViewportResourceOptions = {
      onAfterMainFrame: (resource, _time, sequence) => {
        this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);
        if (this.index && shown !== this.generation) {
          shown = this.generation;
          rendered(this.index.revision);
        }
      },
      onResize: (resource,width,height) => {
        if (this.pendingLocation) {
          this.locate(this.pendingLocation);
          return;
        }
        const previous=refitForCanvas(this.rule,width,height);
        if (previous) this.fitCamera(undefined,previous.keys);
        // Why: Resizing clears the buffer even when the camera still fits and WebKit has paused animation.
        else resource.presentChange();
      },
      onCameraMovedByPerson: () => { this.restoreSupports(); this.rule = personMovedCamera(this.rule); },
      onRestore: () => { this.paint(); this.resource.scheduler.invalidate(); },
    };
    Object.assign(events,listeners);
    this.resource.renderer.domElement.tabIndex = 0;
    this.resource.renderer.domElement.setAttribute("aria-label", "Pipe geometry");
    this.paint();
    this.themeChange.observe(document.documentElement,{attributes:true,attributeFilter:["data-theme"]});
    this.dark.addEventListener("change",this.paint);
    this.watch.attach(this.resource.observeSize.bind(this.resource));
  }

  fitCamera(standard?:StandardView,keys?:readonly EntityKey[]) {
    this.restoreSupports();
    this.position(standard, keys);
    this.resource.presentChange();
  }

  /** Leave the person's view intact when the entire target fits and is legible. */
  locate(keys:readonly EntityKey[]) {
    const {host,camera,origin,labelObstacles}=this.resource;
    const width=host.clientWidth, height=host.clientHeight;
    this.pendingLocation=undefined;
    if (!this.index) return;
    const plan=fitSelectionPlan(this.index,keys,this.hidden,this.appliedRadii);
    if (!plan) return;
    if (!width || !height) {this.pendingLocation=keys;return;}
    this.leaveLoadProfile();
    // Why: The result panel can change the canvas width before ResizeObserver runs.
    if (camera.aspect!==width/height) this.resource.resize();
    camera.updateMatrixWorld();
    const {min,max}=localBounds(plan.bounds,origin);
    const pixels=new THREE.Box2();
    for (const x of [min.x,max.x]) for (const y of [min.y,max.y]) for (const z of [min.z,max.z]) {
      const p=new THREE.Vector3(x,y,z).project(camera);
      if (!(Math.abs(p.z)<=1)) return this.fitCamera(undefined,keys);
      pixels.expandByPoint(new THREE.Vector2((1+p.x)*width/2,(1-p.y)*height/2));
    }
    const size=pixels.getSize(new THREE.Vector2());
    const {min:a,max:b}=pixels;
    const obscured=labelObstacles.some(box=>a.x<box.right && b.x>box.left && a.y<box.bottom && b.y>box.top);
    // Why: The load ring reaches eleven pixels beyond its anchor.
    if (obscured || a.x<12 || a.y<12 || b.x>width-12 || b.y>height-12 || Math.max(size.x,size.y)<16) {
      this.fitCamera(undefined,keys);
    }
  }

  private restoreSupports() {
    if (!this.resource.loadProfile) return false;
    if (this.leaders) this.resource.replaceLayer(this.leaders,[]);
    this.resource.setVisibilityPresentation(this.hidden,this.dimmed);
    this.resource.loadProfile=undefined;
    return true;
  }

  leaveLoadProfile() {
    if (this.restoreSupports()) this.resource.presentChange();
  }

  /** Look perpendicular to both signed vectors without rotating any model coordinate. */
  fitLoads(id:string,[first,second]:readonly Vec3[]) {
    const key=entityKey({type:"support",id});
    const site=this.index?.entities.get(key);
    if (!site) return;
    if (!first || this.hidden.has(key)) return;
    const {camera,origin}=this.resource;
    const target=new THREE.Vector3().copy(authoredToLocal(site.anchor,origin));
    const eye=new THREE.Vector3().crossVectors(first,second ?? camera.up);
    // Why: One vector or two parallel ones leave the viewing plane free to turn around that line.
    if (eye.lengthSq()<1e-12) eye.crossVectors(first,camera.up);
    if (eye.lengthSq()<1e-12) eye.setFromMatrixColumn(viewFrame(camera.up),2);
    // Why: Looking in from the support's side keeps a folded run behind the arrowheads.
    if (eye.dot(target)<0) eye.negate();
    eye.normalize();
    // Why: At the pole lookAt picks an arbitrary horizontal direction. Use the top view's azimuth.
    if (Math.abs(eye.dot(camera.up))===1) eye.addScaledVector(new THREE.Vector3().setFromMatrixColumn(viewFrame(camera.up),2),1e-6);
    const pose=new THREE.Matrix4().lookAt(eye,new THREE.Vector3(),camera.up);
    // Why: The longest arrow and its clearance extend 1.67 units from the support.
    const box=new THREE.Box3().setFromCenterAndSize(target,new THREE.Vector3(3.6,3.6,3.6));
    // Why: A displaced pipe can otherwise cover the force whose attachment is being inspected.
    const context=new Set([...this.dimmed,...this.ghost]);
    context.delete(key);
    for (const other of this.index!.supports) {
      if (other.id!==id) context.add(entityKey({type:"support",id:other.id}));
    }
    this.resource.setVisibilityPresentation(this.hidden,context);
    if (this.leaders) {
      const marks=reactionLeaders(this.resource.resultLayer,key,target);
      this.resource.replaceLayer(this.leaders,marks);
    }
    this.resource.loadProfile=key;
    this.rule=personMovedCamera(this.rule);
    applyCameraPose(this.resource,alongViewPose(new THREE.Quaternion().setFromRotationMatrix(pose),box,camera.fov,camera.aspect));
    this.resource.presentChange();
  }

  private position(standard?:StandardView,keys?:readonly EntityKey[]) {
    const { host,camera } = this.resource;
    const width=host.clientWidth, height=host.clientHeight;
    const view = standard ?? this.rule.standardView;
    let box = this.bounds;
    if (keys) {
      if (!this.index) return;
      const target=fitSelectionPlan(this.index,keys,this.hidden,this.appliedRadii);
      if (!target) return;
      box=localBounds(target.bounds,this.resource.origin);
    }
    const pose = view ? standardViewPose(view,box,camera.fov,camera.aspect,camera.up)
      : alongViewPose(camera.quaternion,box,camera.fov,camera.aspect);
    this.rule = standard ? standardViewApplied(this.rule,standard,width,height)
      : fitApplied(this.rule,keys ? "fit-selection" : "fit-model",width,height,keys);
    applyCameraPose(this.resource,pose);
  }

  show(index: GeometryIndex, overlays: Overlays, options: ViewOptions) {
    const r = this.resource;
    const differentModel=this.index!==index;
    const changed = differentModel || this.appliedRadii !== options.radii;
    const { hiddenKeys, dimmedKeys } = deriveViewportVisibility(index,options.hidden,options.isolate);
    this.hidden = hiddenKeys;
    if (changed) {
      this.generation++;
      this.index = index;
      this.appliedRadii = options.radii;
      const transform = createRenderTransform(index.geometryBounds);
      r.setOrigin(transform.origin);
      // Why: A load marks its attachment and must never intercept a pick of the node.
      const loads=[];
      for (const [key,item] of index.entities) {
        if (item.ref.type==="load") loads.push({key,ref:item.ref,center:authoredToLocal(item.anchor,r.origin),start:null,end:null});
      }
      r.setPointPrimitives(index,pointPickPrimitives(index,transform.origin),loads);
      r.setActualOdRadiusByPipe(options.radii);
      r.replaceLayer(r.modelLayer,drawModel(index,r.origin,options.radii));
      const ground = referenceGroundFromBounds(transform.localBounds,index.up);
      ground.name = "viewport-reference-ground";
      r.replaceLayer(r.diagnosticLayer,[ground]);
    }
    r.setAuxiliaryVisibility(options.grid,true);
    const results=drawResults(index,r.origin,options.radii,overlays,new Set([...hiddenKeys,...dimmedKeys]));
    this.leaders=overlays.reactions ? new THREE.Group() : undefined;
    if (this.leaders) results.push(this.leaders);
    r.replaceLayer(r.resultLayer,results);
    const colours = overlays.colours;
    const active = colours && colours.state === "available" ? colours : undefined;
    r.setResultColourPresentation(active ? colourTable(active) : null);
    r.setVisibilityPresentation(hiddenKeys,dimmedKeys);
    const ghost = options.ghost && overlays.deformation?.state === "available";
    // Why: Dimming the marked positions changes their colours relative to the key.
    const painted = active?.keys;
    const dim=new Set<EntityKey>();
    if (ghost) {
      for (const [key,item] of index.entities) {
        if (!painted?.has(key) && item.ref.type !== "support") dim.add(key);
      }
    }
    this.resource.loadProfile=undefined;
    this.dimmed=dimmedKeys;
    this.ghost=dim;
    r.setUndeformedGhostPresentation(dim);
    const box = new THREE.Box3().setFromObject(r.modelLayer).expandByObject(r.resultLayer);
    this.bounds = box.isEmpty() ? null : { min:box.min, max:box.max };
    if (differentModel) {
      if (this.rule.fitted || this.rule.standardView) this.position();
    } else if (this.rule.fitted) {
      this.position(undefined,this.rule.fitted.keys);
    }
    r.presentChange();
  }

  select(key?:SelectionKey) {
    if (!this.index) return;
    const keys=selectionKeys(this.index,key);
    if (this.pendingLocation?.some(id=>!keys.includes(id))) this.pendingLocation=undefined;
    const restored=this.restoreSupports();
    this.binding.apply(this.resource,this.generation,keys);
    const present=key || restored || this.hadSelection;
    this.hadSelection=keys.length>0;
    if (present) this.resource.presentChange();
  }

  hit(event: {clientX:number;clientY:number}):SelectionKey|undefined {
    if (!this.index) return;
    const ref = this.resource.pick(event);
    return ref ? this.index.entities.get(entityKey(ref))?.selection : undefined;
  }

  dispose() {
    this.themeChange.disconnect();
    this.dark.removeEventListener("change",this.paint);
    this.watch.detach();
    this.binding.clear();
    this.resource.dispose();
  }
}
