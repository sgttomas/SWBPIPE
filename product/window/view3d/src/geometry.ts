import type { NativeModelView, NativeRecord, SelectionKey } from "@swbpipe/app";

export type Vec3 = Readonly<{x:number;y:number;z:number}>;
// Why: An unfinished model may not have an up direction. Its initial camera has always used +Y.
export const initialUp: Vec3 = {x:0,y:1,z:0};
const vertical = new Map<string,Vec3>([
  ["+X",{x:1,y:0,z:0}], ["-X",{x:-1,y:0,z:0}],
  ["+Y",initialUp], ["-Y",{x:0,y:-1,z:0}],
  ["+Z",{x:0,y:0,z:1}], ["-Z",{x:0,y:0,z:-1}],
]);

export function below(point:Vec3, up:Vec3, distance:number):Vec3 {
  return {x:point.x-up.x*distance, y:point.y-up.y*distance, z:point.z-up.z*distance};
}
export type Bounds3 = Readonly<{min:Vec3;max:Vec3}>;
export type EntityRef = Readonly<{type:"node"|"pipe"|"support"|"component"|"load";id:string}>;
export type EntityKey = string;
export type Member = Readonly<{id:string;from:string;to:string}>;
export type Fitting = Member & Readonly<{kind:string;position:Vec3;branch?:string}>;
export type Restraint = Readonly<{id:string;node:string;family:string}>;
export type Site = Readonly<{id:string;position:Vec3}>;
type Primitive = Site | Member | Fitting | Restraint | Pick<Restraint,"id"|"node">;
type Drawn = Readonly<{
  ref: EntityRef;
  selection: SelectionKey;
  record: Primitive;
  anchor: Vec3;
  geometryBounds: Bounds3;
}>;

/** Spatial data for the lifetime of one native revision. Coordinates are always in metres. */
export type GeometryIndex = Readonly<{
  revision:number;
  up:Vec3;
  entities: ReadonlyMap<EntityKey,Drawn>;
  treeOrder: readonly EntityKey[];
  visibilityEligibleKeys: ReadonlySet<EntityKey>;
  invalidGeometry: ReadonlyMap<EntityKey,string>;
  geometryBounds: Bounds3|null;
  spatialChunks: readonly {bounds:Bounds3;entityKeys:readonly EntityKey[]}[];
  nodes: readonly Site[];
  members: readonly Member[];
  supports: readonly Restraint[];
  components: readonly Fitting[];
}>;

export const entityKey = (ref:EntityRef | {type:"project";id:string}) => JSON.stringify([ref.type,ref.id]);
export function entityRefFromKey(key: EntityKey):EntityRef {
  const [type,id]=JSON.parse(key);
  return {type,id};
}

export function boundsIntersect(a:Bounds3,b:Bounds3) {
  return a.min.x<=b.max.x && a.max.x>=b.min.x &&
    a.min.y<=b.max.y && a.max.y>=b.min.y && a.min.z<=b.max.z && a.max.z>=b.min.z;
}

function span(a:Vec3,b:Vec3):Bounds3 {
  return {min:{x:Math.min(a.x,b.x),y:Math.min(a.y,b.y),z:Math.min(a.z,b.z)},
          max:{x:Math.max(a.x,b.x),y:Math.max(a.y,b.y),z:Math.max(a.z,b.z)}};
}
function middle(a:Vec3,b:Vec3):Vec3 {
  return {x:a.x/2+b.x/2,y:a.y/2+b.y/2,z:a.z/2+b.z/2};
}

export function isText(value:unknown):value is string {
  return typeof value==="string";
}

export function field(row:NativeRecord|undefined,key:string):string|undefined {
  const item=row?.fields[key]?.entered?.value;
  return isText(item) ? item : undefined;
}

type Measure = Readonly<{value:number;unit:string}>;

function isMeasure(value:unknown):value is Measure {
  const q=value as Partial<Measure>|undefined;
  if (!q) return false;
  return isText(q.unit) && Boolean(q.unit) && Number.isFinite(q.value);
}

export function measure(row:NativeRecord|undefined,key:string):Measure|undefined {
  const item=row?.fields[key]?.entered?.value;
  return isMeasure(item) ? item : undefined;
}

export function unitless(row:NativeRecord|undefined,key:string):number|undefined {
  const reading=measure(row,key);
  if (!reading) return;
  if (reading.unit==="1") return reading.value;
}

export function coordinates(values: readonly (number|null|undefined)[]):values is readonly [number,number,number] {
  return values.length===3 && values.every(Number.isFinite);
}

export function endpoints(nodes:ReadonlyMap<string,Vec3>,member:Member):{from:Vec3;to:Vec3}|undefined {
  const from=nodes.get(member.from);
  const to=nodes.get(member.to);
  if (!from) return;
  if (!to) return;
  return {from,to};
}

export function geometry(view: NativeModelView):GeometryIndex {
  const {revision,points,connections}=view.geometry;
  if (revision!==view.revision) throw Error("The geometry belongs to another model revision.");
  const records=new Map(view.document.records.map(row=>[row.id,row]));
  const replaced=new Set(view.document.records.filter(s=>s.kind==="expansion_joint").map(row=>field(row,"replaces_span")));
  const entities=new Map<EntityKey,Drawn>();
  const invalidGeometry=new Map<EntityKey,string>();
  const nodes:Site[]=[],members:Member[]=[],supports:Restraint[]=[],components:Fitting[]=[];
  const positions=new Map<string,Vec3>();
  const spatialChunks:{bounds:Bounds3;entityKeys:EntityKey[]}[]=[];
  let geometryBounds:Bounds3|null=null;
  function put(ref: EntityRef,kind:string,record:Primitive,a:Vec3,b=a) {
    const key=entityKey(ref);
    const bounds=span(a,b);
    entities.set(key,{ref,selection:{kind,id:ref.id},record,anchor:middle(a,b),geometryBounds:bounds});
    const chunk=spatialChunks.at(-1);
    if (chunk && chunk.entityKeys.length<128) {
      chunk.entityKeys.push(key);
      chunk.bounds=span(span(chunk.bounds.min,bounds.min).min,span(chunk.bounds.max,bounds.max).max);
    } else spatialChunks.push({bounds,entityKeys:[key]});
    geometryBounds=geometryBounds ?
      span(span(geometryBounds.min,bounds.min).min,span(geometryBounds.max,bounds.max).max) : bounds;
  }
  for(const {id,metres} of points) {
    const ref={type:"node",id} as const;
    const position=coordinates(metres) ? {x:metres[0],y:metres[1],z:metres[2]} : undefined;
    if(!position){
      invalidGeometry.set(entityKey(ref),"Incomplete or invalid geometry");
      continue;
    }
    if (!Object.values(position).every(n=>Number.isFinite(Math.fround(n)))) {
      invalidGeometry.set(entityKey(ref),"Beyond the Float32 presentation range");
      continue;
    }
    const site={id,position};
    positions.set(id,position);
    nodes.push(site);
    put(ref,"node",site,position);
  }
  for (const {kind,id,nodes:ends} of connections) {
    if (replaced.has(id)) continue;
    const straight=kind==="pipe";
    if (kind==="point_load" || kind==="occasional_load") {
      const at=positions.get(ends.node);
      if (at && records.get(id)?.kind===kind) put({type:"load",id},kind,{id,node:ends.node},at);
      continue;
    }
    if (kind==="support") {
      const at=positions.get(ends.node);
      const row=records.get(id);
      const key={type:"support",id} as const;
      if (at && row?.kind===kind) {
        const support={id,node:ends.node,family:field(row,"family") ?? "undefined"};
        supports.push(support);
        put(key,kind,support,at);
      } else invalidGeometry.set(entityKey(key),"Incomplete or invalid geometry");
      continue;
    }
    if (!("from_node" in ends || "to_node" in ends)) continue;
    const ref:EntityRef={type:straight?"pipe":"component",id};
    const member={id,from:ends.from_node,to:ends.to_node};
    const span=endpoints(positions,member);
    if (!span) {
      invalidGeometry.set(entityKey(ref),"Incomplete or invalid geometry");
      continue;
    }
    const {from,to}=span;
    if (ref.type==="pipe") {
      members.push(member);
      put(ref,kind,member,from,to);
    } else {
      const fitting={...member,kind,position:middle(from,to),branch:ends.branch_node};
      components.push(fitting);
      put(ref,kind,fitting,from,to);
    }
  }
  const treeOrder=[...entities.keys()];
  const up = vertical.get(field(view.document.project,"up") ?? "+Y");
  if (!up) throw Error("Unknown project up direction");
  return {revision,up,entities,invalidGeometry,treeOrder,visibilityEligibleKeys:new Set(treeOrder),geometryBounds,
    spatialChunks,nodes,members,supports,components};
}

export function selectionKeys(index:GeometryIndex,selected?:SelectionKey):EntityKey[] {
  if (!selected) return [];
  const result:EntityKey[]=[];
  for (const [key,drawn] of index.entities) {
    if (drawn.selection.id===selected.id && drawn.selection.kind===selected.kind) result.push(key);
  }
  return result;
}
