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
    if (!plan.steps.some(step => step.solve || step.call || step.starts)) return {};
    const events = [];
    let afterTool = 0;
    let held;
    const running = new Map();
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
      async started(step, before) {
        const progress = () => events.slice(before.start).find(e => e.event === "progress");
        await until(progress, 15000, "the solve to start");
        const {solve:job, revision} = progress();
        if (!Number.isSafeInteger(revision) || revision < 1 || revision !== before.revision) {
          throw Error("Solve progress disagrees with the revision before the click");
        }
        running.set(step, job);
        return {job, revision};
      },
      async ended(step) {
        const job = running.get(step);
        const outcome = () => events.find(e => e.event === "outcome" && e.report.job_id === job);
        await until(outcome, 60000, "the running solve to end");
        await pause();
        const {current, report:{state, result_available:available}} = outcome();
        return {job, state, available, current};
      },
      async hold(step) {
        held = {...await this.before(), step};
        await invoke("native_smoke_delivery", {action:"hold"});
      },
      async pending() {
        const deadline = Date.now() + 30000;
        while (!(held.job = await invoke("native_smoke_delivery", {action:"pending"}))) {
          if (Date.now() > deadline) throw Error("No real outcome waiting for delivery");
          await pause();
        }
        const {job, revision, modelState} = held;
        await until(() => events.slice(held.start).some(e => e.event === "progress" && e.solve === job),
          15000, "the held job to start");
        return {job, revision, modelState};
      },
      async solution(before, delayed) {
        if (delayed) {
          if (!held?.job || held.step !== delayed.start) throw Error("Wrong held solve");
          before = held;
          held = undefined;
          await until(() => events.slice(before.start).some(e => e.event === "view" && e.view.revision > before.revision),
            15000, "the edited model view");
          if (events.slice(before.start).some(e => e.event === "outcome")) throw Error("Early solve delivery");
          await invoke("native_smoke_delivery", {action:"release", job:before.job});
        }
        const current = () => events.slice(before.start);
        await until(() => current().some(e => e.event === "outcome"), 30000, "the native solve outcome");
        const rows = current();
        const at = rows.findIndex(e => e.event === "outcome");
        const end = rows[at];
        const id = end.report.job_id;
        const status = await command("solve_status", payload({ solve: id }));
        const progress = rows.slice(0, at).filter(e => e.event === "progress" && e.solve === id);
        let delivery;
        if (delayed) {
          const {target, field} = delayed;
          const edit = rows.findIndex(e => e.event === "change" && e.change.target === target);
          const view = rows.findIndex(e => e.event === "view");
          const change = rows[edit].change;
          const old = await command("read_solved_record", payload({solve:id, revision:before.revision, record:target}));
          const current = rows[view].view.document.records.find(row => row.id === target);
          delivery = {start:before.step, job:before.job, order:[rows.indexOf(progress[0]), edit, view, at],
            target:change.target, author:change.author, model:rows[edit].model, field,
            revision:rows[view].view.revision, state:rows[view].view.state, kind:current.kind,
            entered:change.entries[field].value, visible:current.fields[field].entered.value,
            source:{solve:old.solve, revision:old.revision, state:old.state, current:old.current,
              target:old.record.id, value:old.record.fields[field].entered.value}};
        }
        await pause();
        return { revision: before.revision, modelState: before.modelState, id, current: end.current,
          ...(delivery && {delivery}), solved: end.revision, laterPersonEdit: before.laterPersonEdit,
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
