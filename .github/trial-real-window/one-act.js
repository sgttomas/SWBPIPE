// Trial only, not for merge. The smallest driver for the earlier version's native-smoke build: the app evaluates
// this file in its own webview once the page has loaded (SWBPIPE_NATIVE_SMOKE_DRIVER; apps/desktop/src-tauri/src/
// native_smoke.rs, `install`), as it does apps/desktop/native-smoke/driver.js. It makes one act in the window, a
// native menu command sent through the dispatch a menu click uses (`native_smoke_menu`), and reads one thing back
// from what the window shows (the "Solve proof" status pill, its label and its value). It then holds the window open
// for the workflow's screenshot and calls native_smoke_finish, which writes the report and exits the app.
(() => {
  const ipc = window.__TAURI_INTERNALS__;
  const call = (command, args) => ipc.invoke(command, args ?? {});
  const log = (line) => call("native_smoke_log", { line: `TRIAL ${line}` }).catch(() => {});
  const HOLD_MS = 20000;
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const byTestId = (id) => document.querySelector(`[data-testid="${CSS.escape(id)}"]`);
  const text = (element) => element?.textContent?.replace(/\s+/g, " ").trim() ?? null;
  async function waitFor(label, probe, timeoutMs) {
    const started = Date.now();
    for (;;) {
      const value = probe();
      if (value) return value;
      if (Date.now() - started > timeoutMs) throw new Error(`timed out after ${timeoutMs} ms waiting for ${label}`);
      await sleep(100);
    }
  }

  (async () => {
    const report = { ok: false, user_agent: navigator.userAgent, location: String(window.location), steps: [] };
    try {
      const plan = await call("native_smoke_plan");
      report.nonce = plan.nonce;
      await waitFor("the window's shell and the bundled demo in the tree", () =>
        byTestId("desktop-preview-shell") && byTestId(`tree-row-project-${encodeURIComponent(plan.project_id)}`), 120000);
      report.window = await call("native_smoke_show_window");
      report.page = { visibility: document.visibilityState, inner: [window.innerWidth, window.innerHeight], title: document.title };
      await log(`window shown: ${JSON.stringify(report.window)}; page ${JSON.stringify(report.page)}`);

      const before = text(byTestId("status-pill-solve-proof"));
      report.steps.push({ act: "menu analyze.run (Analyze > Run Mechanics Preview)", before });
      await log(`ACT menu analyze.run; solve proof pill before: ${JSON.stringify(before)}`);
      const startedAt = Date.now();
      await call("native_smoke_menu", { commandId: "analyze.run" });
      const pill = await waitFor("the Solve proof pill naming the bundled demo", () => {
        const element = byTestId("status-pill-solve-proof");
        const value = element?.querySelector("code")?.textContent ?? "";
        const summary = text(byTestId("solve-job-summary")) ?? "";
        if (/\bstate=(failed|cancelled|refused)\b/.test(summary)) throw new Error(`solve ended: ${summary}; ${text(byTestId("solve-job-error")) ?? ""}`);
        return value.includes(`project=${plan.project_id}`) ? element : null;
      }, 300000);
      const read = {
        label: text(pill.querySelector("summary strong")),
        summary: text(pill.querySelector("summary")),
        value: pill.querySelector("code")?.textContent ?? null,
        solve_job_summary: text(byTestId("solve-job-summary")),
        after_ms: Date.now() - startedAt
      };
      report.steps.push({ read });
      await log(`READ ${JSON.stringify(read)}`);
      report.ok = read.label === "Solve proof" && typeof read.value === "string" && read.value.includes(`project=${plan.project_id}`);
    } catch (error) {
      report.error = String(error?.message ?? error);
      await log(`FAILED ${report.error}`);
    }
    await log(`HOLD ${HOLD_MS} ms for the screenshot`);
    await sleep(HOLD_MS);
    await call("native_smoke_finish", { report });
  })();
})();
