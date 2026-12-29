import {useState} from "react";
import {Input} from "../entry/controls.js";

export function thermalTargets(data:FormData) {
  const elements=data.getAll("target");
  if (!elements.length || elements.some(id=>typeof id!=="string" || !id.trim())) {
    throw Error("Choose a pipe for each thermal target.");
  }
  if (new Set(elements).size!==elements.length) throw Error("Choose each pipe only once.");
  return {elements};
}

export function ThermalTargets({pipes}:{pipes:readonly string[]}) {
  const [selected,setSelected]=useState([""]);
  const used=new Set(selected);
  return <>
    {selected.map((id,index)=>
      <Input key={index} name="target" label={index ? "Target pipe "+(index+1) : "Target pipe"}
        options={pipes.filter(pipe=>pipe===id || !used.has(pipe))} required
        onChoice={(_,pipe)=>setSelected(selected.map((value,i)=>i===index ? pipe : value))}/>)}
    {selected.length<pipes.length && <button type="button" onClick={()=>setSelected([...selected,""])}>Add target pipe</button>}
    {selected.length>1 && <button type="button" onClick={()=>setSelected(selected.slice(0,-1))}>Remove last target pipe</button>}
    <small>Enter a signed temperature interval. It applies to each chosen pipe.</small>
  </>;
}
