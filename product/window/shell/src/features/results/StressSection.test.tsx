import { act, assert, click, client, columns, example, fireEvent, identity, job, page, ready, render,
  screen, view, waitFor, within } from "./test/window.js";
import { service } from "../../test/session.js";
import { ResultsPanel } from "./ResultsPanel.js";

const kind = "element_local_bending_normal_stress_y";
const basis = { ref_type: "load_case", ref_id: "case:A" };
const sign = "Positive normal stress is tension.";
const metadata = { location: "end_i", coordinate_system: "element_local", component: "bending_normal_stress_y",
  sign_convention: sign, basis: "recovery; section_basis=nominal_section" };
function sample(ordinal: number, name: string, value = -3) {
  const id = "result:span:" + name + "-section";
  const row = { id, kind, entity_ref: "span", value, unit: "MPa", basis_ref: basis,
    metadata: { ...metadata, basis: "recovery; section_basis=" + name + "_section" } };
  return { ordinal, row };
}
const first = sample(47, "nominal");
const twin = sample(91, "reduced");
const raw = (item = first) => ({
  identity, current: true, offset: item.ordinal, total: 130, located: item.ordinal, rows: [item],
});
const shown = ({ ordinal, row }: typeof first, si = false) => ({
  ordinal, value: row.value, sign, sources: [], cells: ["Bending stress", "span", "load_case:case:A",
    "end_i", "element_local", "bending_normal_stress_y", si ? String(row.value * 1e6) : row.value.toFixed(5),
    si ? "Pa" : "MPa", row.value + " MPa", kind, row.id, sign],
});
const expectBasis = (name: string) => waitFor(() => assert.equal(screen.getByLabelText("Section basis").textContent, name));
const choose = async (index: number) => fireEvent.click(within(await ready()).getAllByRole("row")[index + 1]);

async function open(options: {
  read: (ordinal: number) => unknown; items?: (typeof first)[]; revision?: number;
  linked?: typeof first;
}) {
  const revision = options.revision ?? 2;
  const items = options.items ?? [first];
  const reads: number[] = [];
  const { props, calls } = await client((name, args) => {
    if (name === "save_result_table") return { identity, outcome: "saved", file_name: "Pair.csv", rows: items.length, byte_count: 700 };
    const si = args.units === "si";
    const data = args.query.sort?.direction === "descending" ? [...items].reverse() : items;
    return page({ current: revision === 2, total: items.length, offset: args.query.offset, selection: 17,
      columns: columns.map(([key, title]) => [si && key === "unit" ? "si_unit" : key, title] as const),
      rows: data.slice(args.query.offset, args.query.offset + 8).map(item => shown(item, si)) });
  });
  const snapshot = { ...props.snapshot, view: view(revision) };
  const session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_result_page", service("Read source")],
      ["read_view_array", service("Locate")]]),
    send: async (name: string, text: string, expected?: object) => {
      if (name === "read_view_array" && options.linked) {
        return { identity, current: true, quantity: "Bending stress", place: "member",
          names: { span: { kind: "pipe" } }, entries: [options.linked] };
      }
      if (name !== "read_result_page") return props.session.send(name, text);
      const request = JSON.parse(text);
      const ordinal = request.query.offset;
      reads.push(ordinal);
      assert.deepEqual(request, { ...job, query: { offset: ordinal, limit: 1, locate: ordinal } });
      assert.deepEqual(expected, { model: revision });
      return options.read(ordinal);
    },
  };
  render(<ResultsPanel {...props} session={session} snapshot={snapshot}
    onLocateResult={options.linked ? () => {} : undefined} />);
  await ready();
  return { reads, calls };
}

example("a nominal-only result remains bound to the earlier solved revision after an edit", async () => {
  await open({ revision: 3, read: () => ({ ...raw(), current: false }) });
  await expectBasis("Nominal");
  assert.equal(screen.getByLabelText("Table status").textContent, "Earlier revision");
});

example("equal stress twins reuse the matching located row without replacing the CSV selection", async () => {
  const { reads, calls } = await open({ items: [first, twin], linked: twin, read: () => raw() });
  await expectBasis("Nominal");
  await choose(1);
  await expectBasis("Reduced");
  assert.deepEqual(reads, [47]);
  click("Save CSV");
  await screen.findByText("Saved 2 rows to Pair.csv");
  assert.deepEqual(calls.map(call => call.name), ["prepare_result_table", "save_result_table"]);
  assert.deepEqual(calls[1].args, { ...job, selection: 17 });
});

example("a linked reading with the wrong station cannot lend its section to an equal value", async () => {
  const linked = { ...twin, row: { ...twin.row, metadata: { ...twin.row.metadata, location: "end_j" } } };
  const { reads } = await open({ items: [first, twin], linked, read: () => raw() });
  await expectBasis("Nominal");
  await choose(1);
  await expectBasis("Unavailable");
  assert.deepEqual(reads, [47]);
});

example("an underscore-style mill result keeps its own name", async () => {
  const mill = sample(23, "mill");
  mill.row.id = "result:span:mill_section";
  await open({ items: [mill], read: () => raw(mill) });
  await expectBasis("Mill");
});

example("a legacy ID alone, an unnamed ID and absent recovery metadata cannot supply a section", async () => {
  const unnamed = sample(4, "nominal");
  unnamed.row.id = "legacy:stress:span:end-i";
  const missing = sample(6, "nominal");
  const items = [first, unnamed, missing];
  await open({ items, read: n => {
    if (n === 4) return raw(unnamed);
    const item = n === 6 ? missing : first;
    const metadata = n === 6 ? undefined : { ...item.row.metadata, basis: "recovered_from_local_element_stiffness" };
    return { ...raw(item), rows: [{ ...item, row: { ...item.row, metadata } }] };
  } });
  await expectBasis("Unstated");
  await choose(1);
  await expectBasis("Unavailable");
  await choose(2);
  await expectBasis("Unavailable");
});

example("a late first-page response cannot name another ordinal after paging, sorting or changing units", async () => {
  const other = sample(109, "reduced", -4);
  const items = [first, ...Array.from({ length: 7 }, (_, i) => sample(i + 50, "nominal")), other];
  let resolve!: (data: unknown) => void;
  const late = new Promise(r => { resolve = r; });
  let initial = true;
  const { reads } = await open({ items, read: n => {
    if (initial) { initial = false; return late; }
    return raw(items.find(item => item.ordinal === n)!);
  } });
  click("Next");
  await expectBasis("Reduced");
  await act(async () => resolve(raw()));
  await expectBasis("Reduced");
  fireEvent.change(screen.getByLabelText("Display units"), { target: { value: "si" } });
  await expectBasis("Reduced");
  assert.equal(screen.getByLabelText("Shown value").textContent, "-4000000 Pa");
  click("Sort by ID");
  await expectBasis("Nominal");
  click("Sort by ID");
  await expectBasis("Reduced");
  assert.deepEqual(reads, [47, 109, 109, 47, 109]);
});

example("only the complete single named recovery token agrees with the original result", async () => {
  const bad = ["", "legacy", "section_basis=nominal_section", "; section_basis=nominal_section",
    "x; section_basis=nominal_section; section_basis=nominal_section",
    "x;section_basis=reduced_section; section_basis=nominal_section",
    "x; section_basis=nominal_section_extra", "x; section_basis=nominal_section; trailing"];
  const items = bad.map((_, i) => sample(i, "nominal"));
  await open({ items, read: n => raw({ ordinal: n, row: { ...first.row, metadata: { ...metadata, basis: bad[n] } } }) });
  for (let n = 0; n < bad.length; n++) {
    await choose(n);
    await expectBasis("Unstated");
  }
});

example("contradictory basis, source, identity or ordinal never borrows a section", async () => {
  const changes: ((item: typeof first) => object)[] = [
    ...[{ state: "edited" }, { solve: "other" }, { revision: 1 }].map(change =>
      () => ({ identity: { ...identity, ...change } })),
    () => ({ current: false }), () => ({ located: 0 }), () => ({ offset: 0 }),
    item => ({ rows: [item, item] }), () => ({ rows: [] }), item => ({ rows: [{ ...item, ordinal: 1 }] }),
    ...[{ value: 3 }, { unit: "Pa" }, { id: "other" }, { kind: "wrong" }, { entity_ref: "other" },
      { basis_ref: { ...basis, ref_id: "B" } },
      ...["location", "component", "coordinate_system"].map(k => ({ metadata: { ...metadata, [k]: "other" } })),
      { metadata: twin.row.metadata }].map(change => (item: typeof first) =>
        ({ rows: [{ ...item, row: { ...item.row, ...change } }] })),
  ];
  const items = changes.map((_, i) => sample(i + 1, "nominal"));
  await open({ items, read: n => {
    const item = items[n - 1];
    return { ...raw(item), ...changes[n - 1](item) };
  } });
  for (let i = 0; i < items.length; i++) {
    if (i && i % 8 === 0) { click("Next"); await ready(); }
    await choose(i % 8);
    await expectBasis("Unavailable");
  }
});
