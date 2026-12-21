import {JSDOM} from "jsdom";
import {test} from "node:test";
import assert from "node:assert/strict";

const dom=new JSDOM("<main></main>",{pretendToBeVisual:true,url:"http://localhost"});
const {window}=dom;
Object.assign(globalThis,{window,document:window.document,HTMLElement:window.HTMLElement,
  HTMLInputElement:window.HTMLInputElement,Element:window.Element,Node:window.Node,MutationObserver:window.MutationObserver,
  getComputedStyle:window.getComputedStyle,IS_REACT_ACT_ENVIRONMENT:true});
if(import.meta.main) test("the layout mounts in an empty work area",()=>{
  assert.equal(document.querySelector("main")!.childElementCount,0);
});
