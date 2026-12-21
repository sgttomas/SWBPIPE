import type { NativeModelView } from "@swbpipe/app";
import { directions, type ViewHost } from "./arraySource.js";
import type { Vec3 } from "./geometry.js";
import { convertedRoutingPoint, routingConversionRequests, type DisplayQuantityResult } from "./viewportRouting.js";

export type RouteDraft = Record<string,string>;
export type PointName = "start" | "end";
export const runs = ["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint","rigid"];
export const supports = ["anchor","guide","line_stop","rest","gap","friction","linear_spring",
  "variable_spring_hanger","spring_hanger","constant_effort_support","snubber"];

export function nameOf(id:string) {
  const text = id.replaceAll("_"," ");
  return text.charAt(0).toUpperCase() + text.slice(1);
}

type Edit = {
  id:string;
  operation:string;
  arguments:{target:string;position:number;record?:string;values:Record<string,unknown>};
};
type Field = {key:string; form:"text"|"measure"|"choice"; options?: readonly string[]};
const words = (...names:string[]):Field[] => names.map(key=>({key,form:"text"}));
const quantities = (...names:string[]):Field[] => names.map(key=>({key,form:"measure"}));
const choice = (key:string,...options:string[]):Field => ({key,form:"choice",options});

function joint() {
  const modes = ["tx","ty","tz","rx","ry","rz"];
  const offsets = ["end_i_offset","end_j_offset","reference_translation","reference_rotation"];
  return [
    ...words("motion_basis","reference_state","end_i_axes","end_j_axes","joint_axes","source_reference",
      "measurement_restraints","basis_transform_reference","validity_statement","temperature_applicability"),
    ...quantities("installed_reference_temperature"),
    ...words("calibration","installed_geometry","stiffness_representation","stiffness_source_reference",
      "stiffness_measurement_restraints","stiffness_basis_transform_reference","pressure_model","hardware"),
    choice("includes_pressure_dependent_tangent","true","false"),
    ...quantities("translation_scale","rotation_scale",...offsets.flatMap(key=>directions.map(axis=>key+"_"+axis)),
      ...modes.flatMap((x,i)=>modes.slice(i).map(y=>"work_"+x+"_"+y))),
  ];
}

export function fieldsFor(kind:string):Field[] {
  switch (kind) {
    case "bend": return [...quantities("radius","angle","flexibility_in_plane","flexibility_out_of_plane"),
      ...words("geometry_source","modifier_source")];
    case "tee": case "branch": return [...words("branch_node","geometry_source","connection_type"),
      ...quantities("connection_angle","run_size","header_size")];
    case "valve": case "flange": case "reducer": case "rigid":
      return [...words("geometry_source","stiffness_behaviour_reference","modifier_source"),
        ...quantities("rigid_body_length","end_a_size","end_b_size","component_weight","centre_of_gravity_x",
          "centre_of_gravity_y","centre_of_gravity_z","stiffness_scale")];
    case "expansion_joint": return joint();
    case "rest": case "gap": return [choice("sense","positive","negative","both"),...quantities(...(kind==="gap"?["gap"]:[]))];
    case "friction": return quantities("friction_coefficient","reference_load");
    case "snubber": return [choice("snubber_response","rigid","elastic"),...quantities("snubber_stiffness")];
    case "linear_spring": return [choice("stiffness_axis","UX","UY","UZ"),...quantities("spring_stiffness")];
    case "spring_hanger": case "variable_spring_hanger": case "constant_effort_support":
      return [choice("hanger_type",kind),...words("source_reference"),...quantities("travel"),
        ...(kind==="constant_effort_support" ? quantities("constant_load") :
          [...fieldsFor("linear_spring"),...quantities("hot_load","cold_load","installed_load")])];
    default: return [];
  }
}

function required(draft:RouteDraft,key:string) {
  const value = draft[key];
  if (!value?.trim()) throw Error("Enter " + nameOf(key) + ".");
  return value;
}

function number(value:string,label:string) {
  if (!/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(value.trim()) || !Number.isFinite(Number(value))) {
    throw Error("Enter a finite number for " + label + ".");
  }
  return Number(value);
}

export function enteredPoint(draft:RouteDraft,name:PointName) {
  const unit = required(draft,name+"_unit");
  function coordinate(key:string) {
    return number(required(draft,key),key);
  }
  const point = {x:coordinate(name+"_x"),y:coordinate(name+"_y"),z:coordinate(name+"_z")};
  return {point,unit};
}

function engineeringData(draft:RouteDraft) {
  const values:Record<string,unknown> = {};
  for (const {key,form,options} of fieldsFor(draft.kind)) {
    const raw = draft[key];
    if (!raw?.trim()) continue;
    if (form === "measure") {
      const [digits,unit,extra] = raw.trim().split(/\s+/);
      if (!unit || extra) throw Error("Enter the value and unit for " + nameOf(key) + ".");
      values[key] = {value:number(digits,key),unit};
    } else {
      if (options && !options.includes(raw)) throw Error("Choose " + nameOf(key) + ".");
      values[key] = key === "includes_pressure_dependent_tangent" ? raw === "true" : raw;
    }
  }
  return values;
}

function makeEdit(host:ViewHost,kind:string,id:string,position:number,values:Record<string,unknown>):Edit {
  const options = [...host.offered].flatMap(([operation,entry])=>{
    const detail = entry.operation as {record?:string|readonly string[];action?:string}|undefined;
    if (!detail) return [];
    if (detail.action !== "create") return [];
    const record = detail.record;
    if (record === kind) return [{operation}];
    if (Array.isArray(record) && record.includes(kind)) return [{operation,record:kind}];
    return [];
  });
  if (options.length !== 1) throw Error("Cannot identify a creation command for "+kind+".");
  const {operation,...record} = options[0];
  return {id,operation,arguments:{target:id,position,...record,values}};
}

export function buildDrawing(host:ViewHost,view:NativeModelView,draft:RouteDraft) {
  const kind = required(draft,"kind");
  const id = required(draft,"id");
  const changes:Edit[] = [];
  const used = new Set(view.document.records.map(row=>row.id));
  function add(type:string,target:string,values:Record<string,unknown>) {
    if (used.has(target)) throw Error("This ID is in use: " + target);
    used.add(target);
    changes.push(makeEdit(host,type,target,view.document.records.length+changes.length,values));
  }
  function node(name:PointName) {
    const existing = draft[name];
    if (existing) {
      if (!view.geometry.points.some(point=>point.id===existing)) throw Error("No such node: "+existing);
      return existing;
    }
    const key = required(draft,name+"_id");
    const {point,unit} = enteredPoint(draft,name);
    const fields = Object.fromEntries(directions.map(axis=>[axis,{value:point[axis],unit}]));
    add("node",key,fields);
    return key;
  }

  const values = engineeringData(draft);
  const from = node("start");
  if (supports.includes(kind)) {
    const axes = required(draft,"restraints").trim();
    add("support",id,{family:kind,node:from,restraints:axes==="-" ? [] : axes.split(/[,\s]+/),...values});
    return {changes,target:{kind:"support",id},from};
  }
  if (!runs.includes(kind)) throw Error("Choose a component or support.");
  const to = node("end");
  if (from === to) throw Error("Choose different end nodes.");
  const ends = {from_node:from,to_node:to};
  const span: Record<string,unknown> = {...ends};
  if (["pipe","expansion_joint"].includes(kind) || draft.local_y) {
    const vector = required(draft,"local_y").trim().split(/[,\s]+/);
    if (vector.length!==3) throw Error("Enter three components of local Y.");
    directions.forEach((axis,i)=>{ span["local_y_"+axis]={value:number(vector[i],"local Y"),unit:"1"}; });
  }
  if (draft.section) span.section = draft.section;
  if (draft.material) span.material = draft.material;
  if (["valve","flange"].includes(kind)) {
    const sectionChoice = required(draft,"use_pipe_section");
    if (!["true","false"].includes(sectionChoice)) throw Error("Choose whether to use the pipe section.");
    values.use_pipe_section = sectionChoice==="true";
  }
  if (kind==="expansion_joint") {
    const replaced = required(draft,"replaces_span");
    add("pipe",replaced,span);
    values.replaces_span = replaced;
  }
  add(kind,id,{...span,...values});
  return {changes,target:{kind,id},from,to};
}

// Why: JSON.stringify otherwise loses the sign of an entered zero.
function encode(input:unknown):string {
  if (Object.is(input,-0)) return "-0.0";
  if (Array.isArray(input)) return "["+input.map(encode).join(",")+"]";
  if (input instanceof Object) {
    return "{"+Object.entries(input).map(([key,value])=>JSON.stringify(key)+":"+encode(value)).join(",")+"}";
  }
  return JSON.stringify(input);
}

export async function commitDrawing(host:ViewHost,view:NativeModelView,draft:RouteDraft) {
  const edit = buildDrawing(host,view,draft);
  const response = await host.send("apply_changes",encode({changes:edit.changes}),{model:view.revision}) as {model:number};
  if (response.model!==view.revision+1) throw Error("The drawing did not receive the next native revision.");
  return edit;
}

export async function convertPoint(host:ViewHost,revision:number,point:Vec3,unit:string,from="m") {
  const items = routingConversionRequests(point,from,unit);
  const answer = await host.send("convert_quantities",encode({items}),{model:revision}) as {items:DisplayQuantityResult[]};
  const result = convertedRoutingPoint(answer.items,unit);
  if (!result) throw Error("The point could not be converted.");
  return result;
}
