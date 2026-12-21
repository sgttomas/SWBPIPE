import { act, assert, click, client, columns, example, fireEvent, outcome, page, ready, render, row, screen, view, within } from "./test/window.js";
import { Window } from "../../Window.js";
import { service, trial } from "../../test/session.js";
import activity from "../solve/SolvePanel.js";
import results, { ResultsPanel } from "./ResultsPanel.js";

const tables = { prepare_result_table: service("Read tables") };
const finished = (id: string, revision: number) => ({
  event: "outcome", current: true, revision, report: outcome(id, revision),
});

for (const direct of [false, true]) {
  example("a background solve preserves the " + (direct ? "linked" : "menu") + " table and its search", async () => {
    let si = false;
    const {session, emit, calls} = await trial(tables, () => {
      const rows = [row(0), row(1)].map(item => si ? {...item, value:-0.002375046,
        cells:[...item.cells.slice(0,6), "-0.00237505", "m", ...item.cells.slice(8)]} : item);
      return page({identity:{solve:"prior",revision:1,state:"common"}, rows, total:2,
        columns:columns.map(pair => si && pair[0] === "unit" ? ["si_unit", "SI unit"] : pair)});
    });
    render(<Window session={session} additions={[activity, results]}/>);
    act(() => emit(finished("prior", 1)));
    const progress = (state: string) => act(() => emit({event:"progress", solve:"new", revision:1, state}));
    progress("queued");
    if (direct) click("View results for revision 1");
    else {
      click("Panels");
      click("Results");
    }
    await ready();
    const picker = screen.getByLabelText("Result solve") as HTMLSelectElement;
    const input = screen.getByRole("searchbox", {name:"Search results"}) as HTMLInputElement;
    progress("running");
    assert.ok(picker.isConnected && input.isConnected);
    fireEvent.change(input, {target:{value:"displacement"}});
    await ready();
    si = true;
    fireEvent.change(screen.getByLabelText("Display units"), {target:{value:"si"}});
    const grid = await ready();
    fireEvent.click(within(grid).getByText("N-1"));
    act(() => emit(finished("new", 1)));
    assert.ok(picker.isConnected && input.isConnected && grid.isConnected);
    assert.equal(picker.value, "prior");
    assert.deepEqual(Array.from(picker.options, option => option.value), ["new", "prior"]);
    assert.equal(input.value, "displacement");
    assert.equal(screen.getByLabelText("Entity").textContent, "N-1");
    assert.equal(screen.getByLabelText("Shown value").textContent, "-0.00237505 m");
    assert.ok(screen.getByText("Solve activity updated"));
    assert.deepEqual(calls.filter(call => call.name === "prepare_result_table")
      .map(call => JSON.parse(call.source).arguments.solve), ["prior", "prior", "prior"]);
  });
}

example("a fresh solve leaves a filtered table in place until the person closes it", async () => {
  const {session, emit} = await trial(tables, () =>
    page({identity:{solve:"prior", revision:1, state:"common"}}));
  render(<Window session={session} additions={[activity, results]}/>);
  act(() => emit(finished("prior", 1)));
  click("Panels");
  click("Results");
  await ready();
  const input = screen.getByLabelText("Search results") as HTMLInputElement;
  fireEvent.change(input, {target:{value:"displacement"}});
  const grid = await ready();
  const start = (solve: string) => act(() => emit({event:"progress", state:"queued", revision:1, solve}));
  start("second");
  assert.ok(grid.isConnected && screen.getByText("Solve activity updated"));
  act(() => emit(finished("second", 1)));
  assert.ok(grid.isConnected);
  assert.equal(input.value, "displacement");
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "prior");
  click("Close panel");
  start("third");
  const card = screen.getByText("third").closest("article")!;
  assert.ok(within(card).getByText("Queued"));
  act(() => emit(finished("third", 1)));
  assert.ok(within(card).getByText("Outcome for third"));
  assert.ok(screen.queryByText("Solve activity updated") === null);
});

example("a menu opened while waiting keeps the first result it displays", async () => {
  const {session, emit} = await trial(tables, () =>
    page({identity:{solve:"second", revision:1, state:"common"}}));
  render(<Window session={session} additions={[activity, results]}/>);
  for (const solve of ["first", "second"]) {
    act(() => emit({event:"progress", state:"running", revision:1, solve}));
  }
  click("Panels");
  click("Results");
  assert.ok(screen.queryByText("Waiting for a solve to finish.") !== null);
  act(() => emit(finished("second", 1)));
  const grid = await ready();
  act(() => emit(finished("first", 1)));
  assert.ok(grid.isConnected);
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "second");
});

example("open an earlier job directly, then enter Results normally for the newest preview", async () => {
  let identity = { solve: "older", revision: 1, state: "first" };
  const { session, calls, emit } = await trial(tables, () => page({ identity }));
  render(<Window session={session} additions={[activity, results]} />);
  act(() => emit(finished("older", 1)));
  act(() => emit({ event: "view", view: view(2) }));
  act(() => emit(finished("latest", 2)));
  const actions = screen.getAllByRole("button", { name: /View results/ });
  assert.deepEqual(actions.map(button => button.textContent), ["View results", "View results"]);
  click("Panels");
  click("View results for revision 1");
  await ready();
  assert.equal(screen.getByRole("button", {name: "Panels"}).getAttribute("aria-expanded"), "false");
  assert.equal(screen.getByLabelText("Table status").textContent, "Earlier revision");
  assert.ok(document.activeElement === screen.getByLabelText("Result solve"));
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "older");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments, {
    solve: "older", revision: 1, units: "stored", query: { filter: {}, offset: 0, limit: 8 },
  });
  assert.equal(JSON.parse(calls.at(-1)!.source).expected.model, 2);
  click("Close panel");
  identity = { solve: "latest", revision: 2, state: "second" };
  click("Panels");
  click("Results");
  await ready();
  assert.equal(screen.getByLabelText("Table status").textContent, "Current revision");
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "latest");
  assert.ok(document.activeElement !== screen.getByLabelText("Result solve"));
  assert.deepEqual(calls.slice(3).map(call => call.name), ["prepare_result_table", "prepare_result_table"]);
});

example("jobs at one revision have different destinations", async () => {
  const { session, calls, emit } = await trial(tables, () =>
    page({ identity: { solve: "job-B", revision: 1, state: "common" } }));
  render(<Window session={session} additions={[results, activity]} />);
  act(() => emit(finished("job-A", 1)));
  act(() => emit(finished("job-B", 1)));
  act(() => emit(finished("job-C", 1)));
  const job = screen.getByText("job-B").closest("article")!;
  const action = within(job).getByRole("button", {name: "View results for revision 1"});
  assert.equal(action.getAttribute("aria-describedby"), within(job).getByText("Outcome for job-B").id);
  fireEvent.click(action);
  await ready();
  assert.equal(JSON.parse(calls.at(-1)!.source).arguments.solve, "job-B");
  const selector = screen.getByLabelText("Result solve") as HTMLSelectElement;
  const choices = () => Array.from(selector.options, option => [option.value, option.label]);
  assert.equal(selector.value, "job-B");
  const original = choices();
  assert.deepEqual(original, [
    ["job-C", "Revision 1 · Solve 3"],
    ["job-B", "Revision 1 · Solve 2"],
    ["job-A", "Revision 1 · Solve 1"],
  ]);
  act(() => emit({event: "preview_discarded", solve: "job-A"}));
  assert.deepEqual(choices(), original.slice(0, 2));
  assert.equal(selector.value, "job-B");
  act(() => emit(finished("job-D", 1)));
  assert.ok(within(screen.getByText("job-D").closest("article")!).getByText("Solve 4"));
  const card = screen.getByText("job-B").closest("article")!;
  assert.ok(within(card).getByText("Solve 2"));
  fireEvent.click(within(card).getByRole("button", {name: "View results for revision 1"}));
  await ready();
  const again = screen.getByLabelText("Result solve") as HTMLSelectElement;
  assert.deepEqual(Array.from(again.options, option => [option.value, option.label]),
    [["job-D", "Revision 1 · Solve 4"], ...original.slice(0, 2)]);
  assert.equal(again.value, "job-B");
});

example("a missing destination cannot silently open a different solve", async () => {
  const { props, calls } = await client();
  render(<ResultsPanel {...props} initialSolve="discarded" />);
  assert.equal(calls.length, 0);
  assert.ok(!screen.queryByRole("table"));
  const picker = screen.getByLabelText("Result solve") as HTMLSelectElement;
  assert.equal(picker.value, "");
  assert.equal(picker.selectedOptions[0].label, "Preview unavailable · Choose another solve");
  assert.ok(picker.selectedOptions[0].disabled);
  fireEvent.change(picker, {target: {value: "solve-1"}});
  await ready();
  assert.equal(picker.options.length, 1);
  assert.equal(picker.options[0].label, "Revision 2 · solve-1");
  assert.equal(calls.at(-1)?.args.solve, "solve-1");
});

example("a link can arrive before its result and waits for that specific job", async () => {
  const {props, calls} = await client();
  const early = {...props.snapshot, runs: [{...props.snapshot.runs[0], id:"other"}]};
  const panel = render(<ResultsPanel {...props} initialSolve="solve-1" snapshot={early}/>);
  assert.equal(calls.length, 0);
  assert.ok(screen.queryByRole("table") === null);
  panel.rerender(<ResultsPanel {...props} initialSolve="solve-1"/>);
  await ready();
  assert.deepEqual(calls.map(call => call.args.solve), ["solve-1"]);
});

example("a refused job does not leave the person waiting for a result", async () => {
  const {props, calls} = await client();
  const refused = {...outcome("rejected", 2), state:"refused", result_available:false, result_bytes:null};
  const snapshot = {...props.snapshot, runs:[{id:"rejected", revision:2, progress:[], outcome:{current:true, report:refused}}]};
  render(<ResultsPanel {...props} snapshot={snapshot}/>);
  assert.ok(screen.queryByText("Waiting for a solve to finish.") === null);
  assert.ok(screen.getByText("Run Solve to see results for this model."));
  assert.equal(calls.length, 0);
});

example("an unnamed preview still shows its own job ID", async () => {
  const {props} = await client();
  const unnamed = {...props.snapshot.runs[0], previewName: ""};
  render(<ResultsPanel {...props} snapshot={{...props.snapshot, runs: [unnamed]}} />);
  await ready();
  const picker = screen.getByLabelText("Result solve") as HTMLSelectElement;
  assert.equal(picker.selectedOptions[0].label, "Revision 2 · solve-1");
});

example("do not open a result while it is being discarded", async () => {
  const { session, emit } = await trial({...tables, discard_solve_preview: service("Release")}, () =>
    new Promise(() => {}));
  render(<Window session={session} additions={[results, activity]} />);
  act(() => emit(finished("retiring", 1)));
  const action = screen.getByRole("button", { name: "View results for revision 1" });
  assert.ok(action.classList.contains("primary"));
  assert.equal(action.getAttribute("type"), "button");
  click("Discard preview retiring");
  assert.ok(action.hasAttribute("disabled"));
  fireEvent.click(action);
  assert.ok(screen.getByRole("complementary", { name: "Solve activity" }));
});

example("a shortcut needs a registered table, its native command and an available preview", async () => {
  for (const [installed, offered] of [[false, true], [true, false], [true, true]]) {
    const { session, emit } = await trial(offered ? tables : {});
    const ui = render(<Window session={session} additions={installed ? [activity, results] : [activity]} />);
    const action = () => screen.queryByRole("button", {name: /View results/});
    act(() => emit({event: "progress", solve: "busy", revision: 1, state: "running"}));
    assert.ok(!action());
    act(() => emit({...finished("busy", 1), report: {...outcome("busy"), result_available: false}}));
    assert.ok(!action());
    act(() => emit(finished("new", 1)));
    assert.equal(!!action(), installed && offered);
    act(() => emit({event: "preview_discarded", solve: "new"}));
    assert.ok(!action());
    ui.unmount();
  }
});
