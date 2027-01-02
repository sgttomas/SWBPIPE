import { assert, click, example, fireEvent, render, screen, within } from "../results/test/window.js";
import { StressRatioTablePanel } from "./StressRatioTablePanel.js";
import { client, page, receipt, row, rows } from "./test/outcomes.js";

const table = () => screen.findByRole("table", { name: "Outcomes of My limits" });
const shown = async () => within(await table()).getAllByRole("row").map(line => [...line.children].map(cell => cell.textContent));

example("the table shows the native rows in their order and their words, under the name of the pack", async () => {
  const { props } = await client();
  const { container } = render(<StressRatioTablePanel {...props} />);
  const [heads, ...lines] = await shown();
  assert.deepEqual(heads.slice(0, 2), ["Outcome", "Ratio"]);
  assert.deepEqual(lines.map(line => line.slice(0, 3)), [
    ["Value looks wrong", "No ratio: no outcome", "My rule"], ["Exceeding", "No ratio: limit of zero", "My rule"], ["Within", "0.967523", "My rule"],
  ]);
  assert.equal(lines[2][heads.indexOf("Conversion")], "Value compared as 29.0257 ksi");
  assert.equal(lines[2][heads.indexOf("Limit")] + " " + lines[2][heads.indexOf("Limit unit")], "30.0000 ksi");
  const said = within(screen.getByRole("list", { name: "Summary" })).getAllByRole("listitem").map(item => item.textContent);
  assert.deepEqual(said, page().summary.statements);
  assert.match(container.textContent!, /Rule pack My limits.*draft.*Current revision/);
  assert.doesNotMatch(container.textContent!, /pass|fail|compliant|satisf|acceptable|\bOK\b|✓|✗/i);
});

example("with no rule pack there is no table and no ratio", async () => {
  const { props } = await client(() => { throw "No rule pack is open"; });
  render(<StressRatioTablePanel {...props} />);
  assert.match((await screen.findByRole("alert")).textContent!, /^Rule outcomes No rule pack is open\. No ratio is shown\.$/);
  assert.equal(screen.queryByRole("table"), null);
});

example("a chosen row gives each input in the unit it was solved or entered in, and its record", async () => {
  const { props } = await client();
  const picked: unknown[] = [];
  render(<StressRatioTablePanel {...props} onSelect={key => picked.push(key)} />);
  await table();
  assert.equal(screen.getByLabelText("Outcome").textContent, "Value looks wrong", "the first row is the first to read");
  fireEvent.click(within(await table()).getAllByRole("row")[3]);
  const read = (label: string) => screen.getByLabelText(label).textContent;
  assert.deepEqual([read("Ratio"), read("Value"), read("Limit")], ["0.967523", "200.125 MPa", "30.0000 ksi"]);
  assert.deepEqual([read("Input stress"), read("Input wall")], ["200.125 MPa, solved as row-0", "0.25 in, entered"]);
  assert.deepEqual(picked.splice(0), [{ kind: "pipe", id: "P-0" }]);
  click("Show P-0 in model");
  assert.deepEqual(picked, [{ kind: "pipe", id: "P-0" }]);
});

example("equal ratios use the activated row's raw place on click, Enter and Space", async () => {
  const names = { ...page().names, N: { kind: "node" }, S: { kind: "support" } };
  const equal = ["N", "S", "P-1", "P-0"].map((entity_ref, i) => ({
    ...row(8 - i, "within", { place: "Same label", ratio: "0.500000" }), places: [{ entity_ref }],
  }));
  const { props } = await client(() => page({ names, rows: equal, total: equal.length }));
  const picked: unknown[] = [];
  render(<StressRatioTablePanel {...props} onSelect={key => picked.push(key)} />);
  const cells = within(await table()).getAllByText("0.500000");
  assert.deepEqual(picked, []);
  fireEvent.click(cells[0]);
  fireEvent.keyDown(cells[1].closest("tr")!, { key: "Enter" });
  fireEvent.keyDown(cells[2].closest("tr")!, { key: " " });
  fireEvent.keyDown(cells[2].closest("tr")!, { key: " ", repeat: true });
  fireEvent.keyDown(cells[3].closest("tr")!, { key: "ArrowDown" });
  fireEvent.click(cells[3]);
  assert.deepEqual(picked, [{ kind: "node", id: "N" }, { kind: "support", id: "S" },
    { kind: "bend", id: "B-1" }, { kind: "pipe", id: "P-0" }]);
});

example("two stations on one pipe retain both readings and offer one drawing action", async () => {
  const ends = ["end_i", "end_j"];
  const both = {
    ...row(4, "within", { rule: "Both ends", ratio: "0.00000", place: "P-0 at end_i; P-0 at end_j" }),
    places: ends.map(location => ({ entity_ref: "P-0", location })),
    readings: ends.map(input_id => ({ input_id, row_id: "force-" + input_id, read: { value: 0, unit: "N" } })),
  };
  const { props } = await client(() => page({ rows: [rows[1], both], total: 2 }));
  const picked: unknown[] = [];
  render(<StressRatioTablePanel {...props} onSelect={key => picked.push(key)} />);
  const member = within(await table()).getAllByRole("row")[2];
  fireEvent.click(within(member).getByText("0.00000"));
  assert.equal(screen.getByLabelText("Place").textContent, "P-0 at end_i; P-0 at end_j");
  for (const end of ends) assert.equal(screen.getByLabelText("Input " + end).textContent, "0 N, solved as force-" + end);
  assert.deepEqual(picked.splice(0), [{ kind: "pipe", id: "P-0" }]);
  click("Show P-0 in model");
  assert.deepEqual(picked, [{ kind: "pipe", id: "P-0" }]);
});

example("an unresolved, non-spatial or ambiguous outcome opens its details without choosing a target", async () => {
  const names = { ...page().names, material: { kind: "material" }, gone: { kind: "pipe" } };
  const items = [[], ["unknown"], ["material"], ["gone"], ["P-0", "unknown"], ["P-0", "material"],
    ["P-0", "gone"], ["P-0", "P-0", "unknown"], ["P-0", "P-1"]].map((ids, i) => ({
    ...row(i, "within", { rule: "Rule " + i, ratio: "1" }), places: ids.map(entity_ref => ({ entity_ref })),
  }));
  const { props } = await client(() => page({ names, rows: items, total: items.length }));
  const picked: unknown[] = [];
  render(<StressRatioTablePanel {...props} onSelect={key => picked.push(key)} />);
  for (const [i, line] of within(await table()).getAllByRole("row").slice(1).entries()) {
    fireEvent.click(line);
    assert.equal(screen.getByLabelText("Rule").textContent, "Rule " + i);
  }
  assert.deepEqual(picked, []);
  click("Show B-1 in model");
  assert.deepEqual(picked, [{ kind: "bend", id: "B-1" }]);
});

example("only a current solve on the open state and pack can select a place", async () => {
  const earlier = page({ current: false });
  const wrongState = page({ identity: { ...earlier.identity, state: "another state" } });
  const otherPack = page({ pack: { ...earlier.pack, revision: 5 } });
  const picked: unknown[] = [];
  for (const answer of [earlier, wrongState, otherPack, page()]) {
    const { props } = await client(() => answer);
    const { unmount } = render(<StressRatioTablePanel {...props} onSelect={key => picked.push(key)} />);
    const cell = within(await table()).getByText("0.967523");
    if (answer.current && answer !== wrongState && answer !== otherPack) {
      // Why: The native view can advance before React replaces the table.
      props.session.snapshot = () => ({ ...props.snapshot, view: { ...props.snapshot.view!, revision: 3 } });
    }
    fireEvent.click(cell);
    assert.equal(screen.getByLabelText("Ratio").textContent, "0.967523");
    const button = screen.queryByRole("button", { name: "Show P-0 in model" });
    if (button) fireEvent.click(button);
    assert.deepEqual(picked, []);
    unmount();
  }
});

example("a kind and a page are asked of the evaluation and never cut from the rows in the window", async () => {
  const many = (offset: number) => page({ offset, total: 60, rows: Array.from({ length: Math.min(25, 60 - offset) }, (_, index) =>
    row(offset + index, "within", { outcome: "Within", ratio: "0.5" })) });
  const { props, calls } = await client((_, args) => many(args.query.offset));
  render(<StressRatioTablePanel {...props} onSelect={() => assert.fail("paging or filtering selected a record")} />);
  await table();
  click("Next");
  await screen.findByText("26–50 of 60");
  fireEvent.change(screen.getByLabelText("Outcomes to show"), { target: { value: "within" } });
  await screen.findByText("1–25 of 60");
  assert.deepEqual(calls.map(call => call.args.query), [{ offset: 0, limit: 25 }, { offset: 25, limit: 25 }, { offset: 0, limit: 25, show: ["within"] }]);
});

example("an edit of the pack takes the old outcomes away until the new ones are here", async () => {
  let answer: (reply: unknown) => void = () => {};
  let first = true;
  const { props } = await client(() => {
    if (first) { first = false; return page(); }
    return new Promise(resolve => { answer = resolve; });
  });
  const { rerender } = render(<StressRatioTablePanel {...props} />);
  await table();
  rerender(<StressRatioTablePanel {...props} snapshot={{ ...props.snapshot, pack: 5 }} />);
  assert.equal(screen.queryByRole("table"), null);
  answer(page({ rows: [rows[2]], total: 1 }));
  assert.equal((await shown()).length, 2);
});

example("a save says where the rows went, and an earlier solve says that it is earlier", async () => {
  const { props } = await client(name => name === "evaluate_rules" ? page({ current: false }) : null);
  const { container } = render(<StressRatioTablePanel {...props} />);
  await table();
  assert.match(container.textContent!, /Earlier revision/);
  click("Save CSV");
  assert.equal((await screen.findByLabelText("CSV save")).textContent, "Save cancelled");
});

example("an occupied CSV name needs a new choice and uncertain sync never triggers another save", async () => {
  let saves = 0;
  const { props } = await client(name => {
    if (name === "evaluate_rules") return page();
    if (++saves === 1) throw Error("Choose a new file name. The existing file is unchanged.");
    return { ...receipt, durability: "uncertain" };
  });
  render(<StressRatioTablePanel {...props} />);
  await table();
  click("Save CSV");
  assert.equal((await screen.findByRole("alert")).textContent,
    "The existing file is unchanged. Choose Save CSV again and use Save As with a new name.");
  assert.equal(saves, 1);
  click("Save CSV");
  assert.equal((await screen.findByLabelText("CSV save")).textContent,
    "Saved 3 rows to Mine.csv. Folder sync is uncertain. Check the file before saving again.");
  assert.equal(screen.queryByRole("alert"), null);
  assert.equal(saves, 2);
});

example("without the capability or a solve the panel says so", async () => {
  const none = await client(undefined, []);
  const { rerender } = render(<StressRatioTablePanel {...none.props} />);
  assert.ok(screen.getByText("Rule outcomes are unavailable."));
  const { props } = await client();
  rerender(<StressRatioTablePanel {...props} snapshot={{ ...props.snapshot, runs: [] }} />);
  assert.ok(screen.getByText("Run Solve first. A rule is evaluated on a solve."));
});

example("before solving, a person can inspect and confirm the exact limit the assistant entered", async () => {
  const { openSession } = await import("../../session.js");
  const { service } = await import("../../test/session.js");
  const draft = { content: { value_slots: [{ slot_id: "upper", supplied_value: { value: 80, unit_ref: "MPa" } }] },
    limits: { upper: { author: "assistant", pending: true } } };
  const offers = {
    read_pack: service("Open pack"), evaluate_rules: service("Run rules"),
    edit_bound: { description: "Edit a limit", layers: ["window"], operation: { action: "other", fields: ["limit", "confirm"] } },
  };
  const sent: unknown[] = [];
  const session = await openSession(async (name, bytes) => {
    if (name === "read_capabilities") return offers;
    if (name === "read_pack") return { revision: 4, document: draft };
    const { expected, arguments: args } = JSON.parse(new TextDecoder().decode(bytes));
    sent.push({name, expected, args});
    return { pack: 5 };
  }, async () => () => {});
  render(<StressRatioTablePanel session={session} snapshot={session.snapshot()} close={() => {}} />);
  assert.ok(await screen.findByText("limit upper · 80 MPa · Entered by assistant · Pending"));
  click("Confirm limit upper · 80 MPa");
  assert.deepEqual(sent, [{ name: "edit_bound", expected: { pack: 4 }, args: { target: "upper", values: { confirm: true } } }]);
});
