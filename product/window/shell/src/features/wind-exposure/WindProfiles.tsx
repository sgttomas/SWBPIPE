import {useState} from "react";
import {routes, type TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input, quantity} from "../entry/controls.js";
import {identityLabel, identityValue, listIdentityLabel, RecordOptions} from "../entry/recordOptions.js";

type Props = Pick<EntryProps,"records"|"offered"|"project">;
const lengths = ["m","mm","ft","in"];
const quantities = {
  datum_elevation:{title:"Datum elevation",units:lengths},
  reference_density:{title:"Reference density",units:["kg/m^3","lb/in^3"]},
  drag_coefficient:{title:"Drag coefficient",units:["1"]},
  elevation:{title:"Level elevation",units:lengths},
  pressure:{title:"Wind surface pressure",units:["Pa","kPa","MPa","GPa","bar","psi","ksi"]},
  speed:{title:"Wind speed",units:["m/s"]}
};
type Key = keyof typeof quantities;
const profileFields: Key[] = ["datum_elevation","reference_density","drag_coefficient"];
const levelFields: Key[] = ["elevation","pressure","speed"];

function command(offered: Props["offered"], action:"create"|"delete", kind:string) {
  for (const [name,info] of offered) {
    const op=info.operation as {action?:string;record?:unknown}|undefined;
    if (op?.action===action && Array.isArray(op.record) && op.record.includes(kind)) return name;
  }
}

function selector(label:string, rows:readonly TableRow[], value:string, choose:(id:string)=>void) {
  return <label>{label}
    <select name="target" aria-label={label} value={value} required onChange={e=>choose(e.currentTarget.value)}>
      <RecordOptions ids={rows.map(row=>row.id)}/>
    </select>
  </label>;
}

function chosen(data:FormData, selected:string, rows:readonly TableRow[]) {
  if (!selected || data.get("target")!==selected || !rows.some(row=>row.id===selected)) {
    throw Error("Choose a stored wind profile.");
  }
  return selected;
}

function windQuantity(data:FormData, key:Key, label:string) {
  const value=data.get(key);
  const unit=data.get(key+"Unit");
  if (typeof value!=="string" || !value.trim()) throw Error(label+" is required.");
  if (typeof unit!=="string" || !unit.trim()) throw Error(label+" unit is required.");
  return quantity(data,key);
}

function NewInput({operation,profiles,position,level}:{
  operation:string;profiles:readonly TableRow[];position:number;level:boolean;
}) {
  const [profile,setProfile]=useState("");
  const fields=level ? levelFields : profileFields;
  const title=level ? "wind level" : "wind profile";
  return <Commit label={"Create "+title} build={data=>{
    const target=identityValue(data.get("id"));
    const values:Record<string,unknown>={};
    if (level) values.profile=chosen(data,profile,profiles);
    for (const key of fields) {
      if (key!=="elevation" && !data.get(key) && !data.get(key+"Unit")) continue;
      values[key]=windQuantity(data,key,quantities[key].title);
    }
    if (level && (!values.elevation || (!values.pressure && !values.speed))) {
      throw Error("Enter an elevation and a pressure or speed, each with a unit.");
    }
    return {operation,arguments:{record:level ? "wind_level" : "wind_profile",target,position,values}};
  }}>
    <Input name="id" label={level ? "Wind level ID" : "Wind profile ID"} required/>
    {level && selector("Profile for level",profiles,profile,setProfile)}
    {fields.map(key=><Input key={key} name={key} label={quantities[key].title}
      units={quantities[key].units} required={key==="elevation"}/>)}
    <small>{level ? "Enter pressure or speed at this elevation. Each value keeps its unit." :
      "Leave unspecified profile values blank. Add each elevation separately."}</small>
  </Commit>;
}

function StoredInput({row,profiles,offered,records}:Pick<Props,"offered"|"records"> & {
  row:TableRow;profiles:readonly TableRow[];
}) {
  const [field,setField]=useState("");
  const [profile,setProfile]=useState("");
  const level=row.kind==="wind_level";
  const {fields}=routes(offered,row.kind);
  const remove=command(offered,"delete",row.kind);
  const keys:(Key|"profile")[]=level ? ["profile",...levelFields] : profileFields;
  const title=(key:Key|"profile")=>key==="profile" ? "Profile for level" : quantities[key].title;
  const editable=keys.filter(key=>fields.get(key)?.action==="modify");
  const key=editable.find(k=>title(k)===field);
  const operation=key && fields.get(key)?.command;
  const replacement=key==="profile" ? "Replacement profile" : "New "+field.toLowerCase();
  const linked=records.filter(r=>r.fields.profile?.entered?.value===row.id);
  const id=identityLabel(row.id);
  return <>
    <Current row={row} recordPrompt="Choose…" prefix="Wind input " fields={keys}/>
    {!level && <>
      <p>Referenced by wind loads · {linked.filter(r=>r.kind==="wind_load").map(r=>listIdentityLabel(r.id)).join(", ") || "None"}</p>
      {linked.filter(r=>r.kind==="wind_level").map(r=><Current key={r.id} row={r}
        prefix="Wind level " recordPrompt="Choose…" fields={levelFields}/>)}
    </>}
    {editable.length>0 && <Input name="field" label="Wind field to change" options={editable.map(title)}
      onChoice={(_,next)=>{setField(next);setProfile("");}}/>}
    {key && operation && <div key={key}>
      <Commit label="Change wind input" build={data=>({
        operation,arguments:{record:row.kind,target:row.id,
          values:{[key]:key==="profile" ? chosen(data,profile,profiles) : windQuantity(data,key,replacement)}}
      })}>
        {key==="profile" ? selector(replacement,profiles,profile,setProfile) :
          <Input name={key} label={replacement} units={quantities[key].units} required/>}
      </Commit>
      {row.fields[key]?.entered && key!=="profile" && key!=="elevation" &&
        <Commit label={"Clear "+title(key).toLowerCase()} build={()=>({
          operation,arguments:{record:row.kind,target:row.id,values:{},remove:[key]}
        })}/>}
    </div>}
    {remove && <Commit label={"Remove wind "+(level ? "level " : "profile ")+id}
      build={()=>({operation:remove,arguments:{record:row.kind,target:row.id}})}>
      {!level && linked.length>0 && <small>Reassign or remove linked levels and loads before removing this profile.</small>}
    </Commit>}
  </>;
}

export function WindProfiles({records,offered,project}:Props) {
  const [task,setTask]=useState("");
  const [id,setId]=useState("");
  const profiles=records.filter(r=>r.kind==="wind_profile");
  const levels=records.filter(r=>r.kind==="wind_level");
  const createProfile=command(offered,"create","wind_profile");
  const createLevel=command(offered,"create","wind_level");
  const actions=[
    ...(createProfile ? ["New profile"] : []),
    ...(createLevel && profiles.length ? ["New level"] : []),
    ...(profiles.length ? ["Stored profile"] : []),
    ...(levels.length ? ["Stored level"] : [])
  ];
  if (!actions.length) return null;
  const rows=task==="Stored profile" ? profiles : levels;
  const selected=rows.find(row=>row.id===id);
  return <section aria-label="Wind profiles">
    <h4>Wind profiles and levels</h4>
    <Input name="task" label="Wind input task" options={actions} onChoice={(_,next)=>{setTask(next);setId("");}}/>
    {task && <div key={task}>
      <Current row={project} prefix="Wind elevations · " fields={["up"]}/>
      <small>Elevations follow the signed up direction. Wind levels are stored inputs. Solving a wind load is unavailable.</small>
      {task==="New profile" && createProfile &&
        <NewInput operation={createProfile} profiles={profiles} position={records.length} level={false}/>}
      {task==="New level" && createLevel &&
        <NewInput operation={createLevel} profiles={profiles} position={records.length} level/>}
      {(task==="Stored profile" || task==="Stored level") && selector(task,rows,id,setId)}
      {selected && <StoredInput key={selected.id} row={selected} records={records} profiles={profiles} offered={offered}/>}
    </div>}
  </section>;
}
