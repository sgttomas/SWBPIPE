import assert from "node:assert/strict";
import { test } from "node:test";
import type { ViewHost } from "./arraySource.js";
import { basis, cantilever, identity, reading, record } from "./fixture.test.js";
import { openRecordedDrawing } from "./recordedDrawing.js";

function sample(count=1001,model=cantilever()) {
  const anchor={windowKey:8,openedAt:2,projectRevision:4,ordinal:count-1,id:"x"+(count-1)};
  const kind="global_nodal_displacement_x";
  const selected={identity,project_revision:4,ordinal:anchor.ordinal,id:anchor.id,current:false};
  const quantity={kind,basis,quantity:"Movement",sign:"Positive along X",place:"node",combine:"signed_component",count};
  const geometry={...model,...selected,quantities:[quantity]};
  const requests:number[][]=[];
  const controller=new AbortController();
  let open=true;
  const page=(offset:number,limit:number)=>{
    const end=Math.min(offset+limit,count);
    const entries=Array.from({length:end-offset},(_,i)=>{
      const ordinal=offset+i;
      return {...reading("x"+ordinal,kind,"a",ordinal,"mm"),ordinal};
    });
    const names={a:{kind:"node",name:null},"tip-load":{kind:"case",name:null}};
    const array={...quantity,identity,entries};
    return {...selected,page:{kind,basis,names,offset,limit,total:count,next:end<count?end:null,array}};
  };
  type Reply=ReturnType<typeof page>;
  const read=(alter?:(input:Reply)=>Reply)=>{
    const host:ViewHost={offered:new Map(),async send(name,text,expected){
      assert.equal(name,"read_project_drawing");
      assert.deepEqual(expected,{model:4});
      const {query,...request}=JSON.parse(text);
      assert.deepEqual(request,{...identity,ordinal:anchor.ordinal,id:anchor.id});
      if (query.view==="geometry") return geometry;
      const {offset,limit}=query.page;
      assert.deepEqual(query,{view:"group",basis,kind,page:{offset,limit}});
      requests.push([offset,limit]);
      const result=page(offset,limit);
      return alter ? alter(result) : result;
    }};
    return openRecordedDrawing(host,anchor,identity,count,kind,basis,()=>open,controller.signal);
  };
  return {read,requests,controller,kind,geometry,close:()=>{open=false;}};
}

test("a recorded group ends exactly at or beyond a page boundary and never repeats the chosen page",async()=>{
  for (const count of [999,1000,1001,2000]) {
    const {read,requests,controller,kind}=sample(count);
    const recorded=await read();
    assert.ok(recorded);
    const array=await recorded.group(kind,basis,controller.signal);
    assert.deepEqual(requests,count<=1000 ? [[0,1000]] : [[0,1000],[1000,1000]]);
    assert.equal(array.entries.length,count);
    assert.equal(array.entries.at(-1)?.row.id,recorded.id);
    assert.equal(array.current,false);
    assert.ok(Object.isFrozen(recorded.view.geometry.points[0].metres));
    assert.ok(Object.isFrozen(array.names?.a) && Object.isFrozen(array.entries.at(-1)?.row));
    controller.abort();
    await assert.rejects(recorded.group(kind,basis,controller.signal),/no longer open/);
  }
});

test("only an encoded size refusal shrinks the same page before continuing",async()=>{
  const {read,requests}=sample();
  await read(reply=>{
    if (reply.page.limit===1000) throw Error("The recorded drawing exceeds the reply size limit.");
    return reply;
  });
  assert.deepEqual(requests,[[0,1000],[0,500],[500,500],[1000,500]]);
  await assert.rejects(sample().read(()=>{throw Error("Memory unavailable");}),/Memory unavailable/);
});

test("missing, swapped or inconsistent continuations cannot enter the drawing",async()=>{
  for (const change of ["solve","row","current","state","project","order","duplicate","name","gap","total","next",
    "kind","basis","limit","array","sign","short"]) {
    const {read}=sample();
    await assert.rejects(read(reply=>{
      const {page}=reply;
      if (page.offset===0) return reply;
      const entry=page.array.entries[0];
      switch (change) {
        case "solve": return {...reply,identity:{...identity,solve:"B"}};
        case "state": return {...reply,identity:{...identity,state:"B"}};
        case "row": return {...reply,ordinal:999};
        case "current": return {...reply,current:true};
        case "project": return {...reply,project_revision:5};
        case "order": entry.ordinal=999; break;
        case "duplicate": entry.row={...entry.row,id:"x0"}; break;
        case "name": page.names.a.kind="pipe"; break;
        case "gap": page.offset++; break;
        case "total": page.total++; break;
        case "next": page.next=1000; break;
        case "kind": page.kind="other"; break;
        case "basis": page.basis={...basis,ref_id:"other"}; break;
        case "limit": page.limit--; break;
        case "array": page.array.identity={...identity,state:"other"}; break;
        case "sign": page.array.sign="Opposite"; break;
        case "short": page.array.entries=[]; break;
      }
      return reply;
    }),Error,change);
  }
});

test("reopening or cancelling during a read stops before the next page",async()=>{
  for (const cancel of [false,true]) {
    const {read,requests,controller,close}=sample();
    await assert.rejects(read(reply=>{
      if (cancel) controller.abort(); else close();
      return reply;
    }),/no longer open/);
    assert.deepEqual(requests,[[0,1000]]);
  }
});

test("a bad continuation or fabricated component does not name a solved node",async()=>{
  for (const bad of [{page:undefined},{page:{basis:null}}]) {
    await assert.rejects(sample(1).read(reply=>Object.assign(reply,bad)),/does not continue the selected group/);
  }
  for (const id of ["spoofed-id","component:1:a"]) {
    await assert.rejects(sample(1).read(reply=>{
      Object.assign(reply.page.names,{[id]:{kind:"node",member:"a",name:null}});
      return reply;
    }),/label disagrees/);
  }
  const bend=sample(1,cantilever([record("bend","ø")]));
  const withAlias=(id:string)=>bend.read(reply=>{
    Object.assign(reply.page.names,{[id]:{kind:"bend",member:"ø",name:null}});
    return reply;
  });
  await assert.rejects(withAlias("component:1:ø"),/label disagrees/);
  assert.equal((await withAlias("component:2:ø"))?.initial.names?.["component:2:ø"].member,"ø");
  const invalid=sample(1);
  invalid.geometry.state="other";
  await assert.rejects(invalid.read(),/drawing and recorded solve disagree/);
  await assert.rejects(sample(1).read(reply=>{
    reply.page.array.entries[0].row={...reply.page.array.entries[0].row,id:"another-row"};
    return reply;
  }),/selected row is absent/);
});

test("size refusals terminate at one row and a failed aggregate leaves the next read usable",async()=>{
  const refusal=()=>{throw Error("The recorded drawing exceeds the reply size limit.");};
  const single=sample(1);
  await assert.rejects(single.read(refusal),/exceeds the reply size limit/);
  assert.deepEqual(single.requests.map(([,limit])=>limit),[1000,500,250,125,62,31,15,7,3,1]);

  const big=sample(6);
  // Why: Five 6.8 MB pages exceed 32 MiB in UTF-8 while their character count would fit.
  const ref="ø".repeat(3400000);
  await assert.rejects(big.read(reply=>{
    if (reply.page.limit>1) return refusal();
    const first=reply.page.array.entries[0];
    first.row={...first.row,source_result_refs:[ref]};
    return reply;
  }),/32 MiB drawing limit.*table remains available/);
  assert.deepEqual(big.requests.at(-1),[4,1]);
  assert.equal((await big.read())?.initial.entries.length,6);
  assert.deepEqual(big.requests.at(-1),[0,1000]);
});
