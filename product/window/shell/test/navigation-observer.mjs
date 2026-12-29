import assert from "node:assert/strict";
import {test} from "node:test";
// Why: Only the parent knows the expected identities. The WebView receives coordinates for pixel sampling.
export async function observeNavigation(step, outcome, target, {call, until, pause, drawn, readingTarget}) {
  const list = selector => [...document.querySelectorAll(selector)];
  const request = (name,args={}) => call(name,new TextEncoder().encode(JSON.stringify({id:"inspect",request:"window",arguments:args})));
  const state = async () => ({view:await request("read_model"),history:await request("read_history")});
  const o = outcome.navigation = {};
  if (step.id==="solve-both") {
    globalThis.followSolve={solve:outcome.solve.job,revision:outcome.solve.native.revision};
    o.native=await state();
  }
  const following=globalThis.followSolve;
  if (following && (["enter-node","apply","check-move","load-in-live","delete-clamp","switch-SI","restored-reaction"].includes(step.id)
      || /^(sort|see|read-signed|leave|live-load)-(moved|removed)$/.test(step.id))) {
    o.native=await state();
    o.link=window.followedRow;
    if (/^(sort|read-signed)-(moved|removed)$/.test(step.id) || step.id==="restored-reaction") {
      const table=list('table[aria-label="Solved results"] tbody tr').filter(drawn);
      if (table.length!==1) throw Error("Expected exactly one filtered support row");
      const [row]=table;
      o.table={
        solve:document.querySelector(".result-state [title]")?.title,
        ordinal:row.dataset.trialOrdinal,
        cells:Object.fromEntries([...row.querySelectorAll("td[data-column]")].map(c=>[c.dataset.column,c.textContent])),
        details:Object.fromEntries(list(".result-selection dt").map(d=>[d.textContent,d.nextElementSibling.textContent])),
      };
      // Why: The table, array and drawing can display identical numbers for different source rows.
      const ordinal=Number(o.table.ordinal);
      o.page=await request("read_result_page",{...following,query:{offset:ordinal,limit:1}});
      const [published]=o.page.rows;
      o.array=await request("read_view_array",{...following,basis:published.row.basis_ref,kind:published.row.kind});
      o.solved=await request("read_solved_view",following);
      if (!step.id.startsWith("sort-")) {
        const field=label=>readingTarget(label).value;
        o.drawing={solve:field("Drawing solve"),case:field("Drawing case"),node:field("Reaction node"),
          title:document.querySelector(".linked-reading")?.title,status:field("Drawing results"),
          reading:field("Table reading"),component:field("3D Fy"),value:field("Drawing value"),entity:field("Drawing entity")};
      }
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
  const blank=await present([]);
  const restored=await present(first.keys);
  function changed([x,y],pixels,radius) {
    let count=0;
    for(let i=Math.max(0,Math.floor(x)-radius);i<Math.min(canvas.width,x+radius);i++) {
      for(let j=Math.max(0,Math.floor(y)-radius);j<Math.min(canvas.height,y+radius);j++) {
        const k=(j*canvas.width+i)*4;
        if ([0,1,2,3].some(c=>pixels[k+c]!==first.pixels[k+c])) count++;
      }
    }
    return count;
  }
  o.delta=[changed(point,blank,18),changed(point,restored,18),changed(other,blank,6)];
}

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
