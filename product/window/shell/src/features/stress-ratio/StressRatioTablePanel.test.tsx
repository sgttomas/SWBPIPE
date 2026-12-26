import { assert, click, example, fireEvent, render, screen, within } from "../results/test/window.js";
import { StressRatioTablePanel } from "./StressRatioTablePanel.js";
import { client, page, row, rows } from "./test/outcomes.js";

const table = () => screen.findByRole("table", { name: "Outcomes of My limits" });
const shown = async () => within(await table()).getAllByRole("row").map(line => [...line.children].map(cell => cell.textContent));

example("the table shows the native rows in their order and their words, under the name of the pack", async () => {
  const { props } = await client();
  const { container } = render(<StressRatioTablePanel {...props} />);
  const [heads, ...lines] = await shown();
  assert.deepEqual(heads.slice(0, 2), ["Outcome", "Ratio"]);
  assert.deepEqual(lines.map(line => line.slice(0, 3)), [
    ["Value looks wrong", "No ratio: no outcome", "My rule"], ["Exceeding", "No ratio: limit is zero", "My rule"], ["Within", "0.967523", "My rule"],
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
  click("Show P-0 in model");
  assert.deepEqual(picked, [{ kind: "pipe", id: "P-0" }]);
});

example("a kind and a page are asked of the evaluation and never cut from the rows in the window", async () => {
  const many = (offset: number) => page({ offset, total: 60, rows: Array.from({ length: Math.min(25, 60 - offset) }, (_, index) =>
    row(offset + index, "within", { outcome: "Within", ratio: "0.5" })) });
  const { props, calls } = await client((_, args) => many(args.query.offset));
  render(<StressRatioTablePanel {...props} />);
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
