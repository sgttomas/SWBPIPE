import {axes, convertLengths, endpoint, kinds, nodePosition, number, quantity, type Key,
  type RunSheetHost, type Sheet, type Value, type Vec3} from "./runSheetModel.js";
import {componentFields, needsSectionChoice, RESTRAINT_TOKENS, supportFields, supportKinds,
  type Field} from "./runSheetComponents.js";
import {columns, offers, type Typed} from "./runSheetLedger.js";

type Values = Record<string,Value>;
type Input = {target:string;position:number;values:Values;record?:string;carried?:string[]};
type Change = {id:string;operation:string;arguments:Input};

function required(input: Typed, key:string, label:string) {
  const text = input[key];
  if (!text?.trim()) throw Error("Enter " + label + ".");
  return text;
}

function request(host:RunSheetHost, sheet:Sheet) {
  const changes: Change[] = [];
  const create = (kind:string, id:string, values:Values, carried:string[] = []) => {
    const candidates = [...host.offered].filter(([,description]) => {
      const {action,record} = (description.operation || {}) as {action?:string;record?:unknown};
      if (action !== "create" && action !== "assign") return false;
      if (Array.isArray(record)) return record.includes(kind);
      return record === kind;
    });
    if (candidates.length !== 1) throw Error("Cannot identify a creation command for " + kind + ".");
    const [[operation, description]] = candidates;
    const args:Input = {target:id,position:sheet.document.records.length+changes.length,values};
    if (Array.isArray((description.operation as {record:unknown}).record)) args.record=kind;
    if (carried.length) args.carried=carried;
    changes.push({id, operation, arguments:args});
  };
  return {changes,create};
}

function position(point:Vec3):Values {
  return Object.fromEntries(axes.map(key=>[key,{value:point[key],unit:"m"}]));
}

async function metres(host:RunSheetHost, sheet:Sheet, input:Typed, prefix:string, label:string) {
  const vector = {
    x:number(input[prefix+"x"],label+" X"),
    y:number(input[prefix+"y"],label+" Y"),
    z:number(input[prefix+"z"],label+" Z"),
  };
  return convertLengths(host,sheet.revision,vector,required(input,prefix+"unit",label+" unit"));
}

function data(input: Typed, specs: Field[]) {
  const values:Values = {};
  for (const spec of specs) {
    const raw=input[spec.key];
    if (!raw) continue;
    if (spec.key==="includes_pressure_dependent_tangent") values[spec.key]=raw==="true";
    else values[spec.key] = spec.quantity ? quantity(raw,spec.label) : raw;
  }
  return values;
}

function restraints(raw: string) {
  if (raw.trim()==="*") return [...RESTRAINT_TOKENS];
  if (raw.trim()==="-") return [];
  return raw.trim().split(/[,\s]+/);
}

export function support(host:RunSheetHost,sheet:Sheet,input:Typed) {
  const {changes,create}=request(host,sheet);
  const node=required(input,"node","a node for the support");
  const id=required(input,"id","the support ID");
  const family=required(input,"family","the support kind");
  if (!supportKinds.has(family)) throw Error("Unknown support kind.");
  const values:Values = {
    node, family, restraints:restraints(required(input,"restraints","the restraints")),
    ...data(input,supportFields(family)),
  };
  if (input.name) values.name=input.name;
  create("support",id,values);
  return {changes,target:{kind:"support",id}};
}

function properties(sheet:Sheet,input:Typed,kind:string,start:string) {
  const rows=sheet.document.records;
  const inherit=offers(rows,start);
  const values:Values = {};
  const carried:string[] = [];
  const operating = new Map<string,{values:Values;carried:string[]}>();
  const optional=needsSectionChoice(kind);
  if (optional) {
    const decision=required(input,"use_pipe_section","whether to use a pipe section");
    values.use_pipe_section=decision==="Use section";
  }
  for (const spec of columns(rows)) {
    if (spec.field==="section" && values.use_pipe_section===false) continue;
    const selected=Object.hasOwn(input,spec.key);
    const raw=input[spec.key];
    if (selected ? !raw : !inherit.has(spec.key)) continue;
    const part=spec.condition ? operating.get(spec.condition) || {values:{},carried:[]} : {values,carried};
    if (!selected) part.carried.push(spec.field);
    else if (spec.field==="exposed_to_wind") part.values[spec.field]=raw==="true";
    else part.values[spec.field]=spec.quantity ? quantity(raw,spec.label) : raw;
    if (spec.condition) operating.set(spec.condition,part);
  }
  if (values.use_pipe_section===true && !values.section && !carried.includes("section")) {
    throw Error("Choose the pipe section.");
  }
  return {values,carried,operating};
}

function localY(input:Typed) {
  const parts=required(input,"orientation","the local Y direction").trim().split(/[,\s]+/);
  if (parts.length!==3) throw Error("Local Y needs three direction components.");
  return Object.fromEntries(axes.map((axis,i)=>["local_y_"+axis,{value:number(parts[i],"local Y"),unit:"1"}]));
}

export async function buildRunSheetBatch(host:RunSheetHost,sheet:Sheet,input:Typed) {
  const {changes,create}=request(host,sheet);
  const kind=required(input,"kind","the element kind");
  if (!kinds.has(kind)) throw Error("Unknown element kind.");
  const id=required(input,"pipeId","the element ID");
  const end=required(input,"nodeId","the end node ID");
  const label=required(input,"number","the node number");
  const from=input.from || required(input,"startId","the start node ID");
  const start=input.from ? nodePosition(sheet,from) : await metres(host,sheet,input,"start","Start");
  if (!input.from) create("node",from,position(start));
  const offset=await metres(host,sheet,input,"d","Offset");
  const point=endpoint(start,offset);
  create("node",end,{number:label,...position(point)});
  const {values,carried,operating}=properties(sheet,input,kind,from);
  const ends={from_node:from,to_node:end};
  if (kind==="pipe" || input.orientation) Object.assign(values,localY(input));
  if (kind==="expansion_joint") {
    const span=required(input,"span","the replaced pipe ID");
    const {material,section}=values;
    const supplied:Values={...ends,...localY(input)};
    if (material) supplied.material=material;
    if (section) supplied.section=section;
    create("pipe",span,supplied,carried.filter(key=>["section","material"].includes(key)));
    values.replaces_span=span;
  }
  if (input.name) values.name=input.name;
  create(kind,id,{...ends,...values,...data(input,componentFields(kind))},carried);
  for (const [condition,part] of operating) {
    create("operating_values",id+"."+condition,{element:id,condition,...part.values},part.carried);
  }
  if (kind==="bend" && (input.inPlane || input.outOfPlane || input.place)) {
    create("intensification",id+".sif",{
      element:id,place:required(input,"place","the factor location"),
      in_plane:quantity(required(input,"inPlane","the in-plane factor"),"in-plane factor"),
      out_of_plane:quantity(required(input,"outOfPlane","the out-of-plane factor"),"out-of-plane factor"),
    });
  }
  return {changes,target:{kind,id}};
}

type Payload = string | number | boolean | Payload[] | {[key:string]:Payload};

export function encode(input:Payload):string {
  if (Object.is(input,-0)) return "-0.0";
  if (Array.isArray(input)) return "["+input.map(encode).join(",")+"]";
  if (typeof input==="object") {
    return "{"+Object.entries(input).map(([key,v])=>JSON.stringify(key)+":"+encode(v)).join(",")+"}";
  }
  return JSON.stringify(input);
}

export class LayoutRefusal extends Error {}

export async function commitRow(host:RunSheetHost,sheet:Sheet,input:Typed,placement:boolean):Promise<Key> {
  const edit=placement ? support(host,sheet,input) : await buildRunSheetBatch(host,sheet,input);
  const args=encode({changes:edit.changes});
  try {
    await host.send("apply_changes",args,{model:sheet.revision});
  } catch (error) {
    throw new LayoutRefusal(String(error));
  }
  return edit.target;
}
