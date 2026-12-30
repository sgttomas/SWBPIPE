import assert from "node:assert/strict";
import {test} from "node:test";
// Why: Only the parent knows the expected identities. The WebView receives sample points and any unselected control node.
export async function observeNavigation(step, outcome, target, {call, until, pause, drawn, readingTarget}) {
  const list = selector => [...document.querySelectorAll(selector)];
  const request = name => call(name,new TextEncoder().encode(JSON.stringify({id:"inspect",request:"window",arguments:{}})));
  const state = async () => ({view:await request("read_model"),history:await request("read_history")});
  const o = outcome.navigation = {};
  if (step.id==="find-reaction") {
    const [row,...others]=list(".results-grid tbody tr");
    if (!row || others.length) throw Error("Expected one filtered result");
    const grid=row.closest(".results-grid");
    const sign=row.querySelector('[data-column="sign_convention"]');
    const start=grid.scrollLeft;
    try {
      grid.scrollLeft=grid.scrollWidth;
      // Why: The sticky header and a horizontal scrollbar can leave less than a full row in view.
      const bounds=grid.getBoundingClientRect();
      const top=grid.querySelector("thead th").getBoundingClientRect().bottom;
      const bottom=bounds.top+grid.clientTop+grid.clientHeight;
      const body=row.getBoundingClientRect();
      const range=document.createRange();
      range.selectNodeContents(sign);
      const lines=[...range.getClientRects()];
      const visible=lines.length>0 && lines.every(line=>line.width>0 && line.height>0 &&
        [line.top+1,line.bottom-1].every(y=>sign.contains(document.elementFromPoint(line.left+line.width/2,y))));
      o.result={component:row.querySelector('[data-column="component"]').innerText,sign:sign.innerText,
        complete:body.top>=top && body.bottom<=bottom && visible};
    } finally {
      grid.scrollLeft=start;
    }
  }
  if (step.id==="enumerate" || step.id.startsWith("only-")) {
    o.inventory=list(".record-list [data-record-id]").filter(drawn).map(r=>[r.dataset.recordKind,r.dataset.recordId]);
  }
  if (step.id==="model" || /-(edit|undo|redo|original)$/.test(step.id)) {
    if (document.querySelector(".record-list")) o.native=await state();
  }
  if (step.id==="another-case" || step.id==="load-from-case" || step.id==="load-at-drawing" || step.id==="leave-load-in-drawing") {
    o.cases=list(".case-link[aria-pressed=true]").filter(drawn).map(e=>e.getAttribute("aria-label"));
  }
  // Why: Confirmation, removal and undo advance the revision. Run them after the last scripted reading.
  if (step.id==="cancel-note") {
    const send=async ({id,operation:tool,arguments:args},revision)=>{
      const request={id,request:"check-"+tool,expected:{model:revision},arguments:args};
      const [receipt]=await call("native_smoke_tool",{calls:[[tool,JSON.stringify(request)]]});
      return receipt;
    };
    const start=await state();
    const rev=start.view.revision;
    const stale=await send({id:"late",operation:"set_field",arguments:{record:"valve",target:"gate",values:{name:"Late"}}},rev-1);
    o.stale=[stale.refusal?.reason,JSON.stringify(await state())===JSON.stringify(start)];
    const confirm=await send({id:"confirm",operation:"confirm_value",arguments:{target:"gate",field:"name"}},rev);
    await until(()=>!document.querySelector('[aria-busy="true"]'),3500,"the assistant confirmation");
    const unchanged=await state();
    o.confirm=[confirm.result?.model,unchanged.view, list('.record-list [aria-pressed=true] .record-pending, [data-field="name"] .record-pending')
      .filter(drawn).map(item=>item.textContent)];
    const deleted=await send({id:"remove",operation:"delete_support",arguments:{target:"stop"}},unchanged.view.revision);
    o.prior=start.view.document;
    o.removed=(await state()).view.document;
    await send({id:"restore",operation:"undo",arguments:{}},deleted.result.model);
    o.restored=(await state()).view.document;
  }
  if (outcome.tool?.name==="read_record" && outcome.tool.result.record.kept?.length) {
    const input=readingTarget(step.read);
    const record=outcome.tool.result.record;
    const before=await state();
    o.fields=list(".record-field").map(item=>[item.dataset.field,item.querySelector(".record-value")?.textContent]);
    o.credit=document.querySelector('[data-field="name"] small')?.textContent;
    o.pending=list('.record-list [aria-pressed=true] .record-pending, [data-field="name"] .record-pending')
      .filter(drawn).map(item=>item.textContent);
    o.attribute=[input.dataset.attributeId,input.value,input.readOnly];
    if (["read-l5","read-leg","read-gate","read-stop"].includes(step.id)) {
      input.focus();
      input.select();
      if (document.execCommand("insertText",false,"altered")) throw Error("Typed into a file attribute");
      const paste=new DataTransfer();
      paste.setData("text/plain","altered");
      input.dispatchEvent(new ClipboardEvent("paste",{clipboardData:paste,bubbles:true,cancelable:true}));
      const fields={target:record.id,values:{kept:"altered"}};
      const edit=record.kind==="line"
        ? {id:"kept",operation:"update_line",arguments:fields}
        : record.kind==="support"
          ? {id:"kept",operation:"update_support",arguments:{...fields,record:record.kind}}
          : {id:"kept",operation:"set_field",arguments:{...fields,record:record.kind}};
      const change={id:edit.id,request:"kept-"+record.id,expected:{model:before.view.revision},arguments:edit.arguments};
      try {
        await call("native_smoke_tool",{calls:[[edit.operation,JSON.stringify(change)]]});
      } catch (error) { o.refusal=String(error); }
      await pause();
      if (JSON.stringify(await state())!==JSON.stringify(before) || input.value!==o.attribute[1]) {
        throw Error("Attempted file edit changed the record or history");
      }
    }
  }
  if (step.id==="ratio-start" || step.id==="ratio-end") {
    o.native=await state();
    o.input=window.viewInput;
    o.solve=readingTarget("Solve to evaluate").value;
  }
  if (step.id.startsWith("ratio-pick-")) {
    const [,,action,index]=step.id.split("-");
    if (!["click","enter","space"].includes(action)) throw Error("Unknown ratio action "+action);
    const cells=list('.ratio-grid tbody td[data-column="ratio"]').filter(drawn);
    o.ratios=cells.map(cell=>cell.textContent);
    o.solve=readingTarget("Solve to evaluate").value;
    const cell=cells[index], row=cell.closest("tr");
    row.focus();
    cell.scrollIntoView({block:"center",behavior:"instant"});
    const box=cell.getBoundingClientRect();
    if (!cell.contains(document.elementFromPoint(box.x+box.width/2,box.y+box.height/2))) throw Error("Ratio is covered");
    const before=JSON.stringify(window.viewInput);
    if (action==="click") cell.click();
    else row.dispatchEvent(new KeyboardEvent("keydown",{key:action==="enter"?"Enter":" ",bubbles:true,cancelable:true}));
    await until(()=>JSON.stringify(window.viewInput)!==before,3500,"a new drawing selection for "+step.id);
    await pause();
  }
  if (step.id==="ratio-member") o.buttons=list(".ratio-detail button").filter(drawn).map(button=>button.textContent);
  if (!target) return;
  const inFrame = (item,clip) => {
    const box=item.getBoundingClientRect(), area=clip.getBoundingClientRect();
    const top=clip.querySelector("thead th")?.getBoundingClientRect().bottom ?? area.top;
    return drawn(item) && box.top>=top-1 && box.bottom<=area.top+clip.clientHeight+1 &&
      box.left>=area.left-1 && box.right<=area.left+clip.clientWidth+1 && item.contains(
        document.elementFromPoint((box.left+box.right)/2,(box.top+box.bottom)/2));
  };
  const canvas=document.querySelector(".figure:not([hidden]) canvas");
  await until(()=>canvas.trial?.keys?.length===1,3500,"a selected frame");
  const first=canvas.trial;
  const inside=([x,y,z],margin)=>x>=margin && x<canvas.width-margin &&
    y>=margin && y<canvas.height-margin && Math.abs(z)<=1;
  const point=first.project(target.point);
  const rows=list(".run-grid tbody tr");
  const visible=row=>inFrame(row.cells[0],row.closest(".sheet-scroll"));
  if (target.before) {
    const row=rows.find(row=>row.cells[0].textContent===target.before);
    o.before=[inside(point,0),visible(row)];
    return;
  }
  o.browser=list(".record-list [aria-pressed=true]").map(e=>[e.dataset.recordKind,e.dataset.recordId,inFrame(e,e.closest(".record-list"))]);
  o.layout=rows.filter(r=>r.getAttribute("aria-selected")==="true").map(r=>[r.cells[0].textContent,visible(r)]);
  o.input=window.viewInput;
  o.keys=first.keys.map(k=>JSON.parse(k));
  o.revision=first.revision;
  o.labels=list(".figure-labels button[aria-pressed=true]").filter(drawn).map(b=>[b.getAttribute("aria-label"),b.textContent]);
  const distance=([x,y])=>Math.hypot(x-point[0],y-point[1]);
  const other=target.controls.map(first.project).filter(p=>inside(p,8) && distance(p)>26)
    .sort((a,b)=>distance(b)-distance(a))[0];
  if (!inside(point,0) || !other) throw Error("Missing projected point or comparison point at "+step.id);
  async function present(keys) {
    const previous=canvas.trial.sequence;
    first.present(keys);
    await until(()=>canvas.trial.sequence>previous,3500,"a new selection frame");
    const next=canvas.trial;
    if (JSON.stringify(next.camera)!==JSON.stringify(first.camera) || next.pixels.length!==first.pixels.length) {
      throw Error("Camera or buffer changed during selection comparison");
    }
    return next.pixels;
  }
  // Why: Keep the sample within three CSS pixels of the projected point at any canvas scale.
  // Round the edges separately so a fractional scale cannot push the sample into a neighboring highlight.
  const rx=3*canvas.width/canvas.clientWidth, ry=3*canvas.height/canvas.clientHeight;
  if (![rx,ry].every(r=>Number.isFinite(r) && r>=1)) throw Error("Invalid canvas scale at "+step.id);
  const probe=([x,y])=>[Math.round(x-rx),Math.round(y-ry),Math.round(x+rx),Math.round(y+ry)];
  const box=([x,y],r)=>[Math.floor(x)-r,Math.floor(y)-r,x+r,y+r];
  const blank=await present([]);
  if (target.clear) o.near=target.clear.map(p=>{
    const at=first.project(p);
    if (!inside(at,8)) throw Error("Missing adjacent control at "+step.id);
    return changed(probe(at),blank);
  });
  // Why: A highlighted pipe can cover part of its end node. Adding that node must light up new pixels.
  if (target.ends) o.added=[];
  for (const [p,id] of target.ends??[]) {
    const at=first.project(p);
    if (!inside(at,8)) throw Error("Missing end node at "+step.id);
    const both=await present([...first.keys,JSON.stringify(["node",id])]);
    o.added.push(changed(probe(at),both,true));
  }
  const restored=await present(first.keys);
  function changed([left,bottom,right,top],pixels,onlyClear=false) {
    let count=0;
    for(let i=Math.max(0,left);i<Math.min(canvas.width,right);i++) {
      for(let j=Math.max(0,bottom);j<Math.min(canvas.height,top);j++) {
        const k=(j*canvas.width+i)*4;
        if (onlyClear && [0,1,2,3].some(c=>blank[k+c]!==first.pixels[k+c])) continue;
        if ([0,1,2,3].some(c=>pixels[k+c]!==first.pixels[k+c])) count++;
      }
    }
    return count;
  }
  // Why: For a short pipe a lit endpoint alone can reach the wider selection sample.
  const selection=target.ends?probe(point):box(point,18);
  o.delta=[changed(selection,blank),changed(box(point,18),restored),changed(box(other,6),blank)];
}

if (import.meta.main) test("a pipe, its endpoint and a nearby support stay distinct at different canvas scales", async t => {
  const prior={window:globalThis.window,document:globalThis.document};
  t.after(()=>{
    for (const [key,value] of Object.entries(prior)) {
      if (value===undefined) delete globalThis[key];
      else globalThis[key]=value;
    }
  });
  globalThis.window={};
  const target={point:[32],controls:[[72]],clear:[[20]],ends:[[[46],"end"]]};
  for (const vertical of [false,true]) for (const scale of [1,1.17,1.25,2]) {
    const [clientWidth,clientHeight]=vertical?[32,96]:[96,32];
    const canvas={clientWidth,clientHeight,width:Math.floor(clientWidth*scale),height:Math.floor(clientHeight*scale)};
    globalThis.document={querySelector:()=>canvas,querySelectorAll:()=>[]};
    const project=([place])=>{
      const [x,y]=vertical?[16,place]:[place,16];
      return [x*canvas.width/clientWidth,y*canvas.height/clientHeight,0];
    };
    const offset=place=>{
      const [x,y]=project([place]);
      return 4*(Math.floor(y)*canvas.width+Math.floor(x));
    };
    async function sample(lit,added=46) {
      let sequence=0;
      function present(keys) {
        const pixels=new Uint8Array(canvas.width*canvas.height*4);
        if (keys.length) for (const place of lit) pixels[offset(place)]=255;
        if (keys.length===2) pixels[offset(added)]=128;
        canvas.trial={keys,sequence:++sequence,pixels,present,project};
      }
      present([JSON.stringify(["pipe","p1"])]);
      const outcome={};
      await observeNavigation({id:"read-p1"},outcome,target,{drawn:()=>true,until:check=>assert.ok(check())});
      return outcome.navigation;
    }
    const pipe=await sample([23.5,32]);
    assert.deepEqual(pipe.near,[0],"the pipe's edge is 3.5 CSS pixels from the support");
    assert.deepEqual(pipe.added,[1]);
    assert.deepEqual(pipe.delta,[1,0,0]);
    assert.deepEqual((await sample([22.5,32])).near,[1],"a change inside the support sample counts");
    assert.equal((await sample([46])).delta[0],0,"the endpoint alone cannot stand in for the pipe");
    assert.deepEqual((await sample([32,46])).added,[0],"recoloring a lit pixel adds no endpoint coverage");
    assert.deepEqual((await sample([32],50)).added,[0],"a change away from the endpoint does not count");
    canvas[vertical?"clientHeight":"clientWidth"]=0;
    await assert.rejects(sample([32]),/Invalid canvas scale/);
  }
});

if (import.meta.main) test("an unknown ratio action cannot become a Space press", async () => {
  await assert.rejects(observeNavigation({id:"ratio-pick-other-0"},{},null,{}),/Unknown ratio action/);
});

if (import.meta.main) test("case observations distinguish visible and cleared links", async t => {
  const prior=globalThis.document;
  t.after(()=>{if (prior) globalThis.document=prior; else delete globalThis.document;});
  const link=(name,visible)=>({visible,getAttribute:key=>key==="aria-label"?name:null});
  let items=[link("hidden",false),link("load",true)];
  globalThis.document={querySelectorAll(selector){
    assert.equal(selector,".case-link[aria-pressed=true]");
    return items;
  }};
  const outcome={};
  const observe=id=>observeNavigation({id},outcome,null,{drawn:item=>item.visible});
  await observe("load-at-drawing");
  assert.deepEqual(outcome.navigation.cases,["load"]);
  items=[];
  await observe("leave-load-in-drawing");
  assert.deepEqual(outcome.navigation.cases,[]);
});
