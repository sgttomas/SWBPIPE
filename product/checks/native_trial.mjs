import { chmodSync, cpSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

async function observe(probe) {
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
  const pressQuit = async (how, keep) => {
    await invoke("native_smoke_press_quit", { how, keep });
    const limit = Date.now() + 10000;
    let question;
    while (!(question = await invoke("native_smoke_question"))) {
      check(Date.now() < limit, "no question after " + how);
      await invoke("native_smoke_pause");
    }
    return { question, kept: await invoke("read_model", bytes(input)) };
  };
  const input = { id: "change", request: "visit", arguments: {}, expected: { model: 1 } };
  const bytes = (value) => new TextEncoder().encode(JSON.stringify(value));
  const windowCall = (name, value) => invoke(name, bytes(value));
  const turns = [];
  const turn = async commands => {
    const calls = commands.map(([name, args]) => [name, JSON.stringify(args)]);
    const replies = await invoke("native_smoke_tool", { calls });
    check(replies.length > 0 && replies.length <= calls.length
      && (replies.length === calls.length || replies.at(-1).refusal), "missing tool reply");
    const key = replies[0].key;
    check(key.session === "window" && key.sequence === turns.length + 1, "wrong Engine turn");
    turns.push(key);
    return replies.map((reply, i) => {
      check(reply.route === "engine" && reply.name === commands[i][0] && reply.key.request === commands[i][1].request
        && reply.key.sequence === key.sequence && reply.key.session === key.session, "wrong Engine route or request");
      if (reply.refusal) {
        check(i === replies.length - 1 && reply.before.revision === reply.after.revision
          && reply.before.state === reply.after.state, "call continued after refusal");
        throw Error(reply.refusal.reason);
      }
      return reply.result;
    });
  };
  const call = plan.engine ? async (name, args) => (await turn([[name, args]]))[0] : windowCall;
  const author = plan.engine ? "assistant" : "person";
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
      check(read.revision === revision, "wrong revision after edit");
      check(messages.some(m => m.event === "change" && m.model === revision
        && m.change.author === author && m.change.request === "visit"), "missing change at next reply");
    };
    report.title = document.title;
    if (plan.observeNetwork) report.openingRevision = await displayedRevision(1);
    if (probe) report.observation = await probe();
    const view = await invoke("read_model", bytes(input));
    check(view.revision === 1 && view.document.records.length === 0, "opening view");
    await refuse(invoke("read_model", input), "original UTF-8");
    await refuse(invoke("read_model", new Uint8Array([255])), "utf-8");
    await refuse(invoke("save_report_package", bytes(input)), "Unknown or unavailable");
    if (plan.engine) {
      const same = await call("read_model", input);
      check(view.state === same.state && same.revision === 1, "different open documents");
      await refuse(call("save_report_package", input), "unknown_tool");
      await refuse(turn([["open_model", input], [plan.node.name, { ...input, arguments: plan.node.example }]]),
        "unknown_tool");
      const refused = await windowCall("read_model", input);
      check(refused.revision === view.revision && refused.state === view.state, "refused turn changed the model");
      await refuse(turn([[plan.node.name, { ...input, arguments: plan.node.example }],
        ["read_model", { ...input, request: "other" }]]),
        "same request");
      const unchanged = await windowCall("read_model", input);
      check(unchanged.revision === view.revision && unchanged.state === view.state,
        "mixed requests changed the model");
    } else {
      await refuse(turn([["read_model", input]]), "No scripted client in this window");
    }
    const packet = (model, args = {}) => ({ ...input, arguments: args, expected: { model } });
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
        for (const client of plan.engine ? [windowCall, call] : [windowCall]) {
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
        if (plan.engine) check(values[0] === values[1], "different results across clients");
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
      check(node.source.author === author && node.source.pending === !!plan.engine, "wrong author");
      await refuse(call(plan.node.name, edit), plan.engine ? "stale" : "current model revision");
      report.node = node.id;
    }
    if (plan.history) {
      check(plan.engine, "the grouped history trial needs the installed Engine client");
      const tools = await call("read_capabilities", input);
      const commands = await windowCall("read_capabilities", input);
      const service = handler => {
        const entries = Object.values(tools).filter(row => row.handler === handler);
        check(entries.length === 1 && commands[entries[0].name]?.handler === handler, "service " + handler);
        return entries[0].name;
      };
      const edit = plan.history.at(-1);
      const batch = service("batch");
      const [settings, setup, before] = await turn([
        [batch, packet(1, { changes: plan.history.slice(0, 3) })],
        [batch, packet(2, { changes: plan.history.slice(3, -1) })],
        ["read_model", input],
      ]);
      const built = turns.at(-1);
      check(settings.step === 1 && setup.step === 2 && setup.model === 3, "cantilever setup");
      input.request = "revise";
      const changed = { ...edit.arguments, values: { force_y: { value: 2, unit: "kN" } } };
      const [first, single, last, both] = await turn([
        [edit.operation, packet(3, edit.arguments)], ["read_model", input],
        [edit.operation, packet(4, changed)], ["read_model", input],
      ]);
      const revised = turns.at(-1);
      check(revised.sequence === built.sequence + 1, "request boundary");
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
        row.applied === (i < 2) && row.author === "assistant" && row.scope.sequence === (i < 2 ? built : revised).sequence
        && row.request === (i < 2 ? "visit" : "revise")), "lost request groups");
      report.revision = history.model;
    }
    const limit = Date.now() + 4000;
    const count = plan.history ? plan.history.length + 1 : plan.solve || plan.edit ? 1 : 0;
    const expectedViews = plan.history ? 7 : plan.solve ? 3 : count;
    while ((messages.filter(m => m.event === "ended").length < turns.length
      || messages.filter(m => m.event === "view").length < expectedViews) && Date.now() < limit) {
      await new Promise(resolve => setTimeout(resolve, 15));
    }
    const events = messages.filter(m => m.event === "started" || m.event === "ended");
    check(events.length === turns.length * 2, "unexpected request events");
    for (const [i, key] of turns.entries()) {
      const pair = events.slice(2 * i, 2 * i + 2);
      check(pair[0].event === "started" && pair[1].event === "ended"
        && pair[1].reason === "Scripted window call finished"
        && pair.every(m => m.key.request === key.request && m.key.sequence === key.sequence
          && m.key.session === key.session), "missing or misbound request events");
    }
    report.engineTurns = turns.length;
    const edits = messages.filter(m => m.event === "change" && m.change.author === author);
    const expectedEdits = plan.solve && !plan.engine ? plan.solve.length + 1 : count;
    check(edits.length === expectedEdits && edits.every((m, i) =>
      m.change.request === (plan.history && i >= count - 2 ? "revise" : "visit")), "wrong changes");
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
    if (plan.running) {
      const setup = await windowCall("apply_changes", packet(1, { changes: plan.changes }));
      check(setup.model === 2 && setup.changes.length === plan.changes.length, "incomplete cantilever");
      await invoke("native_smoke_choose", { path: plan.destination });
      const saved = await windowCall("save_project", packet(2));
      check(saved.revision === 2 && !saved.replaced && await invoke("native_smoke_clear_choices") === 0,
        "expected a new project with no unsaved work");
      const start = await windowCall("solve", packet(2, { mode: "sparse_interactive" }));
      check(start.revision === 2 && start.job_id, "no job for the saved revision");
      const until = Date.now() + 10000;
      let status;
      do {
        status = await windowCall("solve_status", packet(2, { solve: start.job_id }));
        if (status.report.state === "running" && status.report.resource.worker_pid) break;
        check(Date.now() < until && ["queued", "running"].includes(status.report.state), "missed the running worker");
        await invoke("native_smoke_pause");
      } while (true);
      report.running = { job: start.job_id, status, saved: saved.file };
    }
    if (plan.discard === false) {
      report.asked = {};
      // Why: Each way is pressed twice, so an answer cannot settle the next request.
      for (const how of [...plan.ways, ...plan.ways]) {
        const { question, kept } = await pressQuit(how, true);
        check(kept.revision === 2 && kept.document.records[0].id === report.node, "discarded despite cancel");
        check(!Object.hasOwn(report.asked, how) || report.asked[how] === question, "the question changed");
        report.asked[how] = question;
      }
    }
    if (plan.observeNetwork) {
      report.closingRevision = await displayedRevision(views.at(-1).revision);
      await new Promise(resolve => setTimeout(resolve, 3100));
    }
    report.completed = true;
  } catch (error) {
    report.error = String(error);
  }
  await invoke("native_smoke_finish", { report, hold: plan.ending === "kill" || !!plan.action || !!plan.quit });
  if (plan.quit) await invoke("native_smoke_press_quit", { how: plan.quit, keep: false });
  else if (plan.action) await invoke("native_smoke_request_close", { kind: plan.action });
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
  const run = "(" + observe.toString() + ")(" + (probe?.toString() ?? "undefined") + ");";
  writeFileSync(driver, run);
  return { app, home, tmpdir, driver, plan, reportPath };
}
