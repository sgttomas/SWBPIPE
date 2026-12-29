// Why: Only the native receipt identifies a value omitted at a join.
import {label, shown} from "@swbpipe/tables";
import {useId} from "react";
import type {Expansion} from "../geometry-tools/previewPredicate.js";

function Fields({values}: {values: Record<string,Parameters<typeof shown>[0]>}) {
  return <dl>{Object.entries(values).map(([key,value]) =>
    <div key={key}><dt>{label(key)}</dt><dd>{shown(value)}</dd></div>)}</dl>;
}

type Omission=Extract<Expansion["selection"][number],{kind:"omitted"}>;
const pair=({record,retained}:Omission)=>JSON.stringify([record,retained]);

export function ExpansionDetails({edit}: {edit: Expansion}) {
  const operations=useId(), shared=useId();
  const matching=useId(), join=useId();
  const matches=edit.selection.filter(item=>item.kind==="match");
  const numbers=edit.selection.filter(item=>item.kind==="shared_number");
  // Why: The same incoming and retained loads can be compared in several cases at one join.
  const counts=new Map<string,number>();
  for (const item of edit.selection) {
    if (item.kind!=="omitted") continue;
    const key=pair(item);
    counts.set(key,(counts.get(key)??0)+1);
  }
  function caption(item:Omission) {
    const title="At the join · "+item.record+" → "+item.retained;
    const loadCase=item.omitted_values.case;
    const repeated=(counts.get(pair(item))??0)>1;
    return repeated && typeof loadCase==="string" ? title+" · Case "+loadCase : title;
  }
  return <div>
    <span id={operations}>Resolved operations</span>
    <ol aria-labelledby={operations}>
      {edit.operations.map(item=><li key={item.id}>{label(item.operation)} · {item.target}</li>)}
    </ol>
    {matches.length>0 && <>
      <span id={matching}>Matching values</span>
      <div aria-labelledby={matching}>
        {matches.map(item=><div key={item.record}>Match · {item.record} · {label(item.field)} · {shown(item.value)}</div>)}
      </div>
    </>}
    {numbers.length>0 && <>
      <span id={shared}>Shared node numbers</span>
      <div aria-labelledby={shared}>
        {numbers.map(item=><div key={item.number}>Shared number · {item.number} · {item.nodes.join(", ")}</div>)}
      </div>
    </>}
    {edit.selection.map((item,index)=>{
      switch(item.kind) {
        case "record": return <div key={index}>Selected · {item.record}</div>;
        case "match":
        case "shared_number": return null;
        case "omitted": return <table key={index}>
          <caption id={join+index}>{caption(item)}</caption>
          <thead><tr><th>Omitted · {item.record}</th><th>Retained · {item.retained}</th></tr></thead>
          <tbody aria-labelledby={join+index}><tr><td><Fields values={item.omitted_values}/></td><td><Fields values={item.retained_values}/></td></tr></tbody>
        </table>;
      }
    })}
  </div>;
}
