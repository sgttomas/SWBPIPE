import assert from "node:assert/strict";
import { test } from "node:test";
import { saveOutcomes } from "./stressRatioSave.js";
import { evaluateRules, firstView, recordsOf, shownColumns } from "./stressRatioTable.js";
import { client, identity, job, page, receipt, row, rows } from "./test/outcomes.js";

test("a page asks for the solve, its revision and the kind to show", async () => {
  const { session, calls } = await client(() => page({ rows: [rows[1]], total: 1 }));
  await evaluateRules(session, job, { ...firstView, show: "exceeding" });
  assert.deepEqual(calls, [{ name: "evaluate_rules", args: { ...job, query: { offset: 0, limit: 25, show: ["exceeding"] } } }]);
});

test("a reply of another solve, another pack or with a gap is refused", async () => {
  const blank = row(0, "within", { outcome: "Within", ratio: " " });
  const pack = { ...page().pack, name: " " };
  for (const [reply, reason] of [
    [page({ identity: { ...identity, solve: "solve-2" } }), /another solve/], [page({ identity: { ...identity, revision: 3 } }), /another solve/], [page({ pack }), /no rule pack/],
    [page({ total: 4 }), /page of outcomes is incomplete/], [page({ offset: 25 }), /page of outcomes is incomplete/],
    [page({ rows: [blank], total: 1 }), /outcome is incomplete/],
    [page({ rows: [{ ...rows[0], cells: rows[0].cells.slice(1) }], total: 1 }), /outcome is incomplete/],
  ] as const) {
    const { session } = await client(() => reply);
    await assert.rejects(evaluateRules(session, job, firstView), reason);
  }
  const { session } = await client();
  await assert.rejects(evaluateRules(session, job, { ...firstView, show: "within" }), /not asked for/);
});

test("a row leads to the record of the solved model, and to none the model does not name", () => {
  assert.deepEqual(rows.map(item => recordsOf(page(), item)), [[], [{ kind: "bend", id: "B-1" }], [{ kind: "pipe", id: "P-0" }]]);
});

test("a conversion, a reason and a warning have a column only where one is said", () => {
  const keys = (shown: typeof rows) => shownColumns(page({ rows: shown })).map(column => column.key);
  const always = ["outcome", "ratio", "rule", "case", "place", "value", "unit", "relation", "limit", "limit_unit"];
  assert.deepEqual(keys([rows[1]]), always);
  assert.deepEqual(keys(rows), [...always, "conversion", "reason"]);
});

test("a save names the pack and the kind shown, and its receipt must match them", async () => {
  const shown = page();
  const { session, calls } = await client();
  assert.equal(await saveOutcomes(session, shown, { ...firstView, show: "within" }), "Saved 3 rows to Mine.csv");
  assert.deepEqual(calls[0], { name: "save_rule_outcomes", args: { ...job, evaluated_pack: "abc", query: { show: ["within"] } } });
  const cancelled = await client(() => null);
  assert.equal(await saveOutcomes(cancelled.session, shown, firstView), "Save cancelled");
  for (const change of [{ rows: 2 }, { identity: { ...identity, state: "state-3" } }, { pack: "other" },
    { file_name: " " }, { byte_count: 0 }, { byte_count: 0.25 }, { outcome: "kept" },
    { durability: "lost" }, { durability: undefined }]) {
    const wrong = await client(() => ({ ...receipt, ...change }));
    await assert.rejects(saveOutcomes(wrong.session, shown, firstView), /does not match/, JSON.stringify(change));
  }
});
