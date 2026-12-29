import { act, assert, click, client, example, fireEvent, identity, job, page, ready, receipt, render,
  row, screen, view, waitFor } from "./test/window.js";
import { service } from "../../test/session.js";
import { ResultsPanel } from "./ResultsPanel.js";

const kind = "support_reaction_component_v2";
const names = ["support:S-A", "support:S-C", "support:S-B"];
const solved = {
  ...identity, current: true,
  document: { records: names.map(id => ({
    kind: "support", id, fields: { node: { entered: { value: id.slice(-1) } } },
  })) },
  geometry: { revision: 2, points: names.map(id => ({ id: id.slice(-1) })),
    connections: names.map(id => ({ kind: "support", id, nodes: { node: id.slice(-1) } })) },
};
const table = (id = names[0], selection = 4) => {
  const value = id === names[0] ? 0 : 10;
  const sign = "Positive force follows the named model axis.";
  const item = { ...row(), value, sign, cells: ["Support reaction component", id, "load_case:L-1", "node",
    "global", "Fx", value ? "10.0000" : "0.00000", "N", value + " N", kind, "r:" + id, sign] };
  return id === names[2] ? page({ selection, rows: [], total: 0 }) : page({ selection, rows: [item] });
};
const picker = () => screen.getByRole("combobox", { name: "Support" });
const position = () => screen.getByLabelText("Support position").textContent;
const change = (id: string) => fireEvent.change(picker(), { target: { value: id } });
const value = async (expected: string) => waitFor(() =>
  assert.equal(screen.getByLabelText("Shown value").textContent, expected));

async function mount(options: {
  read?: () => unknown; prepare?: (id: string) => unknown; save?: () => unknown;
  revision?: number;
} = {}) {
  const { props, calls } = await client((name, args) => {
    if (name === "save_result_table") return options.save?.() ?? receipt;
    if (!args.query.filter.kinds) return page();
    assert.deepEqual(args.query.filter.kinds, [kind]);
    assert.equal(args.query.filter.family, "reaction");
    const id = args.query.filter.entities?.[0];
    return options.prepare?.(id) ?? table(id);
  });
  const revision = options.revision ?? 2;
  const snapshot = { ...props.snapshot, view: view(revision) };
  const session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_solved_view", service("Read solved view")]]),
    send: async (name: string, text: string, expected?: object) => {
      if (name !== "read_solved_view") return props.session.send(name, text);
      assert.deepEqual(JSON.parse(text), job);
      assert.deepEqual(expected, { model: revision });
      return options.read?.() ?? solved;
    },
  };
  render(<ResultsPanel {...props} session={session} snapshot={snapshot}
    selected={{ kind: "support", id: names[1] }} onLocateResult={() => assert.fail("Changed the drawing")} />);
  await ready();
  click("Support components");
  return calls;
}

example("steps through solved supports by button and Alt+Arrow, including zero and empty results", async () => {
  const calls = await mount();
  await value("0.00000 N");
  const control = screen.getByRole("region", { name: "Support components" });
  assert.equal(position(), "All 3 supports");
  assert.deepEqual(Array.from((picker() as HTMLSelectElement).options, option => option.text),
    ["All supports", "support:S-A · Node A", "support:S-C · Node C", "support:S-B · Node B"]);
  click("Next support");
  assert.equal(position(), "Support 1 of 3");
  assert.equal((screen.getByRole("button", { name: "Previous support" }) as HTMLButtonElement).disabled, true);
  await value("0.00000 N");
  fireEvent.click(screen.getByRole("button", { name: "Next support" }));
  assert.equal(position(), "Support 2 of 3");
  await value("10.0000 N");
  assert.ok(document.activeElement === picker());
  fireEvent.keyDown(control, { key: "ArrowRight", altKey: true });
  assert.equal(position(), "Support 3 of 3");
  await ready();
  assert.equal(screen.getByLabelText("Result rows").textContent, "No matching rows");
  assert.equal(screen.queryByLabelText("Shown value"), null);
  assert.equal(screen.queryByRole("button", { name: "Show in model" }), null);
  assert.equal((screen.getByRole("button", { name: "Next support" }) as HTMLButtonElement).disabled, true);
  fireEvent.keyDown(control, { key: "ArrowRight", altKey: true });
  fireEvent.keyDown(control, { key: "ArrowLeft" });
  assert.equal(position(), "Support 3 of 3");
  fireEvent.keyDown(control, { key: "ArrowLeft", altKey: true });
  assert.equal(position(), "Support 2 of 3");
  change(names[0]);
  await value("0.00000 N");
  change("");
  await ready();
  assert.equal(position(), "All 3 supports");
  assert.equal(calls.at(-1)?.args.query.filter.entities, undefined);
});

example("the support picker leaves modified, composing and handled Alt+Arrow events alone", async () => {
  await mount();
  await ready();
  change(names[1]);
  await ready();
  const field = picker();
  field.focus();
  for (const key of ["ArrowLeft", "ArrowRight"]) {
    for (const extra of [{ shiftKey: true }, { metaKey: true }, { ctrlKey: true }, { isComposing: true }]) {
      assert.equal(fireEvent.keyDown(field, { key, altKey: true, ...extra }), true);
      assert.equal(position(), "Support 2 of 3");
    }
    const handled = new KeyboardEvent("keydown", { key, altKey: true, bubbles: true, cancelable: true });
    handled.preventDefault();
    fireEvent(field, handled);
    assert.equal(position(), "Support 2 of 3");
  }
  assert.equal(fireEvent.keyDown(field, { key: "ArrowRight", altKey: true }), false);
  assert.equal(position(), "Support 3 of 3");
  assert.ok(document.activeElement === field);
  await ready();
});

example("focus follows a selected support only at the matching revision and retains the native filters", async () => {
  const calls = await mount();
  await ready();
  click("This case");
  await ready();
  click("This frame");
  await ready();
  click("Sort by Component");
  await ready();
  click("Focus selected support support:S-C");
  await value("10.0000 N");
  assert.ok(document.activeElement === picker());
  assert.deepEqual(calls.at(-1)?.args, { ...job, units: "stored", query: {
    filter: { family: "reaction", kinds: [kind], entities: [names[1]], frame: "global", case: "load_case:L-1" },
    sort: { column: "component", direction: "ascending" }, offset: 0, limit: 8,
  } });
  click("Reset");
  await ready();
  assert.equal(screen.queryByLabelText("Support"), null);
});

example("an earlier solve never borrows focus from a reused support ID", async () => {
  await mount({ revision: 3, read: () => ({ ...solved, current: false }),
    prepare: id => ({ ...table(id), current: false }) });
  await ready();
  assert.equal(position(), "All 3 supports");
  assert.equal(screen.queryByText(/Focus selected support/), null);
  assert.equal(screen.getByLabelText("Table status").textContent, "Earlier revision");
});

example("a late page cannot replace the chosen support or supply the CSV token", async () => {
  let finish!: (reply: unknown) => void;
  const late = new Promise(resolve => { finish = resolve; });
  const calls = await mount({ prepare: id => id === names[0] ? late : table(id, 8),
    save: () => { throw Error("The displayed table changed. Refresh the selection."); } });
  await ready();
  change(names[0]);
  assert.equal(screen.queryByRole("button", { name: "Save CSV" }), null);
  change(names[1]);
  await value("10.0000 N");
  await act(async () => finish(table(names[0], 7)));
  assert.equal(screen.getByLabelText("Entity").textContent, names[1]);
  click("Save CSV");
  assert.match((await screen.findByRole("alert")).textContent!, /displayed table changed/);
  assert.deepEqual(calls.at(-1), { name: "save_result_table", args: { ...job, selection: 8 } });
  assert.equal(screen.queryByLabelText("CSV save"), null);
});

example("a solve without supports has no picker, reading or drawing target", async () => {
  await mount({ read: () => ({ ...solved, document: { records: [] },
    geometry: { revision: 2, points: [], connections: [] } }), prepare: () => page({ rows: [], total: 0 }) });
  await ready();
  assert.ok(screen.getByText("The solved model has no supports."));
  assert.equal(screen.queryByLabelText("Support"), null);
  assert.equal(screen.queryByLabelText("Entity"), null);
  assert.equal(screen.queryByLabelText("Shown value"), null);
});

example("the support filter refuses a row from another member of the same solve", async () => {
  await mount({ prepare: () => table(names[0]) });
  await ready();
  change(names[1]);
  assert.match((await screen.findByRole("alert")).textContent!, /selected support components/);
  assert.equal(screen.queryByRole("button", { name: "Save CSV" }), null);
  change("");
  await value("0.00000 N");
});

example("a pending support lookup cannot mask a reset", async () => {
  let finish!: (reply: unknown) => void;
  const pending = new Promise(resolve => { finish = resolve; });
  await mount({ read: () => pending });
  assert.equal(screen.queryByRole("table"), null);
  click("Reset");
  await ready();
  await act(async () => finish(solved));
  assert.equal(screen.queryByLabelText("Support"), null);
  assert.equal(screen.getByLabelText("Quantity").textContent, "Nodal displacement Y");
});

for (const [reason, read, prepare] of [
  ["different solve", { ...solved, solve: "other" }, table()],
  ["different model states", { ...solved, state: "other" }, table()],
  ["support and node", { ...solved, geometry: { ...solved.geometry, points: [] } }, table()],
  ["selected support components", solved, table("outside")],
  ["selected support components", solved, page()],
] as const) {
  example("a mismatch blocks display and save for " + reason + " (" + prepare.rows[0].cells[1] + ")", async () => {
    await mount({ read: () => read, prepare: () => prepare });
    assert.ok((await screen.findByRole("alert")).textContent?.includes(reason));
    assert.equal(screen.queryByRole("table"), null);
    assert.equal(screen.queryByRole("button", { name: "Save CSV" }), null);
  });
}
