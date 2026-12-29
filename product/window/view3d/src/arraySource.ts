import type { NativeModelView, NativeRecord, ResultBasis, SolveIdentity, SolvedView, ViewArray, ViewQuantity, ViewReading } from "@swbpipe/app";
import { publicationKey, verifyPublication } from "./resultGroups.js";
import { field, unitless, type Vec3 } from "./geometry.js";

export type Readings = ReadonlyMap<string,ViewArray>;
export type ViewHost = Readonly<{
  offered: ReadonlyMap<string,{operation?:object}>;
  send:(name:string,source:string,expected:{model:number})=>Promise<unknown>;
}>;
export type Preview = Readonly<{solve:string;revision:number;name?:string}>;
type Term = Readonly<{id:string;factor:number}>;
type Operand = Term & Readonly<{rows:ReadonlyMap<string,ViewReading>}>;
export type Sources = Readonly<{view:SolvedView;basis:ResultBasis;arrays:Readings;
  operands?:readonly Operand[]; sums?:ReadonlyMap<string,readonly Operand[]>}>;

export const displacementKinds = [
  "global_nodal_displacement_x", "global_nodal_displacement_y", "global_nodal_displacement_z",
] as const;
export const reactionKind = "support_reaction_component_v2";
export const rotationKinds = ["global_nodal_rotation_x","global_nodal_rotation_y","global_nodal_rotation_z"];
const vectorKinds=new Set([...displacementKinds,...rotationKinds,reactionKind]);
export type Axis = keyof Vec3;
export const directions:readonly [Axis,Axis,Axis] = ["x","y","z"];

export function cases(view:NativeModelView):ResultBasis[] {
  return view.document.records.flatMap(({kind,id})=>{
    switch (kind) {
      case "case": return [{ref_type:"load_case",ref_id:id}];
      case "combination": case "envelope": return [{ref_type:kind,ref_id:id}];
      default: return [];
    }
  });
}
export const caseName=(basis:ResultBasis)=>basis.ref_type+":"+basis.ref_id;

export async function solvedView(host:ViewHost,wanted:Preview,revision:number):Promise<SolvedView> {
  const request = {solve:wanted.solve, revision:wanted.revision};
  const view=await host.send("read_solved_view",JSON.stringify(request),{model:revision}) as SolvedView;
  if (view.solve!==wanted.solve || view.revision!==wanted.revision || view.geometry.revision!==wanted.revision ||
      view.current!==(wanted.revision===revision) || !view.state) {
    throw Error("The selected solve and geometry do not agree.");
  }
  return view;
}

export function sameSolve(actual:SolveIdentity,view:SolveIdentity) {
  return actual.solve===view.solve && actual.revision===view.revision && actual.state===view.state;
}

export function verifyArray(array:ViewArray,kind:string,view:SolvedView,basis:ResultBasis|null) {
  if (!sameSolve(array.identity,view) || array.current!==view.current) {
    throw Error("The array belongs to another solve or revision.");
  }
  const ids=new Set<string>();
  let ordinal=-1;
  for (const entry of array.entries) {
    const row=entry.row;
    if (!Number.isSafeInteger(entry.ordinal) || entry.ordinal<=ordinal || row.kind!==kind || !row.id || ids.has(row.id) ||
        row.basis_ref?.ref_type!==basis?.ref_type || row.basis_ref?.ref_id!==basis?.ref_id) {
      throw Error("Unexpected array member for "+(basis ? caseName(basis) : "model")+", "+kind);
    }
    ordinal=entry.ordinal;
    ids.add(row.id);
    if (row.value===null) {
      if (entry.si_value!==null || entry.shown!==null || entry.si_shown!==null) {
        throw Error("An absent reading cannot supply a label or component.");
      }
    } else if (!Number.isFinite(row.value) || !Number.isFinite(entry.si_value) || !entry.shown || !entry.si_shown) {
      throw Error("Incomplete native reading for "+row.id);
    }
  }
}

// Why: A shared sum can occur along many paths. Visit each definition once, without recursing or expanding paths.
function signedPlan(records:readonly NativeRecord[],root:string) {
  const definitions=new Map<string,NativeRecord>();
  const terms=new Map<string,NativeRecord[]>();
  for (const record of records) {
    if (record.kind==="term") {
      const owner=field(record,"combination");
      if (!owner) continue;
      if (!terms.has(owner)) terms.set(owner,[]);
      terms.get(owner)!.push(record);
    } else if (["case","combination","envelope"].includes(record.kind)) {
      if (definitions.has(record.id)) return;
      definitions.set(record.id,record);
    }
  }
  const plan=new Map<string,Term[]|null>();
  const termIds=new Set<string>();
  const active=new Set<string>();
  const stack:(string|{id:string;inputs:Term[]})[]=[root];
  while (stack.length) {
    const next=stack.pop()!;
    if (typeof next!=="string") {
      active.delete(next.id);
      plan.set(next.id,next.inputs);
      continue;
    }
    if (plan.has(next)) continue;
    const record=definitions.get(next);
    if (record?.kind==="case" && next!==root) {
      plan.set(next,null);
      continue;
    }
    if (active.has(next) || record?.kind!=="combination" || field(record,"method")!=="algebraic") return;
    active.add(next);
    const inputs:Term[]=[];
    const seen=new Set<string>();
    stack.push({id:next,inputs});
    for (const term of terms.get(next) ?? []) {
      const id=field(term,"operand");
      const factor=unitless(term,"factor");
      if (!id || seen.has(id) || termIds.has(term.id) || factor===undefined) return;
      termIds.add(term.id);
      seen.add(id);
      inputs.push({id,factor});
      stack.push(id);
    }
    if (!inputs.length && next!==root) return;
  }
  return plan;
}

export async function readArrays(host:ViewHost,view:SolvedView,basis:ResultBasis,revision:number,
  kinds:readonly string[]):Promise<Sources> {
  // Why: Scanning every publication for every operand makes a long chain quadratic.
  const catalogue=new Map<string,Map<string,ViewQuantity>>();
  for (const item of view.quantities ?? []) {
    const name=item.basis ? caseName(item.basis) : "";
    if (!catalogue.has(name)) catalogue.set(name,new Map());
    const group=catalogue.get(name)!;
    const key=publicationKey(item);
    if (group.has(key)) throw Error("Ambiguous published quantity "+key);
    group.set(key,item);
  }
  async function read(target:ResultBasis,keys:readonly string[]) {
    const arrays=new Map<string,ViewArray>();
    const list=catalogue.get(caseName(target));
    for (const key of new Set(keys)) {
      const item=list?.get(key) ?? catalogue.get("")?.get(key);
      if (view.quantities && !item) continue;
      const kind=item?.kind ?? key;
      const source=item ? item.basis : target;
      const request={solve:view.solve,revision:view.revision,basis:source ?? {model:true},kind};
      const response=await host.send("read_view_array",JSON.stringify(request),{model:revision}) as ViewArray;
      verifyArray(response,kind,view,source);
      if (item) verifyPublication(response,item);
      arrays.set(key,response);
    }
    return arrays;
  }
  const arrays=await read(basis,kinds);
  if (basis.ref_type!=="combination") return {view,basis,arrays};
  const plan=signedPlan(view.document.records,basis.ref_id);
  if (!plan) return {view,basis,arrays};
  const inputs=view.quantities ? kinds.filter(kind=>vectorKinds.has(kind)) : kinds;
  const sums=new Map<string,Operand[]>();
  const sources=new Map<string,Map<string,ViewReading>>();
  for (const [id,terms] of plan) {
    if (terms) sums.set(id,terms.map(term=>({...term,rows:sources.get(term.id)!})));
    if (id===basis.ref_id) continue;
    const input=await read({ref_type:terms ? "combination" : "load_case",ref_id:id},inputs);
    const rows=new Map<string,ViewReading>();
    for (const [kind,array] of input) {
      const places=new Set<string>();
      for (const entry of array.entries) {
        const row=entry.row;
        if (rows.has(row.id)) throw Error("Ambiguous operand source "+row.id);
        if (vectorKinds.has(kind)) {
          if (array.combine!=="signed_component" || array.place!==(kind===reactionKind ? "support" : "node")) continue;
          const place=JSON.stringify([row.entity_ref,row.metadata?.component]);
          if (places.has(place)) throw Error("Ambiguous operand component at "+row.entity_ref);
          places.add(place);
        }
        rows.set(row.id,entry);
      }
    }
    sources.set(id,rows);
  }
  const operands=sums.get(basis.ref_id);
  sums.delete(basis.ref_id);
  return {view,basis,arrays,operands,sums};
}

/** Attach new quantities only to the exact view and ordered terms used for the original request. */
export function addQuantities(current:Sources,more:Sources): Sources {
  if (current.view!==more.view || current.basis!==more.basis ||
      current.operands?.length!==more.operands?.length) {
    throw Error("The additional readings belong to a different solve or basis.");
  }
  const arrays=new Map(current.arrays);
  for (const [kind,array] of more.arrays) {
    if (arrays.has(kind)) throw Error("Duplicate quantity "+kind);
    arrays.set(kind,array);
  }
  const merged=new Map<string,Map<string,ViewReading>>();
  function merge(terms:readonly Operand[],extra?:readonly Operand[]) {
    if (!extra || terms.length!==extra.length) throw Error("The combination terms changed.");
    return terms.map((term,i)=>{
      const next=extra[i];
      if (next.id!==term.id || next.factor!==term.factor) throw Error("The combination terms changed.");
      let rows=merged.get(term.id);
      if (!rows) {
        rows=new Map(term.rows);
        for (const [id,row] of next.rows) {
          if (rows.has(id)) throw Error("Ambiguous operand source "+id);
          rows.set(id,row);
        }
        merged.set(term.id,rows);
      }
      return {...term,rows};
    });
  }
  if (current.sums?.size!==more.sums?.size) throw Error("The combination terms changed.");
  const sums=new Map<string,readonly Operand[]>();
  for (const [id,terms] of current.sums ?? []) sums.set(id,merge(terms,more.sums?.get(id)));
  const operands=current.operands && merge(current.operands,more.operands);
  return {...current,arrays,operands,sums:current.sums && sums};
}

export type VectorComponent = Readonly<{
  key:string;
  reading:ViewReading;
  signed:boolean;
}>;

const linearSign="positive value follows explicit user linear combination of matching source result sign conventions";

export function signedComponent(source:Sources,array:ViewArray,entry:ViewReading,
  basis:string,sign:(value:string)=>boolean) {
  const meta=entry.row.metadata;
  if (!meta) return false;
  if (array.combine!=="signed_component" || meta.coordinate_system!=="global" ||
      meta.location!=="node" || entry.si_value===null) return false;
  switch (source.basis.ref_type) {
    case "load_case": return meta.basis===basis && sign(meta.sign_convention);
    case "combination": break;
    default: return false;
  }
  // Why: Each published row names its immediate inputs in term order. Only the leaves establish the body and sign.
  const pending=new Map([[source.basis.ref_id,entry]]);
  const owners=new Map([[entry.row.id,source.basis.ref_id]]);
  for (const [id,value] of pending) {
    const terms=id===source.basis.ref_id ? source.operands : source.sums?.get(id);
    const row=value.row;
    const refs=row.source_result_refs;
    if (row.basis_ref?.ref_type!=="combination" || row.basis_ref.ref_id!==id ||
        row.metadata?.basis!=="explicit_user_linear_combination" || row.metadata.sign_convention!==linearSign ||
        !terms?.length || refs?.length!==terms.length || new Set(refs).size!==terms.length) return false;
    for (const [i,term] of terms.entries()) {
      const input=term.rows.get(refs[i]);
      const m=input?.row.metadata;
      const nested=source.sums?.has(term.id);
      if (!input || !m || input.row.id!==refs[i] || input.si_value===null || input.si_unit!==entry.si_unit ||
          input.row.kind!==entry.row.kind || input.row.unit!==entry.row.unit ||
          input.row.entity_ref!==entry.row.entity_ref || input.row.basis_ref?.ref_id!==term.id ||
          input.row.basis_ref.ref_type!==(nested ? "combination" : "load_case") ||
          m.component!==meta.component || m.location!=="node" || m.coordinate_system!=="global") return false;
      if (owners.has(input.row.id) && owners.get(input.row.id)!==term.id) return false;
      owners.set(input.row.id,term.id);
      if (nested) {
        if (pending.has(term.id) && pending.get(term.id)!==input) return false;
        pending.set(term.id,input);
      } else if (m.basis!==basis || !sign(m.sign_convention)) return false;
    }
  }
  return true;
}

export function triple(axes: readonly VectorComponent[]) {
  const [x,y,z]=axes;
  if (axes.length!==3 || !axes.every(axis=>axis.signed)) return null;
  return {x:x.reading.si_value!,y:y.reading.si_value!,z:z.reading.si_value!};
}

export function shown(component:VectorComponent,si:boolean) {
  return (si ? component.reading.si_shown : component.reading.shown) ?? "Unavailable";
}
