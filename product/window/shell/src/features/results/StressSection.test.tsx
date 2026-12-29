import { act, assert, click, client, columns, example, fireEvent, identity, job, page, ready, render,
  screen, view, waitFor, within } from "./test/window.js";
import { readdirSync, readFileSync } from "node:fs";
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
  ordinal, value: row.value, sign, sources: [], cells: ["Bending stress", row.entity_ref.replace(/^=/, "'="),
    row.basis_ref.ref_type + ":" + row.basis_ref.ref_id,
    "end_i", row.metadata.coordinate_system || "unstated", "bending_normal_stress_y",
    si ? String(row.unit === "MPa" ? row.value * 1e6 : row.value) : row.value.toFixed(5),
    si ? "Pa" : row.unit, (Object.is(row.value, -0) ? "-0" : row.value) + " " + row.unit, row.kind, row.id, sign],
});
const expectBasis = (name: string) => waitFor(() => assert.equal(screen.getByLabelText("Section basis").textContent, name));
const choose = async (index: number) => fireEvent.click(within(await ready()).getAllByRole("row")[index + 1]);

function inventory(revision: number, quantities = [{ kind, section: "published_basis" }]) {
  return { ...identity, current: revision === 2, quantities };
}

async function open(options: {
  read: (ordinal: number) => unknown; items?: (typeof first)[]; revision?: number;
  linked?: typeof first; locate?: () => unknown; missingRead?: boolean; pageOnly?: boolean;
  inventory?: (revision: number) => unknown;
}) {
  let revision = options.revision ?? 2;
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
  const inventories: number[] = [];
  let snapshot = { ...props.snapshot, view: view(revision) };
  let session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_result_page", service("Read source")],
      ["read_view_array", service("Locate")], ["read_solved_view", service("Solved quantities")]]),
    send: async (name: string, text: string, expected?: object) => {
      if (name === "read_solved_view") {
        assert.deepEqual(JSON.parse(text), job);
        assert.deepEqual(expected, { model: revision });
        inventories.push(revision);
        return options.inventory ? options.inventory(revision) : inventory(revision);
      }
      if (name === "read_view_array" && options.locate) return options.locate();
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
  if (options.pageOnly) session.offered.delete("read_solved_view");
  if (options.missingRead) session.offered.delete("read_result_page");
  const locate = options.linked || options.locate ? () => {} : undefined;
  const panel = () => <ResultsPanel {...props} session={session} snapshot={snapshot}
    onLocateResult={locate} />;
  const { rerender, unmount } = render(panel());
  await ready();
  return { reads, calls, inventories, unmount, update(next: number, replaceOwner = false) {
    revision = next;
    snapshot = { ...snapshot, view: view(next) };
    if (replaceOwner) session = { ...session };
    rerender(panel());
  } };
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

function deferred() {
  let resolve!: (value: unknown) => void, reject!: (error: Error) => void;
  const promise = new Promise((ok, fail) => { resolve = ok; reject = fail; });
  return { promise, resolve, reject };
}

const checking = () => {
  const output = screen.getByLabelText("Section basis");
  assert.equal(output.textContent, "Reading…");
  assert.equal(output.parentElement?.getAttribute("aria-busy"), "true");
};

example("all declared stresses, including the directional bend maximum, use the solved inventory once", async () => {
  const folder = new URL("../../../../../../crates/results/kinds/", import.meta.url);
  const declarations = readdirSync(folder).filter(f => f.endsWith(".json")).map(f =>
    JSON.parse(readFileSync(new URL(f, folder), "utf8")) as {
      kind: string; section: string; units: Record<string, { dimension: string }>;
    });
  const stresses = declarations.filter(d => Object.values(d.units).some(u => u.dimension === "stress"));
  assert.ok(stresses.some(d => d.kind === "curved_bend_directional_intensified_bending_maximum_v1"));
  const items = stresses.map((d, i) => {
    const item = sample(i, d.section === "reduced" ? "reduced" : "nominal", 3);
    item.row.kind = d.kind;
    item.row.unit = Object.keys(d.units).find(u => d.units[u].dimension === "stress")!;
    return item;
  });
  const { inventories } = await open({ items, inventory: n => inventory(n, declarations), read: n => raw(items[n]) });
  for (let i = 0; i < items.length; i++) {
    if (i && i % 8 === 0) { click("Next"); await ready(); }
    await choose(i % 8);
    await expectBasis(stresses[i].section === "reduced" ? "Reduced" : "Nominal");
  }
  fireEvent.change(screen.getByLabelText("Display units"), { target: { value: "si" } });
  await ready();
  assert.deepEqual(inventories, [2]);
});

example("revision changes invalidate the same ordinal immediately and reject a stale current flag", async () => {
  const next = deferred();
  let count = 0;
  const { update, reads } = await open({ read: () => count++ ? next.promise : raw() });
  await expectBasis("Nominal");
  update(3);
  await waitFor(() => assert.deepEqual(reads, [47, 47]));
  checking();
  await act(async () => next.resolve(raw()));
  await expectBasis("Unavailable");
});

example("reselecting the same result hides the old label during location and re-reading", async () => {
  const locating = deferred();
  const reread = deferred();
  let count = 0;
  const { reads } = await open({ locate: () => locating.promise, read: () => count++ ? reread.promise : raw() });
  await expectBasis("Nominal");
  click("Show in model");
  checking();
  await act(async () => locating.reject(Error("Location unavailable")));
  await waitFor(() => assert.equal(reads.length, 2));
  checking();
  await act(async () => reread.reject(Error("Read refused")));
  await expectBasis("Unavailable");
});

example("identical replacement models and owners discard obsolete and disposed inventory requests", async () => {
  const old = deferred(), disposed = deferred();
  let index = 0;
  const { update, reads, unmount, inventories } = await open({
    inventory: n => [inventory(n), old.promise, inventory(n), disposed.promise][index++], read: () => raw(),
  });
  await expectBasis("Nominal");
  update(2);
  checking();
  update(2, true);
  await expectBasis("Nominal");
  await act(async () => old.resolve({ ...inventory(2), state: "wrong" }));
  await expectBasis("Nominal");
  update(2);
  unmount();
  await act(async () => disposed.resolve(inventory(2)));
  assert.deepEqual(inventories, [2, 2, 2, 2]);
  assert.deepEqual(reads, [47, 47]);
});

example("a fixed declaration names an unmarked row, contradictions fail and unrelated kinds need no row read", async () => {
  const items = ["fixed", "conflict", "not_stress", "ordinary"].map((kind, i) => {
    const item = sample(i, "nominal");
    item.row.kind = kind;
    if (!i) { item.row.id = "fixed"; item.row.metadata.basis = "recovery"; }
    return item;
  });
  const { reads, inventories } = await open({ items, read: n => raw(items[n]), inventory: n => inventory(n,
    items.map(({ row }, i) => ({ kind: row.kind, section: i < 2 ? "reduced" : "not_applicable" }))) });
  await expectBasis("Reduced");
  await choose(1);
  await expectBasis("Unavailable");
  for (const index of [2, 3]) {
    await choose(index);
    assert.ok(!screen.queryByLabelText("Section basis"));
  }
  assert.deepEqual(reads, [0, 1]);
  assert.deepEqual(inventories, [2]);
});

example("no raw capability leaves a published basis unavailable", async () => {
  const { reads } = await open({ missingRead: true, read: () => raw() });
  await expectBasis("Unavailable");
  assert.deepEqual(reads, []);
});

example("a wrong solved model state cannot declare a section", async () => {
  const { reads } = await open({ inventory: n => ({ ...inventory(n), state: "other" }), read: () => raw() });
  await expectBasis("Unavailable");
  assert.deepEqual(reads, []);
});

example("a page-only reader still needs the matching publication, never just a section ID", async () => {
  const { reads } = await open({ pageOnly: true, items: [first, twin], read: n => n === first.ordinal ? raw() :
    raw({ ...twin, row: { ...twin.row, metadata: { ...metadata, basis: "legacy" } } }) });
  await expectBasis("Nominal");
  await choose(1);
  await expectBasis("Unstated");
  assert.deepEqual(reads, [47, 91]);
});

example("derived cases retain quoted names, missing axes and signed zero without inventing metadata", async () => {
  const items = [sample(0, "nominal", -0), sample(1, "reduced", -3.00000001), sample(2, "nominal", -3)];
  for (const item of items) {
    item.row.basis_ref = { ref_type: item.ordinal ? "envelope" : "combination", ref_id: "case:A" };
    item.row.entity_ref = "=span";
    item.row.metadata.coordinate_system = "";
  }
  await open({ items, read: n => {
    const item = items[n];
    return n !== 2 ? raw(item) : { ...raw(item), rows: [{ ...item, row: { ...item.row,
      metadata: { ...item.row.metadata, basis: null } } }] };
  } });
  await expectBasis("Nominal");
  await choose(1);
  await expectBasis("Reduced");
  await choose(2);
  await expectBasis("Unstated");
});

example("the same ordinal cannot reuse a located reading from before an edit", async () => {
  const { update, reads } = await open({ linked: first, read: () => raw() });
  await expectBasis("Nominal");
  click("Show in model");
  await expectBasis("Nominal");
  update(3);
  await expectBasis("Unavailable");
  assert.deepEqual(reads, [47, 47]);
});

example("late same-ordinal reads after a replacement or disposal cannot publish a section", async () => {
  const prior = deferred(), last = deferred();
  let count = 0;
  const { update, reads, unmount } = await open({ read: () => [prior.promise, { ...raw(), current: false },
    last.promise][count++] });
  await waitFor(() => assert.equal(reads.length, 1));
  update(2, true);
  await expectBasis("Unavailable");
  await act(async () => prior.resolve(raw()));
  await expectBasis("Unavailable");
  update(3);
  await waitFor(() => assert.equal(reads.length, 3));
  checking();
  unmount();
  await act(async () => last.resolve({ ...raw(), current: false }));
  assert.ok(!screen.queryByLabelText("Section basis"));
});
