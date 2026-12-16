import assert from "node:assert/strict";
import { test } from "node:test";
import { openSession, type Description, type Report, type Run } from "../session.js";

export const service = (description: string, args: Record<string, string> = {}): Description => ({
  description, arguments: args, layers: ["window"],
});

export function view(revision: number) {
  return { revision, state: "model-" + revision, document: { records: [{ id: "N" }] },
    geometry: { revision, points: [], connections: [] } };
}

export function outcome(id = "job-1", revision = 1): Report {
  return {
    job_id: id, revision, state: "completed", result_available: true, result_bytes: 10, error_message: null,
    resource: { pool_bytes: 200000, worker_peak_grant_bytes: 58000, worker_peak_footprint_bytes: 35000 },
  };
}

export const run = (report = outcome(), current = true): Run => ({
  id: report.job_id, revision: report.revision, progress: ["queued", "running"], outcome: { report, current },
});

export async function trial(additions: Record<string, Description> = {}, perform: (name: string) => unknown = () => ({})) {
  const calls: { name: string; source: string }[] = [];
  const registrations = {
    read_model: service("Inspect the current view"), read_pack: service("Inspect the current pack"), ...additions,
  };
  let listener: (event: { payload: unknown }) => void;
  let closed = false;
  const session = await openSession(async (name, bytes) => {
    const source = new TextDecoder().decode(bytes);
    calls.push({ name, source });
    if (name === "read_capabilities") return registrations;
    if (name === "read_model") return view(1);
    if (name === "read_pack") return { document: { title: "Private" }, revision: 6 };
    return perform(name);
  }, async (name, receive, options) => {
    assert.equal(name, "session-change");
    assert.deepEqual(options, { target: "main" });
    listener = receive;
    return () => { closed = true; };
  });
  const emit = (payload: unknown) => listener({ payload });
  return { session, calls, emit, closed: () => closed };
}

if (import.meta.main) test("open, observe and close a native session", async () => {
  const { calls, session, closed, emit } = await trial();
  assert.deepEqual(calls.map(call => call.name), ["read_capabilities", "read_model", "read_pack"]);
  emit({ event: "pack", revision: 8 });
  assert.equal(session.snapshot().pack, 8);
  session.close();
  assert.ok(closed());
});
