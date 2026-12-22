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
