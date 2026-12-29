import "../../test/dom.js";
import assert from "node:assert/strict";
import {test} from "node:test";
import {act, renderHook} from "@testing-library/react";
import {useSyncExternalStore} from "react";
import {outcome, trial, view} from "../../test/session.js";
import {useModelSelection} from "./modelSelection.js";

test("an edit retires a live solved reading but keeps its surviving record selected",async()=>{
  const {session,emit}=await trial();
  const key={kind:"node",id:"N"};
  const request={key,source:{solve:"A",revision:1,state:"model-1"}};
  emit({event:"outcome",revision:1,current:true,report:outcome("A",1)});
  const ui=renderHook(()=>useModelSelection(session,useSyncExternalStore(session.subscribe,session.snapshot)));
  act(()=>ui.result.current.locate(request));
  assert.equal(ui.result.current.request,request);
  act(()=>emit({event:"view",view:{...view(2),document:{records:[key]}}}));
  assert.equal(ui.result.current.request,undefined);
  assert.deepEqual(ui.result.current.selected,key);
  act(()=>emit({event:"view",view:{...view(3),document:{records:[]}}}));
  assert.equal(ui.result.current.selected,undefined);
  ui.unmount();
  session.close();
});

test("inspecting an earlier solve never replaces the current model selection", async () => {
  const {session,emit}=await trial();
  const load={kind:"point_load",id:"pull"};
  const old={key:{kind:"support",id:"gone"},source:{solve:"A",revision:1,state:"model-1"}};
  const current={...view(2),document:{records:[load]}};
  emit({event:"outcome",revision:1,current:true,report:outcome("A",1)});
  emit({event:"view",view:current});
  const ui=renderHook(()=>useModelSelection(session,useSyncExternalStore(session.subscribe,session.snapshot)));
  const state=()=>ui.result.current;
  const before=session.snapshot();
  act(()=>state().pick(load));
  for (const leave of ["return","select","discard"]) {
    act(()=>state().locate(old));
    assert.equal(state().request,old);
    assert.deepEqual(state().selected,load);
    assert.equal(session.snapshot(),before);
    act(()=>{
      if (leave==="return") state().returnToModel();
      if (leave==="select") state().pick(load);
      if (leave==="discard") emit({event:"preview_discarded",solve:"A"});
    });
    assert.equal(state().request,undefined);
    assert.deepEqual(state().selected,load);
  }
  act(()=>emit({event:"view",view:{...view(3),document:{records:[load]}},opened_at:3}));
  assert.equal(state().selected,undefined);
  ui.unmount();
  session.close();
});

test("earlier-only dismissal preserves the live request and ordinary clearing still clears it", async () => {
  const { session, emit } = await trial();
  const key = { kind: "node", id: "N" };
  const live = { key, source: { solve: "B", revision: 2, state: "model-2" } };
  const earlier = { key, source: { solve: "A", revision: 1, state: "model-1" } };
  emit({ event: "outcome", revision: 1, current: true, report: outcome("A", 1) });
  emit({ event: "view", view: view(2) });
  emit({ event: "outcome", revision: 2, current: true, report: outcome("B", 2) });
  const ui = renderHook(() => useModelSelection(session, useSyncExternalStore(session.subscribe, session.snapshot)));
  const state = () => ui.result.current;
  act(() => state().locate(live));
  act(() => state().locate(earlier));
  assert.equal(state().request, earlier);
  for (let i = 0; i < 2; i++) {
    act(() => state().locate(undefined, undefined, "earlier-only"));
    assert.equal(state().request, live);
    assert.deepEqual(state().selected, key);
  }
  act(() => state().locate(undefined, earlier));
  assert.equal(state().request, live);
  act(() => state().locate(undefined));
  assert.equal(state().selected, undefined);
  assert.equal(state().request, undefined);
  ui.unmount();
  session.close();
});

test("only explicit drawing actions advance the panel navigation signal", async () => {
  const {session,emit}=await trial();
  const key={kind:"node",id:"N"};
  emit({event:"outcome",revision:1,current:true,report:outcome("B",1)});
  const source={solve:"B",revision:1,state:"model-1"};
  const reading={ordinal:0,kind:"movement",quantity:"Movement",station:"node",component:"Y",frame:"global",value:"2 mm"};
  const request={key,source,reading};
  const ui=renderHook(()=>useModelSelection(session,useSyncExternalStore(session.subscribe,session.snapshot)));
  const nav=()=>ui.result.current;
  const step=()=>nav().drawingNavigation;
  const start=step();
  act(()=>nav().locate(request));
  assert.equal(step(),start+1);
  act(()=>nav().locate({...request,refresh:true,reading:{...reading,value:"0.002 m"}},request));
  assert.equal(nav().request?.reading?.value,"0.002 m");
  act(()=>nav().locate(undefined,request,"earlier-only"));
  act(()=>emit({event:"preview_discarded",solve:"B"}));
  assert.ok(!nav().request);
  assert.equal(step(),start+1);
  act(()=>nav().pick(key));
  act(()=>nav().pick({...key}));
  act(()=>nav().locate(undefined));
  act(()=>nav().returnToModel());
  assert.equal(step(),start+5);
  ui.unmount();
  session.close();
});
