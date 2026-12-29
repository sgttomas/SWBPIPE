import {useId, useMemo, useState} from "react";
import {sameRecord, sourceText, type TableRow} from "@swbpipe/tables";
import type {Panel, PanelProps} from "../../panels.js";
import {EntryHost} from "../entry/EntryHost.js";
import {Commit} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";
import {TextField, field} from "../geometry-tools/batchFormSupport.js";
import {appendRange, keptRanges, moveInRange, nodeRanges} from "./orderedRange.js";
import registration from "./panel.json" with {type:"json"};

function Numbers({nodes}:{nodes:readonly TableRow[]}) {
  const id=useId();
  return <table className="node-numbers">
    <caption>Current node numbers</caption>
    <thead><tr><th>Node ID</th><th>Number</th><th>Source</th></tr></thead>
    <tbody>{nodes.map((node,index)=>{
      const entry=node.fields.number?.entered;
      const heading=id+"-"+index;
      return <tr key={node.id}>
        <th scope="row" id={heading}>Node {node.id}</th>
        <td><output aria-labelledby={heading}>{field(node,"number") || "Not entered"}</output></td>
        <td>{entry && <>{entry.source.pending && <strong>Pending · </strong>}{sourceText(entry.source)}</>}</td>
      </tr>;
    })}</tbody>
  </table>;
}

function renumber(range:string[],first:string,step:string) {
  return {operation:"renumber_nodes",arguments:{target:range[0],run:{range,first,step}}};
}

export function Renumber({records,selected,offered}:EntryProps) {
  const {nodes,lines,members,attached}=useMemo(()=>nodeRanges(records),[records]);
  const attributes=useMemo(()=>keptRanges(records.filter(row=>attached(row.id).length)),[records,attached]);
  const [range,setRange]=useState<string[]>([]);
  const order=useId();
  const [first,setFirst]=useState("");
  const [step,setStep]=useState("");
  const edit=renumber(range,first,step);
  const operation=offered.get(edit.operation)?.operation;
  if (!operation || !("action" in operation) || operation.action!=="expand" ||
      !offered.has("check_changes") || !offered.has("apply_changes")) {
    return <p>Node renumbering is unavailable in this session.</p>;
  }
  if (!nodes.length) return <p>Add nodes to the model before numbering them.</p>;
  const used=new Set(range);
  const last=range.at(-1);
  const paths=new Map<string,string[]>();
  if (last) {
    for (const [member,ends] of members) {
      if (ends.includes(last)) {
        for (const id of ends) if (!used.has(id)) {
          if (!paths.has(id)) paths.set(id,[]);
          paths.get(id)!.push(member);
        }
      }
    }
  }
  const chosen=selected && records.some(r=>sameRecord(r,selected)) ? attached(selected.id) : [];
  const add=(ids:string[])=>setRange(previous=>appendRange(previous,ids));
  return <>
    <Commit label="Renumber nodes" build={()=>{
      if (!range.length) throw Error("Choose at least one node.");
      if (!first || !step) throw Error("Enter the first number and the step.");
      return edit;
    }}>
      <fieldset>
        <legend>Node range</legend>
        <p>Add nodes in numbering order. Follow the run one connection at a time or add a line in element order.</p>
        <TextField label="Add node" choices={nodes.filter(n=>!used.has(n.id)).map(n=>n.id)}
          value="" onChange={id=>id && add([id])}/>
        {last && <label>Continue run from {last}
          <select aria-label={"Continue run from "+last} value="" disabled={!paths.size}
            onChange={event=>event.target.value && add([event.target.value])}>
            <option value="">{paths.size ? "Choose the next node…" : "No further connections"}</option>
            {[...paths].map(([id,via])=><option key={id} value={id}>{id} via {via.join(", ")}</option>)}
          </select>
        </label>}
        {!!lines.size && <TextField label="Add line" choices={[...lines.keys()]} value=""
          onChange={id=>id && add(lines.get(id)!)}/>}
        {!!attributes.size && <TextField label="Add nodes by kept attribute" choices={[...attributes.keys()]} value=""
          onChange={key=>key && add([...attributes.get(key)!].flatMap(attached))}/>}
        <button type="button" disabled={!chosen.some(id=>!used.has(id))} onClick={()=>add(chosen)}>
          Add nodes from selection
        </button>
        <p><span id={order}>Numbering order</span>
          <output aria-labelledby={order}>{range.join(" → ") || "No nodes selected"}</output>
        </p>
        {range.map((id,i)=><div className="range-node" key={id}>
          <span>{i+1}. {id}</span>
          <button type="button" aria-label={"Move "+id+" earlier"} disabled={!i}
            onClick={()=>setRange(moveInRange(range,i,-1))}>Earlier</button>
          <button type="button" aria-label={"Move "+id+" later"} disabled={i===range.length-1}
            onClick={()=>setRange(moveInRange(range,i,1))}>Later</button>
          <button type="button" aria-label={"Remove "+id} onClick={()=>setRange(range.filter(item=>item!==id))}>Remove</button>
        </div>)}
        {range.length>1 && <button type="button" onClick={()=>setRange([...range].reverse())}>Reverse order</button>}
        {!!range.length && <button type="button" onClick={()=>setRange([])}>Clear range</button>}
      </fieldset>
      <div className="entry-field">
        <TextField label="First number" value={first} onChange={setFirst}/>
        <TextField label="Number step" value={step} onChange={setStep}/>
      </div>
      <p>Use whole numbers. A negative step counts down. Zero gives every node the same number.
        Review shared numbers before committing. Use Model entry to undo or redo the whole range.</p>
    </Commit>
    <Numbers nodes={nodes}/>
  </>;
}

const entry={title:registration.title,content:Renumber};
function RenumberPanel({session,snapshot,selected}:PanelProps) {
  return <EntryHost key={session.windowKey+"-"+snapshot.openedAt} session={session}
    snapshot={snapshot} selected={selected} entry={entry}/>;
}

export default {...registration,content:RenumberPanel} satisfies Panel;
