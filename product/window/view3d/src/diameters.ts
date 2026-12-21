import type { NativeModelView } from "@swbpipe/app";
import type { ViewHost } from "./arraySource.js";
import { field, measure, entityKey, type EntityKey } from "./geometry.js";
import type { DisplayQuantityResult } from "./viewportRouting.js";

/** A radius is for rendering and picking only. Keep the native section and its unit untouched. */
export async function outsideRadii(host:ViewHost, view:NativeModelView, revision:number):Promise<ReadonlyMap<EntityKey,number>> {
  const records=new Map(view.document.records.map(row=>[row.id,row]));
  const items=view.document.records.filter(row=>row.kind==="pipe").map(row=>{
    const id=field(row,"section");
    const section=id ? records.get(id) : undefined;
    const q=section?.kind==="section" ? measure(section,"outside_diameter") : undefined;
    if (q && q.value>0) {
      return {id:row.id,from_unit:q.unit,to_unit:"m",dimension_id:"length",value:q.value};
    }
    throw Error("Missing outside diameter or unit on "+row.id);
  });
  if (!items.length) throw Error("There are no pipes with a section in this drawing.");
  const reply=await host.send("convert_quantities",JSON.stringify({items}),{model:revision}) as {items:DisplayQuantityResult[]};
  if (reply.items.length!==items.length) throw Error("Incomplete diameter conversion.");
  return new Map(reply.items.map((item,i)=>{
    const radius=item.value/2;
    if (item.status!=="converted" || item.id!==items[i].id || item.unit!=="m" ||
        !(Math.fround(radius)>0) || !Number.isFinite(Math.fround(radius))) {
      throw Error("Cannot display the diameter of "+items[i].id);
    }
    return [entityKey({type:"pipe",id:item.id}),radius];
  }));
}
