import "../../../test/dom.js";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, it, mock } from "node:test";
import assert from "node:assert/strict";
import { ContextMenu, isContextMenuKey, keyboardMenuRequest, type ContextMenuEntry, type ContextMenuRequest } from "./ContextMenu.js";

afterEach(cleanup);

function Harness({ entries }: { entries: readonly ContextMenuEntry[] }) {
  const [request, setRequest] = useState<ContextMenuRequest | null>(null);
  return (
    <>
      <button type="button" data-testid="before">Before</button>
      <button type="button" data-testid="invoker" onKeyDown={(event) => {
        if (!isContextMenuKey(event)) return;
        event.preventDefault();
        setRequest(keyboardMenuRequest(event.currentTarget));
      }}>Invoker</button>
      <button type="button" data-testid="elsewhere">Elsewhere</button>
      {request ? <ContextMenu label="Commands for node N1" entries={entries} request={request} onClose={() => setRequest(null)} /> : null}
    </>
  );
}

function entries(run = mock.fn()) {
  const list: ContextMenuEntry[] = [
    { kind: "command", id: "hide", label: "Hide selected", shortcut: "H", run: () => run("hide") },
    { kind: "command", id: "isolate", label: "Isolate selected", disabled: true, reason: "Nothing drawable is selected.", run: () => run("isolate") },
    { kind: "separator", id: "sep" },
    { kind: "command", id: "fit", label: "Fit selection", run: () => run("fit") },
    { kind: "command", id: "show", label: "Show all", run: () => run("show") }
  ];
  return { list, run };
}

function open(key: { key: string; shiftKey?: boolean } = { key: "F10", shiftKey: true }) {
  const invoker = screen.getByTestId("invoker");
  invoker.focus();
  fireEvent.keyDown(invoker, key);
  return invoker;
}

const item = (id: string) => screen.getByTestId(`context-menu-item-${id}`);

describe("the context menu", () => {
  it("names the action separately from its shortcut and disabled explanation", () => {
    const { list } = entries();
    render(<Harness entries={[...list, { kind: "command", id: "Inspect", label: " ", run: () => {} }]} />);
    open();
    assert.ok(screen.getByRole("menuitem", {name: "Hide selected"}) === item("hide"));
    assert.ok(screen.getByRole("menuitem", {name: "Isolate selected"}) === item("isolate"));
    assert.equal(item("Inspect").getAttribute("aria-label"), "Inspect");
  });

  it("recognises Shift+F10 and the ContextMenu key only", () => {
    const base = { shiftKey: false, ctrlKey: false, metaKey: false, altKey: false };
    assert.equal(isContextMenuKey({ ...base, key: "F10", shiftKey: true }), true);
    assert.equal(isContextMenuKey({ ...base, key: "ContextMenu" }), true);
    assert.equal(isContextMenuKey({ ...base, key: "F10" }), false);
    assert.equal(isContextMenuKey({ ...base, key: "F10", shiftKey: true, ctrlKey: true }), false);
    assert.equal(isContextMenuKey({ ...base, key: "ContextMenu", altKey: true }), false);
  });

  it("opens from the keyboard with menu semantics and focuses the first enabled item", () => {
    render(<Harness entries={entries().list} />);
    open({ key: "ContextMenu" });
    const menu = screen.getByRole("menu", { name: "Commands for node N1" });
    assert.deepEqual(screen.getAllByRole("menuitem").map((element) => element.textContent), [
      "Hide selectedH", "Isolate selectedNothing drawable is selected.", "Fit selection", "Show all"
    ]);
    assert.ok(screen.getByRole("separator").isConnected);
    assert.ok(menu.contains(document.activeElement as HTMLElement));
    assert.ok(document.activeElement === item("hide"));
    assert.equal(item("hide").getAttribute("aria-keyshortcuts"), "H");
  });

  it("moves with the Arrow keys (wrapping), Home and End, and over disabled items", () => {
    render(<Harness entries={entries().list} />);
    open();
    const menu = screen.getByRole("menu");
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    assert.ok(document.activeElement === item("isolate"));
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    assert.ok(document.activeElement === item("fit"));
    fireEvent.keyDown(menu, { key: "End" });
    assert.ok(document.activeElement === item("show"));
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    assert.ok(document.activeElement === item("hide"));
    fireEvent.keyDown(menu, { key: "ArrowUp" });
    assert.ok(document.activeElement === item("show"));
    fireEvent.keyDown(menu, { key: "Home" });
    assert.ok(document.activeElement === item("hide"));
    fireEvent.keyDown(menu, { key: "s" });
    assert.ok(document.activeElement === item("show"));
  });

  it("acts on Enter and Space, closes and returns focus to the invoker", () => {
    const { list, run } = entries();
    render(<Harness entries={list} />);
    const invoker = open();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    assert.deepEqual(run.mock.calls.at(-1)?.arguments, ["hide"]);
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === invoker);

    open();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "End" });
    fireEvent.keyDown(screen.getByRole("menu"), { key: " " });
    assert.deepEqual(run.mock.calls.at(-1)?.arguments, ["show"]);
    assert.ok(document.activeElement === invoker);
  });

  it("keeps a disabled item focusable, states its reason and does not run it", () => {
    const { list, run } = entries();
    render(<Harness entries={list} />);
    open();
    const isolate = item("isolate");
    assert.equal(isolate.getAttribute("aria-disabled"), "true");
    assert.equal(document.getElementById(isolate.getAttribute("aria-describedby")!)?.textContent, "Nothing drawable is selected.");
    fireEvent.keyDown(screen.getByRole("menu"), { key: "ArrowDown" });
    assert.ok(document.activeElement === isolate);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    fireEvent.click(isolate);
    assert.equal(run.mock.callCount(), 0);
    assert.ok(screen.getByRole("menu").isConnected);
  });

  it("closes on Escape with focus back on the invoker, and keeps keys from the surface below", () => {
    const surfaceKeys = mock.fn();
    render(<div onKeyDown={surfaceKeys}><Harness entries={entries().list} /></div>);
    const invoker = open();
    surfaceKeys.mock.resetCalls();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "h" });
    fireEvent.keyDown(screen.getByRole("menu"), { key: "ArrowDown" });
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    assert.equal(surfaceKeys.mock.callCount(), 0);
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === invoker);
  });

  it("closes on Tab and moves to the tab stop after the invoker, and on Shift+Tab to the one before", () => {
    const surfaceKeys = mock.fn();
    const { list, run } = entries();
    render(<div onKeyDown={surfaceKeys}><Harness entries={list} /></div>);
    open();
    surfaceKeys.mock.resetCalls();
    const tab = fireEvent.keyDown(screen.getByRole("menu"), { key: "Tab" });
    assert.equal(tab, false);
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === screen.getByTestId("elsewhere"));
    open();
    surfaceKeys.mock.resetCalls();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Tab", shiftKey: true });
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === screen.getByTestId("before"));
    assert.equal(surfaceKeys.mock.callCount(), 0);
    assert.equal(run.mock.callCount(), 0);
  });

  it("closes on a pointer press outside without taking focus back", () => {
    render(<Harness entries={entries().list} />);
    open();
    const elsewhere = screen.getByTestId("elsewhere");
    fireEvent.pointerDown(elsewhere);
    elsewhere.focus();
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === elsewhere);
  });

  it("runs a clicked item", () => {
    const { list, run } = entries();
    render(<Harness entries={list} />);
    open();
    fireEvent.click(item("fit"));
    assert.deepEqual(run.mock.calls.at(-1)?.arguments, ["fit"]);
    assert.ok(screen.queryByRole("menu") === null);
  });
});

// A surface that a command can change: the invoker can be hidden or removed, and the surface
// names its equivalents and stable places as the menu request's fallbacks.
function Surface({ effect, fallbacks = true }: { effect: "remove" | "hide" | "hide-surface" | "focus-editor" | "none"; fallbacks?: boolean }) {
  const [request, setRequest] = useState<ContextMenuRequest | null>(null);
  const [state, setState] = useState<"shown" | "removed" | "hidden" | "surface-hidden" | "editing">("shown");
  const run = () => setState(effect === "remove" ? "removed" : effect === "hide" ? "hidden" : effect === "hide-surface" ? "surface-hidden" : effect === "focus-editor" ? "editing" : "shown");
  return (
    <div data-testid="page">
      <div data-testid="surface" className={state === "surface-hidden" ? "inactive" : undefined}>
        {state === "removed" ? null : (
          <button type="button" data-testid="row" hidden={state === "hidden"} onKeyDown={(event) => {
            if (!isContextMenuKey(event)) return;
            event.preventDefault();
            setRequest(keyboardMenuRequest(event.currentTarget, event.currentTarget, fallbacks ? () => [document.querySelector<HTMLElement>('[data-testid="row"]'), document.querySelector<HTMLElement>('[data-testid="container"]')] : undefined));
          }}>Row</button>
        )}
        <div data-testid="container" tabIndex={-1}>Container</div>
        {state === "editing" ? <input aria-label="Editor" autoFocus /> : null}
      </div>
      <section data-testid="replacement" tabIndex={-1}>Replacement page</section>
      {request ? <ContextMenu label="Commands" entries={[{ kind: "command", id: "act", label: "Act", run }]} request={request} onClose={() => setRequest(null)} /> : null}
    </div>
  );
}

function openRowMenu() {
  const row = screen.getByTestId("row");
  row.focus();
  fireEvent.keyDown(row, { key: "F10", shiftKey: true });
  return row;
}

describe("focus after a command changes the invoking surface", () => {
  it("returns to the invoker when it is still shown", () => {
    render(<Surface effect="none" />);
    const row = openRowMenu();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    assert.ok(document.activeElement === row);
  });

  for (const effect of ["remove", "hide"] as const) it("recovers focus on " + effect, () => {
    render(<Surface effect={effect} />);
    openRowMenu();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    assert.ok(document.activeElement !== document.body);
    assert.ok(document.activeElement === screen.getByTestId("container"));
  });

  it("goes to the shown region that replaced a hidden surface", () => {
    render(<Surface effect="hide-surface" />);
    openRowMenu();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    assert.ok(document.activeElement === screen.getByTestId("replacement"));
  });

  it("leaves focus where the command put it", () => {
    render(<Surface effect="focus-editor" />);
    openRowMenu();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
    assert.ok(document.activeElement === screen.getByRole("textbox", { name: "Editor" }));
  });

  it("on Escape after the invoker was removed while the menu was open, goes to the stable place", () => {
    const view = render(<Surface effect="none" />);
    openRowMenu();
    view.getByTestId("row").remove();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    assert.ok(document.activeElement === screen.getByTestId("container"));
  });
});

// Tab from the menu reaches what the browser's Tab from the invoker would (the review's
// Chromium probes, TAB_ORDER): disabled controls, those in a disabled fieldset, inert and
// CSS-invisible ones are skipped (a link in a disabled fieldset is not), a radio group is one
// stop wherever its radios sit, an iframe is a stop, and at the document's ends the browser's
// own Tab proceeds from the invoker (NATIVE_EXTRA; the WebKit edge probe). Positive tabindex
// and shadow roots are outside the product's scope (Design).
type Layout = "fieldset" | "fieldset-link" | "radio" | "radio-unchecked" | "radio-unchecked-before" | "radio-outside-form" | "visibility" | "inert" | "iframe" | "edge-first" | "edge-last";
function TabPage({ layout }: { layout: Layout }) {
  const [request, setRequest] = useState<ContextMenuRequest | null>(null);
  return (
    <div>
      {layout !== "edge-first" ? <button type="button" id="before">Before</button> : null}
      {layout === "radio-unchecked-before" ? <>
        <input id="radio-a" type="radio" name="invented-radio" />
        <input id="radio-b" type="radio" name="invented-radio" />
      </> : null}
      <button type="button" id="invoker" onKeyDown={(event) => {
        if (!isContextMenuKey(event)) return;
        event.preventDefault();
        setRequest(keyboardMenuRequest(event.currentTarget));
      }}>Invoker</button>
      {layout === "fieldset" ? <fieldset disabled><button type="button" id="inherited">Disabled inherited</button></fieldset> : null}
      {layout === "fieldset-link" ? <fieldset disabled><a href="#invented" id="link">Link</a><button type="button">Disabled</button></fieldset> : null}
      {layout === "radio-outside-form" ? <>
        <form id="invented-form"><input id="radio-a" type="radio" name="invented-radio" /></form>
        <input id="radio-b" type="radio" name="invented-radio" form="invented-form" defaultChecked />
      </> : null}
      {layout === "radio" || layout === "radio-unchecked" ? <>
        <input id="radio-a" type="radio" name="invented-radio" />
        <input id="radio-b" type="radio" name="invented-radio" defaultChecked={layout === "radio"} />
      </> : null}
      {layout === "visibility" ? <button type="button" id="invisible" style={{ visibility: "hidden" }}>Invisible</button> : null}
      {layout === "inert" ? <div inert><button type="button" id="inert-button">Inert</button></div> : null}
      {layout === "iframe" ? <iframe id="frame" title="Invented frame" /> : null}
      {layout !== "edge-last" ? <button type="button" id="after">After</button> : null}
      {request ? <ContextMenu label="Commands" entries={[{ kind: "command", id: "act", label: "Act", run: () => undefined }]} request={request} onClose={() => setRequest(null)} /> : null}
    </div>
  );
}

function tabFromMenu(backward = false) {
  const invoker = document.getElementById("invoker")!;
  invoker.focus();
  fireEvent.keyDown(invoker, { key: "F10", shiftKey: true });
  const notPrevented = fireEvent.keyDown(screen.getByRole("menu"), { key: "Tab", shiftKey: backward });
  assert.ok(screen.queryByRole("menu") === null);
  return { id: (document.activeElement as HTMLElement).id, notPrevented };
}

describe("Tab from the menu follows the browser's tab order", () => {
  for (const [layout, key, expected] of [
    ["fieldset", "Tab", "after"],
    ["fieldset-link", "Tab", "link"],
    ["radio-unchecked-before", "Shift+Tab", "radio-b"],
    ["radio-outside-form", "Tab", "radio-b"],
    ["radio", "Tab", "radio-b"],
    ["radio-unchecked", "Tab", "radio-a"],
    ["visibility", "Tab", "after"],
    ["inert", "Tab", "after"],
    ["iframe", "Tab", "frame"],
    ["radio", "Shift+Tab", "before"]
  ] as const) it([layout, key, expected].join(" "), () => {
    render(<TabPage layout={layout} />);
    assert.deepEqual(tabFromMenu(key === "Shift+Tab"), { id: expected, notPrevented: false });
  });

  for (const [layout, key] of [["edge-last", "Tab"], ["edge-first", "Shift+Tab"]] as const) it(
    layout + " leaves " + key + " to the browser", () => {
      render(<TabPage layout={layout} />);
      // jsdom has no default Tab action; the review's WebKit probe shows focus then leaving the web content.
      assert.deepEqual(tabFromMenu(key === "Shift+Tab"), { id: "invoker", notPrevented: true });
    });
});

// Commands that throw, or that put focus somewhere and then hide it (COMMAND_FOCUS), and the
// generic fallback's preference for a place over an action (fallback-negative).
function CommandPage({ effect }: { effect: "throws" | "focus-hidden" | "destructive-neighbour" }) {
  const [request, setRequest] = useState<ContextMenuRequest | null>(null);
  const [hidden, setHidden] = useState(false);
  const run = () => {
    if (effect === "throws") throw new Error("INVENTED_COMMAND_FAILURE");
    if (effect === "focus-hidden") document.getElementById("invoker")?.focus();
    setHidden(true);
  };
  return (
    <div>
      <div className={hidden ? "inactive" : undefined}>
        <button type="button" id="invoker" onKeyDown={(event) => {
          if (!isContextMenuKey(event)) return;
          event.preventDefault();
          setRequest(keyboardMenuRequest(event.currentTarget, event.currentTarget,
            effect === "destructive-neighbour" ? undefined : () => [document.getElementById("stable")]));
        }}>Invoker</button>
        <div id="stable" tabIndex={-1}>Stable place</div>
      </div>
      {effect === "throws" ? null : <>
        <button type="button" id="destructive" tabIndex={-1}>Delete permanently</button>
        <section id="replacement" tabIndex={-1} aria-label="Replacement page">Replacement page</section>
      </>}
      {request ? <ContextMenu label="Commands" entries={[{ kind: "command", id: "act", label: "Act", run }]} request={request} onClose={() => setRequest(null)} /> : null}
    </div>
  );
}

function runFromMenu() {
  const invoker = document.getElementById("invoker")!;
  invoker.focus();
  fireEvent.keyDown(invoker, { key: "F10", shiftKey: true });
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Enter" });
}

describe("focus after unusual commands", () => {
  it("recovers focus when the command throws, and the error still propagates", () => {
    const errors: string[] = [];
    const onError = (event: ErrorEvent) => { errors.push(event.error?.message ?? event.message); event.preventDefault(); };
    window.addEventListener("error", onError);
    try {
      render(<CommandPage effect="throws" />);
      runFromMenu();
    } finally {
      window.removeEventListener("error", onError);
    }
    assert.deepEqual(errors, ["INVENTED_COMMAND_FAILURE"]);
    assert.ok(screen.queryByRole("menu") === null);
    assert.ok(document.activeElement === document.getElementById("invoker"));
  });

  it("does not keep focus a command put on an element it then hid", () => {
    render(<CommandPage effect="focus-hidden" />);
    runFromMenu();
    assert.ok(document.activeElement !== document.getElementById("invoker"));
    assert.ok(document.activeElement === document.getElementById("replacement"));
  });

  it("prefers a page region over a tabindex=-1 button when nothing designated is shown", () => {
    render(<CommandPage effect="destructive-neighbour" />);
    runFromMenu();
    assert.ok(document.activeElement !== document.getElementById("destructive"));
    assert.ok(document.activeElement === document.getElementById("replacement"));
  });
});
