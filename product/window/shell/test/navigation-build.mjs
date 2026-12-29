import assert from "node:assert/strict";
import {test} from "node:test";
import {tmpdir} from "node:os";
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {join} from "node:path";

function insert(path, marker, source) {
  const text = readFileSync(path, "utf8");
  assert.equal(text.split(marker).length, 2, path);
  writeFileSync(path, text.replace(marker, () => marker + "\n" + source));
}

// Why: WebKit can discard the drawing buffer before the next event. Read only the requested frames.
export function instrumentNavigation(work) {
  const product = join(work, "product");
  const src = join(product, "window/view3d/src");
  insert(join(src,"PipeViewport.tsx"), 'const active = !suspended && state === "ready" && rendered === index.revision;', `
  useLayoutEffect(() => {
    if (active) Reflect.set(window,"viewInput",selected ? [selected.kind,selected.id] : null);
  },[active,selected]);`);
  insert(join(src,"display.ts"), "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);", `
        if (Reflect.get(window,"observeSelection")) {
          const canvas=resource.renderer.domElement;
          const keys=this.binding.current(resource.contextSnapshot.generation,this.generation,sequence)?.orderedKeys;
          const gl=resource.renderer.getContext();
          const pixels=new Uint8Array(canvas.width*canvas.height*4);
          gl.readPixels(0,0,canvas.width,canvas.height,gl.RGBA,gl.UNSIGNED_BYTE,pixels);
          const project=([x,y,z]:number[])=>{
            const p=new THREE.Vector3(x-resource.origin.x,y-resource.origin.y,z-resource.origin.z).project(resource.camera);
            return [(p.x+1)*canvas.width/2,(p.y+1)*canvas.height/2,p.z];
          };
          Object.assign(canvas,{trial:{keys,pixels,project,sequence,revision:this.index?.revision,
            camera:[...resource.camera.projectionMatrix.elements,...resource.camera.matrixWorldInverse.elements],
            present:(items:string[])=>{resource.setSelectionPresentation(items);resource.presentChange();}}});
        }`);

  // Why: The visible row number after sorting is not the ordinal in the published result.
  insert(join(product,"window/shell/src/features/results/NativeResultsPanel.tsx"),"<tr key={item.ordinal}",
    "data-trial-ordinal={item.ordinal}");
  insert(join(src,"View.tsx"),"const reading=missing || local ? undefined : linkedReading(result,focus);",`
  useLayoutEffect(()=>{
    const view=result.view;
    Reflect.set(window,"followedRow",{
      selected,focus,reading,target:result.group?.target,
      request:request && {key:request.key,source:request.source,basis:request.basis},
      source:view && {solve:view.solve,revision:view.revision,state:view.state,current:view.current},
    });
  });`);

  const kinds=join(product,"crates/results/kinds");
  const declaration=JSON.parse(readFileSync(join(kinds,"global_nodal_displacement_y.json")));
  const kind="paired_displacement";
  const add=(path,value)=>writeFileSync(path,JSON.stringify(value,null,2),{flag:"wx"});
  add(join(kinds,kind+".json"), {...declaration,kind,label:"Trial displacement",example:{...declaration.example,kind}});
  const fixtures=join(product,"app/tests/fixtures");
  const sample=JSON.parse(readFileSync(join(fixtures,"supplied-cantilever.json")));
  const source=sample.rows.find(row=>row.kind===declaration.kind);
  assert.ok(source);
  for (const id of ["b","a"]) sample.rows.push({...source,id:"trial-row-"+id,kind,entity_ref:id,value:4.25});
  add(join(fixtures,"paired.json"),sample);
  const supplied=join(product,"app/src/session/supplied.rs");
  const original=readFileSync(supplied,"utf8");
  assert.equal(original.split("supplied-cantilever.json").length,2);
  writeFileSync(supplied,original.replace("supplied-cantilever.json","paired.json"));

  const panel=join(product,"window/shell/src/features/pair");
  mkdirSync(panel);
  add(join(panel,"panel.json"),{id:"pair",entry:"Pair.tsx"});
  writeFileSync(join(panel,"Pair.tsx"),`
import { useState, useEffect } from "react";
import { firstView, type ResultTable } from "../result-export/csvTable.js";
import { prepareTable } from "../result-export/resultExportAdapter.js";
import { displayed, filterKey } from "../result-export/csvValues.js";
import { locateResult } from "../results/locateResult.js";
import type {Panel,PanelProps} from "../../panels.js";

function Pair({session,snapshot,onLocateResult}: PanelProps) {
  const [table,set] = useState<ResultTable>();
  const [desc,flip] = useState(false);
  const job = snapshot.runs.find(r=>r.outcome?.report.result_available);
  const revision = snapshot.view?.revision;
  useEffect(()=>{
    let alive=true;
    if (job) void prepareTable(session,{solve:job.id,revision:job.revision},
      {...firstView(),filter:{kinds:["paired_displacement"]},sort:{column:"entity",direction:desc?"descending":"ascending"}})
      .then(t=>{if(alive)set(t);});
    return ()=>{alive=false;};
  },[desc,job,session]);
  if (!table || !revision) return <p aria-busy="true">Reading two rows</p>;
  return <div>
    <span id="first">First row</span> <output aria-labelledby="first">{filterKey(table,table.rows[0],"entity")}</output>
    <button onClick={()=>{set(undefined);flip(!desc);}}>Reverse order</button>
    <table><tbody>{table.rows.map(row=>{
      const name=filterKey(table,row,"entity");
      return <tr key={row.ordinal}><th>{name}</th><td>
        <button aria-label={"Find "+name} onClick={async()=>onLocateResult?.(await locateResult(session,table,row,revision))}>
          {displayed(table,row)}
        </button></td></tr>;
    })}</tbody></table>
  </div>;
}
export default {id:"pair",title:"Equal values",example:"Locate two identical readings",content:Pair} satisfies Panel;
`);
}

if (import.meta.main) test("instrumentation requires a unique insertion point", t => {
  const dir=mkdtempSync(join(tmpdir(),"navigation-"));
  t.after(()=>rmSync(dir,{recursive:true,force:true}));
  const path=join(dir,"sample.ts");
  for (const text of ["other();","draw(); draw();"]) {
    writeFileSync(path,text);
    assert.throws(()=>insert(path,"draw();","observe();"),assert.AssertionError);
    assert.equal(readFileSync(path,"utf8"),text);
  }
  writeFileSync(path,"draw();");
  insert(path,"draw();","observe();");
  assert.equal(readFileSync(path,"utf8"),"draw();\nobserve();");
});
