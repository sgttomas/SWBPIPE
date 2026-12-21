import "./test/dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { openSession, panels, Window, type Panel, type Surface } from "../index.js";
import { outcome, service, trial, view } from "./test/session.js";
import { start } from "./start.js";

function windowTest(name: string, exercise: () => Promise<void>) {
  test(name, async () => {
    try {
      await exercise();
    } finally {
      cleanup();
    }
  });
}

const panel: Panel = {
  id: "inspector", title: "Inspection", example: "Inspect the last node",
  content: ({ close }) => <button onClick={close}>End inspection</button>,
};

windowTest("only named registrations appear and each owns its example and identity", async () => {
  const { session } = await trial();
  const other = {...panel, id: "review", title: "Review", example: "Review the selection",
    content: () => <p>Another surface</p>};
  assert.deepEqual([...panels([other, panel]).values()], [other, panel]);
  assert.throws(() => panels([panel, { ...panel, title: "New" }]), {message: "Duplicate panel inspector"});
  for (const field of ["id", "title", "example"]) assert.throws(() => panels([{ ...panel, [field]: " " }]), /needs/);
  render(<Window additions={[panel, other]} session={session} />);
  assert.deepEqual(screen.getAllByRole("region").map(group => group.getAttribute("aria-label")), ["3D view", "Layout table"]);
  const toggle = screen.getByRole("button", { name: "Panels" });
  const open = () => {
    fireEvent.click(toggle);
    return screen.getByRole("button", { name: "Inspection" });
  };
  const choice = open();
  assert.equal(choice.getAttribute("aria-pressed"), "false");
  assert.equal(choice.getAttribute("title"), panel.example);
  assert.equal(screen.getByRole("button", {name: other.title}).title, other.example);
  fireEvent.click(choice);
  assert.equal(open().getAttribute("aria-pressed"), "true");
  fireEvent.keyDown(toggle, {key: "Escape"});
  assert.equal(toggle.getAttribute("aria-expanded"), "false");
  assert.ok(screen.getByRole("complementary", { name: "Inspection" }));
  fireEvent.click(screen.getByText("End inspection"));
  assert.equal(open().getAttribute("aria-pressed"), "false");
  fireEvent.click(toggle);
  assert.ok(screen.queryByRole("complementary") === null);
  fireEvent.click(open());
  fireEvent.click(toggle);
  fireEvent.click(screen.getByRole("button", { name: "Review" }));
  assert.ok(screen.getByText("Another surface"));
  assert.ok(screen.queryByText("End inspection") === null);
  fireEvent.click(toggle);
  fireEvent.click(screen.getByRole("button", { name: "Review" }));
  assert.ok(screen.queryByRole("complementary") === null);
});

windowTest("a window without a view or solve can still offer an added read and omits assistant commands", async () => {
  const calls: string[] = [];
  const session = await openSession(async name => {
    calls.push(name);
    return {sample_read: {description: "Look up", layers: ["window"]}, private_read: { description: "Private", layers: ["assistant"] }};
  }, async () => () => {});
  render(<Window additions={[]} session={session} />);
  assert.ok(screen.getByText("Unavailable"));
  assert.ok(screen.getByText("0 nodes"));
  assert.ok(screen.queryByText("Solve") === null);
  fireEvent.click(screen.getByRole("button", {name: "Commands"}));
  assert.equal(screen.getAllByRole("menuitem").length, 1);
  fireEvent.click(screen.getByText("Sample read"));
  await screen.findByText("Sample read requested");
  assert.deepEqual(calls, ["read_capabilities", "sample_read"]);
});

windowTest("a panel can report a direct command without replacing the current editor", async () => {
  const { calls, session } = await trial({
    inspect: service("Inspect"), label: service("Label", {name: "text"}),
    create: {...service("Create"), operation: {}}, solve: service("Solve"),
    hidden: {...service("Private"), layers: ["assistant"]},
  }, () => "Changed");
  const unexpected = () => { throw Error("Unexpected panel action"); };
  const inspector: Panel = {...panel, directCommands: new Map([
    ["inspect", read => {
      assert.equal(read, session.snapshot);
      assert.equal("send" in read, false);
      return {complete: reply => ({message: String(reply)}), fail: unexpected};
    }],
    ["label", unexpected], ["hidden", unexpected], ["absent", unexpected],
    ["create", unexpected], ["solve", unexpected],
  ])};
  assert.throws(() => panels([inspector, {...inspector, id: "other"}]), /Duplicate panel command inspect/);
  assert.throws(() => panels([{...panel, directCommands:new Map([[" ", unexpected]])}]), /capability name/);
  const editor = {...panel, id: "edit", title: "Edit", content: () => <label>Draft<input /></label>};
  render(<Window additions={[inspector, editor]} session={session}/>);
  const press = (name: string) => fireEvent.click(screen.getByRole("button", {name}));
  press("Panels");
  press("Edit");
  fireEvent.change(screen.getByLabelText("Draft"), {target: {value: "unfinished"}});
  press("Commands");
  assert.equal(screen.queryByRole("menuitem", {name: /Hidden|Absent/}), null);
  fireEvent.click(screen.getByRole("menuitem", {name: "Inspect"}));
  await screen.findByText("Changed");
  assert.equal(screen.getByRole("status").textContent, "Changed");
  assert.equal((screen.getByLabelText("Draft") as HTMLInputElement).value, "unfinished");
  assert.deepEqual(calls.slice(3).map(call => call.name), ["inspect"]);
  press("Commands");
  for (const name of ["Label", "Create"]) {
    fireEvent.click(screen.getByRole("menuitem", {name}));
    assert.ok(screen.getByLabelText("Arguments (JSON)"));
    press("Run");
    await screen.findByText(name + " requested");
    if (name === "Label") press("Commands");
  }
  press("Solve");
  await screen.findByText("Solve requested");
  assert.deepEqual(calls.slice(3).map(call => call.name), ["inspect", "label", "create", "solve"]);
});

windowTest("the menu alone sends the selected command and a refusal cannot report success", async () => {
  let finish!: (value: unknown) => void;
  let reject!: (error: Error) => void;
  const { session, calls, emit } = await trial({inspect: service("Inspect"), solve: service("Solve")}, () =>
    new Promise((resolve, fail) => { finish = resolve; reject = fail; }));
  const until = new AbortController();
  const errors: unknown[] = [];
  const inspector: Panel = {...panel, directCommands: new Map([["inspect", read => {
    const revision = read().view!.revision;
    return {
      complete: reply => ({
        message: String(reply), detail: "Line 14", until: until.signal,
        update: current => current.view?.revision === revision ? {} : {warning: "Model changed"},
      }),
      fail: error => errors.push(error),
    };
  }]])};
  render(<Window additions={[inspector]} session={session}/>);
  const menu = screen.getByRole("button", {name: "Commands"});
  const choose = () => fireEvent.click(screen.getByRole("menuitem", {name: "Inspect"}));
  fireEvent.click(menu);
  const item = screen.getByRole("menuitem", {name: "Inspect"});
  const solve = screen.getByRole("button", {name: "Solve"});
  act(() => { item.click(); item.click(); solve.click(); });
  assert.ok(item.hasAttribute("disabled") && solve.hasAttribute("disabled") && menu.hasAttribute("disabled"));
  assert.equal(screen.getByRole("status").textContent, "");
  assert.equal(calls.length, 4);
  assert.equal(calls[3].name, "inspect");
  assert.deepEqual(JSON.parse(calls[3].source).arguments, {});
  await act(async () => reject(Error("Refused")));
  assert.match(screen.getByRole("alert").textContent!, /Refused/);
  assert.match(String(errors[0]), /Refused/);
  assert.equal(screen.getByRole("status").textContent, "");
  fireEvent.click(screen.getByRole("button", {name:"Dismiss"}));
  choose();
  await act(async () => finish("Confirmed"));
  assert.ok(screen.getByTitle("Line 14"));
  assert.match(screen.getByRole("status").textContent!, /Confirmed/);
  act(() => emit({event:"view", view:view(2)}));
  assert.equal(screen.getByRole("alert").textContent, "Model changed");
  act(() => until.abort());
  assert.equal(screen.getByRole("status").textContent, "");
  assert.equal(screen.queryByRole("alert"), null);
  fireEvent.click(menu);
  choose();
  await act(async () => finish("  "));
  assert.match(screen.getByRole("alert").textContent!, /No confirmation/);
  fireEvent.click(screen.getByRole("button", {name:"Dismiss"}));
  choose();
  await act(async () => reject(Error("")));
  assert.match(screen.getByRole("alert").textContent!, /Inspect failed/);
  assert.deepEqual(calls.slice(3).map(c => c.name), ["inspect","inspect","inspect","inspect"]);
});

windowTest("a late cancellation leaves the editor intact and a pending form submits once", async () => {
  let finish!: (reply: unknown) => void;
  const { session, calls } = await trial({pick: service("Pick"), edit: service("Edit", {name: "text"})},
    () => new Promise(resolve => { finish = resolve; }));
  const editor: Panel = {...panel, content: () => <label>Draft<input/></label>,
    directCommands: new Map([["pick", () => ({
      complete: value => ({message: value === null ? "Cancelled" : "Chosen"}), fail: assert.fail,
    })]])};
  render(<Window session={session} additions={[editor]}/>);
  const press = (name: string) => fireEvent.click(screen.getByRole("button", {name}));
  press("Panels");
  press("Inspection");
  press("Commands");
  const choice = screen.getByRole("menuitem", {name:"Pick"});
  fireEvent.click(choice);
  fireEvent.keyDown(choice, {key:"Escape"});
  assert.equal(screen.queryByRole("menu"), null);
  const draft = screen.getByLabelText("Draft") as HTMLInputElement;
  fireEvent.change(draft, {target:{value:"during the request"}});
  await act(async () => finish(null));
  assert.equal(screen.getByRole("status").textContent, "Cancelled");
  assert.equal((screen.getByLabelText("Draft") as HTMLInputElement).value, "during the request");
  press("Commands");
  fireEvent.click(screen.getByRole("menuitem", {name:"Edit"}));
  const form = screen.getByLabelText("Arguments (JSON)").closest("form")!;
  fireEvent.submit(form);
  fireEvent.submit(form);
  assert.deepEqual(calls.slice(3).map(c => c.name), ["pick", "edit"]);
  await act(async () => finish({}));
  assert.equal(screen.getByRole("status").textContent, "Edit requested");
});

windowTest("a replacement session cannot inherit a busy menu or the previous session's reply", async () => {
  let finish!: (value: string) => void;
  const first = await trial({pick: service("Pick")}, () => new Promise<string>(resolve => { finish = resolve; }));
  const next = await trial({pick: service("Pick")}, () => "Second");
  const inspector: Panel = {...panel, directCommands: new Map([["pick", () => ({
    complete: value => ({message:String(value)}), fail: assert.fail,
  })]])};
  const show = (session: typeof first.session) => <Window session={session} additions={[inspector]}/>;
  const window = render(show(first.session));
  const open = () => fireEvent.click(screen.getByRole("button", {name:"Commands"}));
  const pick = () => fireEvent.click(screen.getByRole("menuitem", {name:"Pick"}));
  open();
  pick();
  window.rerender(show(next.session));
  assert.ok(!screen.getByRole("button", {name:"Commands"}).hasAttribute("disabled"));
  assert.equal(screen.queryByRole("menu"), null);
  open();
  pick();
  await screen.findByText("Second");
  open();
  await act(async () => finish("First"));
  assert.ok(screen.getByRole("menu"));
  assert.equal(screen.getByRole("status").textContent, "Second");
  assert.equal(screen.queryByRole("alert"), null);
});

windowTest("Solve is available before any panel opens and targets the latest revision", async () => {
  const { calls, session, emit } = await trial({ solve: service("Solve", {mode: "text"}) });
  render(<Window additions={[panel]} session={session} />);
  act(() => emit({event: "view", view: view(9)}));
  assert.ok(screen.getByText("9"));
  assert.ok(screen.queryByRole("complementary") === null);
  fireEvent.click(screen.getByRole("button", {name: "Solve"}));
  await screen.findByText("Solve requested");
  assert.equal(calls.at(-1)?.name, "solve");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source), { id: "window-3", request: "window",
    expected: {model: 9, pack: 6}, arguments: {mode: "sparse_interactive"} });
  assert.ok(screen.queryByRole("complementary") === null);
});

windowTest("a command keeps the revision at which entry began and a refused entry can be corrected", async () => {
  const { calls, session, emit } = await trial({
    edit_node: {...service("Move"), operation: {}}, locate: service("Find", {id: "text"}),
  }, name => { if (name === "locate") throw Error("Missing node"); });
  render(<Window additions={[panel]} session={session} />);
  const open = () => fireEvent.click(screen.getByRole("button", {name: "Commands"}));
  const button = screen.getByRole("button", { name: "Commands" });
  fireEvent.keyDown(button, { key: "Escape" });
  fireEvent.keyDown(button, { key: "Tab" });
  open();
  open();
  assert.ok(screen.queryByRole("menu") === null);
  open();
  const search = screen.getByRole("searchbox");
  fireEvent.keyDown(search, {key: "ArrowDown"});
  fireEvent.change(search, { target: {value: "bad name"} });
  assert.ok(screen.getByText("No matching commands."));
  fireEvent.change(search, {target: {value: "  MoVe "}});
  assert.equal(screen.getAllByRole("menuitem").length, 1);
  fireEvent.change(search, {target: {value: "Move!"}});
  assert.ok(screen.getByText("No matching commands."));
  fireEvent.change(search, {target: {value: "Edit node Move"}});
  assert.equal(screen.getAllByRole("menuitem").length, 1);
  fireEvent.click(screen.getByText("Edit node"));
  act(() => emit({event: "view", view: view(2)}));
  const area = screen.getByRole("textbox");
  assert.equal(area.getAttribute("rows"), "6");
  const raw = '{"x": 1.0000000000000000000003}';
  fireEvent.change(area, {target: {value: raw}});
  fireEvent.click(screen.getByText("Run"));
  await screen.findByText("Edit node requested");
  assert.ok(calls.at(-1)!.source.endsWith(raw + "}"));
  assert.equal(JSON.parse(calls.at(-1)!.source).expected.model, 1);
  open();
  fireEvent.click(screen.getByText("Locate"));
  fireEvent.click(screen.getByText("Run"));
  assert.match((await screen.findByRole("alert")).textContent!, /Missing node/);
  fireEvent.click(screen.getByText("Dismiss"));
  assert.ok(screen.queryByRole("alert") === null);
  fireEvent.click(screen.getByText("Cancel"));
  open();
  fireEvent.keyDown(screen.getByRole("searchbox"), {key: "Escape"});
  assert.ok(screen.queryByRole("menu") === null);
});

windowTest("surfaces get separate selection keys and supply their own menu actions", async () => {
  const { session, emit } = await trial();
  const called: unknown[] = [];
  const surface = (id: string): Surface => ({
    selected: {kind: "node", id},
    select: key => called.push(key),
    content: ({geometry, selected, select, menu}) =>
      <button onClick={event => {
        const key = {kind: "support", id};
        select(key);
        menu({key, request: {returnFocus: event.currentTarget, anchor: {x: 10, y: 20}},
          entries: [{kind: "command", id, label: "Inspect " + id, run: () => called.push(id)}]});
      }}>{selected!.id} at {geometry!.revision}</button>,
  });
  render(<Window additions={[]} session={session} surfaces={{viewport: surface("A"), table: surface("B")}} />);
  fireEvent.click(screen.getByText("A at 1"));
  fireEvent.click(screen.getByText("Inspect A"));
  fireEvent.click(screen.getByText("B at 1"));
  assert.ok(screen.getByText("Inspect B"));
  act(() => emit({ event: "view", view: view(2) }));
  assert.ok(screen.getByText("A at 2"));
  assert.ok(screen.getByText("B at 2"));
  assert.ok(screen.queryByRole("menu") === null);
  assert.deepEqual(called, [{kind: "support", id: "A"}, "A", {kind: "support", id: "B"}]);
});

windowTest("a repeated registration is identified before a native connection is attempted", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  let calls = 0;
  await act(async () => start(host, [panel, panel], async () => { calls++; }, async () => () => {}));
  assert.equal(calls, 0);
  assert.equal(document.body.dataset.ready, undefined);
  assert.match(host.querySelector('[role=alert]')!.textContent!, /Could not open the window.*Duplicate panel inspector/);
  host.remove();
  const other = document.body.appendChild(document.createElement("div"));
  const registered = {...panel, directCommands: new Map([["inspect", () => { throw Error("Unexpected"); }]])};
  await act(async () => start(other, [registered, {...registered, id:"second"}],
    async () => { calls++; }, async () => () => {}));
  assert.equal(calls, 0);
  assert.equal(document.body.dataset.ready, undefined);
  assert.match(other.querySelector('[role=alert]')!.textContent!, /Duplicate panel command inspect/);
  other.remove();
});

windowTest("start subscribes before readiness, detaches on close and reports a refused connection", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  let closed = 0;
  const listen = async () => () => { closed++; };
  await act(async () => start(host, [panel], async () => ({}), listen));
  assert.ok(host.querySelector("main"));
  assert.equal(document.body.dataset.ready, "true");
  assert.equal(closed, 0);
  window.dispatchEvent(new Event("pagehide"));
  assert.equal(closed, 1);
  window.dispatchEvent(new Event("pagehide"));
  assert.equal(closed, 1);
  host.remove();
  delete document.body.dataset.ready;
  const failed = document.createElement("div");
  document.body.append(failed);
  await act(async () => start(failed, [panel], async () => { throw Error("Offline"); }, listen));
  await waitFor(() => assert.match(failed.textContent!, /Offline/));
  assert.equal(document.body.dataset.ready, undefined);
  failed.remove();
});

windowTest("command feedback is empty at opening, clears between requests and follows the active call", async () => {
  let settle!: (response: unknown) => void;
  let refuse!: (reason: Error) => void;
  const { session, calls } = await trial({solve: service("Solve")}, () =>
    new Promise((resolve, reject) => { settle = resolve; refuse = reject; }));
  render(<Window session={session} additions={[]} />);
  const solve = screen.getByRole("button", {name: "Solve"});
  const menu = screen.getByRole("button", {name: "Commands"});
  const empty = () => {
    assert.equal(screen.getByRole("status").textContent, "");
    assert.ok(screen.queryByRole("alert") === null);
  };
  empty();
  fireEvent.click(menu);
  assert.deepEqual(screen.getAllByRole("menuitem").map(item => item.getAttribute("aria-label")), ["Read model", "Read pack"]);
  fireEvent.click(menu);
  fireEvent.click(solve);
  assert.ok(solve.hasAttribute("disabled") && menu.hasAttribute("disabled"));
  assert.equal(solve.closest("[aria-busy]")?.getAttribute("aria-busy"), "true");
  fireEvent.click(solve);
  assert.deepEqual(calls.filter(call => call.name === "solve").length, 1);
  await act(async () => { settle({}); });
  assert.equal(screen.getByRole("status").textContent, "Solve requested");
  assert.ok(!solve.hasAttribute("disabled") && !menu.hasAttribute("disabled"));
  assert.ok(screen.queryByRole("alert") === null);
  fireEvent.click(solve);
  empty();
  await act(async () => { refuse(Error("Invalid load")); });
  assert.match(screen.getByRole("alert").textContent!, /Invalid load/);
  assert.equal(screen.getByRole("status").textContent, "");
  fireEvent.click(solve);
  empty();
  await act(async () => { settle({}); });
  assert.equal(screen.getByRole("status").textContent, "Solve requested");
  assert.ok(screen.queryByRole("alert") === null);
});

windowTest("each reveal compares the latest two views and keeps an open panel when a command consumes Escape", async () => {
  const { session, emit } = await trial();
  const revisions: [number,number][] = [];
  const feature: Panel = {...panel, reveal(before, after) {
    revisions.push([before.view!.revision, after.view!.revision]);
    return before.view!.revision === 2 && after.view!.revision === 3;
  }};
  render(<Window session={session} additions={[feature]} />);
  act(() => emit({event: "view", view: view(2)}));
  assert.ok(screen.queryByRole("complementary") === null);
  const latest = view(3);
  act(() => emit({event: "view", view: {...latest, geometry: {...latest.geometry, points: [
    {id: "n", metres: [0,0,0]}, {id: "m", metres: [1,0,0]},
  ]}}}));
  assert.ok(screen.getByText("2 nodes"));
  assert.deepEqual(revisions, [[1,2],[2,3]]);
  assert.ok(screen.getByRole("complementary"));
  fireEvent.click(screen.getByRole("button", { name: "Commands" }));
  fireEvent.keyDown(screen.getByRole("searchbox"), {key: "Escape"});
  assert.ok(screen.getByRole("complementary"));
  fireEvent.keyDown(screen.getByRole("complementary"), {key: "Escape"});
  assert.ok(screen.queryByRole("complementary") === null);
});

windowTest("the layout waits for the model even if both editing services are offered", async()=>{
  const calls:string[]=[];
  const session=await openSession(async name=>{
    calls.push(name);
    return {convert_quantities:service("Units"),apply_changes:service("Edit")};
  },async()=>()=>{});
  render(<Window session={session} additions={[]}/>);
  assert.ok(screen.getByText("Layout entry unavailable"));
  assert.ok(!screen.queryByRole("button",{name:"Add row"}));
  assert.deepEqual(calls,["read_capabilities"]);
});

windowTest("the desktop hosts layout entry only with the native edit and conversion services", async()=>{
  for (const names of [[],["convert_quantities"],["apply_changes"],["convert_quantities","apply_changes"]]) {
    const capabilities=Object.fromEntries(names.map(name=>[name,service("Example")]));
    const {session}=await trial(capabilities);
    const content=render(<Window session={session} additions={[]}/>);
    if(names.length===2) {
      assert.ok(await screen.findByRole("button",{name:"Draw"}));
      const add=await screen.findByRole("button",{name:"Add row"});
      assert.ok(screen.getByRole("table",{name:"Layout rows"}));
      fireEvent.click(add);
      assert.ok(screen.getByLabelText("Start node ID"));
      fireEvent.keyDown(screen.getByLabelText("Offset X"),{key:"Escape"});
      assert.ok(!screen.queryByLabelText("Offset X"));
    } else {
      assert.ok(screen.getByText("Drawing unavailable in this session"));
      assert.ok(!screen.queryByRole("button",{name:"Draw"}));
      screen.getByText("Layout entry unavailable");
      assert.ok(!screen.queryByRole("button",{name:"Add row"}));
    }
    content.unmount();
  }
});

windowTest("the drawing offers completed previews only and removes a discarded solve",async()=>{
  const {session,emit}=await trial({convert_quantities:service("Units"),apply_changes:service("Edit")});
  render(<Window session={session} additions={[]}/>);
  await screen.findByRole("button",{name:"Draw"});
  const show=()=>screen.queryByRole("button",{name:"Show results on model"});
  act(()=>emit({event:"progress",revision:1,solve:"running",state:"running"}));
  assert.ok(show()===null);
  act(()=>emit({event:"outcome",revision:1,current:true,
    report:{...outcome("refused"),result_available:false}}));
  assert.ok(show()===null);
  act(()=>emit({event:"outcome",revision:1,current:true,report:outcome("visible")}));
  assert.ok(show());
  act(()=>emit({event:"preview_discarded",solve:"visible"}));
  assert.ok(show()===null);
});
