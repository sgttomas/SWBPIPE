// Why: Only the native receipt identifies a value omitted at a join.
import {label, shown} from "@swbpipe/tables";
import type {Expansion} from "../geometry-tools/previewPredicate.js";

function Fields({values}: {values: Record<string,Parameters<typeof shown>[0]>}) {
  return <dl>{Object.entries(values).map(([key,value]) =>
    <div key={key}><dt>{label(key)}</dt><dd>{shown(value)}</dd></div>)}</dl>;
}

export function ExpansionDetails({edit}: {edit: Expansion}) {
  return <div>
    <ol aria-label="Resolved operations">
      {edit.operations.map(item=><li key={item.id}>{label(item.operation)} · {item.target}</li>)}
    </ol>
    {edit.selection.map((item,index)=>{
      switch(item.kind) {
        case "record": return <div key={index}>Selected · {item.record}</div>;
        case "match": return <div key={index}>Match · {item.record} · {label(item.field)} · {shown(item.value)}</div>;
        case "shared_number": return <div key={index}>Shared number · {item.number} · {item.nodes.join(", ")}</div>;
        case "omitted": return <table key={index}>
          <caption>At the join</caption>
          <thead><tr><th>Omitted · {item.record}</th><th>Retained · {item.retained}</th></tr></thead>
          <tbody><tr><td><Fields values={item.omitted_values}/></td><td><Fields values={item.retained_values}/></td></tr></tbody>
        </table>;
      }
    })}
  </div>;
}
