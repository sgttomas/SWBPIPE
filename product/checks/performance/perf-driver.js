(() => {
  const ipc = window.__TAURI_INTERNALS__;
  const call = (command, args) => ipc.invoke(command, args ?? {});
  const log = (line) => call("native_smoke_log", { line: String(line) }).catch(() => {});
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const now = () => performance.now();
  const paint = () => new Promise(resolve => requestAnimationFrame(resolve));
  const read = (command, args = {}, expected) => call(command, new TextEncoder().encode(JSON.stringify({
    id: "rack", request: "performance", arguments: args, expected,
  })));
  const report = {};
  let observer;
  const canvas = () => document.querySelector('canvas[aria-label="Pipe geometry"]');
  const visible = e => e && e.getClientRects().length && e.checkVisibility({checkOpacity:true, checkVisibilityCSS:true});
  const button = label => [...document.querySelectorAll("button")].find(e => !e.disabled && visible(e) &&
    (e.getAttribute("aria-label") || e.innerText.trim()) === label);
  const select = label => document.querySelector('select[aria-label="' + label + '"]');
  const value = label => [...document.querySelectorAll("output")].find(e =>
    document.getElementById(e.getAttribute("aria-labelledby"))?.textContent === label)?.textContent;

  async function waitFor(label, probe, timeoutMs = 30000) {
    const started = Date.now();
    for (;;) {
      const answer = probe();
      if (answer) return answer;
      if (Date.now() - started > timeoutMs) {
        throw Error("Timed out waiting for " + label + " " +
          [...document.querySelectorAll('[role="alert"],.notice')].map(e => e.innerText).join(" "));
      }
      await call("native_smoke_pause");
    }
  }

  async function click(label) {
    (await waitFor(label, () => button(label))).click();
  }

  function choose(label, wanted) {
    const picker = select(label);
    if (![...picker.options].some(option => option.value === wanted)) throw Error("Missing " + wanted);
    picker.value = wanted;
    picker.dispatchEvent(new Event("change", {bubbles: true}));
  }

  function drawingChoice() {
    const heading = document.querySelector(".drawing-key > strong");
    return {basis:select("Drawing case")?.value, colour:select("Colour by")?.value,
      key:visible(heading) ? heading.innerText.trim() : null};
  }

  async function turn() {
    const surface = canvas();
    const {left, top, width, height} = surface.getBoundingClientRect();
    const series = turnSeries();
    await log("rack-capture-start");
    await sleep(4000);
    const y = Math.round(top + height / 2);
    let x = Math.round(left + width / 4);
    const send = (type, buttons) => surface.dispatchEvent(new PointerEvent(type, {
      bubbles:true, pointerId:42, pointerType:"mouse", isPrimary:true, button:0, buttons, clientX:x, clientY:y,
    }));
    // Why: WebKit cannot capture synthetic pointers. All moves and the release go directly to this canvas.
    surface.setPointerCapture = surface.releasePointerCapture = () => {};
    observer.turning(series);
    try {
      const inputStartMs = report.origin + now();
      send("pointerdown", 1);
      const start = now();
      while (series.frames.length < 121) {
        await paint();
        if (series.frames.length >= 121) break;
        if (now() - start > 60000 || document.hidden) throw Error("Turning view stalled or hidden");
        x += Math.max(1, Math.round(height / 250));
        series.move(x, y, now());
        send("pointermove", 1);
      }
      const choice = drawingChoice();
      if (surface !== canvas() || !observer.result(report.display.before) ||
          select("Drawing solve")?.value !== report.display.job || choice.basis !== report.display.basis ||
          choice.colour !== report.display.colour || choice.key !== report.display.key) {
        throw Error("Lost drawing during turn");
      }
      const frames = series.frames;
      const region = {left,top,width,height,innerWidth,innerHeight,inputStartMs,
        startMs:report.origin + frames[0].at,endMs:report.origin + frames.at(-1).at};
      report.turn = {region, frames};
      await log("rack-capture-end " + JSON.stringify(region));
    } finally {
      observer.turning(null);
      send("pointerup", 0);
      delete surface.setPointerCapture;
      delete surface.releasePointerCapture;
    }
  }

  async function run() {
    const plan = await call("native_smoke_plan");
    const {nonce, head, launch, rack} = plan;
    Object.assign(report, {nonce, head, launch, completed:false, request:rack.cases,
      cases:rack.cases.map(({id}) => ({id, outcome:"not observed"})),
      origin: Date.now() - now()});
    await waitFor("ready page", () => document.body?.dataset.ready === "true");
    report.size = [window.innerWidth, window.innerHeight];
    const events = [];
    const handler = ipc.transformCallback(message => {
      const event = message.payload;
      if (["outcome","progress"].includes(event.event)) events.push(event);
    });
    await call("plugin:event|listen", {event:"session-change", target:{kind:"WebviewWindow", label:"main"}, handler});
    const blank = await read("read_model");
    if (blank.revision !== 1 || blank.document.records.length) throw Error("Expected a blank session");
    await click("Panels");
    await click("Model file");
    await call("native_smoke_choose", {path:plan.file});
    const opening = now();
    await click("Open model");
    await waitFor("opened file", () => value("File action") === "Opened revision 2");
    report.openMs = now() - opening;
    const model = await read("read_model");
    await waitFor("rack drawing", () => value("Drawing revision") === "2" && canvas());
    await click("Panels");
    await click("Results");
    await waitFor("empty results", () => document.querySelector("aside")?.innerText.includes("Run Solve"));
    report.open = {revision:model.revision, state:model.state, nodes:model.geometry.points.length,
      previous:events.length, cached:!!(select("Result solve") || button("Show results on model")),
      queued:await call("native_smoke_clear_choices")};
    verifyOpen(rack, report.open);
    if (plan.turn) await click("Fit");
    const solve = await waitFor("enabled solve", () => button("Solve"));
    const watch = canvas();
    observer = observeDrawing(watch);
    report.settings = observer.settings();
    if (!report.settings.grid || !report.settings.labels) throw Error("Grid and Labels must be on");
    if (events.length) throw Error("Solve started before the request");
    const outcome = async () => {
      const end = await waitFor("native outcome", () => events.find(e => e.event === "outcome") ||
        (document.querySelector(".notice [role=alert]") && {error:document.querySelector(".notice").innerText}), 240000);
      report.outcome = end;
      if (!end.current || end.revision !== 2 || end.report.state !== "completed" ||
          !end.report.result_available || typeof end.report.job_id !== "string" || !end.report.job_id.trim() ||
          !events.some(e => e.event === "progress" && e.revision === 2 && e.solve === end.report.job_id)) {
        report.jobFailure = end.report?.state ?? end.error ?? "no fresh job";
        throw Error("The requested solve did not publish all results");
      }
      return end.report.job_id;
    };
    const shown = async job => {
      const before = observer.sequence();
      await revealResults(click, () => document.querySelector('aside[aria-label="Results"]'));
      const ready = () => {
        const drawn = observer.result(before);
        const choice = drawingChoice();
        report.pending = {drawn, before, choice, attached:watch === canvas(), job, drawing:select("Drawing solve")?.value,
          table:select("Result solve")?.value, drawingStatus:value("Drawing results"), tableStatus:value("Table status"),
          scale:visible(document.querySelector(".drawing-key .colour-scale")), row:visible(document.querySelector(".results-grid tbody tr")),
          peak:value("Colour peak at"), bases:[...(select("Drawing case")?.options ?? [])].map(o => o.value),
          legend:document.querySelector(".view-legend")?.innerText.slice(0,650),
          figure:document.querySelector(".figure-note")?.innerText};
        const problem = document.querySelector(".view-legend [role=alert], .result-detail [role=alert]");
        if (problem) throw Error(problem.innerText);
        return watch === canvas() && drawn?.revision === 2 && drawn.sequence > before &&
          select("Drawing solve")?.value === job && select("Result solve")?.value === job &&
          value("Drawing results") === "Current revision" && value("Table status") === "Current revision" &&
          visible(document.querySelector(".drawing-key .colour-scale")) &&
          visible(document.querySelector(".results-grid tbody tr")) && value("Colour peak at") &&
          selectedDrawing(rack, choice) && rack.cases.every(c => report.pending.bases.includes("load_case:" + c.id));
      };
      await waitFor("both result displays", ready);
      const {drawn, choice} = report.pending;
      report.displayEnd = await finishDisplay(plan, paint);
      if (!ready() || report.pending.choice.basis !== choice.basis || report.pending.choice.colour !== choice.colour) {
        throw Error("Lost fresh drawing or table during paint");
      }
      delete report.pending;
      report.display = {drawn, before, job, ...choice,
        table:[...document.querySelectorAll(".results-grid tbody tr")].map(row => [...row.cells].map(e => e.textContent))};
    };
    report.time = await measureSolve(now, () => solve.click(), outcome, shown);
    if (!plan.turn) await log("rack-sampled");
    const solveId = report.outcome.report.job_id;
    const status = await read("solve_status", {solve:solveId});
    if (!status.current || status.solve !== solveId || status.revision !== 2 ||
        status.report.job_id !== solveId || status.report.revision !== 2 || status.report.state !== "completed") {
      throw Error("Stale solve");
    }
    if (plan.turn) {
      await turn();
      await log("rack-sampled");
    }
    // Why: Inspect history after the timed work. Reading it must not delay the displays or the turn.
    report.history = await read("read_project_history", {}, {model:2});
    const identity = {solve:solveId, revision:2, state:rack.state};
    const command = async (name, args) => {
      const data = await read(name, {solve:solveId, revision:2, ...args});
      if (!data.current || Object.entries(identity).some(([key,v]) => data.identity?.[key] !== v)) {
        throw Error("Different solve or state on " + name);
      }
      return data;
    };
    for (const result of report.cases) {
      const basis = {ref_type:"load_case", ref_id:result.id};
      const scalar = async kind => {
        const {entries} = await command("read_view_array", {basis, kind});
        if (entries.length !== 1 || entries[0].row.basis_ref.ref_id !== result.id) throw Error("Missing " + kind);
        return entries[0].row.value;
      };
      try {
        result.converged = await scalar("nonlinear_support_active_set_converged_flag");
        result.iterations = await scalar("nonlinear_support_active_set_iteration_count");
        result.outcome = result.converged === 1 ? "converged" : "not converged";
      } catch (error) {
        result.error = String(error?.message ?? error);
      }
    }
    if (report.cases.some(c => c.outcome !== "converged")) throw Error("Incomplete rack cases");
    const table = (offset, limit, filter = {}, units = "stored") =>
      command("prepare_result_table", {query:{offset,limit,filter}, units});
    const first = await table(0, 8);
    if (JSON.stringify(first.rows.map(row => row.cells)) !== JSON.stringify(report.display.table)) {
      throw Error("The displayed table does not match the fresh native table");
    }
    report.total = first.total;
    const globalKind = "curved_bend_macro_element_review";
    const filter = {case:"unstated", kinds:[globalKind]};
    const bends = await table(0, 1000, filter);
    report.bends = bends.rows.map(({ordinal, cells, value}) => ({
      ordinal, component:cells[1], basis:cells[2], member:cells[3], kind:cells[9], unit:cells[7], value,
    }));

    async function show(kind, choice, needed, basisName) {
      report.inspecting = {kind, choice, basisName};
      const selection = basisName === "Model input" ? "model:" + kind : kind;
      const caseOnly = rack.kinds.find(d => d.kind === kind).place === "case";
      async function change(label, target) {
        const picker = select(label);
        if (!visible(picker) || picker.disabled) throw Error("No enabled " + label + " for " + kind);
        if (picker.value === target) return;
        // Why: Two consecutive case facts change the legend but both require the same uncoloured view.
        const clear = caseOnly && observer.result(report.display.before, true);
        const before = clear ? report.display.before : observer.sequence();
        choose(label, target);
        await paint();
        await waitFor(label + " " + target, () => {
          const problem = document.querySelector(".view-legend [role=alert]");
          if (problem) throw Error(problem.innerText);
          return select(label)?.value === target && select("Drawing solve")?.value === solveId &&
            value("Drawing results") === "Current revision" && observer.result(before, caseOnly) &&
            document.querySelector(".drawing-key")?.dataset.kind === kind;
        });
      }
      await chooseDrawing(selection, choice, needed, select, change, paint);
      const key = document.querySelector(".drawing-key");
      if (!visible(key) || select("Colour by")?.value !== selection || select("Drawing solve")?.value !== solveId ||
          value("Drawing results") !== "Current revision" ||
          (basisName !== "Model input" && select("Drawing case")?.value !== basisName)) {
        throw Error("Missing current key for " + kind);
      }
      const summary = [...key.querySelectorAll("summary")].find(e => e.innerText.trim() === "Case sources");
      if (summary && !summary.parentElement.open) {
        summary.click();
        await paint();
      }
      const {id, ordinal, place, kind:actual} = key.dataset;
      const [physical,sign] = [...key.querySelectorAll(".value-basis")].filter(visible).map(e => e.textContent);
      const drawn = observer.result(report.display.before, caseOnly);
      const reading = {id, ordinal, place, kind:actual, physical, sign, drawn, solve:solveId, case:select("Drawing case").value,
        selection:select("Colour by").value,
        heading:key.querySelector("strong")?.innerText.trim(), key:key.innerText,
        scale:!!key.querySelector(".colour-scale"), value:value("Drawing value"),
        entity:value("Drawing entity"), location:value("Drawing location"),
        member:value("Drawing member"), state:value("Drawing state")};
      report.inspecting.reading = reading;
      return reading;
    }

    const expected = rack.cases.map((item,i) => ({id:item.id,...workload(rack, item, report.cases[i].iterations)}));
    report.expected = expected;
    const view = await read("read_solved_view", {solve:solveId, revision:2});
    if (!view.current || Object.entries(identity).some(([key,v]) => view[key] !== v)) throw Error("Stale solved view");
    report.quantities = view.quantities;
    verifyInventory(rack, expected, report.quantities);
    if (plan.audit) {
      const definition = rack.kinds.find(d => d.kind === globalKind);
      const raw = await command("read_result_page", {query:{offset:0,limit:1000,filter}});
      const entries = modelReadings(definition, rack.bends, raw, bends);
      const ordinals = new Uint8Array(first.total);
      function mark(ordinal) {
        if (!Number.isInteger(ordinal) || ordinals[ordinal] !== 0) throw Error("Unexpected result ordinal " + ordinal);
        ordinals[ordinal] = 1;
      }
      for (const entry of entries) mark(entry.ordinal);
      for (const [i,item] of rack.cases.entries()) {
        await log("rack-audit " + item.id);
        const basis = {ref_type:"load_case", ref_id:item.id};
        const array = kind => command("read_view_array", {basis, kind});
        const basisName = "load_case:" + item.id;
        if (select("Drawing case").value !== basisName) {
          choose("Drawing case", basisName);
          await waitFor(basisName, () => select("Drawing case")?.value === basisName &&
            value("Drawing results") === "Current revision");
        }
        const result = report.cases[i];
        const draw = (d, label, sources) => inspectDrawing(d, label, sources, rack.supports, show);
        result.modelInput = await draw(definition, "Model input", entries);
        await auditCase(result, expected[i], rack.kinds, array, table, basisName, draw, mark);
        verifyCase(item, expected[i], result);
      }
      if (ordinals.includes(0)) throw Error("A published result was not compared");
    }
    delete report.inspecting;
    report.completed = true;
  }

  run().catch(error => {
    report.error = String(error?.message ?? error);
    report.problem = document.querySelector(".notice")?.innerText;
  }).finally(() => {
    observer?.close();
    return call("native_smoke_finish", {report});
  });
})();
