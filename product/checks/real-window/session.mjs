import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { callTool } from "./client.mjs";

function adapter(client) {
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
        const request = call.arguments.request;
        const start = events.length;
        const bridge = (name, input) => invoke("native_smoke_assistant", { session: "trial", request, name, input });
        const key = await bridge("begin", "");
        const send = client(async (url, options) => {
          const { jsonrpc, id, method, params } = JSON.parse(options.body);
          if (method !== "tools/call" || url.hostname !== "127.0.0.1" || options.method !== "POST"
              || options.headers.authorization !== "Bearer " + plan.nonce) throw Error("Wrong scripted request");
          const result = await bridge(params.name, JSON.stringify(params.arguments));
          return Response.json({ jsonrpc, id, result });
        });
        let reason = "failed";
        try {
          const result = await send({ url: "http://127.0.0.1", secret: plan.nonce, name: call.tool, args: call.arguments });
          const changeForRequest = () => events.slice(start).find(e => e.event === "change" && e.change.request === request);
          await until(changeForRequest, 15000, "the scripted change");
          const change = changeForRequest();
          afterTool = events.indexOf(change) + 1;
          reason = "completed";
          return { route: "interim", name: change.change.operation, request: key.request, model: result.model,
            changed: change.model, author: change.change.author, recorded: change.change.request };
        } finally {
          await bridge("finish", reason);
        }
      },
      async before() {
        const current = await command("read_model", payload({}));
        const person = events.slice(afterTool).findLast(e => e.event === "change" && e.change.author === "person");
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
  const client = "(fetch) => { let sequence = 0; return " + callTool.toString() + "; }";
  const source = "(() => { const productSession = (" + adapter.toString() + ")(" + client + ");\n" + driver + "\n})();";
  writeFileSync(target, source, {flag: "wx"});
  return target;
}
