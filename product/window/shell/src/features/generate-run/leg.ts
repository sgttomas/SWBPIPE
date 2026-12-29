import {numeric} from "../entry/encoding.js";

export const axes=["X","Y","Z"];
export const modes=["End coordinates","Length and direction"];
export const quantities=[
  "installation_temperature","insulation_thickness","insulation_density","lining_thickness","lining_density",
  "coating_thickness","coating_density","entered_weight","added_weight","component_weight",
  "offset_x","offset_y","offset_z","centre_of_gravity_x","centre_of_gravity_y","centre_of_gravity_z",
];
export const extra=[...quantities,"exposed_to_wind","added_weight_axis","name","tags","notes"];
export type Part={node:string;pipe:string};
export type Leg={inputs:Record<string,string>; parts:Part[]; properties:string[]};
export const blank=():Part=>({node:"",pipe:""});
export const leg=():Leg=>({inputs:{},parts:[blank()],properties:[]});

function readLeg({inputs,parts,properties}:Leg,index:number) {
  const fail=(message:string):never=>{throw Error("Leg "+(index+1)+" "+message);};
  const field=(key:string)=>inputs[key]?.trim()?inputs[key]:fail("needs "+key+".");
  const vector=(name:string)=>Object.fromEntries(axes.map(axis=>[axis.toLowerCase(),numeric(field(name+" "+axis))]));
  const mode=field("geometry");
  const unit=field("unit");
  const geometry=mode===modes[0]?{to:{...vector("End"),unit}}:
    {length:{value:numeric(field("Length")),unit},direction:vector("Direction")};
  if (!parts.length || parts.some(p=>!p.node.trim() || !p.pipe.trim())) fail("needs a node and pipe ID for each division.");
  const local=axes.some(a=>inputs["Local Y "+a])?vector("Local Y"):undefined;
  function property(key:string) {
    const value=field(key);
    if (quantities.includes(key)) return {value:numeric(value),unit:field(key+" unit")};
    if (key==="exposed_to_wind") return value==="Yes";
    if (key==="tags") {
      const tags:unknown=JSON.parse(value);
      if (!Array.isArray(tags) || tags.some(v=>typeof v!=="string")) fail("needs a list of quoted tags.");
      return tags;
    }
    return value;
  }
  return {parts,geometry,copy_from:inputs.source||undefined,section:inputs.section||undefined,
    material:inputs.material||undefined,local_y:local,
    properties:properties.length?Object.fromEntries(properties.map(key=>[key,property(key)])):undefined};
}

export function generate(target:string,legs:ReturnType<typeof readLeg>[]) {
  return {operation:"generate_run",arguments:{target,run:{legs}}};
}

export function resolveLegs(start:string,legs:Leg[]) {
  if (!start) throw Error("Choose the starting node.");
  if (!legs.length) throw Error("Add a leg.");
  return legs.map(readLeg);
}
