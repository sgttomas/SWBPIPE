import { chmodSync, cpSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { callTool } from "./real-window/client.mjs";

async function observe(client, probe) {
  const invoke = (name, args) => window.__TAURI_INTERNALS__.invoke(name, args);
  const plan = await invoke("native_smoke_plan");
  const report = { nonce: plan.nonce, head: plan.head, launch: plan.launch, completed: false };
  const check = (answer, what) => { if (!answer) throw new Error(what); };
  const displayedRevision = async expected => {
    const limit = Date.now() + 5000;
    const selector = 'main[aria-label="Workspace"] [aria-labelledby="revision-label"]';
    do {
      const field = document.querySelector(selector);
      if (document.body.dataset.ready === "true" && field?.textContent === String(expected)) {
        return Number(field.textContent);
      }
      await new Promise(resolve => setTimeout(resolve, 25));
    } while (Date.now() < limit);
    throw new Error("The product window did not show revision " + expected);
  };
  const refuse = async (operation, text) => {
    try {
      await operation;
    } catch (error) {
      check(String(error).includes(text), String(error));
      return;
    }
    throw new Error("Expected refusal " + text);
  };
  const input = { id: "change", request: "visit", arguments: {}, expected: { model: 1 } };
  const bytes = (value) => new TextEncoder().encode(JSON.stringify(value));
  const bridge = (name, value, session = "check", request = input.request) =>
    invoke("native_smoke_assistant", { session, request, name, input: value });
  // Why: The interim bridge carries JSON-RPC without contacting a provider.
  const send = client(async (url, options) => {
    const { id, jsonrpc, method, params } = JSON.parse(options.body);
    check(method === "tools/call" && options.method === "POST" && url.hostname === "127.0.0.1", "client request");
    check(options.headers.authorization === "Bearer " + plan.nonce, "client session");
    let reply;
    try {
      reply = { result: await bridge(params.name, JSON.stringify(params.arguments)) };
    } catch (error) {
      reply = { error: { code: -32000, message: String(error) } };
    }
    return Response.json({ id, jsonrpc, ...reply });
  });
  const call = (name, args) => send({ url: "http://127.0.0.1", secret: plan.nonce, name, args });
  try {
    const messages = [];
    const event = "session-change";
    const target = { kind: "WebviewWindow", label: "main" };
    const handler = window.__TAURI_INTERNALS__.transformCallback(message => messages.push(message.payload));
    const eventId = await invoke("plugin:event|listen", { event, target, handler });
    await refuse(invoke("plugin:event|emit", { event, payload: { event: "started" } }), "not allowed");
    await refuse(invoke("plugin:event|emit_to", { event, target, payload: { event: "ended" } }), "not allowed");
    const afterEdit = async revision => {
      const read = await call("read_model", input);
      check(read.revision === revision, "wrong revision after assistant change");
      check(messages.some(m => m.event === "change" && m.model === revision
        && m.change.author === "assistant" && m.change.request === "visit"), "missing change at next reply");
    };
    report.title = document.title;
    if (plan.observeNetwork) report.openingRevision = await displayedRevision(1);
    if (probe) report.observation = await probe();
    const view = await invoke("read_model", bytes(input));
    check(view.revision === 1 && view.document.records.length === 0, "opening view");
    await refuse(invoke("read_model", input), "original UTF-8");
    await refuse(invoke("read_model", new Uint8Array([255])), "utf-8");
    await refuse(invoke("save_report_package", bytes(input)), "Unknown or unavailable");
    await refuse(bridge("read_model", ""), "Start the scripted request");
    const started = await bridge("begin", "");
    check(started.sequence === 1 && started.request === "visit", "request identity");
    await refuse(bridge("begin", ""), "new session and request");
    await refuse(bridge("read_model", "", "stale"), "another request");
    await refuse(bridge("read_model", "", "check", "old"), "another request");
    const same = await call("read_model", input);
    check(view.state === same.state && same.revision === 1, "different open documents");
    await refuse(call("save_report_package", input), "Unknown or unavailable");
    const packet = (model, args = {}) => ({ ...input, arguments: args, expected: { model } });
    const windowCall = (name, value) => invoke(name, bytes(value));
    const solveAt = async (invoke, revision) => {
      const job = await invoke("solve", packet(revision, { mode: "sparse_interactive" }));
      const solve = job.job_id;
      check(job.revision === revision && !job.resource.received, "missing start");
      const limit = Date.now() + 15000;
      let status;
      do {
        status = await invoke("solve_status", packet(revision, { solve }));
        if (status.report.result_available) break;
        check(["queued", "running"].includes(status.report.state), JSON.stringify(status));
        await new Promise(resolve => setTimeout(resolve, 25));
      } while (Date.now() < limit);
      check(status.report.result_available && status.solve === solve && status.current && status.revision === revision, "no result");
      report.worker = status.report.resource.worker_pid;
      return solve;
    };
    if (plan.solve) {
      const changes = plan.solve.slice(0, -1);
      const edit = plan.solve.at(-1);
      const setup = await windowCall("apply_changes", packet(1, { changes }));
      check(setup.model === 2 && setup.changes.length === changes.length, "incomplete model");
      const revised = await call(edit.operation, packet(2, edit.arguments));
      check(revised.model === 3, "load revision");
      await afterEdit(3);
      const solve = await solveAt(windowCall, 3);
      const result = packet(3, { solve, revision: 3 });
      const current = await call("read_results", result);
      const state = await windowCall("read_model", input);
      check(current.current && current.state === state.state, "result on wrong revision");
      const readings = async (model) => {
        const basis = { ref_type: "load_case", ref_id: "tip-load" };
        const kind = "global_nodal_displacement_y";
        const query = { offset: 0, limit: 1, filter: { kinds: [kind], entities: ["b"] } };
        const values = [];
        for (const client of [windowCall, call]) {
          const page = await client("read_result_page", packet(model, { solve, revision: 3, query }));
          const array = await client("read_result_array", packet(model, { solve, revision: 3, basis, kind }));
          for (const part of [page, array]) {
            check(part.current === (model === 3) && part.identity.solve === solve &&
              part.identity.revision === 3 && part.identity.state === state.state, "misbound result reading");
          }
          const item = page.rows[0];
          check(page.total === 1 && page.rows.length === 1 && item.row.entity_ref === "b" &&
            item.row.kind === kind && item.row.value < 0, "wrong displacement page");
          check(array.entries.some(e => e.ordinal === item.ordinal && e.row.value === item.row.value),
            "displacement array lost the requested row");
          values.push(item.row.value);
        }
        check(values[0] === values[1], "different results across clients");
        return values[0];
      };
      const displacement = await readings(3);
      const back = { ...edit.arguments, values: { force_y: { value: 1, unit: "kN" } } };
      await windowCall(edit.operation, packet(3, back));
      const old = await windowCall("read_results", result);
      check(!old.current && old.state === current.state && old.revision === 3, "old solve still current");
      check(await readings(4) === displacement, "the prior displacement changed after the edit");
      const load = await call("read_solved_record", packet(4, { solve, revision: 3, record: "pull" }));
      check(!load.current && load.solve === solve && load.record.fields.force_y.entered.value.value === -1000,
        "lost the earlier load");
      report.revision = (await windowCall("read_model", input)).revision;
    }
    if (plan.edit) {
      const edit = { ...input, arguments: plan.node.example };
      const change = await call(plan.node.name, edit);
      check(change.model === 2, "edit refused");
      await afterEdit(2);
      const after = await invoke("read_model", bytes(input));
      const node = after.document.records[0];
      check(after.revision === 2 && node.id === plan.node.example.target, "missing edit");
      check(node.source.author === "assistant" && node.source.pending, "wrong author");
      await refuse(call(plan.node.name, edit), "current model revision");
      report.node = node.id;
    }
    let ending = started;
    if (plan.history) {
      const tools = await call("read_capabilities", input);
      const commands = await windowCall("read_capabilities", input);
      const service = handler => {
        const entries = Object.values(tools).filter(row => row.handler === handler);
        check(entries.length === 1 && commands[entries[0].name]?.handler === handler, "service " + handler);
        return entries[0].name;
      };
      const edit = plan.history.at(-1);
      const batch = service("batch");
      const settings = await call(batch, packet(1, { changes: plan.history.slice(0, 3) }));
      const setup = await call(batch, packet(2, { changes: plan.history.slice(3, -1) }));
      check(settings.step === 1 && setup.step === 2 && setup.model === 3, "cantilever setup");
      const before = await call("read_model", input);
      const finished = await bridge("finish", "built");
      check(finished.key.sequence === 1, "lost earlier request");
      input.request = "revise";
      ending = await bridge("begin", "");
      check(ending.sequence === 2 && ending.request === input.request, "second request");
      const first = await call(edit.operation, packet(3, edit.arguments));
      const single = await call("read_model", input);
      const changed = { ...edit.arguments, values: { force_y: { value: 2, unit: "kN" } } };
      const last = await call(edit.operation, packet(4, changed));
      const both = await call("read_model", input);
      check(first.step === 3 && last.step === 4 && last.model === 5, "change identity");
      const solve = await solveAt(call, 5);
      const result = packet(5, { solve, revision: 5 });
      check((await call("read_results", result)).current, "missing current result");
      const compare = async (action, revision, steps, original, args) => {
        const moved = await call(service(action), packet(revision, args));
        check(moved.model === revision + 1 && moved.movement.author === "assistant"
          && JSON.stringify(moved.movement.steps) === JSON.stringify(steps), "incorrect " + action);
        for (const read of [call, windowCall]) {
          const current = await read("read_model", input);
          check(current.revision === moved.model && current.state === original.state
            && JSON.stringify(current.document) === JSON.stringify(original.document), "records after " + action);
        }
        check(!(await call("read_results", result)).current, "revived stale result");
      };
      await compare("undo", 5, [4], single);
      await compare("redo", 6, [4], both);
      await compare("undo_request", 7, [3, 4], before, { step: first.step });
      const history = await call(service("history"), input);
      check(history.steps.length === 4 && history.steps.every((row, i) =>
        row.applied === (i < 2) && row.author === "assistant" && row.scope.sequence === (i < 2 ? 1 : 2)
        && row.request === (i < 2 ? "visit" : "revise")), "lost request groups");
      report.revision = history.model;
    }
    await refuse(bridge("finish", ""), "ending reason");
    const end = await bridge("finish", "trial complete");
    check(end.reason === "trial complete", "missing ending");
    const limit = Date.now() + 4000;
    while (messages.at(-1)?.event !== "ended" && Date.now() < limit) {
      await new Promise(resolve => setTimeout(resolve, 15));
    }
    const first = messages[0], last = messages.at(-1);
    check(first?.event === "started" && first.key.sequence === started.sequence && first.key.request === "visit",
      "missing request start");
    check(last?.event === "ended" && last.reason === end.reason && last.key.sequence === ending.sequence,
      "missing request ending");
    const edits = messages.filter(m => m.event === "change" && m.change.author === "assistant");
    const count = plan.history ? plan.history.length + 1 : plan.solve || plan.edit ? 1 : 0;
    check(edits.length === count && edits.every((m, i) =>
      m.change.request === (plan.history && i >= count - 2 ? "revise" : "visit")), "wrong assistant changes");
    const views = messages.filter(m => m.event === "view").map(m => m.view);
    check(views.length === (plan.history ? 7 : plan.solve ? 3 : count), "missing or unexpected view");
    check(views.every((view, index) => view.revision === index + 2 && view.geometry.revision === view.revision),
      "view and geometry out of step");
    if (plan.history) {
      const changes = messages.filter(m => m.event === "history");
      check(changes.length === 3 && changes.every((m, i) => m.model === i + 6), "missing history events");
    }
    if (plan.solve || plan.history) {
      const revision = plan.history ? 5 : 3;
      const progress = messages.findIndex(m => m.event === "progress");
      const outcome = messages.findIndex(m => m.event === "outcome");
      check(progress >= 0 && outcome > progress && messages[progress].revision === revision && messages[outcome].revision === revision
        && messages[progress].solve === messages[outcome].report.job_id, "missing or unordered solve events");
    }
    window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(event, eventId);
    await invoke("plugin:event|unlisten", { event, eventId });
    await refuse(call("read_model", input), "Start the scripted request");
    if (plan.discard === false) {
      await invoke("native_smoke_request_close", { kind: "quit" });
      const kept = await invoke("read_model", bytes(input));
      check(kept.revision === 2 && kept.document.records[0].id === report.node, "discarded despite cancel");
    }
    if (plan.observeNetwork) {
      report.closingRevision = await displayedRevision(views.at(-1).revision);
      await new Promise(resolve => setTimeout(resolve, 3100));
    }
    report.completed = true;
  } catch (error) {
    report.error = String(error);
  }
  await invoke("native_smoke_finish", { report, hold: plan.ending === "kill" || !!plan.action });
  if (plan.action) await invoke("native_smoke_request_close", { kind: plan.action });
}

/** Prepare the isolated application and the same sequence of native calls for both observers. */
export function prepareTrial(binary, base, label, plan, probe) {
  const appRoot = join(base, "Trial.app/Contents");
  const app = join(appRoot, "MacOS", label);
  const home = join(base, "home"), tmpdir = join(home, "tmp");
  mkdirSync(tmpdir, { recursive: true });
  mkdirSync(dirname(app), { recursive: true });
  mkdirSync(join(appRoot, "Resources"));
  const notices = "THIRD_PARTY_NOTICES.md";
  cpSync(join(dirname(binary), notices), join(appRoot, "Resources", notices));
  cpSync(binary, app);
  chmodSync(app, 0o755);
  const driver = join(home, "read.js"), reportPath = join(home, "response.json");
  const install = "(fetch) => { let sequence = 0; return " + callTool.toString() + "; }";
  const run = "(" + observe.toString() + ")(" + install + ", " + (probe?.toString() ?? "undefined") + ");";
  writeFileSync(driver, run);
  return { app, home, tmpdir, driver, plan, reportPath };
}
