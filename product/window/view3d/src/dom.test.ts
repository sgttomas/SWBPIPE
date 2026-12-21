import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><html><body></body></html>", {
  url: "http://localhost/", pretendToBeVisual: true,
});
Object.assign(globalThis, { window, document: window.document, getComputedStyle: window.getComputedStyle,
  Node: window.Node, Element: window.Element, HTMLElement: window.HTMLElement, HTMLInputElement: window.HTMLInputElement,
  HTMLCanvasElement: window.HTMLCanvasElement, SVGElement: window.SVGElement, DOMRect: window.DOMRect,
  KeyboardEvent: window.KeyboardEvent, Event: window.Event, EventTarget: window.EventTarget, MouseEvent: window.MouseEvent,
  requestAnimationFrame: window.requestAnimationFrame.bind(window),
  cancelAnimationFrame: window.cancelAnimationFrame.bind(window),
  MutationObserver: window.MutationObserver, IS_REACT_ACT_ENVIRONMENT: true });

// Why: Unmounting exercises the component too. Its errors belong to the test using the view.
export function withCleanup(dispose:()=>void) {
  return (name:string, exercise:()=>void|Promise<void>) => test(name,async()=>{
    const errors:unknown[]=[];
    const record=(event:ErrorEvent)=>{errors.push(event.error ?? event.message);};
    window.addEventListener("error",record);
    try {
      try { await exercise(); } finally { dispose(); }
      if (errors.length) throw new AggregateError(errors,"Error reported by the view");
    } finally {
      window.removeEventListener("error",record);
    }
  });
}

if (import.meta.main) test("a canvas can receive keyboard focus again when the menu closes",()=>{
  const canvas=document.createElement("canvas");
  canvas.tabIndex=0;
  document.body.append(canvas);
  canvas.focus();
  assert.equal(document.activeElement,canvas);
  const menu=document.createElement("button");
  document.body.append(menu);
  menu.focus();
  assert.equal(document.activeElement,menu);
  menu.remove();
  canvas.focus();
  assert.equal(document.activeElement,canvas);
  canvas.remove();
});
