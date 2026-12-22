import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

function adapter() {
  return async (invoke, plan, report, until, pause) => {
    const payload = (args, expected) => ({ id: "runner", request: "fixture", arguments: args, expected });
    const command = (name, input) => invoke(name, new TextEncoder().encode(JSON.stringify(input)));
    const revision = async () => (await command("read_model", payload({}))).revision;
    if (plan.supplied) {
      const model = await command("read_model", payload({}));
      const solve = await invoke("native_smoke_supplied");
      const identity = {solve, revision: model.revision, state: model.state};
      const args = {solve, revision: model.revision, query: {offset: 0, limit: 10}};
      const status = await command("solve_status", payload({solve}));
      const page = await command("read_result_page", payload(args));
      const table = units => command("prepare_result_table", payload({...args, units}));
      report.supplied = {identity, status, page, stored: await table("stored"), si: await table("si")};
      await pause();
    }
    if (plan.setup) {
      await command("apply_changes", payload({ changes: plan.setup }, { model: await revision() }));
      report.opened = await revision();
      await pause();
    }
    if (!plan.steps.some(step => step.solve || step.call)) return {};
    const events = [];
    let afterTool = 0;
    const event = "session-change";
    const handler = window.__TAURI_INTERNALS__.transformCallback(message => events.push(message.payload));
    await invoke("plugin:event|listen", { event, target: { kind: "WebviewWindow", label: "main" }, handler });
    return {
      async tool(call) {
        if (call.via !== "engine") throw Error("Expected an Engine call");
        const start = events.length;
        const input = structuredClone(call.arguments);
        if (input.arguments.solve === "@last") {
          const outcome = events.findLast(e => e.event === "outcome");
          if (!outcome?.current || !outcome.report?.job_id) throw Error("No current solve for this call");
          input.arguments.solve = outcome.report.job_id;
        }
        const replies = await invoke("native_smoke_tool", {calls: [[call.tool, JSON.stringify(input)]]});
        if (replies.length !== 1) throw Error("Expected exactly one Engine reply");
        const [receipt] = replies;
        if (call.tool === "solve" && receipt.result) delete receipt.result.backend_cancellation_token;
        await until(() => events.slice(start).some(e => e.event === "ended" && e.key.sequence === receipt.key.sequence),
          15000, "the Engine request to end");
        const session = events.slice(start);
        const snapshot = await command("read_model", payload({}));
        const changes = session.filter(e => e.event === "change" || e.event === "history").map(e => ({
          ...(receipt.before.state === receipt.after.state && e.change ? {change:e.change} : {}),
          event: e.event, model: e.model, author: (e.change ?? e.movement).author,
          request: (e.change ?? e.movement).request, operation: e.change?.operation, redo: e.movement?.redo,
        }));
        if (changes.length) afterTool = events.length;
        return {...receipt, started: session.find(e => e.event === "started")?.key,
          ended: session.find(e => e.event === "ended")?.key, events: changes,
          visible: {revision: snapshot.revision, state: snapshot.state}};
      },
      async before() {
        const current = await command("read_model", payload({}));
        const person = events.slice(afterTool).findLast(e =>
          (e.event === "change" && e.change.author === "person") ||
          (e.event === "history" && e.movement.author === "person"));
        return { revision: current.revision, modelState: current.state, start: events.length, laterPersonEdit: person?.model };
      },
      async solution(before) {
        const current = () => events.slice(before.start);
        await until(() => current().some(e => e.event === "outcome"), 30000, "the native solve outcome");
        const rows = current();
        const at = rows.findIndex(e => e.event === "outcome");
        const end = rows[at];
        const id = end.report.job_id;
        const status = await command("solve_status", payload({ solve: id }));
        const progress = rows.slice(0, at).filter(e => e.event === "progress" && e.solve === id);
        await pause();
        return { revision: before.revision, modelState: before.modelState, id, current: end.current,
          solved: end.revision, laterPersonEdit: before.laterPersonEdit,
          worker: end.report.resource.worker_pid, phase: end.report.state, available: end.report.result_available,
          progress: progress.map(e => ({revision: e.revision, state: e.state})),
          status: { id: status.solve, revision: status.revision, current: status.current, phase: status.report.state } };
      },
    };
  };
}

export function productDriver(directory) {
  const target = join(directory, "product-driver.js");
  const driver = readFileSync(new URL("./driver.js", import.meta.url), "utf8");
  const source = "(() => { const productSession = (" + adapter.toString() + ")();\n" + driver + "\n})();";
  writeFileSync(target, source, {flag: "wx"});
  return target;
}
