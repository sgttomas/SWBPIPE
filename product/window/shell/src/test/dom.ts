import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><html><body></body></html>", {
  url: "http://localhost/", pretendToBeVisual: true,
});
Object.assign(globalThis, { window, document: window.document, getComputedStyle: window.getComputedStyle,
  Node: window.Node, Element: window.Element, HTMLElement: window.HTMLElement, HTMLInputElement: window.HTMLInputElement,
  KeyboardEvent: window.KeyboardEvent, Event: window.Event, MouseEvent: window.MouseEvent,
  MutationObserver: window.MutationObserver, IS_REACT_ACT_ENVIRONMENT: true });

window.Element.prototype.checkVisibility = function () {
  return !this.closest("[hidden], .inactive, [inert]");
};

if (import.meta.main) test("a replacement can take focus after a surface closes", () => {
  const { body } = window.document;
  body.innerHTML = '<div><button>Row</button></div><button>Show</button>';
  const [row, show] = body.querySelectorAll("button");
  row.focus();
  assert.equal(window.document.activeElement, row);
  assert.ok(row.checkVisibility());
  row.parentElement!.className = "inactive";
  assert.ok(!row.checkVisibility());
  show.focus();
  assert.equal(window.document.activeElement, show);
});
