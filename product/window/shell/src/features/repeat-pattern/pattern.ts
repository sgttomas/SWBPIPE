import {emptyGeometryDraft,geometryPayload,selectedGeometry,sourceKinds} from "../geometry-tools/geometryDraft.js";
import type {Records} from "../geometry-tools/batchFormSupport.js";

export type Copy={inputs:Record<string,string>;names:Map<string,string>};
export const blank=():Copy=>({inputs:{},names:new Map()});
export const kinds=sourceKinds("translate");
export const axes=["X","Y","Z"];

export function patternEdit(range:string[],placement:object,copies:object[]) {
  return {operation:"repeat_pattern",arguments:{target:range[0],run:{range,placement,copies}}};
}

export function repeat(records:Records,range:string[],mode:string,start:string,end:string,rows:Copy[]) {
  const {nodes,pipe_segments,joinable}=selectedGeometry(records,range,kinds);
  if (mode!=="joined" && mode!=="apart") throw Error("Choose how to place the copies.");
  const joined=mode==="joined";
  if (joined && (!joinable.has(start)||!joinable.has(end)||start===end)) throw Error("Choose two different pattern ends.");
  const placement=joined?{mode,start,end}:{mode};
  if (!rows.length) throw Error("Add at least one copy.");
  const copies=rows.map(({inputs,names})=>{
    const {action}=inputs;
    if (action!=="translate" && action!=="rotate" && action!=="mirror") throw Error("Choose a transform for each copy.");
    const xyz=(name:string)=>({x:inputs[name+" X"]??"",y:inputs[name+" Y"]??"",z:inputs[name+" Z"]??""});
    const identity=({id}: {id:string})=>({source_ref:id,id:names.get(id)??"",label:"",provenance:""});
    const {transform,identities}=geometryPayload(records,{
      ...emptyGeometryDraft(),action,mode:"copy",coordinateSystem:"global",pipeRefs:range,
      vector:{...xyz(action==="translate"?"Shift":"Origin"),unit:inputs.unit??""},
      direction:xyz(action==="rotate"?"Axis":"Normal"),angle:{value:inputs.angle??"",unit:inputs.angleUnit??""},
      copyNodes:nodes.map(node=>({...identity(node),joinable:joinable.has(node.id)})),copyPipes:pipe_segments.map(identity),
      joinSource:joined?start:"",joinTarget:joined?end:"",
    });
    // Why: The provider binds the shared node to the preceding copy's end.
    const ids=identities as Record<string,string>;
    if (joined) delete ids[start];
    return {transform,identities:ids};
  });
  return patternEdit(range,placement,copies);
}
