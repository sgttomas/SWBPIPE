import {shown, type TableRow} from "@swbpipe/tables";

export const reuseOptions = [
  {link:"reuse_temperature", name:"temperature", fields:["temperature"]},
  {link:"reuse_pressure", name:"gauge pressure", fields:["pressure"]},
  {link:"reuse_contents", name:"contents", fields:["contents_name","contents_density"]}
];

export function reuseChoices(records: readonly TableRow[], element: unknown) {
  if (typeof element!=="string" || !element.trim()) return [];
  const assignments = records.filter(row=>row.kind==="operating_values" && row.fields.element?.entered?.value===element);
  return reuseOptions.map(option=>{
    const sources = assignments.flatMap(row=>{
      const values = option.fields.flatMap(key=>{
        const entered = row.fields[key]?.entered;
        return entered ? [shown(entered.value)] : [];
      });
      if (values.length!==option.fields.length) return [];
      return [{id:row.id,label:[row.id,row.fields.condition?.entered?.value,...values].join(" · ")}];
    });
    return {...option,label:"Reuse "+option.name,sources};
  });
}
