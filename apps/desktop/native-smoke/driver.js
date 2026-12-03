// Native smoke driver for the desktop walking skeleton. `run.mjs` launches the
// `native-smoke` build of the app, which evaluates this script in the real
// macOS webview once the page has loaded (`src-tauri/src/native_smoke.rs`).
//
// It works the app as a person would: native menu commands go through the same
// dispatch a menu click uses, buttons are clicked, and every observation is read
// from what the window shows. The only substitution is the model-document,
// handoff and report-package choosers (open and save): the driver names the file
// it returns. It records what it saw; `run.mjs` judges. What the smoke's build
// binding guards against, and what it does not: the header of `run.mjs`.
(() => {
  const ipc = window.__TAURI_INTERNALS__;
  const call = (command, args) => ipc.invoke(command, args ?? {});
  // Every log request is kept until it has settled, whoever started it and whether or not it was
  // awaited: the launch's epilogue awaits them all (`settleLogs`) before it names the starved waits
  // and before native_smoke_finish, which exits the app once the report is written, so that no line
  // still in flight is lost. A request that itself rejects stays swallowed, as before.
  const pendingLogs = new Set();
  const log = (line) => {
    const sent = call("native_smoke_log", { line: String(line) }).catch(() => {});
    pendingLogs.add(sent);
    sent.then(() => pendingLogs.delete(sent));
    return sent;
  };
  async function settleLogs() {
    while (pendingLogs.size > 0) await Promise.allSettled([...pendingLogs]);
  }
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const byTestId = (id) => document.querySelector(`[data-testid="${CSS.escape(id)}"]`);
  const text = (id) => byTestId(id)?.textContent?.trim() ?? null;

  // A probe that throws ends the wait at once with its own error: a failure the
  // window names is reported as itself, not as a timeout.
  //
  // Each wait counts its polls and the largest wall-clock gap between two of them (`lastWait`,
  // for a step that prints its waits). The page sleeps 100 ms between polls, so a gap far above
  // that is time the page was not run at all: on 1 December a hidden app starved by a loaded
  // host left the export's 30 s wait unpolled for over a minute, and it gave up at 95 s with
  // nothing to show why. The budget stays wall-clock: a starved page is reported, not hidden.
  // A wait that gives up prints its polls, its largest gap, the page's visibility and, when the
  // caller says how to read it (`stated`), the state of what it waited on; its error is unchanged.
  // A call marked `watch` is one whose give-up the step catches and goes on from, and can still
  // succeed (it only watches for a passing state): its line begins "watch ended:" in place of
  // "wait gave up:", with the same facts. What it throws, and when, is the same.
  // Every wait of this launch whose largest gap exceeded 5 s, however it ended, is kept
  // (`starvedWaits`) and named in one line at the end of the launch (`reportStarvedWaits`): a
  // fact about the page, not a verdict and not a check.
  let lastWait = { label: null, polls: 0, largest_gap_ms: 0 };
  const STARVED_GAP_MS = 5000;
  const starvedWaits = [];
  const pollsText = (wait) => `${wait.polls} polls, largest gap between two ${wait.largest_gap_ms} ms`;
  const visibility = () => document.visibilityState ?? "unknown";
  async function waitFor(label, probe, timeoutMs = 120000, { stated = null, watch = false } = {}) {
    const started = Date.now();
    const wait = { label, polls: 0, largest_gap_ms: 0, largest_gap_ended_at: null };
    lastWait = wait;
    let previous = null;
    try {
      for (;;) {
        const at = Date.now();
        if (previous !== null && at - previous > wait.largest_gap_ms) { wait.largest_gap_ms = at - previous; wait.largest_gap_ended_at = at; }
        previous = at;
        wait.polls += 1;
        const value = probe();
        if (value) return value;
        if (Date.now() - started > timeoutMs) {
          let state = "";
          if (stated) { try { state = `; stated: ${stated()}`; } catch (error) { state = `; stated: unreadable (${error?.message ?? error})`; } }
          void log(`${watch ? "watch ended" : "wait gave up"}: ${label}: after ${timeoutMs} ms; ${pollsText(wait)}; visibility ${visibility()}${state}`);
          throw new Error(`timed out after ${timeoutMs} ms waiting for ${label}`);
        }
        await sleep(100);
      }
    } finally {
      if (wait.largest_gap_ms > STARVED_GAP_MS) starvedWaits.push({ label, largest_gap_ms: wait.largest_gap_ms, ended_at: wait.largest_gap_ended_at });
    }
  }
  // The UTC time of day, to the second, of a time in the page's own clock (milliseconds since the
  // epoch), without the Date constructor: "00:45:24Z".
  const utcSecond = (ms) => {
    const second = Math.floor(ms / 1000) % 86400, two = (n) => String(n).padStart(2, "0");
    return `${two(Math.floor(second / 3600))}:${two(Math.floor(second / 60) % 60)}:${two(second % 60)}Z`;
  };
  // One line naming each wait (a watch included) whose largest gap exceeded 5 s, with the gap and
  // the time it ended, so that it can be placed against process readings; nothing when none did.
  async function reportStarvedWaits() {
    if (starvedWaits.length === 0) return;
    await log(`waits with a gap above 5 s: ${starvedWaits.map((wait) => `${wait.label} ${wait.largest_gap_ms} ms, ended ${utcSecond(wait.ended_at)}`).join("; ")}`);
  }
  const menu = (commandId) => call("native_smoke_menu", { commandId });
  function click(id) {
    const element = byTestId(id);
    if (!element) throw new Error(`no element ${id}`);
    if (element.disabled) throw new Error(`${id} is disabled`);
    element.click();
  }
  function fill(id, value) {
    const element = byTestId(id);
    if (!element) throw new Error(`no element ${id}`);
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(element, value);
    element.dispatchEvent(new Event("input", { bubbles: true }));
  }
  const treeRow = (projectId) => byTestId(`tree-row-project-${encodeURIComponent(projectId)}`);
  const message = () => text("local-project-message") ?? "";
  // DEL-07-07: a window that can no longer write ends a wait at once and says so. After the page's IPC fell back, every
  // raw-body command is refused INGRESS-RAW-BODY-REQUIRED (a solve's start PREVIEW-SOLVE-RAW-BODY-REQUIRED); the band
  // says it with that code in a code field, the statement's or a notice's, whatever command met it first (an autosave
  // included). PR 689 round one's S4: only the code fields are read, every notice's included (a coded notice of an earlier
  // write may come first), never the message's text, which can hold a name the person chose. Null while the window can
  // write.
  const RAW_BODY_CODES = ["INGRESS-RAW-BODY-REQUIRED", "PREVIEW-SOLVE-RAW-BODY-REQUIRED"];
  const codeFields = () => ["project-outcome-band-code", "project-notice-band-code"]
    .flatMap((id) => [...document.querySelectorAll(`[data-testid="${CSS.escape(id)}"]`)].map((element) => element.textContent?.trim() ?? ""));
  const windowCannotWrite = (now = message()) => {
    const code = codeFields().find((field) => RAW_BODY_CODES.includes(field));
    return code ? `the window can no longer write (${code}): ${text("project-notice-band-message") ?? now}` : null;
  };
  const failIfCannotWrite = (now) => { const cannot = windowCannotWrite(now); if (cannot) throw Object.assign(new Error(cannot), { hard: true }); };
  // Choosing the page that is already open closes it (View menu), so the command
  // is sent only when the section is not shown; then the wait is for it to show.
  // Sending it regardless raced: right after a second choice of an open page the
  // wait passed only if its first sample ran before the close was drawn, and
  // otherwise timed out.
  const sectionShown = (section) => {
    const element = byTestId(`workspace-section-${section}`);
    return Boolean(element && element.offsetParent !== null);
  };
  // A click the driver just made can have navigated already without being drawn: React
  // renders a click's update in a microtask, after the driver's own synchronous code. A
  // sample taken before that render sees the old page and would send a toggle that closes
  // the new one. So every show first yields one task, which lets that render land, and only
  // then samples. This is a yield, not a timed wait.
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
  async function showSection(section) {
    await settle();
    if (sectionShown(section)) {
      await log(`show section ${section} (already shown)`);
      return;
    }
    await log(`show section ${section}`);
    await menu(`view.section.${section}`);
    await waitFor(`section ${section}`, () => sectionShown(section));
  }

  // File > Open Model Document…, answering the chooser with `path`.
  async function openModelDocument(path) {
    const name = path.split("/").pop();
    const before = message();
    await call("native_smoke_choose", { path });
    await menu("file.open-model");
    const shown = await waitFor(`open ${name}`, () => {
      const now = message();
      return now !== before && (now.includes(`Opened model document ${name} `) || now.includes(`refused (${name})`)) ? now : null;
    });
    await log(`open ${name}: ${shown}`);
    return shown;
  }

  // W-6a. File > Save Model Document…, answering the save chooser with `path`.
  // The dialog's own intent control is recorded as shown, then chosen. A save
  // refused only because the session's model hash is still being computed is
  // asked again; the queued chooser path is consumed only by a save that
  // reaches the chooser.
  async function saveModelDocument(path, label) {
    await call("native_smoke_choose", { path });
    for (let attempt = 0; ; attempt += 1) {
      const before = message();
      await menu("file.save-model-document");
      await waitFor(`${label}: save dialog`, () => byTestId("model-document-save-dialog"));
      const dialog = {
        label,
        intent_label: byTestId("model-document-save-intent")?.closest("label")?.textContent?.trim() ?? null,
        intent_checked_initially: byTestId("model-document-save-intent")?.checked === true,
        confirm_disabled_before_intent: byTestId("model-document-save-confirm")?.disabled === true,
        cancel_focused: document.activeElement === byTestId("model-document-save-cancel")
      };
      click("model-document-save-intent");
      await waitFor(`${label}: confirm enabled`, () => byTestId("model-document-save-confirm")?.disabled === false);
      click("model-document-save-confirm");
      const pendingAgain = () => attempt > 0 && message() === before && before.includes("MODEL-DOC-SAVE-HASH-PENDING");
      let shown;
      try {
        shown = await waitFor(`${label}: saved`, () => {
          const now = message();
          // PR 689's final repair, item 5: the model document's refusal is the native sentence, so the fault is read from
          // the code fields, as the other waits read it, and ends the wait at once.
          failIfCannotWrite(now);
          return now !== before && (now.startsWith("Saved model document ") || now.startsWith("Save model document")) ? now : null;
        }, attempt === 0 ? 120000 : 10000);
      } catch (error) {
        // A repeated refusal leaves the same status line in place; the fault, met on a retry, ends it.
        if (!error?.hard && pendingAgain() && attempt < 20) continue;
        throw error;
      }
      await log(`${label}: ${shown}`);
      if (shown.includes("MODEL-DOC-SAVE-HASH-PENDING") && attempt < 20) { await sleep(500); continue; }
      if (!shown.startsWith("Saved model document ")) throw new Error(`${label}: ${shown}`);
      return { ...dialog, message: shown };
    }
  }

  // C1 native custody (C2ResultGate.tsx): for a native result, a panel that reads the full result
  // rows sits behind a gate. Since 5629867e5 a gate on a shown page reads the full copy by itself
  // ("Reading the full result for …" until it lands); a gate that offers its read on request is
  // opened by the driver as a person would, by clicking its "Load for …" button, before it waits
  // for the panel. A gate that refused or failed ends the wait at once with its own text. Only the
  // gate for `feature` in this section is touched: other pages hold gates of their own, and one
  // page can hold several.
  function c2Gate(section, feature) {
    const root = byTestId(`workspace-section-${section}`);
    const all = (id) => [...(root?.querySelectorAll(`[data-testid="${CSS.escape(id)}"]`) ?? [])];
    const said = (element) => element?.textContent?.trim() ?? "";
    return {
      root,
      load: all("c2-result-load").find((button) => said(button) === `Load for ${feature}`) ?? null,
      // The gate's own wording (C2ResultGate.tsx; fullResultRefusalWords in nativeResult.ts).
      stopped: all("c2-result-refused").find((element) => {
        const text = said(element);
        return text.includes(`too large for ${feature}:`) || text.includes(`too large for ${feature}.`);
      })
        ?? all("c2-result-failed").find((element) => said(element).startsWith(`${feature} could not read`) || said(element).startsWith(`${feature} has no route`))
        ?? null,
      reading: all("c2-result-loading").some((element) => said(element).includes(`for ${feature}`)),
      offered: Boolean(all("c2-result-explicit").find((element) => said(element).includes(`for ${feature} are read on request`)))
    };
  }
  async function openC2Gate(section, feature, panelId, timeoutMs = 120000) {
    await showSection(section);
    const first = c2Gate(section, feature);
    let loadedOnRequest = false;
    if (first.load) {
      if (first.load.disabled) throw new Error(`Load for ${feature} is disabled`);
      await log(`${section}: Load for ${feature}`);
      first.load.click();
      loadedOnRequest = true;
    }
    await waitFor(`${feature}: ${panelId} in the ${section} section`, () => {
      const gate = c2Gate(section, feature);
      if (gate.stopped) throw new Error(`${feature}: ${gate.stopped.textContent.trim()}`);
      return gate.root?.querySelector(`[data-testid="${CSS.escape(panelId)}"]`) ?? null;
    }, timeoutMs).catch((error) => {
      const gate = c2Gate(section, feature);
      throw new Error(`${error.message}; gate: reading=${gate.reading}; offered=${gate.offered}; load button=${Boolean(gate.load)}; clicked=${loadedOnRequest}`);
    });
    return { loaded_on_request: loadedOnRequest };
  }

  // W-6a. Save the session's model document, re-open the saved file, and save
  // the re-opened session again; run.mjs compares both files and both reported
  // hashes with the RFC 8785 SHA-256 it computes from the source document.
  async function modelDocumentRoundTrip(plan, report) {
    const { first, second } = plan.model_document;
    const saved = await saveModelDocument(first, "model-document/save");
    const reopened = await openModelDocument(first);
    await waitFor("re-opened document in the model tree", () => treeRow(plan.bundled_project_id));
    const resaved = await saveModelDocument(second, "model-document/reopened/save");
    report.model_document = { saved, reopened, resaved };
  }

  // W-6b. File > Save Handoff…, answering the folder chooser with `path`. The
  // dialog's basis and its own controls are recorded as shown, then chosen (the
  // new-state confirmation too, when the model is not a saved state yet). A
  // request refused only because the model hash is still being computed is asked
  // again; the queued chooser path is consumed only by a save that reaches it.
  async function saveHandoff(path, label) {
    await call("native_smoke_choose", { path });
    for (let attempt = 0; ; attempt += 1) {
      const before = message();
      await menu("file.save-handoff");
      const opened = await waitFor(`${label}: handoff dialog`, () => byTestId("handoff-save-dialog") ? "dialog"
        : message() !== before && message().startsWith("Save handoff") ? "refused" : null);
      if (opened === "refused") {
        if (message().includes("MODEL-DOC-SAVE-HASH-PENDING") && attempt < 20) { await sleep(500); continue; }
        throw new Error(`${label}: ${message()}`);
      }
      // The dialog focuses Cancel in an effect that runs after it is first
      // painted; under host load the dialog can be seen before that. Give it a
      // bounded moment (the check below still requires Cancel to have focus).
      await waitFor(`${label}: Cancel focused`, () => document.activeElement === byTestId("handoff-save-cancel"), 2000).catch(() => null);
      const dialog = {
        label,
        basis: text("handoff-save-basis"),
        new_state: Boolean(byTestId("handoff-save-state-confirm")),
        state_name: byTestId("handoff-save-state-name")?.value ?? null,
        intent_label: byTestId("handoff-save-intent")?.closest("label")?.textContent?.trim() ?? null,
        intent_checked_initially: byTestId("handoff-save-intent")?.checked === true,
        confirm_disabled_before_intent: byTestId("handoff-save-confirm")?.disabled === true,
        cancel_focused: document.activeElement === byTestId("handoff-save-cancel")
      };
      click("handoff-save-intent");
      if (dialog.new_state) {
        await sleep(100);
        dialog.confirm_disabled_before_state_confirmed = byTestId("handoff-save-confirm")?.disabled === true;
        click("handoff-save-state-confirm");
      }
      await waitFor(`${label}: confirm enabled`, () => byTestId("handoff-save-confirm")?.disabled === false);
      click("handoff-save-confirm");
      const shown = await waitFor(`${label}: saved`, () => {
        const now = message();
        return now !== before && (now.startsWith("Saved handoff package ") || now.startsWith("Save handoff")) ? now : null;
      });
      await log(`${label}: ${shown}`);
      if (!shown.startsWith("Saved handoff package ")) throw new Error(`${label}: ${shown}`);
      const verified = await call("native_smoke_verify_handoff_package", { path }).then((value) => value, (error) => ({ error: String(error) }));
      return { ...dialog, message: shown, verified };
    }
  }

  // W-6b. Save Handoff… on the stored demo twice: first with a new handoff-basis
  // state, then over the same package, which is replaced and keeps that basis.
  // `reopened` is the project this phase last opened from the store. Ordinarily that is the blank
  // project, and the stored demo is reopened here. Without a blank (phase 1 ended before authoring
  // it), the last one reopened is the stored demo itself: it is already the session, so it is used
  // as it is rather than asked to reopen (openProjectById refuses that).
  async function handoffRoundTrip(plan, report, previousId, reopened) {
    const opened = reopened === plan.bundled_project_id
      ? `already open: ${plan.bundled_project_id} was the last project reopened from the store in this phase`
      : await openProjectById(plan.bundled_project_id, previousId);
    await log(`handoff basis: ${opened}`);
    const first = await saveHandoff(plan.handoff.path, "handoff/save");
    const second = await saveHandoff(plan.handoff.path, "handoff/replace");
    report.handoff = { opened, first, second };
  }

  // W-18 (b2). File > Save Report Package… on the session's Current result (the
  // demo's pressure-free one, and since W-11 the exact route's), after its own
  // local-private selection, answering the save chooser with
  // `path`; then the saved file is re-read with the product's reader. A save refused
  // before its chooser drops the queued path, so it cannot answer a later chooser.
  async function saveReportPackage(path, label) {
    // The package controls are part of the rendered-report panel, behind the Report section's gate.
    await openC2Gate("report", "the rendered report", "rendered-report-panel");
    const intent = await waitFor(`${label}: package controls`, () => byTestId("report-package-private-intent"), 30000);
    const record = {
      label,
      unavailable: text("report-package-source-unavailable"),
      intent_checked_initially: intent.checked === true,
      intent_label: intent.closest("label")?.textContent?.trim() ?? null
    };
    if (!intent.checked) {
      intent.click();
      await waitFor(`${label}: package intent recorded`, () => byTestId("report-package-private-intent")?.checked, 10000);
    }
    await call("native_smoke_choose", { path });
    // A save the native memory pool refused only for this Mac's momentary available
    // memory (nothing ran, nothing was written) is asked again, as a person would.
    record.memory_refusals = 0;
    for (;;) {
      await waitFor(`${label}: package save enabled`, () => byTestId("report-package-save") && !byTestId("report-package-save").disabled, 30000);
      await menu("file.save-report-package");
      // A watch: a save that completes before a poll sees "Saving" is still judged by its outcome below.
      await waitFor(`${label}: package save started`, () => /Saving report package/.test(byTestId("report-package-save")?.textContent ?? "") || null, 10000, { watch: true }).catch(() => null);
      record.status = await waitFor(`${label}: package saved`, () => {
        const now = text("report-package-save-status");
        return now && !/Saving report package/.test(byTestId("report-package-save")?.textContent ?? "") ? now : null;
      }, 300000);
      await log(`${label}: ${record.status}`);
      if (!/RESOURCE_UNAVAILABLE: Not enough available memory/.test(record.status) || record.memory_refusals >= 20) break;
      record.memory_refusals += 1;
      await sleep(5000);
    }
    record.redaction = text("report-package-redaction-summary");
    if (!record.status.startsWith("outcome=saved")) {
      await call("native_smoke_clear_choices");
      return record;
    }
    record.read = await call("native_smoke_read_report_package", { path }).then((value) => value, (error) => ({ error: String(error) }));
    return record;
  }

  // A3 (DEL-07-05 Design stress-ratio-table.md): the stress and ratio table's structure; no values are read.
  function stressRatioStructure() {
    const panel = byTestId("stress-ratio-panel");
    if (!panel) return null;
    const table = byTestId("stress-ratio-table");
    const rows = table ? [...table.querySelectorAll("tbody tr[data-part]")] : [];
    const group = byTestId("stress-ratio-group");
    return {
      table: Boolean(table),
      group: group?.value ?? null,
      mode: byTestId("stress-ratio-mode")?.getAttribute("data-mode") ?? null,
      ratio_disabled: Boolean(byTestId("stress-ratio-mode-ratio")?.disabled),
      rule_groups: group ? group.querySelectorAll('option[value^="rule:"]').length : 0,
      stress_groups: group ? group.querySelectorAll('option[value^="stress:"]').length : 0,
      rows: rows.length,
      ranked: rows.filter((row) => row.getAttribute("data-part") === "ranked").length,
      pinned_incomplete: rows.filter((row) => row.getAttribute("data-part") === "pinned" && row.getAttribute("data-status") === "RULE_INPUTS_INCOMPLETE").length,
      sorted: Boolean(table?.querySelector('th[aria-sort="descending"]'))
    };
  }

  // A8 (DEL-07-05 Design displacement-extremes.md): the displacement extremes panel's structure; no values are read.
  function displacementExtremesStructure() {
    const panel = byTestId("displacement-extremes-panel");
    if (!panel) return null;
    const table = byTestId("displacement-extremes-table");
    const rows = table ? [...table.querySelectorAll("tbody tr")] : [];
    const cases = [...(byTestId("displacement-extremes-cases")?.querySelectorAll('input[type="checkbox"]') ?? [])];
    return {
      table: Boolean(table),
      rows: rows.length,
      cells_per_row: rows.map((row) => row.querySelectorAll('td[data-testid^="displacement-extremes-cell-"]').length),
      page: text("displacement-extremes-page"),
      cases: cases.length,
      cases_chosen: cases.filter((input) => input.checked).length,
      cases_disabled: cases.filter((input) => input.disabled).length,
      no_case: Boolean(byTestId("displacement-extremes-no-case")),
      filters: byTestId("displacement-extremes-filter")?.options.length ?? 0
    };
  }

  // A9 (DEL-07-05 Design weight-cog-summary.md): the weight summary is model data, computed on
  // request with an entered gravity (an invented smoke input; no value is read or pinned).
  async function weightSummaryStructure() {
    if (!byTestId("weight-summary-panel")) return null;
    fillAny("weight-summary-gravity-value", "-9.8");
    fillAny("weight-summary-gravity-unit", "m/s^2");
    fillAny("weight-summary-gravity-axis", "global_z");
    click("weight-summary-compute");
    await waitFor("weight summary", () => !byTestId("weight-summary-pending")
      && (byTestId("weight-summary-summary") || byTestId("weight-summary-unavailable") || byTestId("weight-summary-error")));
    const table = byTestId("weight-summary-table");
    return {
      scopes: byTestId("weight-summary-scope")?.options.length ?? 0,
      table: Boolean(table),
      rows: table ? table.querySelectorAll("tbody tr").length : 0,
      cog_cells: ["x", "y", "z"].filter((axis) => byTestId(`weight-summary-cog-${axis}`)).length,
      no_cog: Boolean(byTestId("weight-summary-no-cog")),
      not_counted: Boolean(byTestId("weight-summary-not-counted")),
      all_counted: Boolean(byTestId("weight-summary-all-counted")),
      unavailable: Boolean(byTestId("weight-summary-unavailable")),
      error: text("weight-summary-error")
    };
  }

  async function observe(label, projectId, probe) {
    await showSection("results");
    const standing = await waitFor("result standing", () => text("numerical-result-standing"));
    let probeEntered = null;
    if (probe) {
      fill("result-filter-input", probe);
      probeEntered = await waitFor(`${probe} row`, () => text(`result-row-dual-${probe}`));
    }
    const filterSummary = text("result-filter-summary");
    const proof = byTestId("status-pill-solve-proof")?.querySelector("code")?.textContent ?? null;
    const field = (name) => proof?.match(new RegExp(`(?:^|; )${name}=([^;]*)`))?.[1] ?? null;
    const dom = document.body.textContent ?? "";
    const observation = {
      label,
      project_id: projectId,
      solver_mode_line: text("solve-job-solver-mode"),
      solve_job_summary: text("solve-job-summary"),
      standing,
      result_filter_summary: filterSummary,
      probe,
      probe_entered: probeEntered,
      solve_proof: proof,
      proof_rows: field("rows") === null ? null : Number(field("rows")),
      proof_model_sha256: field("model_sha256"),
      proof_project: field("project"),
      retained_precision_codes: [...new Set(dom.match(/RETAINED_PRECISION_[A-Z_]+/g) ?? [])],
      retained_precision_elements: document.querySelectorAll('[data-testid*="retained-precision"]').length,
      // A2: the per-support load summary's structure (no values are read).
      support_load: (() => {
        const panel = byTestId("support-load-summary");
        if (!panel) return null;
        const rows = panel.querySelectorAll("tbody tr[data-standing]");
        return {
          position: text("support-load-position"),
          table: Boolean(byTestId("support-load-table")),
          rows: rows.length,
          // DEL-07-05 REQ-019: every row states its values with the numerical standing that applies to it.
          rows_stated: [...rows].filter((row) => ["case_health", "result_standing", "unavailable"].includes(row.getAttribute("data-standing") ?? "")
            && row.querySelector('[data-testid^="support-load-row-standing-"]')?.getAttribute("title")?.trim()).length,
          extreme_rows: panel.querySelectorAll('[data-testid="support-load-extreme-max"], [data-testid="support-load-extreme-min"]').length
        };
      })(),
      stress_ratio: stressRatioStructure(),
      displacement_extremes: displacementExtremesStructure(),
      weight_summary: await weightSummaryStructure()
    };
    if (probe) fill("result-filter-input", "");
    await log(`${label}: ${JSON.stringify(observation)}`);
    return observation;
  }

  // What the window and the native memory pool say about the current solve job,
  // so a memory refusal or a queue wait is told apart from a slow solve. Read
  // only: the Solve panel's own lines, the typed queue reason and refusal in the
  // solve job JSON the panel offers, and `get_memory_pool_status` (the Memory
  // pool panel's own read). It never throws.
  function composeSolveDiagnostics(shown, jobResource, pool) {
    const [source, reason] = jobResource?.refusal ? ["job refusal", jobResource.refusal]
      : jobResource?.queue_reason ? ["job queue reason", jobResource.queue_reason]
      : pool?.last_refusal ? ["memory pool's last refusal", pool.last_refusal] : [null, null];
    // A refused worker growth carries the pool's own verdict as its cause.
    const leaf = reason?.kind === "worker_growth_refused" && reason.cause ? reason.cause : reason;
    const fields = {
      shown,
      job_record: jobResource ? "read" : "not readable",
      reason: reason ? {
        source,
        code: leaf === reason ? reason.kind : `${reason.kind}/${leaf.kind}`,
        required_bytes: reason.required_bytes ?? reason.requested_bytes ?? leaf.required_bytes ?? leaf.requested_bytes ?? null,
        headroom_bytes: leaf.available_bytes ?? null,
        pressure: leaf.level ?? null,
        typed: reason
      } : null,
      memory_pool: !pool || pool.error ? { error: pool?.error ?? "not read" } : {
        headroom_bytes: pool.headroom?.available_bytes ?? null,
        pressure: pool.headroom?.pressure ?? null,
        sample_age_ms: pool.headroom?.sample_age_ms ?? null,
        queued_jobs: pool.queued_jobs ?? null,
        running_jobs: pool.running_jobs ?? null,
        running_workers: pool.running_workers ?? null,
        reserved_bytes: pool.reserved_bytes ?? null,
        pool_bytes: pool.pool_bytes ?? null,
        invocation_budget_bytes: pool.invocation_budget_bytes ?? null,
        last_refusal: pool.last_refusal ?? null
      }
    };
    const q = JSON.stringify;
    const r = fields.reason;
    const m = fields.memory_pool;
    const text = [
      `solve job: summary=${q(shown.summary)}`,
      `progress=${q(shown.progress)}`,
      `queue_reason=${q(shown.queue_reason)}`,
      `refusal=${q(shown.refusal)}`,
      `worker_failure=${q(shown.worker_failure)}`,
      `error=${q(shown.error)}`,
      `memory=${q(shown.resource)}`,
      `job record ${fields.job_record}`,
      r ? `reason code=${r.code} (${r.source}); required_bytes=${r.required_bytes}; headroom_bytes=${r.headroom_bytes}${r.pressure ? `; pressure=${r.pressure}` : ""}` : "reason: none reported",
      m.error ? `memory pool status: ${m.error}`
        : `memory pool now: headroom_bytes=${m.headroom_bytes}; pressure=${m.pressure}; sample_age_ms=${m.sample_age_ms}; queued_jobs=${m.queued_jobs}; running_jobs=${m.running_jobs}; running_workers=${m.running_workers}; reserved_bytes=${m.reserved_bytes}; pool_bytes=${m.pool_bytes}; invocation_budget_bytes=${m.invocation_budget_bytes}; last_refusal=${q(m.last_refusal)}`
    ].join("; ");
    return { fields, text };
  }
  function solveJobRecord() {
    try {
      const href = byTestId("solve-job-export-link")?.getAttribute("href") ?? "";
      if (!href.startsWith("data:")) return null;
      const record = JSON.parse(decodeURIComponent(href.slice(href.indexOf(",") + 1)));
      return record?.resource ?? null;
    } catch {
      return null;
    }
  }
  async function solveJobDiagnostics() {
    const shown = {
      summary: text("solve-job-summary"),
      progress: text("solve-job-progress"),
      queue_reason: text("solve-job-queue-reason"),
      refusal: text("solve-job-resource-refusal"),
      worker_failure: text("solve-job-worker-failure"),
      error: text("solve-job-error"),
      resource: text("solve-job-resource")
    };
    const pool = await Promise.resolve().then(() => call("get_memory_pool_status")).then((value) => value, (error) => ({ error: String(error?.message ?? error) }));
    return composeSolveDiagnostics(shown, solveJobRecord(), pool);
  }
  const proofText = () => byTestId("status-pill-solve-proof")?.querySelector("code")?.textContent ?? null;
  // The terminal job states other than completed (the solve job states of
  // `solveJobAudit.ts`: not_started, queued, running, cancelling, completed,
  // failed, cancelled, refused). Such a job will not complete, so the wait ends
  // at once with its error.
  const UNSOLVED_STATE = /\bstate=(failed|cancelled|refused)(?:;|$)/;
  // The probe a solve wait polls: the job completed with a new proof of
  // `projectId` (not `priorProof`); a job that ended any other way throws. Since
  // e8a322ac6 a Run is withheld, and no job starts, while a solve-blocking model-check
  // finding stands; the Solve panel then states why, and that statement ends the wait.
  function solveDone(label, projectId, priorProof, hard) {
    return () => {
      const summary = text("solve-job-summary") ?? "";
      if (UNSOLVED_STATE.test(summary)) throw Object.assign(new Error(`${label}: ${summary}; ${text("solve-job-error") ?? ""}`), { hard });
      const proof = proofText();
      if (summary.includes("state=completed") && proof && proof !== priorProof && proof.includes(`project=${projectId}`)) return true;
      const withheld = byTestId("solve-withheld-notice");
      if (withheld) throw Object.assign(new Error(`${label}: ${withheld.textContent.trim().replace(/\s+/g, " ").slice(0, 2000)}`), { hard });
      return false;
    };
  }
  // A solve that failed, was refused or cancelled, or did not finish in time,
  // is reported with its job's diagnostics, in the error and in the driver's log.
  async function waitForSolve(label, probe, timeoutMs) {
    try {
      return await waitFor(label, probe, timeoutMs);
    } catch (error) {
      const diagnostics = await solveJobDiagnostics();
      await log(`${label}: ${diagnostics.text}`);
      throw Object.assign(new Error(`${error?.message ?? error}; ${diagnostics.text}`, { cause: error }), { hard: error?.hard, solve_job: diagnostics.fields });
    }
  }

  async function solve(mode, label, projectId, probe) {
    await showSection("solve");
    click(mode === "dense_scrutiny" ? "solver-mode-dense" : "solver-mode-sparse");
    await waitFor(`${mode} selected`, () => byTestId(mode === "dense_scrutiny" ? "solver-mode-dense" : "solver-mode-sparse")?.getAttribute("aria-pressed") === "true");
    const priorProof = proofText();
    await log(`${label}: run`);
    await menu("analyze.run");
    await waitForSolve(`${label} solve completed`, solveDone(label, projectId, priorProof), 300000);
    return observe(label, projectId, probe);
  }

  async function saveAsProject(projectId) {
    const before = message();
    await menu("file.new-local");
    const shown = await waitFor(`save ${projectId}`, () => {
      const now = message();
      failIfCannotWrite(now);
      if (now !== before && now.startsWith("Create failed")) throw new Error(now);
      return now !== before && now.includes("Created local SQLite project snapshot") ? now : null;
    });
    await log(`saved ${projectId}: ${shown}`);
    return shown;
  }

  // A save onto a stored project id asks first (HELP_HUMAN ruling 2026-10-10):
  // record the prompt as shown, then answer it with `choice`. With `refused`, the
  // answer is expected to end in the store's refusal ("Create failed" or "Save
  // failed"), which is recorded as the outcome instead of ending the phase.
  async function saveThroughPrompt(command, choice, label, { refused = false } = {}) {
    const before = message();
    await menu(command);
    await waitFor(`${label}: replace prompt`, () => byTestId("replace-project-prompt"));
    const prompt = {
      label,
      command,
      choice,
      detail: text("replace-project-detail"),
      cancel_focused: document.activeElement === byTestId("replace-project-cancel")
    };
    // Every status line shown while the answer is processed, for a failure report.
    const seen = [];
    const observer = new MutationObserver(() => { const now = message(); if (seen.at(-1) !== now) seen.push(now); });
    observer.observe(document.body, { subtree: true, childList: true, characterData: true });
    click(`replace-project-${choice}`);
    await waitFor(`${label}: prompt closed`, () => !byTestId("replace-project-prompt"));
    const wanted = choice === "cancel" ? "Not saved: the stored project"
      : command === "file.new-local" ? "Created local SQLite project snapshot" : "Saved current project model snapshot";
    prompt.message = await waitFor(`${label}: ${choice}`, () => {
      const now = message();
      // The expected refusal is the store's; a window that can no longer write is not it.
      failIfCannotWrite(now);
      if (refused) return now !== before && /^(Create|Save) failed/.test(now) ? now : null;
      if (/^(Create|Save) failed/.test(now)) throw new Error(now);
      return now !== before && (choice === "cancel" ? now.startsWith(wanted) : now.includes(wanted)) ? now : null;
    }).catch((error) => {
      throw new Error(`${error.message}; status lines seen: ${JSON.stringify(seen)}`);
    }).finally(() => observer.disconnect());
    await log(`${label}: ${JSON.stringify(prompt)}`);
    return prompt;
  }

  // Save Local Project of the session's own stored project: a save in place,
  // with no prompt (HELP_HUMAN, 2026-10-10).
  async function saveInPlace(label) {
    const before = message();
    let prompted = false;
    await menu("file.save-local");
    const shown = await waitFor(`${label}: saved in place`, () => {
      if (byTestId("replace-project-prompt")) { prompted = true; click("replace-project-cancel"); }
      const now = message();
      failIfCannotWrite(now);
      if (/^(Create|Save) failed/.test(now)) throw new Error(now);
      return now !== before && (now.includes("Saved current project model snapshot") || now.startsWith("Not saved")) ? now : null;
    });
    const record = { label, command: "file.save-local", prompted, message: shown };
    await log(`${label}: ${JSON.stringify(record)}`);
    return record;
  }

  async function replaceFlows(doc, report) {
    // A second New Local Project of the same document asks; Cancel keeps the stored project.
    report.prompts.push(await saveThroughPrompt("file.new-local", "cancel", `${doc.case}/second-save`));
    // Save as a new project: same document, new project id, so a new model hash.
    const prompt = await saveThroughPrompt("file.new-local", "save-as-new", `${doc.case}/save-as-new`);
    const prefix = `tree-row-project-${encodeURIComponent(`${doc.project_id}:copy-`)}`;
    const row = await waitFor("renamed project in the model tree", () => document.querySelector(`[data-testid^="${CSS.escape(prefix)}"]`));
    prompt.new_project_id = decodeURIComponent(row.getAttribute("data-testid").slice("tree-row-project-".length));
    prompt.original_kept_in_tree = Boolean(treeRow(doc.project_id));
    report.prompts.push(prompt);
    report.observations.push({ case: `${doc.case}/copy`, mode: doc.modes[0], ...(await solve(doc.modes[0], `${doc.case}/copy/${doc.modes[0]}`, prompt.new_project_id, doc.probe)) });
    // The session is now the copy: Save Local Project saves it in place.
    report.prompts.push(await saveInPlace(`${doc.case}/copy/own-save`));
    // Another writer saves the copy (smoke-only, through the product's own
    // persistence functions, with no run): this session's base is no longer the
    // stored revision, so its next save asks; Cancel keeps the other writer's copy,
    // which the app's own copy of the store, taken now, shows to the judge.
    await call("native_smoke_external_save", { projectId: prompt.new_project_id });
    report.prompts.push(await saveThroughPrompt("file.save-local", "cancel", `${doc.case}/copy/stale-base`));
    await call("native_smoke_checkpoint", { name: "stale-cancel", report: { label: `${doc.case}/copy/stale-base`, at: Date.now() }, storeSnapshot: true });
    // Then Replace: a confirmed replacement is written. The session still holds its own
    // solve of the copy, so the save carries that run over a row the other writer left
    // with none: the store's stored-run rule has nothing to keep (DEL-02-05 REQ-028).
    report.prompts.push(await saveThroughPrompt("file.save-local", "replace", `${doc.case}/copy/stale-base-replace`));
    // Replace of the stored original by its own document, reopened from file: the
    // session holds no result for it and the stored original holds its run of this
    // same model, so the store refuses the replacement by name and keeps the run
    // (DEL-02-05 REQ-028, STORED-RUN-NOT-REPLACED).
    await openModelDocument(doc.path);
    await waitFor(`${doc.case} reopened from file`, () => treeRow(doc.project_id));
    report.prompts.push(await saveThroughPrompt("file.new-local", "replace", `${doc.case}/replace`, { refused: true }));
  }

  async function exportResult(label) {
    // Times only, in the page's own clock from the moment the Exports page is asked for. Each
    // line's send is started at once, its rejection caught and the send not awaited, so the step
    // it times does not wait for it; a send that throws synchronously aborts the step (`call` is
    // not async, and `log` catches only a rejected promise).
    const asked = performance.now();
    const timed = (what) => { void log(`${label} export timing: ${what} at ${Math.round(performance.now() - asked)} ms after the Exports page was asked for`); };
    await showSection("exports");
    // One line, whatever the waits' end (the link, a stated end, a give-up of either wait), with each
    // wait's polls and largest gap and the page's visibility, so that runs with and without a starved
    // page compare.
    let panelWait = null;
    const polls = (linkWait, linkReached = true) => { void log(`${label} export polls: the panel's wait ${pollsText(panelWait)}; the link's wait ${linkWait ? pollsText(linkWait) : linkReached ? "not needed" : "not reached"}; visibility ${visibility()}`); };
    let available;
    try {
      available = await waitFor("result export panel", () => byTestId("result-export-link") ? "available" : byTestId("result-export-empty") ? "empty" : null, 30000);
    } finally {
      panelWait = lastWait;
      if (available === undefined) polls(null, false);
    }
    timed(available === "empty" ? "panel first seen as the empty line" : "panel first seen as the link");
    let linkWait = null;
    if (available === "empty") {
      // The packet is assembled asynchronously after a solve: the demo's took
      // 8.5 s on a loaded Mac, so a fixed 2 s sample missed it. The line states its
      // state (`data-state`, ResultExportPanel.tsx): the link is waited for while it
      // says idle or assembling; held, not offered and refused end the wait at once,
      // and the result (the milestone's) reads as not offered.
      const stated = () => {
        const line = byTestId("result-export-empty");
        const state = line?.getAttribute("data-state") ?? null;
        const held = line?.getAttribute("data-held") ?? null;
        return state === null ? "no state" : held === null ? state : `${state} (${held})`;
      };
      const ended = (state) => state === "held" || state === "not_offered" || state === "refused";
      const seen = await waitFor("result export packet", () => byTestId("result-export-link") ? "link"
        : ended(byTestId("result-export-empty")?.getAttribute("data-state")) ? "ended" : null, 30000, { stated }).catch(() => null);
      linkWait = lastWait;
      if (seen !== "link") {
        timed(seen === "ended" ? `the line stated ${stated()}` : `the wait for the link gave up, the line stating ${stated()}`);
        polls(linkWait);
        return { label, available: false, reason: text("result-export-empty") };
      }
    }
    timed("link seen");
    polls(linkWait);
    const intentId = "result-export-link-local-private-intent";
    if (byTestId(intentId) && !byTestId(intentId).checked) {
      click(intentId);
      await waitFor("local-private intent recorded", () => byTestId(intentId)?.checked, 30000);
      timed("intent ticked");
      await sleep(250);
    }
    await waitFor("export enabled", () => byTestId("result-export-link") && !byTestId("result-export-link").disabled, 30000);
    timed("export enabled");
    const summary = text("result-export-summary");
    click("result-export-link");
    timed("export clicked");
    const status = await waitFor("export saved", () => {
      const now = text("result-export-link-native-save-status") ?? "";
      // The fault is read first: where both arrive, the window's state is the cause (round one's S4).
      failIfCannotWrite(message());
      if (now.startsWith("Save failed")) throw new Error(now);
      return now.startsWith("Saved ") ? now : null;
    }, 60000).catch((error) => {
      throw new Error(`${error.message}; status="${text("result-export-link-native-save-status")}"; intent=${byTestId(intentId)?.checked}`);
    });
    timed("save done");
    await log(`${label} export: ${status}`);
    return { label, available: true, summary, status };
  }

  // The open's status line repeats from one project open to the next, so the
  // model tree is the witness: the reopened project replaces `previousId`.
  async function openProjectById(projectId, previousId) {
    // That witness cannot exist for the project already open: its row would have to be shown and
    // gone at once. Such a request is the driver's own error, so it is named, not waited out.
    if (projectId === previousId) throw new Error(`reopen ${projectId}: it is already the open project; the driver asked to reopen the project it has open, which the model tree cannot witness`);
    // List once. Listing is a project operation, and a click that lands while
    // a list is in flight is dropped, so a project already listed is opened
    // from the existing list.
    if (!byTestId(`project-index-open-${projectId}`)) await menu("file.list-local");
    await waitFor(`listed ${projectId}`, () => byTestId(`project-index-open-${projectId}`) && !byTestId(`project-index-open-${projectId}`).disabled);
    click(`project-index-open-${projectId}`);
    const shown = await waitFor(`reopen ${projectId}`, () => {
      const now = message();
      if (now.startsWith("Open failed")) throw new Error(now);
      return now.includes("Opened local SQLite project snapshot") && treeRow(projectId) && !treeRow(previousId) ? now : null;
    }).catch((error) => {
      throw new Error(`${error.message}; message="${message()}"; shown=${Boolean(treeRow(projectId))}; previous=${Boolean(treeRow(previousId))}`);
    });
    await log(`reopened ${projectId}: ${shown}`);
    return shown;
  }

  // --- W-4: a model authored from blank in the GUI, and the output gates ----
  // Controlled inputs other than <input> (selects, textareas) take the value
  // through their own prototype's setter.
  function setValue(element, value) {
    const proto = element instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype
      : element instanceof HTMLSelectElement ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto, "value").set.call(element, value);
    element.dispatchEvent(new Event("input", { bubbles: true }));
    element.dispatchEvent(new Event("change", { bubbles: true }));
  }
  function fillAny(id, value) {
    const element = byTestId(id);
    if (!element) throw new Error(`no element ${id}`);
    setValue(element, value);
  }
  function checkBox(id) {
    const element = byTestId(id);
    if (!element) throw new Error(`no element ${id}`);
    if (!element.checked) element.click();
  }
  function chooseRadio(name) {
    const radio = [...document.querySelectorAll('input[type="radio"]')]
      .find((item) => item.labels?.[0]?.textContent?.trim() === name || item.getAttribute("aria-label") === name);
    if (!radio) throw new Error(`no radio ${name}`);
    if (!radio.checked) radio.click();
  }
  // The searchable target picker: type the id, then click the option that ends with it.
  async function pickTarget(testId, value) {
    const picker = byTestId(testId);
    if (!picker) throw new Error(`no picker ${testId}`);
    const search = picker.querySelector('[role="combobox"]');
    if (!search) throw new Error(`no combobox in ${testId}`);
    search.focus();
    setValue(search, value);
    const option = await waitFor(`${testId} option ${value}`, () => [...picker.querySelectorAll('[role="option"]')].find((item) => item.textContent.trim().endsWith(value)), 10000);
    option.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    option.click();
    await waitFor(`${testId} = ${value}`, () => picker.querySelector(".virtual-target-picker-current")?.textContent?.includes(value), 10000);
  }
  const visible = (element) => Boolean(element && element.offsetParent !== null);
  // Review changes. Queuing an intent opens it itself (handleQueueEditorIntent), and View >
  // Review changes closes it when it is already open; so, as showSection, nothing is sent
  // when it shows. Otherwise the Model stage's tab, which only opens it, is used where shown;
  // the menu only where it is not. At 15c1996957 the from-blank load step sampled before the
  // queue's own navigation was drawn, sent the menu command, and that toggle closed the page.
  async function showOperations() {
    await settle();
    if (!sectionShown("operations")) {
      if (visible(byTestId("workspace-review"))) click("workspace-review");
      else await menu("view.section.operations");
    }
    await waitFor("operations section", () => sectionShown("operations"));
    const tab = byTestId("operation-tab-review");
    if (tab && tab.getAttribute("aria-pressed") !== "true") tab.click();
  }
  // Close the open page and wait until it has closed (its Close control is gone), so that
  // the next show samples the closed state rather than a close not yet drawn.
  async function closeSection() {
    await settle();
    const close = byTestId("workspace-dock-close");
    if (!visible(close)) return;
    close.click();
    await waitFor("page closed", () => !visible(byTestId("workspace-dock-close")), 20000);
  }
  // Apply the queued intent through Review changes, as a person does.
  async function applyQueued(label) {
    await showOperations();
    const apply = await waitFor(`${label}: apply`, () => { const item = document.querySelector('[data-testid^="apply-intent-"]'); return item && !item.disabled ? item : null; }, 15000);
    const before = text("operation-apply-message");
    apply.click();
    const shown = await waitFor(`${label}: applied`, () => {
      const now = text("operation-apply-message") ?? "";
      if (now !== before && /refus|reject|fail/i.test(now)) throw Object.assign(new Error(`${label}: ${now}`), { hard: true });
      return now !== before && now.includes("Applied") ? now : null;
    }, 30000);
    await closeSection();
    return shown;
  }
  async function applyReviewedDraft(label) {
    await waitFor(`${label}: review`, () => byTestId("viewport-draft-review-preview"), 10000);
    click("apply-reviewed-draft");
  }
  // The Inspector toggle is a toggle too: sample after a yield, press at most once, and wait
  // for the inspector to be open rather than a fixed pause.
  const inspectorOpen = () => byTestId("toggle-inspector")?.getAttribute("aria-expanded") === "true";
  async function ensureInspector() {
    await settle();
    if (inspectorOpen()) return;
    if (byTestId("toggle-inspector")?.getAttribute("aria-disabled") === "true") {
      click("view-switch-both");
      await waitFor("inspector toggle enabled", () => byTestId("toggle-inspector")?.getAttribute("aria-disabled") !== "true" || inspectorOpen(), 20000);
    }
    if (!inspectorOpen()) byTestId("toggle-inspector")?.click();
    await waitFor("inspector open", inspectorOpen, 20000);
  }
  const typedTreeRow = (type, id) => byTestId(`tree-row-${encodeURIComponent(type)}-${encodeURIComponent(id)}`);
  // The project ids the model tree shows.
  const projectRowIds = () => [...document.querySelectorAll('[data-testid^="tree-row-project-"]')]
    .map((row) => decodeURIComponent(row.getAttribute("data-testid").slice("tree-row-project-".length)));
  // The probe for New Blank Project having taken effect. Create closes the units
  // dialog at once, but the blank becomes the session only when its native create
  // and hashes return; until then the tree still shows the previous project, and
  // an edit made meanwhile lands in that project and supersedes the create
  // (workspaceSession.ts createBlankProjectFrom). So the wait is for the create's
  // own status line and a tree whose project is no longer `previousId`.
  const BLANK_NOT_CREATED = ["Blank create failed", "Not created: the model's hash could not be computed", "The create's reply could not be verified"];
  function blankInstalled(previousId) {
    return () => {
      const now = message();
      // Every ending of New Blank that did not create it (PR 644, C): failed, refused for an empty hash, or a reply
      // that could not be verified.
      if (BLANK_NOT_CREATED.some((start) => now.startsWith(start))) throw Object.assign(new Error(now), { hard: true });
      if (!now.startsWith("Created blank local model document")) return null;
      const ids = [...new Set(projectRowIds())];
      return ids.length === 1 && ids[0] !== previousId ? ids[0] : null;
    };
  }
  // After Create: the blank's project id, once it is the session.
  function awaitBlankProject(previousId, timeoutMs = 120000) {
    const installed = blankInstalled(previousId);
    return waitFor(`blank project in the tree in place of ${previousId}`, () => { failIfCannotWrite(message()); return installed(); }, timeoutMs).catch((error) => {
      throw Object.assign(new Error(`${error.message}; message="${message()}"; tree projects=${JSON.stringify(projectRowIds())}`), { hard: error.hard });
    });
  }
  const CODE_PATTERN = /\b[A-Z][A-Z0-9]*(?:[-_][A-Z0-9]+)+\b/g;
  const codesIn = (element) => [...new Set((element?.textContent ?? "").match(CODE_PATTERN) ?? [])];

  // One solve from the current session in the default (sparse) mode, read from the window.
  async function solveCurrent(label, projectId, probe) {
    await showSection("solve");
    click("solver-mode-sparse");
    await waitFor("sparse selected", () => byTestId("solver-mode-sparse")?.getAttribute("aria-pressed") === "true");
    const prior = proofText();
    await menu("analyze.run");
    await waitForSolve(`${label} solve`, solveDone(label, projectId, prior, true), 300000);
    const observation = await observe(label, projectId, probe);
    if (probe) {
      // The probe row is the displacement magnitude; its signed components are separate rows.
      fill("result-filter-input", probe);
      observation.components = {};
      for (const axis of ["ux", "uy", "uz"]) observation.components[axis] = await waitFor(`${probe}:${axis} row`, () => text(`result-row-dual-${probe}:${axis}`));
      fill("result-filter-input", "");
    }
    // With the filter cleared, the summary must count every solved row.
    const all = `${observation.proof_rows} of ${observation.proof_rows} results match filter`;
    observation.all_rows_summary = await waitFor(`${label}: unfiltered summary`, () => text("result-filter-summary") === all ? all : null, 15000).catch(() => text("result-filter-summary"));
    observation.deformation = text("viewport-deformation-summary");
    observation.health = text("numerical-health-header-line");
    return observation;
  }

  async function renderLocalPrivateReport(label) {
    // The panel is behind the Report section's gate (5629867e5): it is read once the full copy lands.
    await openC2Gate("report", "the rendered report", "rendered-report-panel");
    // The gate reads again when the result's run record changes; the selection is waited for, briefly.
    const intent = await waitFor("local-private report selection", () => byTestId("rendered-report-local-private-intent"), 30000)
      .catch(() => { throw new Error("no local-private report selection"); });
    if (!intent.checked) { intent.click(); await waitFor("report intent", () => byTestId("rendered-report-local-private-intent")?.checked, 10000); }
    await waitFor("render enabled", () => byTestId("rendered-report-render") && !byTestId("rendered-report-render").disabled, 30000);
    click("rendered-report-render");
    await waitFor(`${label} render`, () => byTestId("rendered-report-hash") || byTestId("rendered-report-error") || byTestId("rendered-report-route"), 180000);
    await waitFor(`${label} render settled`, () => !/Rendering/.test(byTestId("rendered-report-render")?.textContent ?? ""), 180000);
    const html = byTestId("rendered-report-preview")?.getAttribute("srcdoc") ?? "";
    const observation = {
      label,
      redaction: text("rendered-report-redaction-summary"),
      hash: text("rendered-report-hash"),
      gate: text("rendered-report-gate"),
      error: text("rendered-report-error"),
      local_private_warning: Boolean(byTestId("rendered-report-local-private-warning")),
      save_offered: Boolean(byTestId("rendered-report-save-local-private")),
      preview_local_private_notice: /LOCAL PRIVATE REPORT/.test(html),
      preview_chars: html.length
    };
    await log(`${label}: ${JSON.stringify(observation)}`);
    return observation;
  }

  // Print… of the shown local-private report (DEL-08-01 REQ-022). The native-smoke build presents no system print
  // dialog: on the print window's own handle the native print records the print document. The driver drains any
  // earlier record, presses Print, waits for the panel's outcome line, takes the record and closes the print window.
  // It hands the shown canonical HTML and hash with the record; `report-print-evidence.mjs` judges them in run.mjs.
  // This shows which document reached the native print path, not that a dialog appeared or a job completed.
  async function printShownReport(label) {
    const drained = await call("native_smoke_take_report_prints");
    const canonical_html = byTestId("rendered-report-preview")?.getAttribute("srcdoc") ?? "";
    const shown_hash = text("rendered-report-hash");
    click("rendered-report-print");
    const status = await waitFor(`${label}: print outcome`, () => {
      const now = text("rendered-report-print-status") ?? "";
      return /^(Print window opened|Not printed)/.test(now) ? now : null;
    }, 60000);
    const events = [];
    if (/^Print window opened/.test(status)) {
      // The record is made when the print window's page has loaded; a second record would be taken too.
      const started = Date.now();
      while (events.length === 0 && Date.now() - started < 30000) {
        events.push(...(await call("native_smoke_take_report_prints")));
        if (events.length === 0) await sleep(250);
      }
      await sleep(1000);
      events.push(...(await call("native_smoke_take_report_prints")));
    }
    const closed = await call("native_smoke_close_report_print");
    const observation = { label, drained_before: drained.length, status, events, closed, canonical_html, shown_hash };
    await log(`${label}: ${JSON.stringify({ status, events: events.map(({ print_html, ...rest }) => ({ ...rest, print_chars: print_html?.length ?? null })), closed })}`);
    return observation;
  }

  // The Solve section's rule checks, as a person runs them: Load demo rule pack, Run checks. The run
  // reads the result native custody holds, by its handle, so no full copy is loaded for it: the
  // panel is shown at once. A full-copy gate for rule checks appearing in the section ends the
  // wait at once, with what it showed; `full_copy_offered` records that none did.
  async function runRuleChecks(label) {
    await showSection("solve");
    await waitFor(`${label}: rule-check run panel`, () => {
      const shown = c2Gate("solve", "rule checks");
      if (shown.load || shown.reading || shown.offered || shown.stopped) {
        throw new Error(`${label}: a full-copy gate for rule checks appeared (${JSON.stringify({ load: Boolean(shown.load), reading: shown.reading, offered: shown.offered, stopped: shown.stopped?.textContent?.trim() ?? null })})`);
      }
      return byTestId("rule-check-run-panel");
    }, 120000);
    const gate = { full_copy_offered: false };
    click("rule-check-load-demo");
    // The panel keeps the pack an earlier result's run loaded, so Run can be enabled before this
    // load lands, and is disabled while it is in flight. Run is pressed once the load says so.
    const run = await waitFor(`${label}: rule-check run enabled`, () => {
      const status = text("rule-check-run-status") ?? "";
      if (status.startsWith("RULE-CHECK-DEMO-LOAD-ERROR")) throw new Error(`${label}: ${status}`);
      if (!status.startsWith("Loaded the bundled invented demonstration rule pack")) return null;
      const button = byTestId("rule-check-run");
      return button && !button.disabled ? button : null;
    }, 30000).catch((error) => { throw new Error(`${error.message}; status="${text("rule-check-run-status")}"`); });
    run.click();
    const aggregate = await waitFor(`${label}: rule-check aggregate`, () => text("rule-check-aggregate-status"), 120000)
      .catch((error) => { throw new Error(`${error.message}; status="${text("rule-check-run-status")}"`); });
    const observation = { label, gate, aggregate, status: text("rule-check-run-status"), outcomes: text("rule-check-outcomes")?.slice(0, 600) ?? null };
    // A3: the session's run reaches the Results section's stress and ratio table.
    await showSection("results");
    observation.stress_ratio = await waitFor(`${label}: stress and ratio table`, () => (stressRatioStructure()?.rule_groups > 0 ? stressRatioStructure() : null), 15000)
      .catch(() => stressRatioStructure());
    await log(`${label}: ${JSON.stringify(observation)}`);
    return observation;
  }

  // EX (pressure-2) output gates: the rendered report and the report package admit the
  // eligible exact result (W-11, DEL-08-01 Design exact-route-report-sections.md §5.1;
  // owner, 2026-10-26), and the driver renders it under the local-private selection and
  // saves and re-reads its package; the export panels say what they offer.
  async function exactRouteGates(plan, report) {
    const shown = await openModelDocument(plan.exact.path);
    await waitFor("exact model in the model tree", () => treeRow(plan.exact.project_id));
    const solved = await solveCurrent("exact", plan.exact.project_id, null);
    // The new result's full copy is read by the Report section's gate (5629867e5) before the panel
    // exists; sampled earlier, the panel reads as absent.
    await openC2Gate("report", "the rendered report", "rendered-report-panel");
    // The rendered-report panel's own output gate: it adds no refusal since W-11.
    const renderedPanel = byTestId("rendered-report-panel");
    const gates = {
      opened: shown,
      solve: solved,
      rendered_report_panel: Boolean(renderedPanel),
      render_control_present: Boolean(renderedPanel?.querySelector('[data-testid="rendered-report-render"]')),
      render_refusal: renderedPanel?.querySelector('[data-testid="rendered-report-load-reference-output-unavailable"]')?.textContent?.trim() ?? null,
      report_package_refusal: text("report-package-source-unavailable"),
      report_package_controls: Boolean(byTestId("report-package-controls"))
    };
    // W-11 §5.1 item 6: the exact report rendered under the local-private selection, and
    // its package saved and re-read with the product's reader.
    gates.report_render = await renderLocalPrivateReport("exact/report");
    if (plan.exact.report_package) gates.report_package = await saveReportPackage(plan.exact.report_package.path, "exact/report-package");
    await showSection("exports");
    // The result packet is assembled asynchronously (8.5 s observed on a loaded Mac).
    gates.result_export_link = Boolean(await waitFor("exact result export link", () => byTestId("result-export-link"), 40000).catch(() => null));
    const mbfPanel = byTestId("caepipe-mbf-panel");
    gates.mbf_panel = Boolean(mbfPanel);
    gates.mbf_refusal = mbfPanel?.querySelector('[data-testid="caepipe-mbf-load-reference-output-unavailable"]')?.textContent?.trim() ?? null;
    // DEL-17-04 slice 4b.2b: the panel's one control is its Export MBF… action (the download links are retired, A-6).
    // Its follow-up removed the result-output gate: the action is offered beside the exact result too.
    gates.mbf_export_action = Boolean(mbfPanel?.querySelector('[data-testid="caepipe-mbf-export"]'));
    gates.mbf_download_links = mbfPanel?.querySelectorAll("a[download]").length ?? null;
    gates.export_codes = codesIn(byTestId("workspace-section-exports"));
    gates.rule_checks = await runRuleChecks("exact/rule-checks");
    await log(`exact gates: ${JSON.stringify({ ...gates, solve: undefined, rule_checks: undefined, report_render: undefined, report_package: undefined })}`);
    report.exact = gates;
  }

  // Author a cantilever from blank through the GUI: units dialog, node, material,
  // pipe to a new node, fixed support, load case and a tip force; solve; save in place.
  async function authorFromBlank(plan, report) {
    const blank = plan.blank;
    const steps = [];
    report.blank = { steps };
    const step = async (name, fn) => { await log(`blank: ${name}`); const value = await fn(); steps.push(name); return value; };
    await closeSection();
    await step("units dialog", async () => {
      const previousId = projectRowIds()[0] ?? null;
      report.blank.previous_project_id = previousId;
      await menu("file.new-blank");
      await waitFor("units dialog", () => byTestId("project-units-dialog"), 20000);
      const preset = byTestId("project-units-preset");
      report.blank.unit_presets = preset ? [...preset.querySelectorAll("option")].map((option) => option.value) : [];
      click("project-units-create");
      await waitFor("units dialog closed", () => !byTestId("project-units-dialog"), 20000);
      // Nothing is authored before the blank is the session (see blankInstalled).
      report.blank.project_id = await awaitBlankProject(previousId);
    });
    await step("node", async () => {
      click("command-node");
      await waitFor("node form", () => byTestId("viewport-create-node-id"), 10000);
      fillAny("viewport-create-node-id", blank.anchor); fillAny("viewport-create-node-label", "Anchor");
      fillAny("viewport-create-node-x", "0"); fillAny("viewport-create-node-y", "0"); fillAny("viewport-create-node-z", "0");
      fillAny("viewport-create-node-provenance", blank.provenance);
      click("queue-explicit-node-intent");
      await applyReviewedDraft("node");
      await waitFor("node in the tree", () => typedTreeRow("node", blank.anchor), 20000);
    });
    await step("material", async () => {
      await ensureInspector();
      click("toolkit-entry"); await sleep(300); click("toolkit-properties.material");
      await waitFor("material form", () => byTestId("create-material-id"), 10000);
      fillAny("create-material-id", blank.material); fillAny("create-material-label", "Invented steel");
      fillAny("create-material-elastic", String(blank.elastic_modulus_pa)); fillAny("create-material-poisson", String(blank.poisson_ratio));
      fillAny("create-material-provenance", blank.provenance);
      click("queue-create-material-intent");
      await applyQueued("material");
    });
    await step("pipe", async () => {
      click("command-pipe");
      await waitFor("pipe form", () => byTestId("viewport-create-pipe-id"), 10000);
      fillAny("viewport-create-pipe-id", blank.pipe); fillAny("viewport-create-pipe-label", "Cantilever");
      await pickTarget("viewport-create-pipe-from", blank.anchor);
      chooseRadio("New node");
      fillAny("viewport-route-end-id", blank.tip); fillAny("viewport-route-end-label", "Free end");
      fillAny("viewport-route-end-x", String(blank.length_m)); fillAny("viewport-route-end-y", "0"); fillAny("viewport-route-end-z", "0");
      fillAny("viewport-route-end-provenance", blank.provenance);
      await pickTarget("viewport-create-pipe-material", blank.material);
      fillAny("viewport-create-pipe-od", String(blank.outside_diameter_m)); fillAny("viewport-create-pipe-wall", String(blank.wall_m));
      fillAny("viewport-create-pipe-yref-x", "0"); fillAny("viewport-create-pipe-yref-y", "0"); fillAny("viewport-create-pipe-yref-z", "1");
      fillAny("viewport-create-pipe-provenance", blank.provenance);
      click("queue-explicit-pipe-intent");
      await applyReviewedDraft("pipe");
      await waitFor("pipe in the tree", () => typedTreeRow("pipe", blank.pipe), 20000);
    });
    await step("support", async () => {
      click("command-support");
      await waitFor("support form", () => byTestId("create-support-id"), 10000);
      fillAny("create-support-id", blank.support); fillAny("create-support-label", "Anchor support");
      await pickTarget("create-support-node", blank.anchor);
      for (const dof of ["TX", "TY", "TZ", "RX", "RY", "RZ", "UX", "UY", "UZ"]) if (byTestId(`create-support-restraint-${dof}`)) checkBox(`create-support-restraint-${dof}`);
      fillAny("create-support-provenance", blank.provenance);
      click("queue-create-support-intent");
      await applyQueued("support");
    });
    await step("load", async () => {
      await showSection("loads");
      fillAny("load-manager-create-load-id", blank.load_case); fillAny("load-manager-create-load-label", "Invented tip force");
      fillAny("load-manager-create-load-kind", "primitive_user_load"); fillAny("load-manager-create-load-status", "preview_only");
      fillAny("load-manager-create-load-provenance", blank.provenance);
      click("queue-create-load-case-intent");
      // On the exact-route blank a new case is one batch: its create and its empty region list (cleanup C1).
      await applyQueuedBatch("load case");
      await showSection("loads");
      await pickTarget("load-manager-create-primitive-load-case", blank.load_case);
      fillAny("load-manager-create-primitive-category", "concentrated_force");
      fillAny("load-manager-create-primitive-id", `${blank.load_case}-FY`);
      await pickTarget("load-manager-create-primitive-node", blank.tip);
      fillAny("load-manager-create-primitive-direction", "global_y");
      fillAny("load-manager-create-primitive-magnitude", String(blank.force_n));
      fillAny("load-manager-create-primitive-provenance", blank.provenance);
      click("queue-create-primitive-intent");
      await applyQueued("tip force");
    });
    // The new document states Timoshenko: solved as authored, then set to shear deformation not included
    // through Loads › Analysis settings as a person chooses it, so the solve and the save below are Euler-Bernoulli's.
    report.blank.solve_as_authored = await step("solve, as authored", () => solveCurrent("blank/as-authored", report.blank.project_id, blank.probe));
    report.blank.shear_not_included = await step("shear deformation: not included", () => chooseShear("blank/not-included", report.blank.project_id, "euler_bernoulli"));
    report.blank.solve = await step("solve", () => solveCurrent("blank", report.blank.project_id, blank.probe));
    report.blank.save = await step("save in place", () => saveInPlace("blank/save"));
  }

  // Loads › Analysis settings' "Shear deformation in straight members" on the exact-route blank (cleanup C1): read the
  // profile line, choose the pressure profile and the shear model `value`, queue the profile, apply it, and read the
  // line again. Returns what was chosen and what the line said.
  async function chooseShear(label, projectId, value) {
    const before = await shearEffective(label, projectId);
    const settings = byTestId("load-manager-analysis-settings");
    const profile = settings?.querySelector('select[aria-label="Pressure profile"]');
    const shear = settings?.querySelector('select[aria-label="Shear deformation in straight members"]');
    if (!profile || !shear) throw new Error(`${label}: no pressure profile or shear model control in Analysis settings`);
    setValue(profile, "exact_pressure_v3");
    setValue(shear, value);
    const pressed = shear.selectedOptions?.[0]?.textContent ?? null;
    const queue = await waitFor(`${label}: queue`, () => [...settings.querySelectorAll("button")].find((item) => item.textContent.trim() === "Queue pressure profile" && !item.disabled) ?? null, 15000);
    queue.click();
    await waitFor(`${label}: queued`, () => [...settings.querySelectorAll('[role="status"]')].some((item) => /Pressure profile queued for validation and review/.test(item.textContent)) ? true : null, 15000);
    const applied = await applyQueued(label);
    await shearEffective(label, projectId);
    // The line once it shows the change; if it never does, what it shows (the check judges it).
    const after = await waitFor(`${label}: profile line changed`, () => { const now = text("pressure-profile-line"); return now && now !== before ? now : null; }, 15000)
      .catch(() => text("pressure-profile-line"));
    return { pressed, before, after, applied };
  }

  // The project's Analysis settings line for its pressure profile and shear model, as the Loads page shows it.
  async function shearEffective(label, projectId) {
    await ensureInspector();
    typedTreeRow("project", projectId)?.click();
    await showSection("loads");
    const settings = await waitFor(`${label}: analysis settings`, () => byTestId("load-manager-analysis-settings"), 15000);
    if (!settings.open) settings.querySelector("summary")?.click();
    return (await waitFor(`${label}: profile line`, () => byTestId("pressure-profile-line"), 15000)).textContent;
  }

  // Batch review's own Validate (when its preview gate asks) and Apply for the one live batch, as applyQueued does for
  // a single change.
  async function applyQueuedBatch(label) {
    await showOperations();
    const entry = await waitFor(`${label}: batch`, () => [...document.querySelectorAll('article[data-testid^="batch-"]')].find((item) => item.getAttribute("data-retired") !== "true") ?? null, 15000);
    const key = entry.getAttribute("data-testid").slice("batch-".length);
    if (byTestId(`preview-required-${key}`)) {
      click(`validate-batch-${key}`);
      await waitFor(`${label}: validated`, () => !byTestId(`preview-required-${key}`) && byTestId(`apply-batch-${key}`) && !byTestId(`apply-batch-${key}`).disabled ? true : null, 30000);
    }
    const before = text("batch-review-message");
    const apply = await waitFor(`${label}: apply`, () => { const item = byTestId(`apply-batch-${key}`); return item && !item.disabled ? item : null; }, 15000);
    apply.click();
    const shown = await waitFor(`${label}: applied`, () => {
      const now = text("batch-review-message") ?? "";
      if (now !== before && /refus|reject|fail|blocked/i.test(now)) throw Object.assign(new Error(`${label}: ${now}`), { hard: true });
      return now !== before && now.includes("Batch applied") ? now : null;
    }, 30000);
    await closeSection();
    return shown;
  }

  async function phaseOpenSolveSave(plan, report) {
    // The session starts on the bundled demo, unedited.
    await modelDocumentRoundTrip(plan, report);
    for (const refusal of plan.refusals) {
      report.refusals.push({ file: refusal.path.split("/").pop(), message: await openModelDocument(refusal.path), prior_model_kept: Boolean(treeRow(plan.bundled_project_id)) });
    }
    for (const doc of plan.documents) {
      const shown = await openModelDocument(doc.path);
      await waitFor(`${doc.case} in the model tree`, () => treeRow(doc.project_id));
      report.opened.push({ case: doc.case, message: shown });
      for (const mode of doc.modes) report.observations.push({ case: doc.case, mode, ...(await solve(mode, `${doc.case}/${mode}`, doc.project_id, doc.probe)) });
      report.exports.push(await exportResult(doc.case));
      // W-18 (b2): the bundled demo's package, in the session whose result JSON was just exported.
      if (plan.report_package && doc.project_id === plan.bundled_project_id) report.report_package = await saveReportPackage(plan.report_package.path, `${doc.case}/report-package`);
      report.saved.push({ case: doc.case, message: await saveAsProject(doc.project_id) });
      if (doc.replace_flows) await replaceFlows(doc, report);
    }
    // The session is now the saved demo: its local-private report and rule checks.
    report.report_render = await renderLocalPrivateReport("demo/report");
    // A failed print step is recorded and judged, not allowed to end the phase.
    report.report_print = await printShownReport("demo/print").catch((error) => ({ label: "demo/print", error: String(error?.message ?? error) }));
    report.rule_checks = await runRuleChecks("demo/rule-checks");
    await exactRouteGates(plan, report);
    await authorFromBlank(plan, report);
  }

  async function phaseReopen(plan, report) {
    // The bundled demo is not exempt: saving it over the stored demo asks.
    report.prompts.push(await saveThroughPrompt("file.save-local", "cancel", "bundled-demo/save"));
    let previousId = plan.bundled_project_id;
    // The project last opened from the store (the session starts on the bundled demo, not stored).
    let reopened = null;
    for (const doc of plan.documents) {
      report.opened.push({ case: doc.case, message: await openProjectById(doc.project_id, previousId) });
      previousId = reopened = doc.project_id;
      for (const mode of doc.modes) report.observations.push({ case: doc.case, mode, ...(await solve(mode, `${doc.case}/${mode}/reopened`, doc.project_id, doc.probe)) });
    }
    // W-4: the project authored from blank, reopened in this fresh process and solved again.
    if (plan.blank?.project_id) {
      report.opened.push({ case: "blank", message: await openProjectById(plan.blank.project_id, previousId) });
      report.blank = { solve: await solveCurrent("blank/reopened", plan.blank.project_id, plan.blank.probe) };
      previousId = reopened = plan.blank.project_id;
      // Then the authored default survives a save and a reopen: shear deformation set back to included
      // through Model settings, solved, saved in place, and the project reopened from the store (another
      // stored project opened first, as the model tree requires) and solved again.
      const other = plan.documents.find((doc) => doc.project_id !== plan.blank.project_id)?.project_id;
      if (!other) throw new Error("blank/included: no other stored project to open before reopening the blank project");
      const included = report.blank.included = {};
      included.shear = await chooseShear("blank/included", plan.blank.project_id, "timoshenko_annulus_energy_v1");
      included.solve = await solveCurrent("blank/included", plan.blank.project_id, plan.blank.probe);
      included.save = await saveInPlace("blank/included/save");
      report.opened.push({ case: "blank/included/other", message: await openProjectById(other, plan.blank.project_id) });
      report.opened.push({ case: "blank/included", message: await openProjectById(plan.blank.project_id, other) });
      included.reopened_effective = await shearEffective("blank/included/reopened", plan.blank.project_id);
      included.solve_reopened = await solveCurrent("blank/included/reopened", plan.blank.project_id, plan.blank.probe);
    }
    // W-6b: last, so nothing the earlier checks observe changes.
    if (plan.handoff) await handoffRoundTrip(plan, report, previousId, reopened);
  }

  // Under the driver's node test only: hand over the helpers instead of running.
  const testHooks = globalThis.__SWBPIPE_NATIVE_SMOKE_DRIVER_TEST__;
  if (testHooks) {
    Object.assign(testHooks, { saveModelDocument, waitFor, waitForSolve, solveDone, solveJobDiagnostics, composeSolveDiagnostics, awaitBlankProject, saveAsProject, saveInPlace, windowCannotWrite, showSection, showOperations, closeSection, ensureInspector, openC2Gate, runRuleChecks, openProjectById, handoffRoundTrip, printShownReport, exportResult, reportStarvedWaits });
    return;
  }

  (async () => {
    const report = { phase: null, nonce: null, ok: false, refusals: [], opened: [], observations: [], exports: [], saved: [], prompts: [], user_agent: navigator.userAgent, location: String(window.location) };
    try {
      const plan = await call("native_smoke_plan");
      report.phase = plan.phase;
      // The runner's nonce for this launch, handed back so that it can tell this run's report from any other.
      report.nonce = plan.nonce ?? null;
      await waitFor("bundled demo session", () => byTestId("desktop-preview-shell") && treeRow(plan.bundled_project_id), 120000);
      await log(`phase ${plan.phase} started`);
      if (plan.phase === "open-solve-save") await phaseOpenSolveSave(plan, report);
      else if (plan.phase === "reopen") await phaseReopen(plan, report);
      else throw new Error(`unknown phase ${plan.phase}`);
      report.ok = true;
    } catch (error) {
      report.error = `${error?.message ?? error}${error?.stack ? `\n${error.stack}` : ""}`;
      if (error?.solve_job) report.solve_job_diagnostics = error.solve_job;
      await log(`FAILED: ${report.error}`);
    }
    // Whatever the launch's end: a give-up that ended the phase was caught above. Every log request
    // still in flight (a give-up's line, the export's polls line) is settled first, and the starved
    // waits are named, before finish exits the app.
    await settleLogs();
    await reportStarvedWaits();
    await settleLogs();
    await call("native_smoke_finish", { report });
  })();
})();
