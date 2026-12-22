import type { NativeModelView, ResultBasis, SolveIdentity, SolvedView, ViewArray, ViewReading } from "@swbpipe/app";
import { availableFor, verifyPublication, type Publication } from "./resultGroups.js";
import { field, unitless, type Vec3 } from "./geometry.js";

export type Readings = ReadonlyMap<string,ViewArray>;
export type ViewHost = Readonly<{
  offered: ReadonlyMap<string,{operation?:object}>;
  send:(name:string,source:string,expected:{model:number})=>Promise<unknown>;
}>;
export type Preview = Readonly<{solve:string;revision:number;name?:string}>;
type Operand = Readonly<{id:string;factor:number;rows:ReadonlyMap<string,ViewReading>}>;
export type Sources = Readonly<{view:SolvedView;basis:ResultBasis;arrays:Readings;operands?:readonly Operand[]}>;

export const displacementKinds = [
  "global_nodal_displacement_x", "global_nodal_displacement_y", "global_nodal_displacement_z",
] as const;
export const reactionKind = "support_reaction_component_v2";
export const rotationKinds = ["global_nodal_rotation_x","global_nodal_rotation_y","global_nodal_rotation_z"];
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

function sameSolve(actual:SolveIdentity,view:SolvedView) {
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

type ModelPage=Readonly<{
  identity:SolveIdentity; current:boolean; offset:number; total:number; rows:readonly Pick<ViewReading,"row"|"ordinal">[];
}>;

function modelLabel(value:number,unit:string) {
  // Why: The table rounds a midpoint to even. JavaScript rounds it away from zero.
  const [full]=Math.abs(value).toExponential(100).split("e");
  const [rounded,power]=Math.abs(value).toExponential(5).split("e");
  const digits=/^\d\.\d{4}[02468]50+$/.test(full) ? full.slice(0,7) : rounded;
  const exponent=Number(power);
  const label=exponent>=-4 && exponent<6 ? Number(digits+"e"+power).toFixed(5-exponent) : digits+"e"+exponent;
  return (value<0 || Object.is(value,-0) ? "-" : "")+label+" "+unit;
}

async function readModelInputs(host:ViewHost,view:SolvedView,item:Publication,revision:number):Promise<ViewArray> {
  const entries:ViewReading[]=[];
  while (entries.length<item.count) {
    const query={offset:entries.length,limit:1000,filter:{case:"unstated",kinds:[item.kind]}};
    const request={solve:view.solve,revision:view.revision,query};
    const page=await host.send("read_result_page",JSON.stringify(request),{model:revision}) as ModelPage;
    if (!sameSolve(page.identity,view) || page.current!==view.current || page.offset!==query.offset ||
        page.total!==item.count || !page.rows.length) throw Error("Incomplete model inputs for "+item.quantity);
    for (const {ordinal,row} of page.rows) {
      const shown=row.value===null ? null : modelLabel(row.value,row.unit);
      entries.push({ordinal,row,shown,si_unit:row.unit,si_shown:shown,si_value:row.value});
    }
  }
  return {...item,identity:view,current:view.current,entries};
}

export async function readArrays(host:ViewHost,view:SolvedView,basis:ResultBasis,revision:number,
  kinds:readonly string[]):Promise<Sources> {
  const arrays=new Map<string,ViewArray>();
  const list=availableFor(view,basis);
  for(const kind of new Set(kinds)) {
    const item=list?.find(entry=>entry.kind===kind);
    if (list && !item) continue;
    const request={solve:view.solve,revision:view.revision,basis:item ? item.basis : basis,kind};
    const response=item && !item.basis ? await readModelInputs(host,view,item,revision) :
      await host.send("read_view_array",JSON.stringify(request),{model:revision}) as ViewArray;
    verifyArray(response,kind,view,request.basis);
    if (item) verifyPublication(response,item);
    arrays.set(kind,response);
  }
  if (basis.ref_type!=="combination") return {view,basis,arrays};
  const records=view.document.records;
  const combo=records.find(row=>row.id===basis.ref_id && row.kind==="combination");
  if (field(combo,"method")!=="algebraic") return {view,basis,arrays};
  const terms=records.filter(row=>row.kind==="term" && field(row,"combination")===basis.ref_id);
  const inputs=view.quantities ? kinds.filter(kind=>displacementKinds.some(k=>k===kind) ||
    rotationKinds.includes(kind) || kind===reactionKind) : kinds;
  const operands:Operand[]=[];
  for (const term of terms) {
    const id=field(term,"operand");
    const factor=unitless(term,"factor");
    if (factor===undefined) return {view,basis,arrays};
    if (!id) return {view,basis,arrays};
    if (!records.some(r=>r.kind==="case" && r.id===id)) return {view,basis,arrays};
    const input=await readArrays(host,view,{ref_type:"load_case",ref_id:id},revision,inputs);
    const rows=new Map<string,ViewReading>();
    for (const array of input.arrays.values()) {
      for (const row of array.entries) {
        if (rows.has(row.row.id)) throw Error("Ambiguous operand source "+row.row.id);
        rows.set(row.row.id,row);
      }
    }
    operands.push({id,factor,rows});
  }
  return {view,basis,arrays,operands};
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
  const operands=current.operands?.map((term,i)=>{
    const next=more.operands![i];
    if (next.id!==term.id || next.factor!==term.factor) throw Error("The combination terms changed.");
    const rows=new Map(term.rows);
    for (const [id,row] of next.rows) {
      if (rows.has(id)) throw Error("Ambiguous operand source "+id);
      rows.set(id,row);
    }
    return {...term,rows};
  });
  return {...current,arrays,operands};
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
  if (meta.basis!=="explicit_user_linear_combination" || meta.sign_convention!==linearSign) return false;
  const terms=source.operands;
  if (!terms) return false;
  const refs=entry.row.source_result_refs;
  if (!refs) return false;
  if (!terms.length || refs.length!==terms.length) return false;
  return terms.every((operand,i)=>{
    const value=operand.rows.get(refs[i]);
    if (!value) return false;
    const parent=value.row.metadata;
    if (!parent) return false;
    return value.si_value!==null && value.si_unit===entry.si_unit && value.row.kind===entry.row.kind &&
      value.row.entity_ref===entry.row.entity_ref && parent.component===meta.component &&
      parent.basis===basis && parent.location==="node" && parent.coordinate_system==="global" &&
      sign(parent.sign_convention);
  });
}

export function triple(axes: readonly VectorComponent[]) {
  const [x,y,z]=axes;
  if (axes.length!==3 || !axes.every(axis=>axis.signed)) return null;
  return {x:x.reading.si_value!,y:y.reading.si_value!,z:z.reading.si_value!};
}

export function shown(component:VectorComponent,si:boolean) {
  return (si ? component.reading.si_shown : component.reading.shown) ?? "Unavailable";
}
