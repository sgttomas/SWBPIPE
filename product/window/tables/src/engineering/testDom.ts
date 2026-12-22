import {JSDOM} from "jsdom";

const {window} = new JSDOM("<main></main>", {pretendToBeVisual:true});
Object.assign(globalThis, {window,document:window.document, HTMLElement:window.HTMLElement, Element:window.Element,
  Node:window.Node, HTMLInputElement:window.HTMLInputElement, getComputedStyle:window.getComputedStyle,
  MutationObserver:window.MutationObserver, IS_REACT_ACT_ENVIRONMENT:true});
