import assert from "node:assert/strict";
import { test } from "node:test";
import { openSession } from "../../../session.js";
import { outcome, run, service, view } from "../../../test/session.js";
import { firstView, type ResultTable, type ResultRow } from "../../result-export/csvTable.js";

export const job = { solve: "solve-1", revision: 2 };
export const identity = { ...job, state: "state-2" };
export const report = run(outcome(job.solve, job.revision));
export const columns = [
  ["quantity", "Quantity"], ["entity", "Entity"], ["case", "Case"], ["station", "Location"],
  ["frame", "Frame"], ["component", "Component"], ["value", "Value"], ["unit", "Unit"],
  ["source_value", "Entered source"], ["kind", "Kind"], ["id", "ID"], ["sign_convention", "Sign convention"],
] as const;

export function row(ordinal = 0): ResultRow {
  const sign = "Positive along model Y.";
  return { ordinal, value: -2.375046, sign, sources: [],
    cells: ["Nodal displacement Y", "N-" + ordinal, "load_case:A", "node", "model", "Y", "-2.37505",
      "mm", "-2.375046 mm", "global_nodal_displacement_y", "row-" + ordinal, sign] };
}

export function page(fields: Partial<ResultTable> = {}): ResultTable {
  return { identity, columns, current: true, selection: 3, total: 1, offset: 0, located: null, rows: [row()], ...fields };
}

export const receipt = { outcome: "saved", durability: "synced", file_name: "Results.csv", rows: 1, byte_count: 360, identity };

type Reply = (name: string, args: any) => unknown;
export async function client(reply: Reply = name => name === "save_result_table" ? receipt : page(), save = true) {
  const calls: { name: string; args: any }[] = [];
  const offers = {
    read_model: service("Current view"),
    prepare_result_table: service("Result table"),
    ...(save ? { save_result_table: service("Save results") } : {}),
  };
  const session = await openSession(async (name, bytes) => {
    if (name === "read_capabilities") return offers;
    if (name === "read_model") return view(2);
    const args = JSON.parse(new TextDecoder().decode(bytes)).arguments;
    calls.push({ name, args });
    return reply(name, args);
  }, async () => () => {});
  const props = { session, snapshot: { ...session.snapshot(), runs: [report] }, close() {} };
  return { session, calls, props };
}

export { firstView, run, outcome, view };

if (import.meta.main) test("a result page can be requested in a read-only session", async () => {
  const { session } = await client(undefined, false);
  assert.equal(session.offered.has("save_result_table"), false);
  assert.ok(session.offered.has("prepare_result_table"));
});
