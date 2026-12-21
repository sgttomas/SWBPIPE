import {test} from "node:test";
import assert from "node:assert/strict";
import { readFileSync,readdirSync } from "node:fs";
import {cantilever,record,testHost} from "./fixture.test.js";
import {outsideRadii} from "./diameters.js";
import {readArrays,solvedView} from "./arraySource.js";

test("refused native reads neither retry through another authority nor write to the project",async()=>{
  const {host}=testHost();
  const model=cantilever([record("section","size",{outside_diameter:{unit:"mm",value:4}}),
    record("pipe","ab",{section:"size"})]);
  const attempts:string[]=[];
  const denied={...host,async send(name:string):Promise<never>{attempts.push(name);throw Error("Read refused");}};
  await assert.rejects(outsideRadii(denied,model,4),/Read refused/);
  await assert.rejects(solvedView(denied,{solve:model.solve,revision:4},4),/Read refused/);
  await assert.rejects(readArrays(denied,model,{ref_type:"load_case",ref_id:"tip-load"},4,["kind"]),/Read refused/);
  assert.deepEqual(attempts,["convert_quantities","read_solved_view","read_view_array"]);
});

test("the view uses its host and keeps the renderer private",()=>{
  const entry=readFileSync("index.ts","utf8");
  assert.doesNotMatch(entry,/three|viewportResource|layers|\.\.\//i);
  for(const name of readdirSync("src").filter(n=>/\.tsx?$/.test(n)&&!n.includes(".test."))) {
    const source=readFileSync("src/"+name,"utf8");
    assert.doesNotMatch(source,/from ["'](?:@tauri-apps|@swbpipe\/(?:tables|shell)|\.\.\/)|\b(?:PreviewModel|ModelIndex|queueIntent)\b/,name);
    if(name==="PipeViewport.tsx") assert.doesNotMatch(source,/<(?:input|form|select|fieldset|button)\b|CreationTool|RouteDraft/);
  }
});
