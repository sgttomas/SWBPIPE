import assert from "node:assert/strict";
import { test } from "node:test";
import { openSession } from "../../../session.js";
import { outcome, run, service, view } from "../../../test/session.js";
import type { RatioRow, RatioTable } from "../stressRatioTable.js";

export const job = { solve: "solve-1", revision: 2 };
export const identity = { ...job, state: "state-2" };
export const columns = [
  ["outcome", "Outcome"], ["ratio", "Ratio"], ["rule", "Rule"], ["case", "Case"], ["place", "Place"], ["value", "Value"],
  ["unit", "Unit"], ["relation", "Must be"], ["limit", "Limit"], ["limit_unit", "Limit unit"], ["conversion", "Conversion"],
  ["reason", "Why there is no outcome"], ["warnings", "Solve warnings"], ["inputs", "Inputs as solved or entered"],
] as const;

type Cells = Partial<Record<typeof columns[number][0], string>>;

export function row(position: number, kind: RatioRow["kind"], cells: Cells): RatioRow {
  const usual: Cells = { rule: "My rule", case: "Sustained", place: "P-" + position + " at i", inputs: "stress: 200.125 MPa" };
  const all = { ...usual, ...cells };
  return {
    position, kind, cells: columns.map(([key]) => all[key] ?? ""), places: [{ entity_ref: "P-" + position, location: "i" }],
    readings: [{ input_id: "stress", row_id: "row-" + position, read: { value: 200.125, unit: "MPa" } }],
    entered: [{ input_id: "wall", read: { value: 0.25, unit: "in" } }],
  };
}

export const rows = [
  row(3, "looks_wrong", { outcome: "Value looks wrong", ratio: "No ratio: no outcome", reason: "stress: the value looks wrong" }),
  row(1, "exceeding", { outcome: "Exceeding", ratio: "No ratio: limit of zero", value: "5.00000", unit: "MPa",
    relation: "less than", limit: "0.00000", limit_unit: "MPa" }),
  row(0, "within", { outcome: "Within", ratio: "0.967523", value: "200.125", unit: "MPa", relation: "less than", limit: "30.0000",
    limit_unit: "ksi", conversion: "Value compared as 29.0257 ksi" }),
];

export function page(fields: Partial<RatioTable> = {}): RatioTable {
  return {
    identity, current: true, pack: { name: "My limits", revision: 4, sha256: "abc", status: "draft" },
    summary: { statements: ["Exceeding, with no ratio: My rule, Sustained, P-1 at i (limit of zero)", "My limits: 1 within, 1 exceeding"] },
    offset: 0, total: rows.length, columns, rows, names: { "P-0": { kind: "pipe" }, "P-1": { kind: "bend", member: "B-1" } }, ...fields,
  };
}

export const receipt = { outcome: "saved", durability: "synced", identity, pack: "abc", file_name: "Mine.csv", rows: 3, byte_count: 900 };

type Reply = (name: string, args: any) => unknown;
const usualReply: Reply = name => name === "save_rule_outcomes" ? receipt : page();

export async function client(reply: Reply = usualReply, offered = ["evaluate_rules", "save_rule_outcomes"]) {
  const calls: { name: string; args: any }[] = [];
  const offers = { read_model: service("Current view"), ...Object.fromEntries(offered.map(name => [name, service(name)])) };
  const session = await openSession(async (name, bytes) => {
    if (name === "read_capabilities") return offers;
    if (name === "read_model") return { ...view(2), state: identity.state, geometry: {
      revision: 2, points: [{ id: "N", metres: [0, 0, 0] }], connections: [
        { kind: "pipe", id: "P-0", nodes: { from_node: "N" } },
        { kind: "bend", id: "B-1", nodes: { to_node: "N" } },
        { kind: "support", id: "S", nodes: { node: "N" } },
      ],
    } };
    const args = JSON.parse(new TextDecoder().decode(bytes)).arguments;
    calls.push({ name, args });
    return reply(name, args);
  }, async () => () => {});
  const snapshot = { ...session.snapshot(), pack: 4, runs: [run(outcome(job.solve, job.revision))] };
  const props = { session: { ...session, snapshot: () => snapshot }, snapshot, close() {} };
  return { session, calls, props };
}

if (import.meta.main) test("every invented row fills every column", () => {
  for (const item of rows) assert.equal(item.cells.length, columns.length);
});
