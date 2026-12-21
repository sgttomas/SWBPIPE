import "./dom.test.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { drawingMenu } from "./PipeViewport.js";
import { cantilever } from "./fixture.test.js";
import { selectionKeys,geometry } from "./geometry.js";

test("the supplied shell menu receives the picked key, anchor and focus return point",()=>{
  const node={kind:"node",id:"b"};
  const canvas=document.createElement("canvas");
  const events:unknown[]=[];
  const menu=drawingMenu(node,canvas,{x:320,y:144},key=>events.push(key),()=>events.push("fit"));
  assert.deepEqual(menu.request.anchor,{x:320,y:144});
  assert.equal(menu.request.returnFocus,canvas);
  assert.equal(menu.key,node);
  assert.deepEqual(events,[]);
  menu.entries.forEach(entry=>entry.run());
  assert.deepEqual(events,[node,"fit"]);
  assert.deepEqual(selectionKeys(geometry(cantilever()),menu.key),['["node","b"]']);
  assert.deepEqual(selectionKeys(geometry(cantilever()),{...node,kind:"support"}),[]);
});
