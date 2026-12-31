import { test } from "node:test";
import { deepStrictEqual, equal, rejects } from "node:assert/strict";
import { connect, observeSession, referenceShape } from "../index.js";

test("the client distinguishes references by record, field and side", () => {
  equal(referenceShape("support", "node", "entered"), "scalar");
  equal(referenceShape("support", "node", "offered"), undefined);
  equal(referenceShape("node", "node", "entered"), undefined);
  equal(referenceShape("case", "loads", "entered"), "list");
  equal(referenceShape("case", "loads", "offered"), undefined);
  equal(referenceShape("case", "resisted_loads", "offered"), "list");
  equal(referenceShape("support", "tags", "entered"), undefined);
  equal(referenceShape("node", "number", "offered"), undefined);
});

test("session notifications come from the main webview, in order, until detached", async () => {
  let listening = false;
  const received: unknown[] = [];
  const messages = [{ event: "started" }, { event: "change", model: 2 }, { event: "ended" }];
  const stop = await observeSession(async (name, handler, options) => {
    equal(name, "session-change");
    deepStrictEqual(options, { target: "main" });
    listening = true;
    for (const payload of messages) handler({ payload });
    return () => { listening = false; };
  }, message => received.push(message));
  deepStrictEqual(received, messages);
  equal(listening, true);
  stop();
  equal(listening, false);
});

test("a session binds just the advertised commands and carries each source token intact", async () => {
  const sent: [string, string][] = [];
  const surface = { read_model: { layers: ["window", "assistant"] }, apply_changes: { layers: ["window", "assistant"] } };
  const client = await connect(async (name, raw) => {
    equal(raw instanceof Uint8Array, true);
    sent.push([name, new TextDecoder().decode(raw)]);
    if (name === "read_capabilities") return surface;
    if (name === "apply_changes") throw Error("revision must be an integer");
    return { revision: 12 };
  });
  deepStrictEqual(Object.keys(client.commands), ["read_model", "apply_changes"]);
  deepStrictEqual(client.descriptions, surface);
  const input = '{"request":"µ","id":"z","arguments":{},"expected":{"model":12}}';
  const original = '{"expected":{"model":1.0000000000000001},"arguments":{"x":9007199254740993,"y":1.25e90}}';
  deepStrictEqual(await client.commands.read_model(input), { revision: 12 });
  await rejects(client.commands.apply_changes(original), /integer/);
  deepStrictEqual(sent, [
    ["read_capabilities", '{"id":"catalogue","request":"startup","arguments":{}}'],
    ["read_model", input], ["apply_changes", original],
  ]);
});

test("failed discovery does not publish a client", async () => {
  await rejects(connect(async () => { throw Error("offline"); }), /offline/);
});
