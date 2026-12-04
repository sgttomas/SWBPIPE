// Driver of the native walkthrough (README.md, "The launched app"), evaluated in the launched `native-smoke` app's
// real web view once the page has loaded (`src-tauri/src/native_smoke.rs`). It is not evaluated as it stands: the
// runner (`run.mjs`, composeDriver) writes it into one script after the text of readScreenCounts and
// scrollLongestRegion (`../screen-counts.mjs`, the browser walkthrough's own) and takeSnapshot (`snapshot.mjs`).
//
// It works the window as a person would: native menu commands through the dispatch a menu click uses, and the
// window's own controls. The only substitution is the file chooser: `native_smoke_choose` names the file the next
// one returns (every answer the runner plans lies inside the throwaway home). Print is not pressed. At each step it
// records the counts and a snapshot of the document as drawn, and writes them as the checkpoint `step-<number>`
// (`native_smoke_checkpoint`, no store copy). Once per launch it reads the menu the app built
// (`native_smoke_menu_items`) and writes it as the checkpoint `menu`; with the plan's `show_window` (the runner's
// --show-window) it first has the app bring its own window to the front (`native_smoke_show_window`), waits for the
// page to report itself visible, writes the outcome as the checkpoint `window`, and at each step waits for a drawn
// frame of the 3D view before the record. A step whose control is missing or disabled is recorded as where a
// person stops, with the reason the window gives, and the journey's later steps as not reached. It judges nothing.
// With the plan's `attended` (the runner's --attended) it makes only the start, writes the checkpoint `start` and then
// takes no step and touches nothing until the launch ends (attendedStart): it stops the page's file fields and the
// agent's Start, file drops and file field changes (installAttendedGuards) and records, with times, what the launch
// stopped and the counts on screen whenever the page settles (observeAttended); the build itself logs each print it
// substitutes.
(() => {
  const ipc = window.__TAURI_INTERNALS__;
  // The scripted-run build's substitutions for a person's act (DEL-07-11 REQ-010). Each one a step uses is recorded
  // on that step, so the index can mark it: the file a chooser returns, a native menu command, a request to quit or
  // to close the main window, the print dialog, the close of a report view window.
  let substitutions = null;
  const SUBSTITUTED = {
    native_smoke_choose: (args) => ({ kind: "file chooser", what: `the next file chooser returns ${String(args.path).split("/").pop()}, named by the harness; no chooser is shown` }),
    native_smoke_menu: (args) => ({ kind: "native menu command", what: `${args.commandId} delivered through the menu's own dispatch, not by a click in the menu bar` }),
    native_smoke_request_close: (args) => ({ kind: "quit or window close request", what: args.kind === "window" ? "the main window asked to close by the window's own close request, not by a click on its close button" : "Quit asked by the menu item's own handling, not by a click in the menu bar or the keyboard shortcut" }),
    native_smoke_take_report_prints: () => ({ kind: "report print dialog", what: "the print document recorded in place of the system print dialog" }),
    native_smoke_close_report_views: () => ({ kind: "report view window close", what: "the report view window closed by the harness through the window's own API, not by a click on its close button" })
  };
  const call = (command, args) => {
    if (substitutions && SUBSTITUTED[command]) substitutions.push(SUBSTITUTED[command](args ?? {}));
    return ipc.invoke(command, args ?? {});
  };
  const log = (line) => call("native_smoke_log", { line: String(line) }).catch(() => {});
  let nonce = null;
  let T = { ui: 60000, step: 300000, solve: 900000, save: 900000 };
  // Whether this launch's window was brought to the front (--show-window) and its page then reported visible.
  let windowShown = false;
  // The act about to start, written as the `act` checkpoint: a strict chooser stop is named by it.
  const act = async (name) => {
    await log(`act: ${name}`);
    await call("native_smoke_checkpoint", { name: "act", report: { nonce, act: name, at: Date.now() }, storeSnapshot: false });
  };
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
  const byTestId = (id, root = document) => root.querySelector(`[data-testid="${CSS.escape(id)}"]`);
  const text = (id, root) => byTestId(id, root)?.textContent?.replace(/\s+/g, " ").trim() ?? null;
  const menu = (commandId) => call("native_smoke_menu", { commandId });
  const visible = (element) => Boolean(element && element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
  // What a picture made now shows of `root`, as text: the text of elements that are rendered, not inside a closed
  // details (its own summary excepted), and whose place is inside the window and inside every ancestor that clips
  // what overflows it (a scrolled table's cells out of view are not read). Null when none is shown. The notes of
  // the save-and-reopen journeys read the window only through this.
  function seenText(root) {
    if (!root || !visible(root)) return null;
    const parts = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const words = node.textContent.replace(/\s+/g, " ").trim();
      const parent = node.parentElement;
      // Text kept for assistive technology only (`.visually-hidden`) is not in the picture.
      if (!words || !parent || !visible(parent) || parent.closest(".visually-hidden")) continue;
      const closed = parent.closest("details:not([open])");
      if (closed && parent.closest("summary")?.parentElement !== closed) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const box = range.getBoundingClientRect();
      if (box.width === 0 || box.height === 0 || !insideClips(parent, box)) continue;
      // Text an ellipsis cuts is drawn only in part: said as cut, so a note never quotes a word the picture
      // does not show whole.
      parts.push(cutByEllipsis(parent, root) ? `${words} [drawn cut off by an ellipsis]` : words);
    }
    return parts.join(" ").replace(/\s+/g, " ").trim() || null;
  }
  /** Where keyboard focus is, read from the page (focus rings are not drawn in the pictures). */
  function focusSays() {
    const at = document.activeElement;
    if (!at || at === document.body || at === document.documentElement) return "keyboard focus is on the document's body (read from the page; focus is not drawn in the picture)";
    const named = at.getAttribute("data-testid") ?? at.closest("[data-testid]")?.getAttribute("data-testid") ?? at.tagName.toLowerCase();
    return `keyboard focus is on ${at.tagName.toLowerCase()} ${named}${at.getAttribute("data-cell") ? ` (cell ${at.getAttribute("data-cell")})` : ""} (read from the page; focus is not drawn in the picture)`;
  }
  /** Whether `element`, or an ancestor up to `root`, draws its text cut off by an ellipsis (its text is wider
   * than its box and its style ends overflowing text with one). */
  function cutByEllipsis(element, root) {
    for (let node = element; node; node = node.parentElement) {
      const style = getComputedStyle(node);
      if (style.textOverflow === "ellipsis" && node.scrollWidth > node.clientWidth + 1) return true;
      if (node === root) break;
    }
    return false;
  }
  /** Whether the middle of `box` lies inside the window and inside every ancestor of `element` that clips overflow. */
  function insideClips(element, box) {
    const x = (box.left + box.right) / 2, y = (box.top + box.bottom) / 2;
    if (x < 0 || y < 0 || x > window.innerWidth || y > window.innerHeight) return false;
    for (let node = element; node && node !== document.documentElement; node = node.parentElement) {
      const style = getComputedStyle(node);
      if (!/(auto|scroll|hidden|clip)/.test(`${style.overflowX} ${style.overflowY}`)) continue;
      const clip = node.getBoundingClientRect();
      if (x < clip.left || x > clip.right || y < clip.top || y > clip.bottom) return false;
    }
    return true;
  }
  const disabledReason = (element) => {
    const described = element.getAttribute("aria-describedby");
    const fromIds = described ? described.split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ").trim() : "";
    return fromIds || element.getAttribute("title") || "no reason given";
  };

  async function waitFor(label, probe, timeoutMs = T.step) {
    const started = Date.now();
    for (;;) {
      const value = probe();
      if (value) return value;
      const elapsed = Date.now() - started;
      if (elapsed > timeoutMs) throw new Error(`nothing showed ${label} within ${Math.round(elapsed / 1000)} s`);
      await sleep(100);
    }
  }
  // A step acts as a person does: only on what is shown, never inside a section or form left closed (a query can find
  // a control there, a person cannot). `acted` collects, for the step's record, each control used and that it was
  // shown and in no closed section at that moment.
  let acted = null;
  const closedSection = (element) => {
    const details = element.closest("details:not([open])");
    const summary = element.closest("summary");
    if (details && !(summary && summary.parentElement === details)) return `the closed section "${details.querySelector(":scope > summary")?.textContent?.replace(/\s+/g, " ").trim() ?? "untitled"}"`;
    if (element.closest("[hidden], [inert], [aria-hidden='true']")) return "a hidden or inert part of the page";
    return null;
  };
  function acting(element, name) {
    const closed = closedSection(element);
    if (closed) throw new Error(`${name} is inside ${closed}: a person opens it first`);
    if (!visible(element)) throw new Error(`${name} is not shown`);
    if (acted) acted.push({ control: name, shown: true, in_closed_section: false });
    return element;
  }
  // The control a person would press: missing, hidden, closed away or disabled is where they stop, with the reason.
  async function control(id, { root, timeoutMs = T.ui } = {}) {
    const found = await waitFor(`the control ${id}`, () => { const item = byTestId(id, root); return visible(item) ? item : null; }, timeoutMs).catch(() => null);
    if (!found) {
      const present = byTestId(id, root);
      const closed = present && closedSection(present);
      throw new Error(closed ? `the control ${id} is inside ${closed}: a person opens it first` : present ? `the control ${id} is on the page but not shown` : `the window shows no control ${id}`);
    }
    if (found.disabled || found.getAttribute("aria-disabled") === "true") throw new Error(`the control ${id} is disabled: "${disabledReason(found)}"`);
    return acting(found, id);
  }
  async function press(id, options) {
    (await control(id, options)).click();
    await settle();
  }
  const sectionShown = (section) => visible(byTestId(`workspace-section-${section}`));
  async function showSection(section) {
    await settle();
    if (sectionShown(section)) return;
    await menu(`view.section.${section}`);
    await waitFor(`the ${section} section`, () => sectionShown(section), T.ui);
  }
  function setValue(target, value) {
    // A value is entered only in a field, a list or a text area; anything else is named, never the browser's setter error.
    if (!(target instanceof HTMLInputElement || target instanceof HTMLSelectElement || target instanceof HTMLTextAreaElement)) {
      throw new Error(`a value is entered only in a field, a list or a text area, not in ${target?.tagName?.toLowerCase() ?? "nothing"}${target?.getAttribute?.("data-testid") ? ` (${target.getAttribute("data-testid")})` : ""}`);
    }
    const prototype = target instanceof HTMLSelectElement ? HTMLSelectElement.prototype : target instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(prototype, "value").set.call(target, value);
    target.dispatchEvent(new Event(target instanceof HTMLSelectElement ? "change" : "input", { bubbles: true }));
  }
  const slug = (value) => String(value).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "unnamed";
  const closeOverlays = async () => {
    for (const id of ["key-results-close", "solve-progress-close"]) { const item = byTestId(id); if (visible(item)) { acting(item, id).click(); await settle(); } }
    for (const drawer of ["issues-home", "audit-boundary-drawer"]) {
      const close = byTestId(drawer) && [...byTestId(drawer).querySelectorAll("button")].find((button) => button.textContent.trim() === "Close" || button.getAttribute("aria-label") === "Close");
      if (visible(close)) { acting(close, `${drawer} Close`).click(); await settle(); }
    }
  };

  // ------------------------------------------------------------ the record of one journey

  class Journey {
    constructor(plan) {
      this.number = plan.number;
      this.name = plan.journey;
      this.count = 0;
      this.broken = null;
    }

    async capture() {
      let counts;
      try { counts = readScreenCounts(); } catch (error) { counts = { counts_error: String(error?.message ?? error) }; }
      let snapshot;
      try { snapshot = windowShown ? await drawnSnapshot() : await takeSnapshot(); } catch (error) { snapshot = null; counts.snapshot_error = String(error?.message ?? error); }
      return { ...counts, snapshot, window_shown: windowShown, page_visibility: document.visibilityState };
    }

    async write(record) {
      await call("native_smoke_checkpoint", { name: `step-${record.number}`, report: { nonce, ...record }, storeSnapshot: false });
    }

    /** Does `action`, then records the screen. An action may return what it found, which joins the note. */
    async step(step, note, action) {
      this.count += 1;
      const record = { journey: this.name, number: this.number * 100 + this.count, step, note };
      if (this.broken) {
        await this.write({ ...record, not_reached: true });
        return;
      }
      await act(`${this.name}: ${step}`);
      substitutions = [];
      acted = [];
      try {
        const found = action ? await action() : undefined;
        if (typeof found === "string" && found) record.note = `${note}: ${found}`;
        // Let transitions and the canvas settle before the record.
        await sleep(350);
        Object.assign(record, await this.capture());
      } catch (error) {
        this.broken = step;
        record.failed = String(error?.message ?? error).split("\n")[0].slice(0, 400);
        Object.assign(record, await this.capture());
      }
      record.substitutions = substitutions;
      record.acted_on = acted;
      substitutions = null;
      acted = null;
      await this.write(record);
    }

    /** Steps that apply only where the page scrolls further: scroll, record, up to `screens` times. */
    async scrolled(step, note, screens = 2, within) {
      for (let index = 1; index <= screens; index += 1) {
        if (this.broken || !scrollLongestRegion({ count: 1, scope: within ?? null })) return;
        await this.step(`${step}-scroll${index}`, `${note}, scrolled ${index} screen${index === 1 ? "" : "s"} down`);
      }
    }
  }

  // ------------------------------------------------------------ the window and the menu (once per launch)

  // With the window shown: the page visible first, then a snapshot whose 3D view read a drawn frame, tried up to
  // three times, half a second apart; the last attempt is kept, and the notes say how many were made.
  async function drawnSnapshot() {
    await waitFor("the page reported visible", () => document.visibilityState === "visible", 5000).catch(() => null);
    let snapshot = null;
    let attempts = 0;
    while (attempts < 3) {
      attempts += 1;
      snapshot = await takeSnapshot({ frameTimeoutMs: 5000 });
      if (snapshot.view_3d !== "not captured") break;
      await sleep(500);
    }
    if (attempts > 1) snapshot.notes.push(`the 3D view was read ${attempts} times for a drawn frame (${snapshot.view_3d} at the last)`);
    return snapshot;
  }
  async function showWindow() {
    const record = { nonce, at: Date.now() };
    try {
      record.window = await call("native_smoke_show_window");
      const started = Date.now();
      const visible = await waitFor("the page reported visible", () => document.visibilityState === "visible", 10000).then(() => true, () => false);
      record.waited_ms = Date.now() - started;
      record.page_visibility = document.visibilityState;
      record.focus = document.hasFocus() ? "held" : "not held";
      windowShown = Boolean(record.window?.visible) && visible;
    } catch (error) {
      record.error = String(error?.message ?? error).slice(0, 400);
    }
    await log(`window: ${JSON.stringify(record)}`);
    await call("native_smoke_checkpoint", { name: "window", report: record, storeSnapshot: false });
  }
  async function readMenu() {
    const record = { nonce, read_when: "once, when the shell first showed and before the journey's first step" };
    try { record.menus = await call("native_smoke_menu_items"); } catch (error) { record.error = String(error?.message ?? error).slice(0, 400); }
    await call("native_smoke_checkpoint", { name: "menu", report: record, storeSnapshot: false });
  }

  // ------------------------------------------------------------ the attended launch's guards and records

  // In an attended launch only, before the handover. Each act the launch stops, and each substitution the build
  // performs while the attendant works, is recorded with its time in the checkpoint `substitutions` (rewritten whole
  // on each, at most ATTENDED_LIMITS.substitutions of them); the runner marks each on the capture that follows it.
  const ATTENDED_LIMITS = { substitutions: 2000 };
  const STOPPED_FILE_PANEL = "The launch stopped this control from opening the system's file panel.";
  const STOPPED_FILE_DROP = "The launch stopped a file dropped on the window from reaching the page.";
  const STOPPED_FILE_CHANGE = "The launch stopped a file given to this field from reaching the page, and cleared the field.";
  const STOPPED_AGENT_START = "The launch stopped this control from starting the embedded agent: an attended launch has no scripted provider, and no other provider is used.";
  const attendedSubstitutions = [];
  const substituted = (item) => {
    if (attendedSubstitutions.length >= ATTENDED_LIMITS.substitutions) return;
    attendedSubstitutions.push({ at: Date.now(), ...item });
    call("native_smoke_checkpoint", { name: "substitutions", report: { nonce, substitutions: attendedSubstitutions }, storeSnapshot: false }).catch(() => {});
  };
  const accessibleName = (element) => String(element?.labels?.[0]?.textContent ?? element?.getAttribute?.("aria-label") ?? element?.textContent ?? "").replace(/\s+/g, " ").trim().slice(0, 200) || "an unnamed control";
  const fileInputOf = (target) => {
    if (typeof target?.closest !== "function") return null;
    if (target.matches('input[type="file"]')) return target;
    const control = target.closest("label")?.control;
    return control && typeof control.matches === "function" && control.matches('input[type="file"]') ? control : null;
  };
  // A page file field (Import hanger library, Proposal file) would open the system's file panel, which the strict
  // chooser does not govern: every activation of one is stopped. A click on the field or on its label (which is how
  // a keyboard press reaches it too) has its default prevented in the capture phase, before anything else sees it,
  // and showPicker on a file field does nothing. The embedded agent's Start agent is stopped the same way: only the
  // agent journeys' scripted provider (a loopback stand-in their own runner starts) may be used, and an attended launch
  // has none, so no provider, model, key, network or sign-in is reached from its pane. A file reaches the page by
  // two other ways, and each is stopped in the capture phase before the page's own handlers: a drag carrying files
  // (dragenter, dragover and drop on the window, with the drop's default prevented so the web view opens nothing), and
  // a change of a file field (its change and input events, the field cleared). Each stop is recorded. The guards are
  // installed as soon as the plan says the launch is attended, before the window is brought to the front and before
  // the start; nothing else on the page is changed.
  const agentStartOf = (target) => {
    if (typeof target?.closest !== "function") return null;
    const button = target.closest('section[aria-label="Embedded agent"] button');
    return button && String(button.textContent ?? "").trim() === "Start agent" ? button : null;
  };
  const guards = { installed: [], at: null, error: null };
  function installAttendedGuards() {
    document.addEventListener("click", (event) => {
      const input = fileInputOf(event.target);
      const start = input ? null : agentStartOf(event.target);
      if (!input && !start) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (input) substituted({ kind: "file panel stopped by the launch", control: accessibleName(input), what: STOPPED_FILE_PANEL });
      else substituted({ kind: "agent start stopped by the launch", control: "Embedded agent: Start agent", what: STOPPED_AGENT_START });
    }, true);
    const carriesFiles = (event) => {
      const types = event.dataTransfer?.types;
      return Boolean(types && Array.from(types).includes("Files")) || (event.dataTransfer?.files?.length ?? 0) > 0;
    };
    for (const type of ["dragenter", "dragover", "drop"]) {
      window.addEventListener(type, (event) => {
        if (!carriesFiles(event)) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        try { if (event.dataTransfer) event.dataTransfer.dropEffect = "none"; } catch { /* read-only in some events */ }
        if (type === "drop") substituted({ kind: "file drop stopped by the launch", control: accessibleName(fileInputOf(event.target) ?? event.target), what: STOPPED_FILE_DROP });
      }, true);
    }
    for (const type of ["change", "input"]) {
      document.addEventListener(type, (event) => {
        const input = typeof event.target?.matches === "function" && event.target.matches('input[type="file"]') ? event.target : null;
        if (!input) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        try { input.value = ""; } catch { /* a field that cannot be cleared is still kept from the page */ }
        if (type === "change") substituted({ kind: "file field change stopped by the launch", control: accessibleName(input), what: STOPPED_FILE_CHANGE });
      }, true);
    }
    const Input = typeof HTMLInputElement === "function" ? HTMLInputElement : null;
    const showPicker = Input?.prototype?.showPicker;
    if (typeof showPicker === "function") {
      Input.prototype.showPicker = function attendedShowPicker() {
        if (this.type === "file") { substituted({ kind: "file panel stopped by the launch", control: accessibleName(this), what: STOPPED_FILE_PANEL }); return undefined; }
        return showPicker.call(this);
      };
    }
  }

  // The application's own report of the words and controls on screen while the attendant works: readScreenCounts, the
  // count a scripted step records, read whenever the page settles after a change and written with its time as the
  // checkpoint `observed-<n>`. It reads and changes nothing: no press, focus, scroll or resize, and no document
  // snapshot (takeSnapshot dispatches a resize to have the 3D view draw, which a record must not). A change is a
  // mutation anywhere in the document, a scroll or a resize of the window; a record follows once the page has been
  // quiet for quiet_ms, no sooner than min_gap_ms after the previous record and no later than max_wait_ms after the
  // first change it covers; one is taken at the handover. At most `records` records, each at most `record_bytes`
  // (the controls list is cut to fit and says so). Each record says when the first change it covers came
  // (`covers_from`), and the first change after a record is written at once as the checkpoint `pending` (the record it
  // follows and its time), so that a capture taken after a change no record yet covers is known not to match the last
  // record. The report prints the build substitutes for the system print dialog are not taken here: the build appends
  // each to the run's print log at the instant it is recorded (native_smoke.rs record_report_print).
  const OBSERVED = { quiet_ms: 800, min_gap_ms: 1500, max_wait_ms: 5000, records: 1200, record_bytes: 256 * 1024 };
  function observedRecord(n, coversFrom) {
    let counts;
    try { counts = readScreenCounts(); } catch (error) { counts = { counts_error: String(error?.message ?? error).slice(0, 400) }; }
    const report = { nonce, n, at: Date.now(), covers_from: coversFrom, page_visibility: document.visibilityState, ...counts };
    if (n === OBSERVED.records) report.last = `the bound of ${OBSERVED.records} records was reached: no later record is made`;
    if (Array.isArray(report.controls) && JSON.stringify(report).length > OBSERVED.record_bytes) {
      const all = report.controls.length;
      let kept = all;
      while (kept > 0 && JSON.stringify({ ...report, controls: report.controls.slice(0, kept) }).length > OBSERVED.record_bytes - 200) kept = Math.floor(kept * 0.9);
      report.controls = report.controls.slice(0, kept);
      report.controls_cut = `${kept} of ${all} controls kept, to keep the record within ${OBSERVED.record_bytes} bytes`;
    }
    return report;
  }
  function observeAttended() {
    let n = 0;
    let last = 0;
    let first = null;
    let timer = null;
    const record = () => {
      timer = null;
      const coversFrom = first;
      first = null;
      if (n >= OBSERVED.records) return;
      n += 1;
      const report = observedRecord(n, coversFrom);
      last = report.at;
      call("native_smoke_checkpoint", { name: `observed-${n}`, report, storeSnapshot: false }).catch(() => {});
    };
    const changed = () => {
      const now = Date.now();
      if (first === null) {
        first = now;
        // The page has changed since record n: until a record covers it, the last record may not match the page.
        call("native_smoke_checkpoint", { name: "pending", report: { nonce, after: n, at: now }, storeSnapshot: false }).catch(() => {});
      }
      if (n >= OBSERVED.records) return;
      if (timer !== null) clearTimeout(timer);
      const due = Math.max(Math.min(now + OBSERVED.quiet_ms, first + OBSERVED.max_wait_ms), last + OBSERVED.min_gap_ms);
      timer = setTimeout(record, Math.max(0, due - now));
    };
    record();
    new MutationObserver(changed).observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true });
    document.addEventListener("scroll", changed, { capture: true, passive: true });
    window.addEventListener("resize", changed, { passive: true });
  }

  // ------------------------------------------------------------ the attended launch's start (run.mjs --attended)

  // The start and nothing after it. With the plan's `open` (a journey's `place` and `open`), the prepared project is
  // opened by the File menu exactly as that journey opens it (openPrepared, its own action, no step recorded), and any
  // chooser answer left queued is cleared, so the attendant's own chooser meets the strict chooser. The checkpoint
  // `start` records what was done, then the driver takes no step and touches nothing, and only records (observeAttended): the promise never settles, so
  // native_smoke_finish is never called. A failed start is recorded, and the app is then ended by native_smoke_finish.
  async function attendedStart(journey, plan) {
    const record = { nonce, attended: true, start: plan.start ?? null, at: Date.now(), window_shown: windowShown, page_visibility: document.visibilityState, opened: null, substitutions: [], unused_answers: null };
    try {
      if (plan.open) {
        substitutions = [];
        try {
          const opening = { step: async (step, note, action) => { record.opened = { step, note, outcome: (await action()) ?? null }; } };
          await openPrepared(opening, plan, `the start of ${plan.start}`);
        } finally {
          record.substitutions = substitutions ?? [];
          substitutions = null;
          record.unused_answers = await call("native_smoke_clear_choices");
        }
      }
      record.ok = true;
    } catch (error) {
      record.ok = false;
      record.error = String(error?.message ?? error).split("\n")[0].slice(0, 400);
    }
    if (record.ok) {
      if (guards.error) { record.ok = false; record.error = `the launch's guards could not be installed: ${guards.error}`; }
      else { record.guards = guards.installed; record.guards_installed_at = guards.at; }
    }
    record.ready_at = Date.now();
    await call("native_smoke_checkpoint", { name: "start", report: record, storeSnapshot: false });
    if (!record.ok) throw new Error(`the attended start failed: ${record.error}`);
    observeAttended();
    await log("attended: the start is made; the driver takes no further step and only records");
    return new Promise(() => {});
  }

  // ------------------------------------------------------------ shared acts

  const solveOutcome = () => {
    for (const id of ["solve-progress-failure", "solve-progress-refusal", "solve-progress-cancellation", "solve-progress-result-too-large"]) {
      const shown = byTestId(id);
      if (visible(shown)) return { failed: `the solve did not complete: ${shown.textContent.replace(/\s+/g, " ").trim().slice(0, 300)}` };
    }
    const completed = byTestId("solve-progress-completed");
    return visible(completed) ? { completed: completed.textContent.replace(/\s+/g, " ").trim() } : null;
  };
  async function pressRun() {
    await closeOverlays();
    await press("toolbar-run");
    return "Run pressed in the toolbar";
  }
  // The solve's phases as the page shows them, timed from Run: the Solve panel's state before its job reports
  // ("Starting"), each job event it lists (state and message, in the order listed), and the outcome line. Neither the
  // panel nor the native job record it shows carries a time, so the clock is the page's own, read on every change of
  // the document (a MutationObserver, which runs whether or not the page draws; a timer or an animation frame is
  // slowed or stopped in a hidden page). Events listed in the same change are first seen together and cannot be told
  // apart: such a phase reads 0.0 s.
  function watchSolvePhases(startedAt) {
    const seen = [];
    const keys = new Set();
    const note = (key, label) => { if (keys.has(key)) return; keys.add(key); seen.push({ label, at: Date.now() - startedAt }); };
    const read = () => {
      const panel = byTestId("solve-progress-panel");
      if (!panel) return;
      if (panel.getAttribute("data-state") === "starting") note("starting", "Starting");
      [...panel.querySelectorAll('[data-testid="solve-progress-events"] li[data-event-id]')].forEach((item, index) =>
        note(`event:${index}:${item.getAttribute("data-event-id")}`, item.textContent.replace(/\s+/g, " ").trim().slice(0, 100)));
      if (byTestId("solve-progress-completed")) note("outcome", "the outcome");
    };
    const observer = new MutationObserver(read);
    observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["data-state"] });
    read();
    return () => { read(); observer.disconnect(); return seen; };
  }
  /** "(N s after Run: phase A a s, phase B b s, …)": each phase's time from its first sight to the next's. */
  function phaseClock(totalMs, seen) {
    const s = (ms) => (Math.round(ms / 100) / 10).toFixed(1);
    const ending = seen.findIndex((phase) => phase.label === "the outcome");
    const phases = [{ label: "Run pressed", at: 0 }, ...(ending >= 0 ? seen.slice(0, ending) : seen)];
    const end = ending >= 0 ? seen[ending].at : totalMs;
    const parts = phases.map((phase, index) => `${phase.label} ${s((index + 1 < phases.length ? phases[index + 1].at : end) - phase.at)} s`);
    return `${s(totalMs)} s after Run: ${parts.join(", ")}${ending >= 0 ? "" : "; the outcome line was not seen"}`;
  }
  async function awaitSolve() {
    const outcome = await waitFor("the solve's outcome", solveOutcome, T.solve);
    if (outcome.failed) throw new Error(outcome.failed);
    return outcome.completed;
  }
  async function openStage(stage) {
    await closeOverlays();
    await press(`rail-stage-${stage}`);
  }
  async function scrollTo(element, block = "end") {
    element.scrollIntoView({ block, inline: "nearest" });
    await sleep(100);
  }

  // ------------------------------------------------------------ journeys

  // A. Solve and read results, on the bundled demonstration model.
  async function solveAndResults(journey, plan) {
    await journey.step("first-open", "The application as first opened, with its demonstration model");
    await journey.step("run", "Run pressed on the demonstration model", pressRun);
    await journey.step("solve-progress", "The solve's progress, once it ended", awaitSolve);
    await journey.step("solve-progress-details", "The ended solve's Details opened", async () => {
      const details = byTestId("solve-progress-details");
      if (!visible(details)) return "no Details on the card";
      details.open = true;
      await sleep(300);
      return `${details.querySelectorAll("li").length} event(s)`;
    });
    await journey.step("solve-progress-escape", "Escape pressed on the ended solve card's Close, then where focus went", async () => {
      if (!visible(byTestId("solve-progress-panel"))) return "the card is not open";
      const close = byTestId("solve-progress-close");
      if (!visible(close)) return "the card shows no Close";
      close.focus();
      close.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await sleep(300);
      const focused = document.activeElement;
      const where = focused === document.body || !focused ? "the page's body" : focused.getAttribute("data-testid") || focused.getAttribute("aria-label") || focused.tagName;
      return `${visible(byTestId("solve-progress-panel")) ? "the card stayed open" : "the card closed"}; focus on ${where}`;
    });
    await journey.step("results-stage", "The Results stage as first shown", async () => {
      await openStage("results");
      await waitFor("the results table's rows", () => document.querySelector('[data-testid^="result-row-"]'), T.step);
    });
    // Each table or panel in the Results section, scrolled to its foot.
    const section = byTestId("workspace-section-results");
    let root = section;
    while (root && root.children.length === 1) root = root.children[0];
    const panels = root ? [...root.children].filter((panel) => visible(panel) && panel.getBoundingClientRect().height > 0) : [];
    const names = new Set();
    for (const panel of panels) {
      const heading = panel.querySelector("h2, h3, legend, caption")?.textContent?.trim();
      let name = slug(panel.getAttribute("data-testid") || panel.getAttribute("aria-label") || heading || panel.className);
      while (names.has(name)) name = `${name}-2`;
      names.add(name);
      await journey.step(`panel-${name}`, `Results: ${heading || name}, scrolled to its foot`, async () => { await scrollTo(panel, "end"); });
    }
    await journey.step("filter-support", `The results filter used to find the rows of ${plan.support_text}`, async () => {
      const input = await control("result-filter-input");
      await scrollTo(input, "center");
      input.focus();
      setValue(input, plan.support_text);
      await sleep(500);
      return text("result-filter-summary") ?? "no filter summary shown";
    });
    await journey.step("row-chosen", "A row of the filtered results chosen", async () => {
      const row = await waitFor("a result row", () => [...document.querySelectorAll('tr[data-testid^="result-row-"]')].find(visible), T.ui).catch(() => null);
      if (!row) throw new Error(`the filter shows no row: ${text("result-filter-empty") ?? text("result-filter-summary") ?? "no reason shown"}`);
      acting(row, row.getAttribute("data-testid")).click();
      await sleep(300);
      return row.getAttribute("data-testid");
    });
    await journey.step("row-in-viewport", "The chosen row's location in the viewport (Both view)", async () => {
      const both = byTestId("view-switch-both");
      if (both && both.getAttribute("aria-pressed") !== "true") await press("view-switch-both");
      return text("status-selection") ?? "";
    });
    await journey.step("key-results", "Key results opened", async () => {
      if (!visible(byTestId("key-results-panel"))) await press("key-results-open");
      await waitFor("the Key results panel", () => visible(byTestId("key-results-panel")), T.ui);
    });
    for (const action of ["ratio", "deflection", "support", "contact", "results-table", "stress-ratio-table", "displacement-extremes"]) {
      await journey.step(`key-results-${action}`, `Key results: ${action.replace(/-/g, " ")}`, async () => {
        if (!visible(byTestId("key-results-panel"))) await press("key-results-open");
        const button = await waitFor(`key-results-${action}`, () => { const item = byTestId(`key-results-${action}`); return visible(item) ? item : null; }, T.ui).catch(() => null);
        if (!button) throw new Error(`Key results shows no ${action} view control`);
        // An unavailable view is pressed too: it says why, which is what a person meets.
        acting(button, `key-results-${action}`).click();
        await sleep(400);
        // An unavailable view says why and does nothing else: recorded, not a stop.
        return byTestId(`key-results-${action}-reason`)?.textContent?.trim() ?? text("key-results-status") ?? "";
      });
    }
    await journey.step("evidence-tab", "The Results stage's Evidence tab", async () => {
      await closeOverlays();
      await press("stage-tab-evidence");
    });
    await journey.scrolled("evidence-tab", "The Evidence tab");
    await journey.step("analyze-page", "The Analyze page after the solve", async () => { await closeOverlays(); await showSection("solve"); });
    await journey.scrolled("analyze-page", "The Analyze page", 3);
    await journey.step("issues-drawer", "The Issues drawer, from the status bar", async () => { await press("issues-drawer-toggle"); });
    await journey.scrolled("issues-drawer", "The Issues drawer", 2, '[data-testid="issues-home"]');
  }

  // ---- loads-unit-kept (journey 29), a bounded block: its function and its own table, read by the dispatch below.
  // On the reference system opened as a model document: Add load under RS-SUS, 714.125 entered, kN chosen in the
  // unit list (the unit catalog the launched app reads), then the direction turned to global Z; the form, then the
  // load queued and Review changes. It judges nothing: the pictures show the unit the form and the queued change hold.
  async function loadsUnitKept(journey, plan) {
    const flat = (element) => (element?.textContent ?? "").replace(/\s+/g, " ").trim();
    const field = (id) => byTestId(id)?.value ?? "absent";
    await openPrepared(journey, plan, "the reference system");
    await journey.step("entered", "Add load under RS-SUS: 714.125 entered and kN chosen in the unit list, the direction not yet turned", async () => {
      await openStage("loads");
      await press("load-manager-case-load:RS-SUS");
      await press("load-manager-add-load");
      setValue(await control("load-manager-create-primitive-magnitude"), "714.125");
      const unit = await control("load-manager-create-primitive-unit");
      await waitFor("kN among the unit list's options", () => [...unit.options].some((option) => option.value === "kN"), T.ui);
      setValue(unit, "kN");
      await settle();
      await scrollTo(byTestId("load-manager-add-load-form"), "start");
      return `unit ${field("load-manager-create-primitive-unit")}, direction ${field("load-manager-create-primitive-direction")}`;
    });
    await journey.step("direction-turned", "The direction turned to global Z: the unit the form then holds", async () => {
      setValue(await control("load-manager-create-primitive-direction"), "global_z");
      await settle();
      await scrollTo(byTestId("load-manager-add-load-form"), "start");
      return `unit ${field("load-manager-create-primitive-unit")}, direction ${field("load-manager-create-primitive-direction")}, magnitude ${field("load-manager-create-primitive-magnitude")}`;
    });
    await journey.step("queued", "Queued, and shown in Review changes: the unit the queued load holds", async () => {
      await waitFor("Queue load enabled", () => { const item = byTestId("queue-create-primitive-intent"); return visible(item) && !item.disabled ? item : null; }, T.ui);
      await press("queue-create-primitive-intent");
      await openStage("model");
      if (byTestId("workspace-review")?.getAttribute("aria-pressed") !== "true") await press("workspace-review");
      const review = byTestId("operation-tab-review");
      if (visible(review) && review.getAttribute("aria-pressed") !== "true") { acting(review, "operation-tab-review").click(); await settle(); }
      const queued = await waitFor("the queued load in Review changes", () => { const item = document.querySelector('[data-testid^="apply-intent-"]'); return visible(item) ? item : null; }, T.ui);
      const card = queued.closest("article");
      await scrollTo(card ?? queued, "center");
      return flat(card).slice(0, 400);
    });
  }
  const LOADS_CHOICES_JOURNEYS = { "loads-unit-kept": loadsUnitKept };
  // ---- end of loads-unit-kept

  // Open in a window (report_view.rs), pressed as a person does. The build records what the view window's protocol
  // served it (native_smoke_take_report_views), not what WebKit drew. The step fails unless the window opened and was
  // served the rendered document (its SHA-256 the render's). The window is then closed (native_smoke_close_report_views,
  // a substitution) and its leaving the window registry confirmed, so that later steps and captures show the main window.
  async function openViewWindow() {
    await press("rendered-report-open-window");
    const status = await waitFor("the window's outcome", () => { const now = text("rendered-report-view-status"); return now && !/^Opening/.test(now) ? now : null; }, T.step);
    if (status !== "Report opened in a window.") throw new Error(`the report window did not open: ${status}`);
    const views = [];
    const started = Date.now();
    for (;;) {
      views.push(...(await call("native_smoke_take_report_views")));
      if (views.some((view) => view.document_served) || Date.now() - started > T.ui) break;
      await sleep(250);
    }
    const served = views.find((view) => view.document_served);
    if (!served) throw new Error(`the report window was not served its document within ${Math.round(T.ui / 1000)} s (${views.length} record(s))`);
    const rendered = /[0-9a-f]{64}/.exec(text("rendered-report-hash") ?? "")?.[0] ?? null;
    if (served.document_sha256_hex !== rendered) throw new Error(`the report window was served a document of SHA-256 ${served.document_sha256_hex}, not the render's ${rendered ?? "(no hash shown)"}`);
    const closed = await call("native_smoke_close_report_views");
    if (!Array.isArray(closed) || !closed.includes(served.window_label)) throw new Error(`the report window ${served.window_label} was not closed (closed: ${JSON.stringify(closed)})`);
    return `${status} ${served.window_label} ${served.kind}: wrapper ${served.wrapper_served ? "served" : "not served"}, document served (${served.document_byte_count} B, SHA-256 ${served.document_sha256_hex}, the render's); closed ${closed.join(", ")}`;
  }

  // Render report with its defaults (the local-private box clear), as a person first presses it: one picture while it
  // works, one when it has settled, and one of the Report packet column beside it.
  async function renderDefault(journey) {
    await journey.step("render-default-working", "Render report pressed with its defaults: the window while it works", async () => {
      const intent = await control("rendered-report-local-private-intent", { timeoutMs: T.step });
      if (intent.checked) { intent.click(); await waitFor("the local-private intent cleared", () => !byTestId("rendered-report-local-private-intent")?.checked, T.ui); }
      const render = await control("rendered-report-render", { timeoutMs: T.step });
      await scrollTo(render, "center");
      render.click();
      await sleep(400);
      return text("rendered-report-render") ?? "";
    });
    await journey.step("render-default", "Render report with its defaults: what the window says", async () => {
      await waitFor("the render settled", () => !/Rendering/.test(byTestId("rendered-report-render")?.textContent ?? "")
        && (byTestId("rendered-report-hash") || byTestId("rendered-report-error") || byTestId("rendered-report-route") || byTestId("rendered-report-redaction-summary")), T.save);
      const said = byTestId("rendered-report-withheld") ?? byTestId("rendered-report-redaction-summary") ?? byTestId("rendered-report-hash");
      if (said) await scrollTo(said, "center");
      return said?.textContent?.replace(/\s+/g, " ").trim().slice(0, 400) ?? "";
    });
    await journey.step("report-packet", "The Report packet column beside it", async () => {
      const packet = byTestId("report-panel");
      if (!visible(packet)) return "not on screen";
      await scrollTo(packet, "start");
      return text("report-redaction-blocked") ?? "";
    });
  }

  // B. The report, from the Review stage to a saved package.
  async function report(journey, plan) {
    await journey.step("run", "Run pressed on the demonstration model", pressRun);
    await journey.step("solved", "The solve, once it ended", awaitSolve);
    await journey.step("review-stage", "The Review stage", async () => { await openStage("review"); });
    await journey.step("report-tab", "The Report tab as first shown", async () => {
      await press("stage-tab-report");
      await waitFor("the report panel", () => byTestId("rendered-report-panel") || byTestId("report-panel"), T.step);
    });
    await journey.scrolled("report-tab", "The Report tab", 3);
    await journey.step("load-for", "“Load for…”, where the window offers it", async () => {
      const load = byTestId("c2-result-load");
      if (!visible(load)) return "not offered on this screen";
      await scrollTo(load, "center");
      acting(load, "c2-result-load").click();
      await sleep(500);
      return `pressed: ${load.textContent.trim()}`;
    });
    await journey.step("composer", "The report composer", async () => {
      const composer = await control("report-composer", { timeoutMs: T.step });
      await scrollTo(composer, "start");
    });
    await renderDefault(journey);
    await journey.step("render", "Render, local private", async () => {
      const intent = await control("rendered-report-local-private-intent", { timeoutMs: T.step });
      if (!intent.checked) { intent.click(); await waitFor("the local-private intent ticked", () => byTestId("rendered-report-local-private-intent")?.checked, T.ui); }
      const render = await control("rendered-report-render", { timeoutMs: T.step });
      await scrollTo(render, "center");
      render.click();
      await waitFor("the render's outcome", () => byTestId("rendered-report-hash") || byTestId("rendered-report-error") || byTestId("rendered-report-route"), T.save);
      await waitFor("the render settled", () => !/Rendering/.test(byTestId("rendered-report-render")?.textContent ?? ""), T.save);
      const error = text("rendered-report-error");
      if (error) throw new Error(`the render was refused: ${error}`);
      return text("rendered-report-hash") ?? "";
    });
    await journey.step("preview", "The rendered report's preview", async () => {
      const preview = await control("rendered-report-preview", { timeoutMs: T.ui });
      await scrollTo(preview, "start");
    });
    await journey.step("view-window", "Open in a window: the rendered report in a native window of its own, then closed", openViewWindow);
    await journey.step("shareable-dialog", "File > Save Shareable Report Package…: the release dialog", async () => {
      await menu("file.save-shareable-report-package");
      await waitFor("the release dialog", () => visible(byTestId("user-release-dialog")), T.step);
      return text("user-release-refusal") ?? "";
    });
    await journey.step("shareable-cancelled", "The release dialog cancelled", async () => {
      await press("user-release-cancel", { root: byTestId("user-release-dialog") ?? document });
      await waitFor("the release dialog closed", () => !byTestId("user-release-dialog"), T.ui);
    });
    await journey.step("save-package", "File > Save Report Package… (local private), its chooser answered inside the throwaway home", async () => {
      const intent = await control("report-package-private-intent", { timeoutMs: T.step });
      if (!intent.checked) { intent.click(); await waitFor("the package intent ticked", () => byTestId("report-package-private-intent")?.checked, T.ui); }
      await control("report-package-save", { timeoutMs: T.step });
      const prior = text("report-package-save-status");
      await call("native_smoke_choose", { path: plan.local_package });
      await menu("file.save-report-package");
      const saving = () => /Saving report package/.test(byTestId("report-package-save")?.textContent ?? "");
      await waitFor("the save started", () => saving() || text("report-package-save-status") !== prior, T.step);
      const status = await waitFor("the save's outcome", () => { const now = text("report-package-save-status"); return now && !saving() ? now : null; }, T.save);
      const unused = await call("native_smoke_clear_choices");
      await scrollTo(byTestId("report-package-save-status") ?? document.body, "center");
      return `${status}${unused > 0 ? ` (the queued chooser answer was not taken)` : ""}`;
    });
    await journey.step("outcome-list", "The report outputs' outcome list", async () => {
      const list = byTestId("report-output-status");
      // The list shows report output outcomes of the kinds it records (save, print); the window may show none here.
      if (!visible(list)) return "the window shows no outcome list after the package save";
      await scrollTo(list, "center");
      return `${list.querySelectorAll('[data-testid^="report-output-"][data-testid$="-text"]').length} outcome(s) listed`;
    });
  }

  // C. The Exports page after the solve, top to foot.
  async function exportsPage(journey) {
    await journey.step("run", "Run pressed on the demonstration model", pressRun);
    await journey.step("solved", "The solve, once it ended", awaitSolve);
    await journey.step("exports-page", "The Exports page, from the View menu", async () => { await closeOverlays(); await showSection("exports"); });
    await journey.scrolled("exports-page", "The Exports page", 10);
  }

  // A prepared project (run.mjs JOURNEYS `place` and `open`): the files were placed in the home before the app
  // started; it is opened here by the File menu, as a person opens it. One step, "opened".
  /** `seenOnly`: the note reads only what the step's picture shows (`seenText`); the open's outcome is waited for on
   * the Project page's line either way. */
  async function openPrepared(journey, plan, what, { seenOnly = false } = {}) {
    const outcome = (shown) => !seenOnly ? shown
      : seenText(byTestId("local-project-message")) ?? `the open ended; its line is on the Project page, not in this picture; the model tree: ${seenText(byTestId(`tree-row-project-${encodeURIComponent(open.project_id)}`)) ?? "(not shown)"}`;
    const open = plan.open;
    if (!open) throw new Error("the journey declares nothing to open");
    if (open.by === "model-document") {
      const name = open.file.split("/").pop();
      await journey.step("opened", `File > Open Model Document… of ${what} (the chooser returns the placed ${name})`, async () => {
        const before = text("local-project-message") ?? "";
        await call("native_smoke_choose", { path: open.file });
        await menu("file.open-model");
        const shown = await waitFor(`the open of ${name}`, () => {
          const now = text("local-project-message") ?? "";
          return now !== before && (now.includes(`Opened model document ${name} `) || now.includes(`refused (${name})`)) ? now : null;
        }, T.step);
        if (!shown.includes("Opened model document")) throw new Error(shown);
        await waitFor("the opened project in the model tree", () => byTestId(`tree-row-project-${encodeURIComponent(open.project_id)}`), T.step);
        return outcome(shown);
      });
    } else if (open.by === "local-project") {
      await journey.step("opened", `File > Open Most Recent Local Project of ${what}, from the store placed in the home`, async () => {
        const before = text("local-project-message") ?? "";
        await menu("file.open-local");
        const shown = await waitFor("the open's outcome", () => { const now = text("local-project-message") ?? ""; return now && now !== before ? now : null; }, T.step);
        if (open.project_id) await waitFor("the opened project in the model tree", () => byTestId(`tree-row-project-${encodeURIComponent(open.project_id)}`), T.ui).catch(() => { throw new Error(shown); });
        return outcome(shown);
      });
    } else {
      throw new Error(`the journey declares an unknown way to open: ${open.by}`);
    }
  }

  // E. A prepared project, opened: the proof that a journey can start from files placed before launch.
  async function preparedProject(journey, plan) {
    await journey.step("first-open", "The application as first opened, before the prepared project is opened");
    await openPrepared(journey, plan, "the prepared project");
    await journey.step("model-tree", "The opened project in the model tree", async () => {
      await closeOverlays();
      const row = byTestId(`tree-row-project-${encodeURIComponent(plan.open.project_id)}`);
      if (!visible(row)) await press("rail-stage-model");
      await scrollTo(byTestId(`tree-row-project-${encodeURIComponent(plan.open.project_id)}`), "start");
    });
    await journey.step("loads-stage", "The opened project's Loads stage", async () => { await openStage("loads"); });
  }

  // A copy of the local project store, written by the app through a read-only connection (the checkpoint's store
  // snapshot) as `<report>.store-<name>.store.sqlite3`; the runner reads its stored runs after the launch
  // (run.mjs storedRunEvidence). Nothing in the store is written.
  const storeCopy = (name) => call("native_smoke_checkpoint", { name: `store-${name}`, report: { nonce, store_copy: name, at: Date.now() }, storeSnapshot: true });
  // Stands in a note for the stored records the runner counts after the launch in the store copy `name` (run.mjs
  // storeCountsInNotes): what the store held at the moment of the step, not something its picture shows.
  const storeCountMark = (name) => `[store records at copy ${name}]`;
  const projectMessage = () => text("local-project-message") ?? "";

  // F. A saved project whose stored run's record binds its result rules at a revision this version does not read,
  // opened from the placed store: what the person is told, the Results stage, and a save in place.
  async function refusedStoredRun(journey, plan) {
    await openPrepared(journey, plan, "a saved project whose stored run this version does not read");
    await journey.step("project-page", "The Project page after the open, with what it says of the stored run", async () => {
      await storeCopy("after-open");
      await closeOverlays();
      await showSection("project");
      return projectMessage() || "the Project page shows no message";
    });
    await journey.step("results-stage", "The Results stage: what the window says of the run", async () => {
      await closeOverlays();
      const stage = await waitFor("the Results stage in the rail", () => { const item = byTestId("rail-stage-results"); return visible(item) ? item : null; }, T.ui);
      if (stage.disabled || stage.getAttribute("aria-disabled") === "true") {
        // Not pressed: a disabled stage is read where a person reads it, its reason shown on focus.
        acting(stage, "rail-stage-results").focus();
        await sleep(300);
        const caption = text("rail-caption-results");
        return `the Results stage is disabled: "${disabledReason(stage)}"${caption ? `; its caption: "${caption}"` : ""}`;
      }
      await openStage("results");
      const section = await waitFor("the Results section", () => { const item = byTestId("workspace-section-results"); return visible(item) ? item : null; }, T.ui);
      return section.textContent.replace(/\s+/g, " ").trim().slice(0, 400);
    });
    await journey.step("save", "File > Save Local Project: what the person is told", async () => {
      await closeOverlays();
      const before = projectMessage();
      await menu("file.save-local");
      const said = await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      await storeCopy("after-save");
      // The message is the project strip's; it is on screen only where the window shows that strip.
      return `${said}${visible(byTestId("local-project-message")) ? "" : " (this message is not on screen here: the window shows it in the Project page's strip)"}`;
    });
  }

  // DEL-07-05 REQ-019, REQ-013: the summaries an engineer reads, each value with the standing that applies to it, the
  // line above each summary, and Key results' standing line and support contact rows. Used by every journey that reads
  // a solved result's summaries.
  // A support load summary's picture: the support's name (its stepper) at the top of the pane, and,
  // inside the table's own scrolling box, its maximum and minimum rows with the column that carries the
  // first value among the checks-passed cases brought across into view (or the maximum's first column).
  async function frameSupportExtremes() {
    const box = document.querySelector(".support-load-table-scroll");
    const target = document.querySelector('[data-testid^="support-load-extreme-"][data-testid$="-checks-passed"]') ?? byTestId("support-load-extreme-max");
    if (box && target) {
      // Down: the maximum row's top just under the sticky column headings, so the maximum and the
      // minimum below it are seen together. Across: the column of the target's cell, centred.
      const boxRect = box.getBoundingClientRect(), cell = (target.closest("td") ?? target).getBoundingClientRect();
      const first = byTestId("support-load-extreme-max")?.getBoundingClientRect();
      const heading = box.querySelector("thead")?.getBoundingClientRect().height ?? 0;
      if (first) box.scrollTop += first.top - boxRect.top - heading;
      box.scrollLeft += cell.left - boxRect.left - box.clientWidth / 2 + cell.width / 2;
    }
    // The panel's own top: its heading and the support's name are seen whole, the table's box below them.
    const panel = byTestId("support-load-summary");
    if (panel) await scrollTo(panel, "start");
    await sleep(100);
  }

  async function summarySteps(journey) {
    // DEL-07-05 REQ-019: each summary's values with the standing that applies to them, and its line.
    await journey.step("support-load-summary", "The support load summary: each case's values with its numerical standing, and its line", async () => {
      await closeOverlays();
      const panel = await control("support-load-summary", { timeoutMs: T.ui });
      await scrollTo(panel, "start");
      return [text("support-load-standing-line") ?? "no standing line", text("support-load-position") ?? ""].join(" | ");
    });
    await journey.step("support-load-extremes", "The support load summary's maximum and minimum, each with its case's standing", async () => {
      await frameSupportExtremes();
      return ["Fx", "Fy", "Fz"].map((column) => text(`support-load-extreme-max-${column}`) ?? "none").join(" | ");
    });
    await journey.step("displacement-extremes", "The displacement extremes: each extreme with its case's standing, and its line", async () => {
      const panel = await control("displacement-extremes-panel", { timeoutMs: T.ui });
      await scrollTo(panel, "start");
      return text("displacement-extremes-standing-line") ?? text("displacement-extremes-no-case") ?? "no standing line";
    });
    await journey.step("displacement-extremes-table", "The displacement extremes table", async () => {
      const table = byTestId("displacement-extremes-table");
      if (table) await scrollTo(table, "start");
      return text("displacement-extremes-exclusions") ?? "no table";
    });
    // DEL-07-05 REQ-013, REQ-019: Key results' standing line, and its support contact rows with their standing.
    await journey.step("key-results", "Key results opened: its standing line", async () => {
      if (!visible(byTestId("key-results-panel"))) await press("key-results-open");
      await waitFor("the Key results panel", () => visible(byTestId("key-results-panel")), T.ui);
      return text("key-results-standing") ?? "no standing line";
    });
    await journey.step("key-results-contact", "Key results: support contact and lift-off rows in the results table, each with what is written beside it", async () => {
      if (!visible(byTestId("key-results-panel"))) await press("key-results-open");
      // Where the product offers no such view (no nonlinear support state), what it says is the step's outcome.
      const contact = byTestId("key-results-contact");
      if (visible(contact) && (contact.disabled || contact.getAttribute("aria-disabled") === "true")) return `the support contact view is not offered: "${disabledReason(contact)}"`;
      await press("key-results-contact");
      await sleep(800);
      // The panel is closed so the table's rows are seen; the kind filter it set stays until cleared below.
      await closeOverlays();
      // The kind filter's line, with the rows it shows below it.
      const shown = byTestId("results-kind-filter") ?? document.querySelector('tr[data-testid^="result-row-"]');
      if (shown) await scrollTo(shown, "start");
      const marks = [...document.querySelectorAll('[data-testid^="result-row-standing-"], [data-testid^="result-row-withheld-"]')];
      return `${marks.length} rows marked; first: ${marks[0] ? marks[0].textContent.trim() : "none"}; ${text("results-kind-filter") ?? ""}`;
    });
    await journey.step("key-results-contact-cleared", "The kind filter cleared, the table as it was", async () => {
      await closeOverlays();
      const clear = byTestId("results-kind-filter-clear");
      if (visible(clear)) { acting(clear, "results-kind-filter-clear").click(); await settle(); }
      return text("results-kind-filter") ?? "no kind filter";
    });
  }

  // G and H. A model the product solves into a state that is not checks passed in every case, opened as a model
  // document (its request's model member, as committed), solved, and its summaries read with each case's standing.
  async function standingJourney(journey, plan, what) {
    await journey.step("first-open", "The application as first opened");
    await openPrepared(journey, plan, what);
    await journey.step("run", `Run pressed on ${what}`, pressRun);
    await journey.step("solved", "The solve, once it ended", awaitSolve);
    await journey.step("results-stage", "The Results stage as first shown", async () => {
      await openStage("results");
      await waitFor("the results table's rows", () => document.querySelector('[data-testid^="result-row-"]'), T.step);
      return text("results-headline") ?? "the stage shows no headline values";
    });
    await journey.step("health-line", "The numerical health line", async () => {
      const line = await control("numerical-health-header-line", { timeoutMs: T.ui });
      await scrollTo(line, "center");
      return line.textContent.replace(/\s+/g, " ").trim().slice(0, 300);
    });
    await journey.step("health-by-case", "Numerical health by load case: each case's state and the product's own reason", async () => {
      const details = await control("numerical-health-detail", { timeoutMs: T.ui });
      if (!details.open) { acting(details.querySelector(":scope > summary"), "numerical-health-detail summary").click(); await settle(); }
      await scrollTo(details, "start");
      return details.textContent.replace(/\s+/g, " ").trim().slice(0, 900);
    });
    await journey.step("headline", "The largest values the stage opens on, each with its case's standing", async () => {
      const headline = await control("results-headline", { timeoutMs: T.ui });
      await scrollTo(headline, "start");
      return [text("results-headline-standing-line") ?? "no standing line", ...["displacement", "support-force", "support-moment"].map((item) => text(`results-headline-${item}`))].join(" | ");
    });
    await summarySteps(journey);
    // Every other support's summary, each pictured: a sensitive case may govern a value at one of them.
    for (let guard = 0; guard < 12; guard += 1) {
      const next = byTestId("support-load-next");
      if (!next || next.disabled) break;
      await journey.step(`support-load-summary-${guard + 2}`, "The support load summary of the next support, its maximum and minimum with each case's standing and any value among the checks-passed cases", async () => {
        await closeOverlays();
        acting(next, "support-load-next").click();
        await settle();
        await frameSupportExtremes();
        const seconds = [...document.querySelectorAll('[data-testid^="support-load-extreme-"][data-testid$="-checks-passed"]')].map((item) => item.textContent.trim());
        return `${text("support-load-position") ?? ""}: ${byTestId("support-load-select")?.selectedOptions?.[0]?.textContent ?? ""}; values among the checks-passed cases: ${seconds.length ? seconds.join(" | ") : "none given"}`;
      });
    }
  }

  // D. The reference system, opened as a model document and solved, then read as DEL-07-06 AC-007 "Review and export
  // results" asks: the largest displacement and support load found and chosen, a case's reaction table ordered by
  // value (its first and last pages) and exported to CSV.
  async function referenceSystem(journey, plan) {
    const flat = (element) => (element?.textContent ?? "").replace(/\s+/g, " ").trim();
    const rowIds = () => [...document.querySelectorAll('tr[data-testid^="result-row-"]')].map((row) => row.getAttribute("data-testid").slice("result-row-".length));
    const firstRowText = () => { const row = document.querySelector('tr[data-testid^="result-row-"]'); return row ? flat(row).slice(0, 240) : "no row"; };
    const rowsSettled = async (label, before) => {
      await waitFor(label, () => !byTestId("result-page-reading") && document.querySelector('tr[data-testid^="result-row-"]') && rowIds().join() !== before ? true : null, T.step);
      await sleep(300);
    };
    await journey.step("first-open", "The application as first opened");
    await openPrepared(journey, plan, "the reference system");
    await journey.step("run", "Run pressed on the reference system", pressRun);
    await journey.step("solve-progress", "The solve's progress, a minute in", async () => {
      const outcome = await waitFor("a minute of the solve, or its outcome", () => solveOutcome(), 60000).catch(() => null);
      if (outcome?.failed) throw new Error(outcome.failed);
      return outcome?.completed ?? "still running";
    });
    await journey.step("solved", "The solve, once it ended", awaitSolve);
    await journey.step("results-stage", "The Results stage as first shown", async () => {
      await openStage("results");
      await waitFor("the results table's rows", () => document.querySelector('[data-testid^="result-row-"]'), T.step);
      return text("results-headline") ?? "the stage shows no headline values";
    });
    await journey.step("health-line", "The numerical health line", async () => {
      const line = await control("numerical-health-header-line", { timeoutMs: T.ui });
      await scrollTo(line, "center");
      return line.textContent.replace(/\s+/g, " ").trim().slice(0, 300);
    });
    await journey.step("headline", "The largest values the stage opens on", async () => {
      const headline = await control("results-headline", { timeoutMs: T.ui });
      await scrollTo(headline, "center");
      return ["displacement", "support-force", "support-moment"].map((item) => text(`results-headline-${item}`)).join(" | ");
    });
    await summarySteps(journey);
    await journey.step("standing", "The result's standing, its disclosure opened", async () => {
      // The disclosure, where the route folds its standing, is opened by its summary, as a person opens it.
      const details = byTestId("result-standing-details");
      if (details && visible(details) && !details.open) { acting(details.querySelector(":scope > summary"), "result-standing-details summary").click(); await settle(); }
      const standing = await control("numerical-result-standing", { timeoutMs: T.ui });
      await scrollTo(details ?? standing, "start");
      return standing.textContent.replace(/\s+/g, " ").trim().slice(0, 300);
    });
    await journey.step("largest-displacement", "The largest displacement chosen: its node selected, its row in the displacement extremes", async () => {
      await closeOverlays();
      const headline = await control("results-headline", { timeoutMs: T.ui });
      await scrollTo(headline, "center");
      await press("results-headline-displacement-show");
      await sleep(600);
      return `${text("results-headline-displacement")}; selection: ${text("status-selection") ?? "none shown"}`;
    });
    await journey.step("largest-displacement-in-viewport", "The chosen node in the viewport (Both view)", async () => {
      const both = byTestId("view-switch-both");
      if (both && both.getAttribute("aria-pressed") !== "true") await press("view-switch-both");
      return text("status-selection") ?? "";
    });
    await journey.step("largest-support-force", "The largest support force chosen: its support selected, its rows in the support load summary", async () => {
      const headline = await control("results-headline", { timeoutMs: T.ui });
      await scrollTo(headline, "center");
      await press("results-headline-support-force-show");
      await sleep(600);
      return `${text("results-headline-support-force")}; selection: ${text("status-selection") ?? "none shown"}; summary: ${text("support-load-position") ?? ""}`;
    });
    for (const [which, label] of [["support-force", "support"], ["displacement", "node"]]) {
      await journey.step(`largest-${which}-table-view`, `The largest ${which.replace("-", " ")} chosen again in the Table view: its ${label}'s row and value in view`, async () => {
        const table = byTestId("view-switch-table");
        if (table && table.getAttribute("aria-pressed") !== "true") await press("view-switch-table");
        const headline = await control("results-headline", { timeoutMs: T.ui });
        await scrollTo(headline, "center");
        await press(`results-headline-${which}-show`);
        await sleep(600);
        const cell = document.querySelector(`${which === "displacement" ? ".displacement-extremes" : ".support-load-summary"} td[data-focused="true"]`);
        return cell ? `cell: ${cell.textContent.replace(/\s+/g, " ").trim()}; row: ${cell.closest("tr").textContent.replace(/\s+/g, " ").trim().slice(0, 200)}` : "no chosen cell shown";
      });
    }
    await journey.step("back-to-both", "The Both view again", async () => {
      const both = byTestId("view-switch-both");
      if (both && both.getAttribute("aria-pressed") !== "true") await press("view-switch-both");
    });
    // DEL-05-01 REQ-014 (KR-07): the hydrostatic test case RS-HYD as the Results stage names it.
    // The select is closed in the picture: the case list is read from the page's text, the note under it is seen.
    await journey.step("test-case-selector", "The case selector with every case shown, and the note under it naming RS-HYD as the hydrostatic test case; the selector's option list is read from the page's text", async () => {
      const select = await control("results-navigator-case-select");
      // Centred, so that the selector and the note under it are in the picture, clear of the panel's top edge.
      await scrollTo(select, "center");
      return `${[...select.options].map((item) => item.textContent).join(" | ").slice(0, 400)}; ${text("results-navigator-case-test") ?? "no test-case note"}`;
    });
    await journey.step("test-case", "RS-HYD chosen: the selector names it as the hydrostatic test case, and its test condition is stated under the selector", async () => {
      const select = await control("results-navigator-case-select");
      const option = [...select.options].find((item) => /\bRS-HYD\b/.test(item.textContent));
      if (!option) throw new Error("the case list offers no RS-HYD");
      const prior = rowIds().join();
      setValue(select, option.value);
      await rowsSettled(`the rows of ${option.textContent}`, prior);
      await scrollTo(select, "center");
      return `${option.textContent}: ${text("results-navigator-case-test") ?? "no test-case note"}; first row: ${firstRowText()}`;
    });
    await journey.step("test-case-rows", "RS-HYD still chosen: the results table's first rows, each Case cell naming the hydrostatic test case", async () => {
      const row = document.querySelector('tr[data-testid^="result-row-"]');
      if (!row) throw new Error("the results table shows no row");
      // The first row centred, so the column headings above it (Case among them) are in the picture too.
      await scrollTo(row, "center");
      const cells = [...document.querySelectorAll('[data-testid^="result-row-case-"]')].slice(0, 5).map((cell) => flat(cell));
      return `Case cells of the first ${cells.length} row(s): ${cells.join(" | ")}`;
    });
    await journey.step("reaction-table", "The results table: the Reaction rows of one load case", async () => {
      const before = rowIds().join();
      await press("result-family-reaction");
      await rowsSettled("the Reaction rows", before);
      const select = await control("results-navigator-case-select");
      const option = [...select.options].find((item) => /\bRS-OPE\b(?!-)/.test(item.textContent)) ?? [...select.options].find((item) => item.value !== "all");
      if (!option) throw new Error("the case list offers no load case");
      const prior = rowIds().join();
      setValue(select, option.value);
      await rowsSettled(`the rows of ${option.textContent}`, prior);
      await scrollTo(select, "start");
      return `${option.textContent}: ${text("result-filter-summary")}; ${text("result-page-summary")}`;
    });
    await journey.step("reaction-sorted", "The case's reactions ordered by value, largest magnitude first: the first page", async () => {
      const sort = await control("result-sort");
      const prior = rowIds().join();
      setValue(sort, "magnitude_descending");
      await rowsSettled("the rows in order of magnitude", prior);
      const table = document.querySelector('tr[data-testid^="result-row-"]')?.closest("table");
      if (table) await scrollTo(table, "start");
      return `${text("result-page-summary")}; first row: ${firstRowText()}; ${text("result-sort-rule") ?? ""}`;
    });
    await journey.step("reaction-sorted-last-page", "The same order, its last page", async () => {
      for (let guard = 0; guard < 400; guard += 1) {
        const next = byTestId("next-result-page");
        if (!next || next.disabled) break;
        const prior = rowIds().join();
        await press("next-result-page");
        await rowsSettled("the next page", prior);
      }
      const rows = document.querySelectorAll('tr[data-testid^="result-row-"]');
      const last = rows[rows.length - 1];
      if (last) await scrollTo(last, "end");
      return `${text("result-page-summary")}; last row: ${last ? flat(last).slice(0, 240) : "none"}`;
    });
    await journey.step("reaction-csv", "Export CSV of the case's reactions (saved by the app to the throwaway home's Downloads)", async () => {
      const id = "result-group-reaction-export-csv";
      const button = await control(id, { timeoutMs: T.ui });
      await scrollTo(button, "center");
      const prior = text(`${id}-status`);
      acting(button, id).click();
      const status = await waitFor(`${id} saved`, () => {
        const now = text(`${id}-status`);
        return now && now !== prior && /^(Saved |CSV export did not complete|Downloaded )/.test(now) ? now : null;
      }, T.save);
      return status;
    });
    await journey.step("report", "The Review stage's Report tab", async () => {
      await openStage("review");
      await waitFor("the report panel", () => byTestId("rendered-report-panel") || byTestId("report-panel"), T.step);
      return text("report-package-source-unavailable") ?? text("rendered-report-precondition") ?? "";
    });
    await journey.scrolled("report", "The Report tab", 2);
    await renderDefault(journey);
    await journey.step("render-private", "Render, local private", async () => {
      const intent = await control("rendered-report-local-private-intent", { timeoutMs: T.step });
      if (!intent.checked) { intent.click(); await waitFor("the local-private intent ticked", () => byTestId("rendered-report-local-private-intent")?.checked, T.ui); }
      const render = await control("rendered-report-render", { timeoutMs: T.step });
      await scrollTo(render, "center");
      render.click();
      await waitFor("the render's outcome", () => byTestId("rendered-report-hash") || byTestId("rendered-report-error") || byTestId("rendered-report-route"), T.save);
      await waitFor("the render settled", () => !/Rendering/.test(byTestId("rendered-report-render")?.textContent ?? ""), T.save);
      const error = text("rendered-report-error");
      if (error) throw new Error(`the render was refused: ${error}`);
      return text("rendered-report-hash") ?? "";
    });
    await journey.step("preview", "The rendered report's preview", async () => {
      const preview = await control("rendered-report-preview", { timeoutMs: T.ui });
      await scrollTo(preview, "start");
    });
  }

  // G. Save, reopen and quit: a saved local project reopened within the launch, and what Quit says of work entered and
  // not in the model (a queued change whose value must be entered again, a cell being typed, a drafted row). Each
  // step's note says only what its picture shows: text on a page or in a part of the window not shown is not read.
  async function saveAndReopen(journey, plan) {
    const saved = plan.open?.project_id ?? plan.bundled_project_id;
    const savedRow = () => byTestId(`tree-row-project-${encodeURIComponent(saved)}`);
    // Every note reads the window through `seenText`: what the step's picture shows.
    const shownText = (id, root) => seenText(byTestId(id, root));
    // The toolbar, which is on every screen: the project's name, and the save, backup, autosave and opening statuses.
    // The save note shows a short line; its full sentence is its title and accessible text, not on screen.
    const noteShown = () => shownText("toolbar-save-not-kept");
    const toolbarSays = () => [...["toolbar-project-name", "project-edited", "autosave-status", "backup-status", "toolbar-opening-status"].map((id) => shownText(id)), noteShown()].filter(Boolean).join(" · ");
    const prompted = () => { const prompt = byTestId("unsaved-changes-prompt"); return visible(prompt) ? prompt : null; };
    const promptSays = (prompt) => seenText(prompt) ?? "(the prompt shows no text)";
    const toRunSheet = async () => {
      await closeOverlays();
      await press("rail-stage-model");
      const table = byTestId("view-switch-table");
      if (table && table.getAttribute("aria-pressed") !== "true") await press("view-switch-table");
      await press("layout-mode-grid");
      await press("entity-grid-type-run-sheet");
      return control("run-sheet", { timeoutMs: T.ui });
    };
    await journey.step("first-open", "The application as first opened, with its demonstration model");
    if (plan.open) await openPrepared(journey, plan, "the model to save", { seenOnly: true });
    let runAt = 0;
    // The saved project's name, read from the toolbar once it is saved: whichever stage shows, the toolbar names it.
    let savedName = null;
    // The solve's phases, watched from the press of Run to the outcome (watchSolvePhases).
    let phasesSeen = () => [];
    await journey.step("run", "Run pressed", async () => { runAt = Date.now(); phasesSeen = watchSolvePhases(runAt); return pressRun(); });
    await journey.step("solved", "The solve, once it ended", async () => {
      try {
        const outcome = await awaitSolve();
        return `${outcome} (${phaseClock(Date.now() - runAt, phasesSeen())})`;
      } finally {
        phasesSeen();
      }
    });
    await journey.step("saved", "File > Save as New Local Project: the solved model saved as a local project, and the Project page's line about it", async () => {
      await closeOverlays();
      const before = projectMessage();
      const started = Date.now();
      await menu("file.new-local");
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      const took = Math.round((Date.now() - started) / 100) / 10;
      savedName = text("toolbar-project-name");
      // The save's sentence is the Project page's: shown there so that the picture holds what the note says.
      await showSection("project");
      return `the Project page says: ${shownText("local-project-message") ?? "(not shown)"} (${took} s after the command); the toolbar: ${toolbarSays()}`;
    });
    await journey.step("new-blank-dialog", "File > New Blank Project: the dialog", async () => {
      await menu("file.new-blank");
      await waitFor("the New blank project dialog", () => visible(byTestId("project-units-dialog")), T.ui);
    });
    await journey.step("blank-project", "The blank project, created", async () => {
      await press("project-units-create");
      await waitFor("the blank project in place of the saved one", () => !byTestId("project-units-dialog") && !savedRow(), T.step);
      return `the toolbar: ${toolbarSays()}`;
    });
    await journey.step("project-page", "The Project page, with its saved projects", async () => {
      await showSection("project");
      const list = await control("project-saved-list", { timeoutMs: T.ui });
      await waitFor("the saved projects listed", () => list.querySelector("button"), T.ui);
      return [...list.querySelectorAll("li")].map((item) => seenText(item)).filter(Boolean).join(" | ");
    });
    let pressedAt = 0;
    await journey.step("reopen-from-list", "The saved project's row pressed in the Project page's list: what the window says at once", async () => {
      const before = projectMessage();
      const started = Date.now();
      await press(`project-saved-open-${saved}`);
      pressedAt = started;
      await sleep(300);
      // Read from the page at that moment. The step's picture is made after the read and may show the project already open.
      const line = shownText("local-project-message");
      return `read a third of a second after the press, and not in the picture, which is made later and may show the project already open: the Project page said: ${line && projectMessage() !== before ? line : "nothing new"}; the row read: ${shownText(`project-saved-open-${saved}`) ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("reopened", "The saved project, once it opened", async () => {
      const opened = await waitFor("the saved project in the model tree", savedRow, T.step).then(() => true, () => false);
      if (!opened) throw new Error(`the saved project did not open: ${projectMessage()}`);
      const openedAfter = Math.round((Date.now() - pressedAt) / 100) / 10;
      // The picture is made after this note: let the window settle (the opened model's hash is computed after it
      // opens, and the toolbar says "Edited" until it is), so that the note reads what the picture shows.
      await sleep(1500);
      return `opened ${openedAfter} s after the press; read 1.5 s later, the toolbar: ${toolbarSays()}${shownText("local-project-message") ? `; the Project page says: ${shownText("local-project-message")}` : ""}`;
    });
    await journey.step("reopened-results", "The reopened project's Results stage", async () => {
      await closeOverlays();
      const stage = await waitFor("the Results stage in the rail", () => { const item = byTestId("rail-stage-results"); return visible(item) ? item : null; }, T.ui);
      if (stage.disabled || stage.getAttribute("aria-disabled") === "true") return `the Results stage is disabled: "${disabledReason(stage)}"`;
      await openStage("results");
      const section = await waitFor("the Results section", () => { const item = byTestId("workspace-section-results"); return visible(item) ? item : null; }, T.ui);
      await sleep(1500);
      return (seenText(section) ?? "").slice(0, 300);
    });
    await journey.step("enter-again-queued", "A bend's SIF typed in the Inspector and added to the review queue: a value only the person enters", async () => {
      await closeOverlays();
      await press("rail-stage-model");
      const componentRow = () => [...document.querySelectorAll('[data-testid^="tree-row-component-"]')].find(visible) ?? null;
      if (!componentRow()) {
        const group = [...document.querySelectorAll('[data-testid^="tree-group-"]')].find((item) => visible(item) && /component/i.test(item.textContent) && item.getAttribute("aria-expanded") !== "true");
        if (group) { acting(group, group.getAttribute("data-testid")).click(); await settle(); }
      }
      const row = await waitFor("a component in the model tree", componentRow, T.ui);
      acting(row, row.getAttribute("data-testid")).click();
      await settle();
      const toggle = byTestId("toggle-inspector");
      if (toggle && toggle.getAttribute("aria-expanded") !== "true") await press("toggle-inspector");
      const tab = await waitFor("the Inspector's Task tab", () => [...document.querySelectorAll('#shell-inspector [role="tab"]')].find((item) => visible(item) && item.textContent.trim() === "Task") ?? null, T.ui);
      acting(tab, "Inspector Task tab").click();
      await settle();
      if (visible(byTestId("inspector-start-task"))) await press("inspector-start-task");
      const field = await control("editor-intent-field", { timeoutMs: T.ui });
      acting(field, "editor-intent-field").click();
      await settle();
      const list = await waitFor("the property list", () => { const id = field.getAttribute("aria-controls"); return id ? document.getElementById(id) : null; }, T.ui);
      const option = await waitFor("the SIF user value property", () => list.querySelector('[role="option"][data-value="modifiers.sif_user_value.value"]'), T.ui);
      acting(option, "SIF user value").click();
      await settle();
      setValue(await control("editor-intent-value", { timeoutMs: T.ui }), "1.5");
      await settle();
      await press("queue-editor-intent");
      await sleep(400);
      return `the component chosen: ${(seenText(row) ?? "(not shown)").slice(0, 80)}; the Inspector says: ${shownText("editor-intent-panel")?.slice(0, 200) ?? "(not shown)"}`;
    });
    await journey.step("quit-with-enter-again", "Quit asked with that change queued: what the window asks of a change whose value must be entered again", async () => {
      await log("quit requested with a queued change whose stored record cannot be queued again");
      await call("native_smoke_request_close", { kind: "quit" });
      // Without a prompt the application quits here, and the launch ends at this step with no later record.
      return promptSays(await waitFor("a prompt about the queued change", prompted, 15000));
    });
    await journey.step("quit-enter-again-cancelled", "Cancel: the application stays open with the change queued", async () => {
      await press("unsaved-changes-cancel", { root: prompted() ?? document });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      return `the toolbar: ${toolbarSays()}`;
    });
    await journey.step("blank-again-asked", "File > New Blank Project again, to work on a model with nothing applied: what the window asks of the queued change", async () => {
      await menu("file.new-blank");
      const prompt = await waitFor("the prompt or the New blank project dialog", () => prompted() ?? (visible(byTestId("project-units-dialog")) ? "dialog" : null), T.ui);
      return prompt === "dialog" ? "no prompt: the New blank project dialog opened at once" : promptSays(prompt);
    });
    await journey.step("blank-again", "Discard, then Create: the blank project in place of the reopened one", async () => {
      const prompt = prompted();
      if (prompt) await press("unsaved-changes-discard", { root: prompt });
      await press("project-units-create", { timeoutMs: T.ui });
      await waitFor("the blank project in place of the saved one", () => !byTestId("project-units-dialog") && !savedRow(), T.step);
      return `the toolbar: ${toolbarSays()}`;
    });
    await journey.step("open-local-menu", "File > Open Local Project…: the Project page with its saved projects", async () => {
      await closeOverlays();
      await press("rail-stage-model");
      await menu("file.list-local");
      const list = await waitFor("the saved projects on the Project page", () => { const item = byTestId("project-saved-list"); return visible(item) && item.querySelector("button") ? item : null; }, T.step);
      return [...list.querySelectorAll("li")].map((item) => seenText(item)).filter(Boolean).join(" | ");
    });
    let typingCell = null;
    await journey.step("typing-cell", "The run sheet: a row added and a value being typed into its dX cell, the editor still open", async () => {
      await toRunSheet();
      const rowsBefore = document.querySelectorAll('[data-testid^="run-sheet-row-header-"]').length;
      await press("run-sheet-add-row");
      await waitFor("the added row", () => document.querySelectorAll('[data-testid^="run-sheet-row-header-"]').length > rowsBefore, T.ui);
      const rows = [...document.querySelectorAll('tr[data-testid^="run-sheet-row-"]')];
      const cell = rows[rows.length - 1].querySelector('td[data-cell$="|dx"]');
      if (!cell) throw new Error("the added row shows no dX cell");
      acting(cell, cell.getAttribute("data-testid")).focus();
      cell.dispatchEvent(new KeyboardEvent("keydown", { key: "2", bubbles: true, cancelable: true }));
      const input = await waitFor("the cell's editor", () => cell.querySelector("input"), T.ui);
      setValue(input, "2.5");
      typingCell = cell;
      await sleep(300);
      return `the cell's editor holds "${input.value}", not committed; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("quit-while-typing", "Quit asked while the value is being typed: what the window asks", async () => {
      await log("quit requested with a run sheet cell being typed");
      await call("native_smoke_request_close", { kind: "quit" });
      return promptSays(await waitFor("a prompt about the cell being typed", prompted, 15000));
    });
    await journey.step("draft-row", "Cancel: the typed value kept as a drafted row, not queued", async () => {
      await press("unsaved-changes-cancel", { root: prompted() ?? document });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      await sleep(300);
      // The editor commits what it holds when it loses focus (the prompt took it); if it is still open, Enter commits it.
      const input = typingCell?.querySelector("input");
      const how = input ? "the editor was still open after Cancel; Enter committed it" : "the editor committed the value when the prompt took focus";
      if (input) {
        acting(input, "the cell's editor").focus();
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
        await sleep(400);
      }
      const row = typingCell?.closest("tr");
      if (!row || !/2\.5/.test(row.textContent)) throw new Error(`the typed value is not in the row after Cancel: ${row?.textContent?.replace(/\s+/g, " ").trim() ?? "(row gone)"}`);
      return `${how}; the row reads: ${(seenText(row) ?? "(not shown)").slice(0, 120)}; the footer says: ${shownText("run-sheet-queue-reason") ?? "(not shown)"}; ${focusSays()}`;
    });
    await journey.step("save-with-draft", "File > Save Local Project with the drafted row unqueued: what the toolbar says beside it", async () => {
      const before = projectMessage();
      await menu("file.save-local");
      // The save's outcome is waited for on the Project page's line; the note reads only what this screen shows.
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save).catch(() => null);
      await waitFor("the toolbar's save status", noteShown, T.ui).catch(() => null);
      return `the toolbar: ${toolbarSays()}; the run sheet footer says: ${shownText("run-sheet-queue-reason") ?? "(not shown)"}`;
    });
    await journey.step("quit-with-draft", "Quit asked with the drafted row unqueued: what the window asks", async () => {
      await log("quit requested with a drafted, unqueued run sheet row");
      await call("native_smoke_request_close", { kind: "quit" });
      // Without a prompt the application quits here, and the launch ends at this step with no later record.
      return promptSays(await waitFor("a prompt about the drafted row", prompted, 15000));
    });
    await journey.step("quit-cancelled", "Cancel: the application stays open with the drafted row", async () => {
      await press("unsaved-changes-cancel", { root: prompted() ?? document });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      await showSection("project");
      return `the Project page says: ${shownText("local-project-message") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    // A change queued after a save, and the prompt following the work while it is open: the saved demonstration
    // reopened (Discard gives up the drafted row), a node coordinate queued, then Apply pressed and Quit asked at
    // once. The prompt first names the queued change; when the apply lands, the same prompt, still open, names
    // the model's unsaved edits instead.
    await journey.step("reopen-saved", "The saved project reopened from the Project page; Discard gives up the drafted row", async () => {
      await showSection("project");
      await waitFor("the saved row", () => byTestId(`project-saved-open-${saved}`), T.ui);
      await press(`project-saved-open-${saved}`);
      const prompt = await waitFor("the prompt about the drafted row", prompted, T.ui).catch(() => null);
      if (prompt) await press("unsaved-changes-discard", { root: prompt });
      await waitFor("the saved project named in the toolbar", () => text("toolbar-project-name") === savedName && !byTestId("toolbar-opening-status"), T.step);
      await sleep(1500);
      return `the toolbar: ${toolbarSays()}`;
    });
    let queuedNode = false;
    await journey.step("queued-after-save", "A node's Y changed in the grid and queued, after the last save: what the toolbar says of it", async () => {
      await closeOverlays();
      await press("rail-stage-model");
      const table = byTestId("view-switch-table");
      if (table && table.getAttribute("aria-pressed") !== "true") await press("view-switch-table");
      await press("layout-mode-grid");
      const nodes = byTestId("entity-grid-type-nodes");
      if (nodes && nodes.getAttribute("aria-pressed") !== "true") await press("entity-grid-type-nodes");
      const disclosure = await control("node-grid-review-disclosure", { timeoutMs: T.ui });
      if (disclosure.getAttribute("aria-expanded") !== "true") { acting(disclosure, "node-grid-review-disclosure").click(); await settle(); }
      const cell = await waitFor("a node's Y cell", () => [...document.querySelectorAll('[data-testid^="review-cell-node:"][data-testid$="-y"]')].find(visible) ?? null, T.ui);
      acting(cell, cell.getAttribute("data-testid")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      const input = await waitFor("the cell's editor", () => byTestId("engineering-table-review")?.querySelector("input"), T.ui);
      setValue(input, "0.75");
      await settle();
      await press("queue-entity-grid-intents");
      await waitFor("the queued change", () => document.querySelector('[data-testid^="apply-intent-editor-intent-"]'), T.ui);
      queuedNode = true;
      await sleep(400);
      return `the toolbar: ${toolbarSays()}`;
    });
    // DEL-07-11 L1: an Apply is work in hand from its press until the model holds the change. Quit while it runs asks
    // whether to keep waiting, and that question closes as Keep waiting when the apply lands; an apply that landed
    // before the request is asked about as the model's unsaved edits.
    const waitingAsked = () => { const question = byTestId("quit-while-busy-prompt"); return visible(question) ? question : null; };
    let askedToWait = false;
    await journey.step("apply-then-quit", "Apply pressed on the queued change and Quit asked at once: what the window asked first", async () => {
      if (!queuedNode) return "skipped: nothing was queued";
      const apply = [...document.querySelectorAll('[data-testid^="apply-intent-editor-intent-"]')].find(visible);
      if (!apply || apply.disabled) return `Apply is not available: ${apply ? disabledReason(apply) : "no Apply shown"}`;
      acting(apply, apply.getAttribute("data-testid")).click();
      await call("native_smoke_request_close", { kind: "quit" });
      // The keep-waiting question can open and close between two reads when the apply is quick; its closing sentence
      // on the Project page is read then.
      const closedSaying = () => /no longer being added to the review queue or applied to the working model/.test(projectMessage()) ? projectMessage() : null;
      const asked = await waitFor("a question, or its closing sentence", () => waitingAsked() ?? prompted() ?? closedSaying(), 15000);
      askedToWait = typeof asked === "string" || asked === waitingAsked();
      return `read when it first showed, and not in the picture, which is made later and may show it already closed: ${typeof asked === "string" ? `the keep-waiting question opened and closed as the apply landed: the Project page says: ${asked}` : `${askedToWait ? "while the apply ran, whether to keep waiting: " : "the apply had landed: "}${promptSays(asked)}`}`;
    });
    await journey.step("prompt-updated", "Once the apply landed, Quit asks about the model's unsaved edits", async () => {
      if (!queuedNode) return "skipped: nothing was queued";
      let said = "";
      if (askedToWait) {
        await waitFor("the keep-waiting question closed when the apply landed", () => !waitingAsked(), T.ui);
        said = `the keep-waiting question closed, and the Project page says: ${projectMessage()}; Quit asked again: `;
        await call("native_smoke_request_close", { kind: "quit" });
      }
      const prompt = await waitFor("the prompt naming unsaved edits", () => { const open = prompted(); return open && !byTestId("unsaved-changes-queued", open) && /unsaved edits/.test(open.textContent) ? open : null; }, T.ui).catch(() => prompted());
      return `${said}${prompt ? promptSays(prompt) : "the prompt is not open"}`;
    });
    await journey.step("quit-cancelled-again", "Cancel: the application stays open with the applied edit", async () => {
      if (prompted()) await press("unsaved-changes-cancel", { root: prompted() });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      await sleep(300);
      return `the toolbar: ${toolbarSays()}`;
    });
  }

  // H. The unsaved-changes guard on the real store (DEL-07-11 REQ-006, rule 1): the third reviewer of PR 631's last
  // round's sequence. The solved reference system saved and reopened with its stored run; a proposal imported and
  // saved while a node is selected; the queue cleared and saved empty; the same proposal imported again; the
  // project's row pressed. The question is asked, and Cancel keeps the proposal. The store is copied at three moments
  // and its records counted after the launch (run.mjs storedRecordEvidence). Every note reads only what its picture
  // shows (`seenText`).
  async function guardRealStore(journey, plan) {
    const saved = plan.open.project_id;
    const shownText = (id, root) => seenText(byTestId(id, root));
    const toolbarSays = () => ["toolbar-project-name", "project-edited", "autosave-status", "backup-status", "toolbar-opening-status", "toolbar-save-not-kept"].map((id) => shownText(id)).filter(Boolean).join(" · ");
    const prompted = () => { const prompt = byTestId("unsaved-changes-prompt"); return visible(prompt) ? prompt : null; };
    let savedName = null;
    await openPrepared(journey, plan, "the reference system", { seenOnly: true });
    await journey.step("run", "Run pressed", async () => pressRun());
    await journey.step("solved", "The solve, once it ended", async () => awaitSolve());
    await journey.step("saved-new", "File > Save as New Local Project: the solved model stored with its run", async () => {
      await closeOverlays();
      const before = projectMessage();
      await menu("file.new-local");
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      savedName = text("toolbar-project-name");
      await showSection("project");
      return `the Project page says: ${shownText("local-project-message") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("blank", "File > New Blank Project, created: a blank in its place", async () => {
      await menu("file.new-blank");
      await press("project-units-create", { timeoutMs: T.ui });
      await waitFor("the blank", () => !byTestId("project-units-dialog") && text("toolbar-project-name") !== savedName, T.step);
      return `the toolbar: ${toolbarSays()}`;
    });
    await journey.step("reopened", "The saved project reopened from its row on the Project page, its stored run restored", async () => {
      await showSection("project");
      await waitFor("the saved row", () => { const row = byTestId(`project-saved-open-${saved}`); return visible(row) && !row.disabled ? row : null; }, T.ui);
      await press(`project-saved-open-${saved}`);
      await waitFor("the saved project named in the toolbar", () => text("toolbar-project-name") === savedName && !byTestId("toolbar-opening-status"), T.step);
      await sleep(1500);
      return `the toolbar: ${toolbarSays()}`;
    });
    const proposal = { batch_id: "walkthrough-guard-coordinate", operations: [{ operation_id: "op:walkthrough-guard-coordinate", operation_kind: "modify", operation_status: "proposed", author_type: "user", target: { object_type: "Node", ref: "node:RS-010" }, source: { source_ref: "walkthrough:coordinate", source_channel: "walkthrough" }, change: { change_id: "chg:walkthrough-guard-coordinate", change_kind: "set_field", field_label: "Y", field_path: "position.y", before: "0", after: '{"value":0.713,"unit":"m"}', unit: "m" } }] };
    const importProposal = async () => {
      await closeOverlays();
      await showSection("operations");
      await press("operation-tab-agent");
      const form = await waitFor("the offline proposal intake", () => document.querySelector("#offline-proposal-intake"), T.ui);
      const area = await waitFor("its text field", () => form.querySelector("textarea"), T.ui);
      setValue(area, JSON.stringify(proposal));
      await settle();
      const queue = [...form.querySelectorAll("button")].find((button) => button.textContent.includes("Queue imported"));
      if (!queue) throw new Error("the intake shows no Queue imported button");
      queue.scrollIntoView();
      acting(queue, "Queue imported").click();
      await waitFor("the imported proposal in the queue", () => text("batch-review-summary")?.includes("1 queued batches"), T.ui);
      await press("operation-tab-review");
      await sleep(300);
      return `Batch review says: ${shownText("batch-review-summary") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    };
    await journey.step("proposal-queued", "One proposal imported (offline intake) and queued", importProposal);
    await journey.step("saved-while-selecting", "File > Save Local Project, and a node selected while the save runs", async () => {
      await openStage("model");
      if (visible(byTestId("stage-tab-model-tree"))) await press("stage-tab-model-tree");
      if (visible(byTestId("layout-mode-tree"))) await press("layout-mode-tree");
      const nodes = [...document.querySelectorAll('[data-testid^="tree-row-node-"]')].filter(visible);
      if (!nodes.length) throw new Error("no node row in the model tree");
      const before = projectMessage();
      await menu("file.save-local");
      await sleep(235);
      const chosen = nodes.find((row) => row.getAttribute("aria-selected") !== "true") ?? nodes[0];
      acting(chosen, "a node row, selected while the save runs").click();
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      await waitFor("the save finished", () => !byTestId("project-save")?.disabled, T.save).catch(() => null);
      await sleep(1000);
      await storeCopy("after-first-save");
      return `the toolbar: ${toolbarSays()} (the save's line is on the Project page, not in this picture)`;
    });
    // Rule 1's headline case, the one PR 631 failed on: the proposal saved (the store holds its record) and still
    // queued; the question is asked all the same. The app copies its store at the moment it asks, and the runner
    // puts that copy's count in this step's note after the launch (STORE_COUNT_MARK, run.mjs storeCountsInNotes).
    await journey.step("saved-and-asked", "With the proposal saved and still queued, the project's row pressed: the question asked about it", async () => {
      await menu("file.list-local");
      await waitFor("the row", () => { const row = byTestId(`project-saved-open-${saved}`); return visible(row) && !row.disabled ? row : null; }, T.ui);
      await press(`project-saved-open-${saved}`);
      const prompt = await waitFor("the question", prompted, T.ui);
      await storeCopy("saved-asked");
      return `${seenText(prompt) ?? "(the prompt shows no text)"}; ${storeCountMark("saved-asked")}`;
    });
    await journey.step("saved-and-asked-cancelled", "Cancel: the project not reopened, and the saved proposal still queued", async () => {
      await press("unsaved-changes-cancel", { root: prompted() ?? document });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      await showSection("operations");
      await press("operation-tab-review");
      await sleep(500);
      return `Batch review says: ${shownText("batch-review-summary") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("cleared-and-saved-empty", "Clear pending changes and batches, then File > Save Local Project with the queue empty", async () => {
      await showSection("operations");
      await press("operation-tab-review");
      await press("clear-pending-batches");
      await waitFor("no queued batch", () => text("batch-review-summary")?.includes("0 queued batches"), T.ui);
      const before = projectMessage();
      await menu("file.save-local");
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      await waitFor("the save finished", () => !byTestId("project-save")?.disabled, T.save).catch(() => null);
      await sleep(1000);
      await storeCopy("after-empty-save");
      return `Batch review says: ${shownText("batch-review-summary") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("proposal-queued-again", "The same proposal imported and queued again", importProposal);
    await journey.step("row-pressed-asked", "The project's row pressed on the Project page: the question asked about the queued proposal", async () => {
      await menu("file.list-local");
      await waitFor("the row", () => { const row = byTestId(`project-saved-open-${saved}`); return visible(row) && !row.disabled ? row : null; }, T.ui);
      await press(`project-saved-open-${saved}`);
      const prompt = await waitFor("the question", prompted, T.ui);
      return seenText(prompt) ?? "(the prompt shows no text)";
    });
    await journey.step("cancel-kept", "Cancel: the project not reopened, and the proposal still queued", async () => {
      await press("unsaved-changes-cancel", { root: prompted() ?? document });
      await waitFor("the prompt closed", () => !byTestId("unsaved-changes-prompt"), T.ui);
      await showSection("operations");
      await press("operation-tab-review");
      await sleep(500);
      await storeCopy("after-asked");
      return `Batch review says: ${shownText("batch-review-summary") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    // C5 on the real store: Save as a new project with a withdrawn batch, chosen from "Save Local Project, then quit".
    // The placed reference document is opened again over the stored project's id (the session then holds no stored
    // base, so a save meets the storage conflict), a plan bound to the model's hash is queued, and Quit is asked: the
    // save chosen becomes Save as a new project, which withdraws the bound plan. The copy is saved, the withdrawal is
    // said, and the application stays open (a quit that went ahead would end the app and this journey).
    await journey.step("document-over-the-store", "File > Open Model Document… of the reference system again, over the stored project's id (Open without saving gives up the queued proposal)", async () => {
      const name = plan.open.file.split("/").pop();
      await closeOverlays();
      const before = text("local-project-message") ?? "";
      await call("native_smoke_choose", { path: plan.open.file });
      await menu("file.open-model");
      const prompt = await waitFor("the question", prompted, T.ui);
      const asked = seenText(prompt) ?? "(the prompt shows no text)";
      await press("unsaved-changes-discard", { root: prompt });
      await waitFor(`the open of ${name}`, () => { const now = text("local-project-message") ?? ""; return now !== before && now.includes(`Opened model document ${name} `) ? now : null; }, T.step);
      await showSection("project");
      return `asked first: ${asked}; then the Project page says: ${shownText("local-project-message") ?? "(not shown)"}`;
    });
    const boundPlan = { ...proposal, batch_id: "walkthrough-guard-plan", source_model_hash: `sha256:${"0".repeat(64)}`, operations: proposal.operations.map((operation) => ({ ...operation, operation_id: "op:walkthrough-guard-plan", change: { ...operation.change, change_id: "chg:walkthrough-guard-plan" } })) };
    await journey.step("plan-queued", "A plan bound to the model's hash imported (offline intake) and queued", async () => {
      await closeOverlays();
      await showSection("operations");
      await press("operation-tab-agent");
      const form = await waitFor("the offline proposal intake", () => document.querySelector("#offline-proposal-intake"), T.ui);
      const area = await waitFor("its text field", () => form.querySelector("textarea"), T.ui);
      setValue(area, JSON.stringify(boundPlan));
      await settle();
      const queue = [...form.querySelectorAll("button")].find((button) => button.textContent.includes("Queue imported"));
      if (!queue) throw new Error("the intake shows no Queue imported button");
      queue.scrollIntoView();
      acting(queue, "Queue imported").click();
      await waitFor("the plan in the queue", () => text("batch-review-summary")?.includes("1 queued batches"), T.ui);
      await press("operation-tab-review");
      await sleep(300);
      return `Batch review says: ${shownText("batch-review-summary") ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("quit-asked-plan", "Quit asked with the plan queued: what the window asks", async () => {
      await log("quit requested with a plan bound to the model's hash queued");
      await call("native_smoke_request_close", { kind: "quit" });
      const prompt = await waitFor("the question", prompted, T.ui);
      return seenText(prompt) ?? "(the prompt shows no text)";
    });
    await journey.step("quit-save-conflict", "Save Local Project, then quit: the store holds this project's id, and the window asks; Save as a new project says it withdraws the plan", async () => {
      await press("unsaved-changes-save", { root: prompted() ?? document });
      const dialog = await waitFor("the storage conflict", () => { const shown = byTestId("replace-project-prompt"); return visible(shown) ? shown : null; }, T.save);
      await sleep(300);
      return seenText(dialog) ?? "(the dialog shows no text)";
    });
    await journey.step("copy-saved-still-open", "Save as a new project: the copy saved, the withdrawal said, and the application still open", async () => {
      const before = projectMessage();
      await press("replace-project-save-as-new");
      await waitFor("the outcome", () => { const now = projectMessage(); return now && now !== before && /^Not quit: /.test(now) ? now : null; }, T.save);
      await sleep(1000);
      await storeCopy("after-copy");
      await showSection("project");
      return `the Project page says: ${shownText("local-project-message") ?? "(not shown)"}; the toolbar: ${toolbarSays()}; ${storeCountMark("after-copy")}`;
    });
  }

  // DEL-07-05 REQ-023: the solver-written mixed result, read as mixed-standing reads its result, then its rows.
  async function healthOneRuleMixed(journey, plan) {
    await standingJourney(journey, plan, "the mixed result's model");
    await journey.step("rows", "The results table with every kind shown: the rows' numerical health badges, by case", async () => {
      await closeOverlays();
      const row = document.querySelector('tr[data-testid^="result-row-"]');
      if (row) await scrollTo(row, "start");
      const counts = {};
      for (const item of document.querySelectorAll('[data-testid^="result-row-health-"]')) { const words = item.textContent.replace(/\s+/g, " ").trim(); counts[words] = (counts[words] ?? 0) + 1; }
      return Object.entries(counts).map(([words, count]) => `${count} × ${words}`).join(" | ") || "no row badge on this page";
    });
  }

  // I. DEL-07-05 REQ-023 (AC-008, VER-007): the given documents C1, C2 and M, each a saved project with its stored run
  // (the placed store, written by the product's own writers: stored_custody_tests.rs health_one_rule_store), opened
  // from the Project page's list as a person reopens a stored result, and read where the one rule states each case.
  async function healthOneRuleStored(journey, plan) {
    await journey.step("first-open", "The application as first opened, before the store's projects are opened");
    await journey.step("project-list", "File > Open Local Project…: the Project page with the store's saved projects", async () => {
      await closeOverlays();
      await menu("file.list-local");
      const list = await waitFor("the saved projects on the Project page", () => { const item = byTestId("project-saved-list"); return visible(item) && item.querySelector("button") ? item : null; }, T.step);
      return [...list.querySelectorAll("li")].map((item) => seenText(item)).filter(Boolean).join(" | ");
    });
    const cases = (root) => [...root.querySelectorAll('[data-testid^="numerical-health-case-badge-"], [data-testid^="numerical-health-case-text-"]')].map((item) => seenText(item)).filter(Boolean);
    // The store's projects (stored_custody_tests.rs given_projects).
    for (const [given, id] of [["C1", "project:health-one-rule-c1"], ["C2", "project:health-one-rule-c2"], ["M", "project:health-one-rule-m"]]) {
      const tag = given.toLowerCase();
      await journey.step(`${tag}-opened`, `${given}: its row pressed on the Project page, once its project opened`, async () => {
        await closeOverlays();
        await showSection("project");
        await press(`project-saved-open-${id}`);
        await waitFor(`${given}'s project in the model tree`, () => byTestId(`tree-row-project-${encodeURIComponent(id)}`), T.step).catch(() => { throw new Error(projectMessage() || `${given} did not open`); });
        await sleep(1500);
        return projectMessage() || "the Project page shows no message";
      });
      await journey.step(`${tag}-indicator`, `${given}: the Results stage, the numerical health indicator with its detail open`, async () => {
        await openStage("results");
        const details = await control("numerical-health-detail", { timeoutMs: T.step });
        if (!details.open) { acting(details.querySelector(":scope > summary"), "numerical-health-detail summary").click(); await settle(); }
        await scrollTo(byTestId("numerical-health-header-line") ?? details, "start");
        return [text("numerical-health-header-line"), ...cases(details)].filter(Boolean).join(" | ");
      });
      await journey.step(`${tag}-results-line`, `${given}: the results line, its section opened`, async () => {
        // The line sits in the result's standing section, closed until a person opens it.
        const fold = byTestId("result-standing-details");
        if (visible(fold) && !fold.open) { acting(fold.querySelector(":scope > summary"), "result-standing-details summary").click(); await settle(); }
        const line = await control("numerical-result-standing", { timeoutMs: T.ui });
        await scrollTo(line, "center");
        return seenText(line) ?? "no results line";
      });
      const rowMarks = () => [...document.querySelectorAll('[data-testid^="result-row-health-"], [data-testid^="result-row-standing-"]')].map((item) => item.textContent.replace(/\s+/g, " ").trim());
      await journey.step(`${tag}-key-results`, `${given}: Key results opened (from the Results section's actions), then the loads section shown beside it: its standing line`, async () => {
        await closeOverlays();
        await openStage("results");
        await press("key-results-open");
        await waitFor("the Key results panel", () => visible(byTestId("key-results-panel")), T.ui);
        await showSection("loads");
        const stays = visible(byTestId("key-results-panel"));
        return `${text("key-results-standing") ?? "no standing line"}${stays ? "" : " (the panel closed when the loads section was shown; read before)"}`;
      });
      await journey.step(`${tag}-key-results-table`, `${given}: Key results' "Results table" action: where it takes the person`, async () => {
        if (!visible(byTestId("key-results-panel"))) { await openStage("results"); await press("key-results-open"); }
        await press("key-results-results-table");
        const header = await waitFor("the indicator", () => { const item = byTestId("numerical-health-header-line"); return visible(item) ? item : null; }, T.ui);
        await scrollTo(header, "start");
        return `${seenText(header)}; the first rows: ${rowMarks().slice(0, 4).join(" | ") || "none marked"}`;
      });
      await journey.step(`${tag}-rows-contact`, `${given}: Key results' support contact view as the window offers it (for a reopened run, the note that no view is offered)`, async () => {
        if (!visible(byTestId("key-results-panel"))) { await openStage("results"); await press("key-results-open"); }
        const contact = byTestId("key-results-contact");
        // Where the product offers no such view (a reopened run), what it says is the step's outcome.
        if (visible(contact) && (contact.disabled || contact.getAttribute("aria-disabled") === "true")) return `the support contact view is not offered: "${disabledReason(contact)}"`;
        await press("key-results-contact");
        await sleep(800);
        await closeOverlays();
        const shown = byTestId("results-kind-filter") ?? document.querySelector('tr[data-testid^="result-row-"]');
        if (shown) await scrollTo(shown, "start");
        const marks = rowMarks();
        return `${marks.length} marks; first: ${marks.slice(0, 3).join(" | ") || "none"}; ${text("results-kind-filter") ?? ""}`;
      });
      await journey.step(`${tag}-rows-all-kinds`, `${given}: the results table with every kind shown ("Show all kinds" pressed where a kind filter was set), the rows with their badges`, async () => {
        await closeOverlays();
        const clear = byTestId("results-kind-filter-clear");
        if (visible(clear)) { acting(clear, "results-kind-filter-clear").click(); await settle(); }
        const row = document.querySelector('tr[data-testid^="result-row-"]');
        if (row) await scrollTo(row, "start");
        const marks = rowMarks();
        return `${marks.length} marks on this page; first: ${marks.slice(0, 3).join(" | ") || "none"}`;
      });
      for (const [name, panelId, lineIds] of [["support load summary", "support-load-summary", ["support-load-standing-line"]], ["displacement extremes", "displacement-extremes-panel", ["displacement-extremes-standing-line", "displacement-extremes-no-case"]], ["stress and ratio table", "stress-ratio-panel", ["stress-ratio-standing", "stress-ratio-unavailable"]]]) {
        await journey.step(`${tag}-${panelId}`, `${given}: the ${name} and its line`, async () => {
          await closeOverlays();
          const panel = byTestId(panelId);
          if (!visible(panel)) return `the window shows no ${name}`;
          await scrollTo(panel, "start");
          if (panelId === "support-load-summary") await frameSupportExtremes();
          return lineIds.map((lineId) => text(lineId)).find(Boolean) ?? "no line";
        });
      }
      await journey.step(`${tag}-solve-badge`, `${given}: the Analyze section's numerical health badge`, async () => {
        await closeOverlays();
        await showSection("solve");
        const badge = byTestId("solve-numerical-health-badge");
        if (!visible(badge)) return "the Analyze section shows no numerical health badge";
        await scrollTo(badge, "center");
        return seenText(badge);
      });
    }
  }

  // ------------------------------------------------------------ a window that can no longer write (DEL-07-07)

  // THE INSTRUMENT (DEL-07-11 REQ-010: the scripted-run build only). Tauri 2.11.1's IPC script (`ipc-protocol.js`)
  // sends each call by `fetch` over its custom protocol; the first time that fetch, or the reading of its reply, fails,
  // it switches the whole page to postMessage for good and sends the same call again there. postMessage cannot carry a
  // raw body, so the native admission refuses that re-send, and every later ingress call, INGRESS-RAW-BODY-REQUIRED. The
  // script calls the global `fetch` at call time, so a wrapper on `window.fetch` reaches it. `loseNextReply` lets the
  // next custom-protocol request for `command` reach the native host and its reply arrive, reads the reply whole, and
  // then rejects as a lost reply would: the read-only determination's sequence (the store committed, the reply lost, the
  // re-send refused). One request; `window.fetch` is the page's own again before that request is sent. It lives only in
  // this driver, which only the scripted-run build evaluates (`native_smoke.rs` `install`, compiled only with the
  // `native-smoke` feature, which no product build enables); `walkthrough/native/run.test.mjs` checks that nothing the
  // product build takes in names it. Its record of the reply is the reply's status, its Tauri-Response header, its size and
  // the project id its summary names (the summary carries no revision or update time; the store's row, read apart, shows
  // the change).
  function loseNextReply(command) {
    const pageFetch = window.fetch;
    const seen = { command, sent: false, reply: null, at: null };
    const address = (input) => (typeof input === "string" ? input : input?.url ?? String(input));
    const ipcCommand = (url) => { const match = /^(?:ipc:\/\/localhost|https?:\/\/ipc\.localhost)\/([^/?#]+)/.exec(url); return match ? decodeURIComponent(match[1]) : null; };
    window.fetch = async function lostReplyFetch(input, init) {
      if (seen.sent || ipcCommand(address(input)) !== command) return pageFetch.call(this, input, init);
      seen.sent = true;
      seen.at = Date.now();
      window.fetch = pageFetch;
      const response = await pageFetch.call(this, input, init);
      const body = await response.arrayBuffer();
      let summary = null;
      try { const reply = JSON.parse(new TextDecoder().decode(body)); summary = reply?.summary ? { project_id: reply.summary.project_id ?? null } : null; } catch { summary = "not JSON"; }
      seen.reply = { status: response.status, tauri_response: response.headers.get("Tauri-Response"), bytes: body.byteLength, summary };
      throw new TypeError(`native-smoke: the reply of ${command} was lost on purpose`);
    };
    return seen;
  }

  // THE JOURNEY. The demonstration model, autosave at its shortest interval, saved as a local project, one change
  // applied from the Inspector (unsaved); then the instrument armed for `save_local_project` and File > Save Local
  // Project: the save that meets the fault, the band, its notice's Details, what the store holds; the notice closed,
  // the autosave line at its next tick (a background refusal: the closed notice stays closed); a change applied from
  // the Inspector afterwards (the person's own act: the notice is said again) and the Apply Operations panel's line on the
  // Review changes tab; a materials table cell's own Apply; File > Open Model Document… in this state. Notes read the
  // window through `seenText`, what the step's picture shows; the instrument's record and the store's row are read from
  // the page and named as such.
  async function windowCannotWrite(journey, plan) {
    const shownText = (id, root) => seenText(byTestId(id, root));
    const toolbarSays = () => ["toolbar-project-name", "toolbar-project-status", "project-edited", "autosave-status", "backup-status", "toolbar-opening-status"].map((id) => shownText(id)).filter(Boolean).join(" · ");
    const bandSays = () => [
      shownText("project-outcome-band") ? `the band's statement: ${shownText("project-outcome-band")}` : "no statement in the band",
      shownText("project-notice-band") ? `the band's notice: ${shownText("project-notice-band")}` : "no notice in the band"
    ].join("; ");
    const autosaveTitle = () => byTestId("autosave-status")?.getAttribute("title") ?? null;
    const projectRow = () => { const list = byTestId("project-saved-list"); return list ? [...list.querySelectorAll("li")].map((item) => seenText(item)).filter(Boolean).join(" | ") : null; };
    // A change of a component's SIF user value in the Inspector's Task tab, then its own Apply (the inline control).
    const inspectorChange = async (value) => {
      await closeOverlays();
      await press("rail-stage-model");
      const componentRow = () => [...document.querySelectorAll('[data-testid^="tree-row-component-"]')].find(visible) ?? null;
      if (!componentRow()) {
        const group = [...document.querySelectorAll('[data-testid^="tree-group-"]')].find((item) => visible(item) && /component/i.test(item.textContent) && item.getAttribute("aria-expanded") !== "true");
        if (group) { acting(group, group.getAttribute("data-testid")).click(); await settle(); }
      }
      const row = await waitFor("a component in the model tree", componentRow, T.ui);
      acting(row, row.getAttribute("data-testid")).click();
      await settle();
      const toggle = byTestId("toggle-inspector");
      if (toggle && toggle.getAttribute("aria-expanded") !== "true") await press("toggle-inspector");
      const tab = await waitFor("the Inspector's Task tab", () => [...document.querySelectorAll('#shell-inspector [role="tab"]')].find((item) => visible(item) && item.textContent.trim() === "Task") ?? null, T.ui);
      acting(tab, "Inspector Task tab").click();
      await settle();
      if (visible(byTestId("inspector-start-task"))) await press("inspector-start-task");
      const field = await control("editor-intent-field", { timeoutMs: T.ui });
      acting(field, "editor-intent-field").click();
      await settle();
      const list = await waitFor("the property list", () => { const id = field.getAttribute("aria-controls"); return id ? document.getElementById(id) : null; }, T.ui);
      const option = await waitFor("the SIF user value property", () => list.querySelector('[role="option"][data-value="modifiers.sif_user_value.value"]'), T.ui);
      acting(option, "SIF user value").click();
      await settle();
      setValue(await control("editor-intent-value", { timeoutMs: T.ui }), value);
      await settle();
      const before = byTestId("operation-apply-summary")?.textContent ?? "";
      await press("apply-editor-intent-inline");
      return { row: (seenText(row) ?? "(not shown)").slice(0, 80), before };
    };
    let lost = null;
    let rowBefore = null;
    await journey.step("first-open", "The application as first opened, with its demonstration model");
    await journey.step("autosave-shortest", "Autosave set to its shortest interval, so that its next tick comes within the journey", async () => {
      const details = byTestId("toolbar-appearance");
      if (details && !details.open) { acting(details.querySelector("summary"), "toolbar-appearance").click(); await settle(); }
      const select = await waitFor("the autosave interval, its settings read", () => { const item = byTestId("autosave-interval"); return item && !item.disabled && item.value !== "" ? item : null; }, T.step);
      const shortest = [...select.options].map((option) => option.value).filter((value) => Number(value) > 0).sort((a, b) => Number(a) - Number(b))[0];
      setValue(select, shortest);
      await waitFor(`the interval ${shortest}`, () => byTestId("autosave-interval")?.value === shortest && !byTestId("autosave-interval").disabled, T.step);
      // Closed again by its own summary, as a person closes it, so that it covers nothing in the pictures that follow.
      if (details?.open) { acting(details.querySelector("summary"), "toolbar-appearance").click(); await waitFor("Appearance closed", () => !byTestId("toolbar-appearance")?.open, T.ui); }
      return `${shortest} minute(s); the toolbar: ${toolbarSays()}`;
    });
    await journey.step("saved", "File > Save as New Local Project: the demonstration model saved as a local project", async () => {
      await closeOverlays();
      const before = projectMessage();
      await menu("file.new-local");
      await waitFor("the save's outcome", () => { const now = projectMessage(); return now && now !== before ? now : null; }, T.save);
      await showSection("project");
      await waitFor("the saved project listed", () => byTestId("project-saved-list")?.querySelector("button"), T.ui).catch(() => null);
      rowBefore = projectRow();
      return `the Project page says: ${shownText("local-project-message") ?? "(not shown)"}; its list: ${rowBefore ?? "(not shown)"}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("edited", "A component's SIF user value changed in the Inspector and applied: an unsaved change", async () => {
      const { row } = await inspectorChange("1.5");
      await waitFor("the change applied", () => /Edited/.test(text("project-edited") ?? ""), T.step);
      return `the component: ${row}; the toolbar: ${toolbarSays()}`;
    });
    await journey.step("fault-save", "The instrument armed (the next reply of save_local_project is lost after it arrives), then File > Save Local Project: the save that meets the fault, and the band", async () => {
      await closeOverlays();
      await log("instrument: the next reply of save_local_project is lost on purpose");
      lost = loseNextReply("save_local_project");
      await menu("file.save-local");
      await waitFor("the save's outcome beside the project's name", () => { const words = text("toolbar-project-status"); return words && !/…$/.test(words) && lost.sent ? words : null; }, T.save);
      await sleep(500);
      return `the instrument (read from the page, not in the picture): sent ${lost.sent}, its reply ${JSON.stringify(lost.reply)}; the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
    await journey.step("notice-details", "The band's notice with its Details open", async () => {
      const details = byTestId("project-notice-band-details");
      if (!details) return "the band shows no notice";
      if (!details.open) { acting(details.querySelector("summary"), "project-notice-band-details").click(); await settle(); }
      return `${bandSays()}; the notice's Details: ${seenText(details) ?? "(not shown)"}`;
    });
    await journey.step("store", "File > Open Local Project…: the Project page's list, what the store holds after the save that met the fault", async () => {
      await closeOverlays();
      await menu("file.list-local");
      await waitFor("the saved projects on the Project page", () => { const item = byTestId("project-saved-list"); return visible(item) && item.querySelector("button") ? item : null; }, T.step).catch(() => null);
      return `before the fault the list read: ${rowBefore ?? "(not read)"}; now: ${projectRow() ?? "(not shown)"}; the Project page says: ${shownText("local-project-message") ?? "(not shown)"}`;
    });
    await journey.step("notice-closed", "The band's notice closed", async () => {
      const close = byTestId("project-notice-band-close");
      if (!visible(close)) return `no notice to close; ${bandSays()}`;
      acting(close, "project-notice-band-close").click();
      await settle();
      return bandSays();
    });
    await journey.step("autosave-tick", "The autosave line at its next tick after the fault (a background refusal: the closed notice is not said again)", async () => {
      const said = await waitFor("the autosave line after the fault", () => { const line = text("autosave-status"); return line && /^Autosave not/.test(line) ? line : null; }, Math.min(T.step, 150000)).catch(() => null);
      return `${said ? `the line: ${shownText("autosave-status") ?? said}; its title: ${autosaveTitle() ?? "(none)"}` : `no autosave line after the fault within 150 s; the toolbar: ${toolbarSays()}`}; ${bandSays()}`;
    });
    await journey.step("edit-after", "The same Inspector change tried afterwards (value 2.0), its own Apply pressed: what the Inspector, the toolbar and the band show", async () => {
      const { before } = await inspectorChange("2.0");
      await sleep(1500);
      const reviewShown = visible(byTestId("operation-apply-summary"));
      return `the Inspector says: ${shownText("editor-intent-panel")?.slice(0, 240) ?? "(not shown)"}; the Review changes tab ${reviewShown ? "is in view" : "is not in view"}${(byTestId("operation-apply-summary")?.textContent ?? "") !== before ? "" : " and its summary did not change"}; the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
    // The silent Apply (DEL-07-11 REQ-002): the Inspector's own Apply is said by the Inspector's region; the Review panel
    // keeps a line only for a change it lists, so it is not expected to hold one for this Apply.
    await journey.step("edit-after-review", "The Apply Operations panel, on the Review changes tab, after the Inspector's refused Apply: the panel's own line, if any (the refusal is said at the Inspector)", async () => {
      const atInspector = [text("inspector-apply-outcome-line"), text("inspector-apply-outcome-code")].filter(Boolean).join(" ") || null;
      await closeOverlays();
      await showSection("operations");
      const tab = [...document.querySelectorAll('[role="tab"]')].find((item) => visible(item) && /^Review/.test(item.textContent.trim()));
      if (tab && tab.getAttribute("aria-selected") !== "true") { acting(tab, "Review changes tab").click(); await settle(); }
      return `the Inspector's region (read from the page before this tab was shown, not in the picture): ${atInspector ?? "(no region)"}; the panel's line: ${shownText("operation-apply-message") ?? "(none)"}; ${bandSays()}`;
    });
    // A table cell's own Apply, by this head's route: the Model stage in Table view, Grid, Materials, the first
    // material's Elastic cell edited in place and its table's Apply pressed.
    await journey.step("cell-after", "A material's Elastic value edited in its table cell (Model, Table view, Grid, Materials), the table's own Apply pressed: what the cell, the toolbar and the band show", async () => {
      await closeOverlays();
      await press("rail-stage-model");
      const table = byTestId("view-switch-table");
      if (table && table.getAttribute("aria-pressed") !== "true") await press("view-switch-table");
      // The Tables strip may still be on "Review changes" (the step before chose it): its "Model" tab, by its label.
      const strip = await control("stage-tab-strip", { timeoutMs: T.ui });
      const modelTab = [...strip.querySelectorAll("button")].find((button) => button.textContent.trim() === "Model");
      if (!modelTab) throw new Error("the Tables strip shows no \"Model\" tab");
      if (modelTab.getAttribute("aria-pressed") !== "true") { acting(modelTab, "Tables: Model").click(); await waitFor("the Model tab chosen", () => modelTab.getAttribute("aria-pressed") === "true", T.ui); }
      await press("layout-mode-grid");
      await press("entity-grid-type-materials");
      const materials = await control("material-engineering-table", { timeoutMs: T.ui });
      // A cell as the window shows it: its read-only mark, its title (a read-only cell's reason) and its button's state.
      const said = (cell) => { const box = cell.closest('[role="gridcell"]'); return `aria-readonly ${box?.getAttribute("aria-readonly") ?? "(none)"}, title "${box?.getAttribute("title") ?? ""}", ${cell.disabled ? "disabled" : "enabled"}`; };
      const elastic = await waitFor("a material's Elastic cell", () => materials.querySelector('[data-testid^="table-cell-"][data-testid$="-elastic"]'), T.ui);
      const notes = [`the Elastic cell reads ${(elastic.textContent ?? "").trim()} (${said(elastic)})`];
      // The cell edited in place: the Elastic cell when it can be edited, else the first cell of the table that can (a
      // read-only cell is recorded, and the journey goes on to the steps after this one).
      const editable = (cell) => cell && cell.closest('[role="gridcell"]')?.getAttribute("aria-readonly") !== "true" && !cell.disabled;
      const cell = editable(elastic) ? elastic : [...materials.querySelectorAll('[role="gridcell"] button[data-table-cell]')].find(editable) ?? null;
      if (!cell) return `${notes.join("; ")}; no cell of the table can be edited in place; the toolbar: ${toolbarSays()}; ${bandSays()}`;
      if (cell !== elastic) notes.push(`the cell edited instead: ${cell.getAttribute("data-testid")} (${said(cell)})`);
      const was = (cell.textContent ?? "").trim();
      const number = Number.parseFloat(was.replace(/[^0-9.eE+-]/g, ""));
      acting(cell, cell.getAttribute("data-testid")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      const input = await waitFor("the cell's editor", () => materials.querySelector("input"), 15000).catch(() => null);
      if (!input) return `${notes.join("; ")}; double-clicked, no editor opened within 15 s (${said(cell)}); the toolbar: ${toolbarSays()}; ${bandSays()}`;
      setValue(input, cell === elastic && Number.isFinite(number) && number > 0 ? String(number * 1.01) : `${was} (edited)`);
      await settle();
      const apply = [...materials.querySelectorAll("button")].find((button) => button.textContent.trim() === "Apply");
      if (!apply) return `${notes.join("; ")}; the editor opened, but the table shows no Apply`;
      acting(apply, "material table Apply").click();
      await sleep(1500);
      return `${notes.join("; ")}; the cell was ${was}; the table says: ${(seenText(materials) ?? "(not shown)").slice(0, 300)}; the Review changes tab ${visible(byTestId("operation-apply-summary")) ? "is in view" : "is not in view"}; the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
    // PR 689 round one, B3's exception: a second File > Save Local Project after the save that met the fault. The first may
    // have stored the project, so this one says "Save not confirmed" again, never "Not saved".
    await journey.step("second-save", "File > Save Local Project again after the fault: what the toolbar and the band say", async () => {
      await closeOverlays();
      const before = text("toolbar-project-status");
      await menu("file.save-local");
      await sleep(500);
      await waitFor("the second save's outcome beside the project's name", () => { const words = text("toolbar-project-status"); return words && !/…$/.test(words) ? words : null; }, T.save).catch(() => null);
      await sleep(500);
      return `before it the toolbar's status read: ${before ?? "(none)"}; the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
    // Round one, B2: the Project page's line. This window is bound to the project it saved before the fault, so its line
    // is the bound project's (the edit and the store's time stated apart); an unbound window whose save met the fault reads
    // "Save not confirmed: this model may or may not have been saved as a project."
    await journey.step("project-line", "File > Open Local Project…: the Project page's line about this project after the fault", async () => {
      await closeOverlays();
      await menu("file.list-local");
      const line = await waitFor("the Project page's line", () => { const item = byTestId("project-page-saved-line"); return visible(item) ? item : null; }, T.step).catch(() => null);
      return `the line: ${seenText(line) ?? "(not shown)"}; the list: ${projectRow() ?? "(not shown)"}`;
    });
    // File > Open Model Document… in this state. The chooser returns the placed document; the unsaved-changes question is
    // recorded (round one, B1: in this state it offers no save, its title is "This window can no longer save" and its
    // third button keeps "… without saving"), then answered with its third button.
    await journey.step("open-document-asked", "File > Open Model Document… with the window unable to write: what the window asks (no save on offer)", async () => {
      await closeOverlays();
      await call("native_smoke_choose", { path: plan.open.file });
      await menu("file.open-model");
      const asked = await waitFor("the question or the open", () => { const prompt = byTestId("unsaved-changes-prompt"); return visible(prompt) ? prompt : (text("local-project-message") ?? "").startsWith("Opened model document") ? "opened" : null; }, T.step);
      if (asked === "opened") return `no question: the document opened at once; the toolbar: ${toolbarSays()}; ${bandSays()}`;
      const buttons = [...asked.querySelectorAll("button")].map((button) => seenText(button)).filter(Boolean);
      return `the window asks: ${seenText(asked) ?? "(no text shown)"}; its buttons: ${buttons.join(" | ") || "(none)"}; a save offered: ${byTestId("unsaved-changes-save") ? "yes" : "no"}`;
    });
    await journey.step("open-document", "Discard chosen: the model document in place of the unsaved model, and what the band and the toolbar then say", async () => {
      const prompt = byTestId("unsaved-changes-prompt");
      if (visible(prompt)) await press("unsaved-changes-discard", { root: prompt });
      const shown = await waitFor("the open's outcome", () => { const now = text("local-project-message") ?? ""; return /^(Opened model document|Model document)/.test(now) || now.includes("refused") ? now : null; }, T.step).catch(() => null);
      return `the Project page's line: ${shown ?? "(no outcome seen)"}; the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
    // Round one, B3: a New Blank begun after the window knew it could no longer write wrote nothing, and says so in the
    // certain form ("Not created: this window can no longer save or export the model, so this attempt wrote nothing.").
    await journey.step("new-blank-dialog", "File > New Blank Project after the fault: the dialog", async () => {
      await closeOverlays();
      await menu("file.new-blank");
      const asked = await waitFor("the dialog or the question", () => (visible(byTestId("project-units-dialog")) ? "dialog" : visible(byTestId("unsaved-changes-prompt")) ? "prompt" : null), T.ui);
      if (asked === "prompt") { await press("unsaved-changes-discard", { root: byTestId("unsaved-changes-prompt") }); await waitFor("the New blank project dialog", () => visible(byTestId("project-units-dialog")), T.ui); }
      return `the toolbar: ${toolbarSays()}`;
    });
    await journey.step("new-blank-after", "Create pressed: what the toolbar and the band say of the blank begun after the fault", async () => {
      const before = text("toolbar-project-status");
      await press("project-units-create");
      await waitFor("the create's outcome", () => { const words = text("toolbar-project-status"); return !byTestId("project-units-dialog") && words && words !== before && !/…$/.test(words) ? words : null; }, T.save).catch(() => null);
      await sleep(500);
      return `the toolbar: ${toolbarSays()}; ${bandSays()}`;
    });
  }

  // ------------------------------------------------------------ the silent Apply: each place on a refusal (DEL-07-11)

  // THE JOURNEY. DEL-07-11 REQ-002, AC-011 and VER-011: an Apply's outcome is said at the control that was pressed. The
  // five places, each on an engine refusal that an invalid value reaches without any instrument (silent-apply,
  // sentences.md section 5): the Inspector (C-110's SIF user value 0), a queued row's Apply (the same change, Added),
  // Apply entire batch (that change and a valid one, as one batch), the viewport's Add (a pipe whose y-reference is
  // parallel to its chord), and a table cell on the reference system (Section RS-S270's Wall 200). Then, with the
  // window-cannot-write instrument (`loseNextReply`) armed for apply_model_operation, the Inspector and a table cell in
  // the window's state. Each step reads the region at the pressed control (its line, code, role and Details), where focus
  // is, the value still entered, and whether the Review changes tab is mounted or in view; each region's Details is
  // opened in a step of its own, so the findings are pictured word for word. Notes read the window through `seenText`.
  async function silentApply(journey, plan) {
    const shownText = (id, root) => seenText(byTestId(id, root));
    const bandSays = () => [
      shownText("project-outcome-band") ? `the band's statement: ${shownText("project-outcome-band")}` : "no statement in the band",
      shownText("project-notice-band") ? `the band's notice: ${shownText("project-notice-band")}` : "no notice in the band"
    ].join("; ");
    // The Review changes tab: mounted (its section rendered at all) and in view (shown).
    const reviewSays = () => {
      const panel = byTestId("operation-apply-panel");
      return panel ? `the Review changes tab is mounted and ${visible(panel) ? "in view" : "not in view"}` : "the Review changes tab is not mounted";
    };
    // The region at a place: its role, first line, code and Details as drawn.
    const regionSays = (region) => {
      if (!region) return "no region at the control";
      const live = region.querySelector('[role="alert"], [role="status"]');
      const details = region.querySelector("details");
      return `the region (${live?.getAttribute("role") ?? "no role"}) says: ${seenText(live) ?? "(not shown)"}${details ? `; its Details ${details.open ? `reveal: ${revealedSays(details)}` : "are closed"}` : "; no Details"}${regionInView(region)}`;
    };
    // Whether the whole of `element` lies inside the window and inside every ancestor that clips overflow.
    const wholeInView = (element) => {
      const box = element.getBoundingClientRect();
      if (box.width === 0 || box.height === 0 || box.top < 0 || box.left < 0 || box.bottom > window.innerHeight || box.right > window.innerWidth) return false;
      for (let node = element.parentElement; node && node !== document.documentElement; node = node.parentElement) {
        const style = getComputedStyle(node);
        if (!/(auto|scroll|hidden|clip)/.test(`${style.overflowX} ${style.overflowY}`)) continue;
        const clip = node.getBoundingClientRect();
        if (box.top < clip.top || box.bottom > clip.bottom || box.left < clip.left || box.right > clip.right) return false;
      }
      return true;
    };
    // In view, and not drawn over by anything (sticky tabs, a sticky footer, an overlay): what is hit near its top, at its
    // middle and near its bottom, at its start and at its middle, is itself (a line half under the tabs is covered).
    // `owns`: what may be hit there and still count as the element (an edited row's cell editor, drawn over the row).
    const uncovered = (element, owns = (hit) => hit === element || element.contains(hit)) => {
      if (!element || !wholeInView(element)) return false;
      const box = element.getBoundingClientRect();
      const xs = [box.left + Math.min(4, box.width / 2), (box.left + box.right) / 2];
      const ys = [box.top + Math.min(2, box.height / 2), (box.top + box.bottom) / 2, box.bottom - Math.min(2, box.height / 2)];
      return xs.every((x) => ys.every((y) => { const hit = document.elementFromPoint(x, y); return Boolean(hit && owns(hit)); }));
    };
    // A row as wide as its whole table (the compact grid's, moved sideways under a clip) is read across its drawn part:
    // its height whole in view, and what is hit near its top, middle and bottom, at its drawn start and middle, is the
    // row. wholeInView's sideways edges would call it NOT in view while its height is drawn whole (picture 3618).
    const rowSays = (row, name, owns) => {
      if (!row) return `${name}: not on the page`;
      const box = row.getBoundingClientRect();
      let left = Math.max(box.left, 0), right = Math.min(box.right, window.innerWidth);
      let tall = box.height > 0 && box.top >= 0 && box.bottom <= window.innerHeight;
      for (let node = row.parentElement; node && node !== document.documentElement; node = node.parentElement) {
        const style = getComputedStyle(node);
        if (!/(auto|scroll|hidden|clip)/.test(`${style.overflowX} ${style.overflowY}`)) continue;
        const clip = node.getBoundingClientRect();
        if (box.top < clip.top || box.bottom > clip.bottom) tall = false;
        left = Math.max(left, clip.left); right = Math.min(right, clip.right);
      }
      if (!tall || right - left < 1) return `${name} is NOT in view`;
      const xs = [left + Math.min(4, (right - left) / 2), (left + right) / 2];
      const ys = [box.top + Math.min(2, box.height / 2), (box.top + box.bottom) / 2, box.bottom - Math.min(2, box.height / 2)];
      const hits = xs.every((x) => ys.every((y) => { const hit = document.elementFromPoint(x, y); return Boolean(hit && owns(hit)); }));
      return `${name} is ${hits ? "in view, uncovered" : "in view but drawn over"} (drawn ${Math.round(left)}-${Math.round(right)} px across, ${Math.round(box.top)}-${Math.round(box.bottom)} px down)`;
    };
    const viewSays = (element, name, owns) => !element ? `${name}: not on the page` : `${name} is ${uncovered(element, owns) ? "in view, uncovered" : wholeInView(element) ? "in view but drawn over" : "NOT in view"}`;
    // The region as the person sees it after their own press: the driver never scrolls it; whether the product brought
    // its first line and its Details control into view is read here.
    const regionInView = (region) => {
      if (!region) return "";
      const line = region.querySelector('[role="alert"], [role="status"]');
      const summary = region.querySelector("details > summary");
      return `; after the press, ${viewSays(line, "the region's first line")}${summary ? `, ${viewSays(summary, "its Details control")}` : ""}`;
    };
    // A person reaches a control before pressing it: scrolled into view, then pressed. `block` "end" puts a pressed Apply
    // at the bottom edge of its panel (Agent 0: the region as it lands after a press with the control there).
    const reach = async (element, name, block = "nearest") => {
      element.scrollIntoView({ block, inline: "nearest" });
      await sleep(150);
      acting(element, name).click();
      await settle();
    };
    const pressInView = async (id, block) => reach(await control(id, { timeoutMs: T.ui }), id, block);
    // What an open Details reveals, read from the page (its text apart from the Details button's own label), and how much
    // of it is in view: what is drawn can be scrolled within the region or lie below the panel's visible part.
    // How much of `element`'s height is drawn: its box cut by the window and by every ancestor that clips overflow.
    const visibleHeight = (element) => {
      const box = element.getBoundingClientRect();
      let top = Math.max(box.top, 0), bottom = Math.min(box.bottom, window.innerHeight);
      for (let node = element.parentElement; node && node !== document.documentElement; node = node.parentElement) {
        const style = getComputedStyle(node);
        if (!/(auto|scroll|hidden|clip)/.test(`${style.overflowX} ${style.overflowY}`)) continue;
        const clip = node.getBoundingClientRect();
        top = Math.max(top, clip.top); bottom = Math.min(bottom, clip.bottom);
      }
      return { shown: Math.max(0, bottom - top), total: box.height };
    };
    const revealedSays = (details) => {
      const parts = [...details.children].filter((child) => child.tagName !== "SUMMARY");
      const text = parts.map((child) => (child.textContent ?? "").replace(/\s+/g, " ").trim()).filter(Boolean).join(" ");
      if (!text) return "(nothing revealed)";
      // Partly in view is said as partly, with how much: a paragraph cut by the region's cap, the pane or the window.
      const heights = parts.map(visibleHeight);
      const shown = heights.reduce((sum, item) => sum + item.shown, 0), total = heights.reduce((sum, item) => sum + item.total, 0);
      const line = parseFloat(getComputedStyle(parts[0]).lineHeight) || parseFloat(getComputedStyle(parts[0]).fontSize) * 1.3 || 16;
      const view = total > 0 && shown >= total - 0.5 ? "all of it in view"
        : shown <= 0.5 ? "none of it in view"
          : `partly in view: ${Math.round(shown)} of ${Math.round(total)} px, about ${Math.floor(shown / line)} of ${Math.round(total / line)} lines`;
      return `"${text}" (${view})`;
    };
    // The findings' popover (Agent 0's ruling after the stopped last launch): where the room under a region's cap is short,
    // Details opens the findings in a popover in the top layer, so only the window and the popover's own scroll cut them.
    const popoverOf = (region) => region?.querySelector(':scope > [popover][data-open="true"]') ?? null;
    const popoverSays = (pop) => {
      const parts = [...pop.querySelectorAll(":scope > p")];
      const text = parts.map((child) => (child.textContent ?? "").replace(/\s+/g, " ").trim()).filter(Boolean).join(" ");
      const frame = pop.getBoundingClientRect();
      const heights = parts.map((part) => { const b = part.getBoundingClientRect(); return { shown: Math.max(0, Math.min(b.bottom, frame.bottom, window.innerHeight) - Math.max(b.top, frame.top, 0)), total: b.height }; });
      const shown = heights.reduce((sum, item) => sum + item.shown, 0), total = heights.reduce((sum, item) => sum + item.total, 0);
      const view = !text ? "nothing in it" : total > 0 && shown >= total - 0.5 ? "all of it in view" : shown <= 0.5 ? "none of it in view" : `partly in view: ${Math.round(shown)} of ${Math.round(total)} px`;
      return `in the popover at ${box(pop)}, ${Math.round(frame.left)}-${Math.round(frame.right)} px across: "${text}" (${view})`;
    };
    const openDetails = async (region, name) => {
      const details = region?.querySelector("details");
      if (!details) return "no Details";
      if (!details.open && !popoverOf(region)) await reach(details.querySelector("summary"), `${name} Details`);
      const pop = popoverOf(region);
      if (pop) return popoverSays(pop);
      return revealedSays(details);
    };
    const findingsSays = (region) => {
      const pop = popoverOf(region);
      if (pop) return popoverSays(pop);
      const details = region?.querySelector("details");
      return !details ? "no Details" : details.open ? `inline, ${revealedSays(details)}` : "Details closed, nothing drawn";
    };
    // What each of the last launch's pictures must keep (Agent 0): the region's first line, its Close, the pressed Apply
    // and, at a table, the edited row, each in view and uncovered; and whether the findings are drawn.
    const keptSays = (region, apply, edited) => [
      viewSays(region?.querySelector('[role="alert"], [role="status"]'), "the first line"),
      viewSays(region?.querySelector(":scope > .apply-outcome-close"), "Close"),
      viewSays(apply, "Apply"),
      // In view and unclipped: whole inside every ancestor that clips, the region's own cap included, and the window.
      viewSays(region?.querySelector(":scope > .apply-outcome-details > summary"), "the Details control"),
      ...(edited ? [edited.row ? rowSays(edited.row, "the edited row", edited.owns) : "the edited row is not drawn"] : []),
      `the findings: ${findingsSays(region)}`].join("; ");
    // The edited row, by the rule commit 54's avoid() uses: the persistent editor's anchor, or, in a table without one (the
    // compact Node fields), the cell being edited, whose own editor is inside the row. Null only where neither is drawn.
    const editedRow = (table) => table.querySelector("[data-editor-anchor], .engineering-table-cell.editing")?.closest('[role="row"]') ?? null;
    const tableKeptSays = (table) => {
      if (!table) return "no table";
      const row = editedRow(table);
      const layer = table.querySelector(".engineering-table-editor-layer");
      const owns = (hit) => Boolean(row && (hit === row || row.contains(hit) || (layer && layer.contains(hit))));
      return keptSays(table.querySelector('[data-testid="table-apply-outcome"]'), table.querySelector('button[data-table-action="apply"]'), { row, owns });
    };
    // A manual popover has no light dismiss: one left open by the step before is closed as a person closes it, by Escape,
    // so it covers nothing this step uses; what Escape did is said.
    const closeFindings = async () => {
      const pop = document.querySelector('.apply-outcome > [popover][data-open="true"]');
      if (!pop) return "";
      const summary = pop.parentElement?.querySelector(":scope > details > summary");
      pop.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
      await settle();
      return `the popover left open by the step before: Escape ${pop.dataset.open ? "did NOT close it" : "closed it"}, focus ${document.activeElement === summary ? "back on its Details" : `on ${document.activeElement?.getAttribute("data-testid") ?? document.activeElement?.tagName ?? "nothing"}`}; `;
    };
    // The Model stage with the Tables strip on its "Model" tab: an earlier step may have left the strip on "Review
    // changes" (journey 35's cell-after learned this), and a grid step leaves the Model tab's layout on Grid.
    const modelStage = async ({ tree }) => {
      await closeOverlays();
      await press("rail-stage-model");
      const strip = await control("stage-tab-strip", { timeoutMs: T.ui });
      const modelTab = [...strip.querySelectorAll("button")].find((button) => button.textContent.trim() === "Model");
      if (!modelTab) throw new Error("the Tables strip shows no \"Model\" tab");
      if (modelTab.getAttribute("aria-pressed") !== "true") { acting(modelTab, "Tables: Model").click(); await waitFor("the Model tab chosen", () => modelTab.getAttribute("aria-pressed") === "true", T.ui); await settle(); }
      const treeMode = byTestId("layout-mode-tree");
      if (tree && visible(treeMode) && treeMode.getAttribute("aria-pressed") !== "true") await press("layout-mode-tree");
    };
    // F1 and F2 (Agent 0's ruling after the fourth launch): the bounds a person must keep, read after the press.
    const scrollingParent = (element) => { for (let node = element?.parentElement; node; node = node.parentElement) if (/(auto|scroll)/.test(getComputedStyle(node).overflowY)) return node; return null; };
    const box = (element) => { const r = element.getBoundingClientRect(); return `${Math.round(r.top)}-${Math.round(r.bottom)} px`; };
    const footerBoundsSays = () => {
      const footer = byTestId("task-action-footer");
      const pane = footer ? scrollingParent(footer) : null;
      if (!footer || !pane) return "no Task footer in a pane";
      const tabs = pane.querySelector(".inspector-view-tabs");
      const f = footer.getBoundingClientRect(), p = pane.getBoundingClientRect(), t = tabs?.getBoundingClientRect();
      const within = f.top >= (t ? t.bottom : p.top) - 0.5 && f.bottom <= p.bottom + 0.5;
      const buttons = [...footer.querySelectorAll(":scope > button")];
      const tight = footer.dataset.outcomeTight === "true" ? `the floor did not fit: the tabs ${tabs?.classList.contains("scrolls-with-form") ? "scroll with the form" : "are STILL sticky"}, Close on Details' row, the pane scrolled to ${Math.round(pane.scrollTop)} px` : "the floor fits: the tabs sticky, Close on its own row";
      return [tight, `the footer at ${box(footer)} in a pane at ${box(pane)}${t ? `, its tabs to ${Math.round(t.bottom)} px` : ""}: ${within ? "within the pane and clear of the tabs" : "NOT within the pane, or under the tabs"}`,
        `the buttons row ${buttons.every((b) => uncovered(b)) ? "all in view and uncovered" : `NOT all in view and uncovered (${buttons.filter((b) => !uncovered(b)).map((b) => b.textContent.trim()).join(", ")})`}`,
        viewSays(byTestId("inspector-apply-outcome")?.querySelector('[role="alert"], [role="status"]'), "the region's first line"),
        `the region ${byTestId("inspector-apply-outcome") ? box(byTestId("inspector-apply-outcome")) : "absent"}, its measured cap ${footer.style.getPropertyValue("--inspector-outcome-cap") || "(none)"}`].join("; ");
    };
    const tableBoundsSays = (table) => {
      const header = table.querySelector(".engineering-table-header-clip");
      const row = editedRow(table);
      const editor = table.querySelector("input");
      const region = table.querySelector('[data-testid="table-apply-outcome"]');
      const noSpace = [...table.querySelectorAll('[role="alert"], p')].some((item) => /No space is available for table rows/.test(item.textContent ?? "") && visible(item));
      // The edited row counts as uncovered where the hit is the row or anything in it, its cell's editor (drawn over the
      // row's cell from the table's editor layer) included.
      const layer = table.querySelector(".engineering-table-editor-layer");
      const ownsRow = (hit) => Boolean(row && (hit === row || row.contains(hit) || (layer && layer.contains(hit))));
      return [viewSays(header, "the header"), row ? rowSays(row, "the edited row", ownsRow) : "the edited row is not drawn", viewSays(editor, "the cell's editor"),
        viewSays(region?.querySelector('[role="alert"], [role="status"]'), "the region's first line"),
        `the region ${region ? box(region) : "absent"} in a table at ${box(table)}, its measured cap ${table.style.getPropertyValue("--table-outcome-cap") || "(none)"}`,
        noSpace ? "the rail says No space is available for table rows" : "no No-space line"].join("; ");
    };
    // The nearest ancestor that scrolls, and how the task's height compares with it.
    const scroller = (element) => { for (let node = element?.parentElement; node; node = node.parentElement) { const style = getComputedStyle(node); if (/(auto|scroll)/.test(style.overflowY) && node.scrollHeight > node.clientHeight) return node; } return null; };
    const paneSays = () => {
      const pane = scroller(byTestId("task-action-footer"));
      const task = byTestId("editor-intent-panel");
      return pane && task ? `the task is ${Math.round(task.scrollHeight)} px tall in a pane ${Math.round(pane.clientHeight)} px tall (${task.scrollHeight > pane.clientHeight ? "taller than the pane" : "not taller than the pane"})` : "the Inspector's pane does not scroll";
    };
    const inspectorViewSays = () => [viewSays(byTestId("editor-intent-value"), "the value field"), viewSays(byTestId("apply-editor-intent-inline"), "Apply"), paneSays()].join("; ");
    // `row`: the tree row's test id, or a function finding it; `kind`: the words its tree group is named by.
    const inspectorTask = async (row, kind) => {
      await modelStage({ tree: true });
      const find = typeof row === "function" ? row : () => (visible(byTestId(row)) ? byTestId(row) : null);
      if (!find()) {
        const group = [...document.querySelectorAll('[data-testid^="tree-group-"]')].find((item) => visible(item) && item.getAttribute("aria-expanded") !== "true" && kind.test(item.textContent));
        if (group) await reach(group, group.getAttribute("data-testid"));
      }
      const found = await waitFor("the entity's row in the model tree", find, T.ui);
      await reach(found, found.getAttribute("data-testid"));
      const toggle = byTestId("toggle-inspector");
      if (toggle && toggle.getAttribute("aria-expanded") !== "true") await press("toggle-inspector");
      const tab = await waitFor("the Inspector's Task tab", () => [...document.querySelectorAll('#shell-inspector [role="tab"]')].find((item) => visible(item) && item.textContent.trim() === "Task") ?? null, T.ui);
      acting(tab, "Inspector Task tab").click();
      await settle();
      if (visible(byTestId("inspector-start-task"))) await pressInView("inspector-start-task");
    };
    const chooseProperty = async (fieldPath, name) => {
      const field = await control("editor-intent-field", { timeoutMs: T.ui });
      acting(field, "editor-intent-field").click();
      await settle();
      const list = await waitFor("the property list", () => { const id = field.getAttribute("aria-controls"); return id ? document.getElementById(id) : null; }, T.ui);
      const option = await waitFor(`the ${name} property`, () => list.querySelector(`[role="option"][data-value="${fieldPath}"]`), T.ui);
      acting(option, name).click();
      await settle();
    };
    const SIF = "modifiers.sif_user_value.value";
    const C110 = `tree-row-component-${encodeURIComponent("component:C-110")}`;
    const reviewTab = async () => {
      await closeOverlays();
      await showSection("operations");
      await press("operation-tab-review");
      await settle();
    };
    const chooseTarget = async (testId, value) => {
      const picker = await control(testId, { timeoutMs: T.ui });
      setValue(picker.querySelector('[role="combobox"]'), value);
      await settle();
      const option = await waitFor(`${value} in ${testId}`, () => [...picker.querySelectorAll("button")].find((item) => visible(item) && item.textContent.trim().endsWith(value)) ?? null, T.ui);
      acting(option, `${testId} ${value}`).click();
      await settle();
    };
    // The grid's family, as the grid shows it: its tabs, or in the compact grid (the Model view's tables drawer, where the
    // tabs are hidden) its Family list.
    const chooseFamily = async (family) => {
      const list = byTestId("entity-grid-family");
      if (visible(list)) {
        const select = acting(list, "Grid family");
        if (select.value !== family) { setValue(select, family); await settle(); }
        return;
      }
      await press(`entity-grid-type-${family}`);
    };
    const gridTable = async (family, tableId) => {
      await modelStage({ tree: false });
      const table = byTestId("view-switch-table");
      if (table && table.getAttribute("aria-pressed") !== "true") await press("view-switch-table");
      await press("layout-mode-grid");
      await chooseFamily(family);
      return control(tableId, { timeoutMs: T.ui });
    };
    const cellApply = async (tableEl, cellMatch, value) => {
      const cell = await waitFor("the cell", () => [...tableEl.querySelectorAll('[data-testid^="table-cell-"]')].find((item) => cellMatch(item.getAttribute("data-testid"))) ?? null, T.ui);
      const was = (cell.textContent ?? "").trim();
      cell.scrollIntoView({ block: "nearest", inline: "nearest" });
      await sleep(150);
      acting(cell, cell.getAttribute("data-testid")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      const input = await waitFor("the cell's editor", () => tableEl.querySelector("input"), T.ui);
      setValue(input, value);
      await settle();
      const apply = await waitFor("the table's Apply", () => [...tableEl.querySelectorAll('button[data-table-action="apply"]')].find(visible) ?? null, T.ui);
      await reach(apply, "the table's Apply", "end");
      await waitFor("the table's outcome", () => tableEl.querySelector('[data-testid="table-apply-outcome"], [role="alert"]'), T.step).catch(() => null);
      await sleep(500);
      return { was, input: tableEl.querySelector("input")?.value ?? "(the editor is closed)" };
    };

    await journey.step("first-open", "The application as first opened, with its demonstration model");

    // I. The Inspector: C-110's SIF user value 0, its own Apply. OP-VALUE-NOT-POSITIVE is expected, one finding.
    // Agent 0 rules on the sticky footer from these pictures: two cases, each before and after the refusal, at a task made
    // taller than the pane (Operation details opened). (A) the edited field in the middle of the pane's visible part;
    // (B) the field the last thing above the footer, Apply at the pane's bottom edge. For each: whether the value field,
    // Apply and the region's first line are in view and uncovered (elementFromPoint at each one's middle). Apply is
    // pressed where it is; nothing is scrolled after a press.
    const inspectorCaseSays = () => {
      const footer = byTestId("task-action-footer");
      const above = footer?.previousElementSibling;
      const line = byTestId("inspector-apply-outcome")?.querySelector('[role="alert"], [role="status"]');
      return [viewSays(byTestId("editor-intent-value"), "the value field"), viewSays(byTestId("apply-editor-intent-inline"), "Apply"),
        line ? viewSays(line, "the region's first line") : "no region", paneSays(),
        `just above the footer: ${above?.getAttribute("data-testid") ?? above?.className ?? "(nothing)"}`].join("; ");
    };
    const pressInspectorApply = async () => {
      acting(await control("apply-editor-intent-inline", { timeoutMs: T.ui }), "apply-editor-intent-inline").click();
      await settle();
      const region = await waitFor("the Inspector's region", () => byTestId("inspector-apply-outcome"), T.step).catch(() => null);
      await sleep(300);
      return `${inspectorCaseSays()}; ${regionSays(region)}; the value still entered: ${byTestId("editor-intent-value")?.value ?? "(no field)"}; ${focusSays()}; ${reviewSays()}; ${bandSays()}`;
    };
    await journey.step("inspector-before-a", "Case A, before: C-110's SIF user value entered as 0 in the Inspector's Task, Operation details open, the value field in the middle of the pane", async () => {
      await inspectorTask(C110, /component/i);
      await chooseProperty(SIF, "SIF user value");
      setValue(await control("editor-intent-value", { timeoutMs: T.ui }), "0");
      await settle();
      const more = [...(byTestId("editor-intent-panel")?.querySelectorAll("details.inspector-details > summary") ?? [])].find(visible);
      if (more && !more.parentElement.open) await reach(more, "Operation details");
      byTestId("editor-intent-value").scrollIntoView({ block: "center", inline: "nearest" });
      await sleep(150);
      return inspectorCaseSays();
    });
    await journey.step("inspector-refused-a", "Case A, after: Apply pressed where it is; what the Inspector says by its Apply, and what stays in view", pressInspectorApply);
    await journey.step("inspector-before-b", "Case B, before: the region closed, then the pane scrolled so the value field is the last thing above the footer and Apply sits at the pane's bottom edge", async () => {
      const close = byTestId("inspector-apply-outcome-close");
      if (visible(close)) await reach(close, "the region's Close");
      byTestId("apply-editor-intent-inline").scrollIntoView({ block: "end", inline: "nearest" });
      await sleep(150);
      return inspectorCaseSays();
    });
    await journey.step("inspector-refused-b", "Case B, after: Apply pressed where it is; what the Inspector says by its Apply, and what stays in view", pressInspectorApply);
    await journey.step("inspector-refused-details", "The Inspector's region with its Details open: the engine's finding word for word", async () => `the Details: ${await openDetails(byTestId("inspector-apply-outcome"), "the Inspector's")}`);

    // R. The same change Added to the queue, then the row's own Apply on Review changes.
    await journey.step("row-refused", "The same change Added (not applied), then its row's Apply on Review changes › Apply Operations: what the row says", async () => {
      await pressInView("queue-editor-intent");
      await settle();
      await reviewTab();
      const apply = await waitFor("the queued row's Apply", () => [...document.querySelectorAll('[data-testid^="apply-intent-"]')].find(visible) ?? null, T.ui);
      const key = apply.getAttribute("data-testid").slice("apply-intent-".length);
      await reach(apply, apply.getAttribute("data-testid"), "end");
      const region = await waitFor("the row's region", () => byTestId(`operation-apply-outcome-${key}`), T.step).catch(() => null);
      return `${regionSays(region)}; the row is ${byTestId(`operation-apply-row-${key}`) ? "still queued" : "gone"}; ${focusSays()}; the panel's top says: ${shownText("operation-apply-message") ?? "(nothing)"}`;
    });
    await journey.step("row-refused-details", "The row's region with its Details open", async () => `the Details: ${await openDetails(document.querySelector('[data-testid^="operation-apply-outcome-"]'), "the row's")}`);

    // B. A valid second change Added, both reviewed as one batch, Apply entire batch: blocked at step 1.
    await journey.step("batch-refused", "C-110's flexibility factor 1.2 Added, both queued changes moved to Batch review as one batch, Apply entire batch pressed: what the entry says", async () => {
      await inspectorTask(C110, /component/i);
      await chooseProperty("modifiers.flexibility_factor_user_value.value", "flexibility factor");
      setValue(await control("editor-intent-value", { timeoutMs: T.ui }), "1.2");
      await settle();
      await pressInView("queue-editor-intent");
      await settle();
      await reviewTab();
      await pressInView("review-all-as-batch");
      const apply = await waitFor("the batch's Apply entire batch", () => [...document.querySelectorAll('[data-testid^="apply-batch-"]')].find((item) => visible(item) && !item.disabled) ?? null, T.step);
      const key = apply.getAttribute("data-testid").slice("apply-batch-".length);
      await reach(apply, apply.getAttribute("data-testid"), "end");
      const region = await waitFor("the entry's region", () => byTestId(`batch-apply-outcome-${key}`), T.step).catch(() => null);
      return `${regionSays(region)}; the entry is ${byTestId(`batch-${key}`) ? "still queued" : "gone"}; ${focusSays()}; the panel's top says: ${shownText("batch-review-message") ?? "(nothing)"}`;
    });
    await journey.step("batch-refused-details", "The entry's region with its Details open", async () => `the Details: ${await openDetails(document.querySelector('[data-testid^="batch-apply-outcome-"]'), "the entry's")}`);

    // V. The viewport's pipe: N-100 to N-120 with a y-reference parallel to its chord; Add. OP-CONNECT-PIPE-ORIENTATION-DEGENERATE.
    await journey.step("viewport-add-refused", "The viewport's Pipe tool: P-900 from N-100 to N-120, y-reference (4, 3, 0) parallel to its chord, Add route pressed: what the Route review says", async () => {
      await closeOverlays();
      await press("rail-stage-model");
      await press("command-pipe");
      await chooseTarget("viewport-create-pipe-from", "node:N-100");
      // End mode is a fieldset of two radios, not a list: "Existing node" is chosen by its own radio, as a person does.
      const existing = byTestId("viewport-route-end-mode")?.querySelector('input[type="radio"][value="existing"]');
      if (!existing) throw new Error("the viewport's End mode shows no Existing node");
      if (!existing.checked) await reach(existing, "End mode: Existing node");
      await chooseTarget("viewport-create-pipe-to", "node:N-120");
      setValue(await control("viewport-create-pipe-id"), "P-900");
      setValue(await control("viewport-create-pipe-label"), "Walkthrough pipe");
      await chooseTarget("viewport-create-pipe-material", "material:invented-carbon-steel");
      setValue(await control("viewport-create-pipe-od"), "0.168");
      setValue(await control("viewport-create-pipe-wall"), "0.007");
      // The length unit is a compact select (a button that opens a list): opened, then its "m" option chosen.
      const unit = await control("viewport-create-pipe-length-unit", { timeoutMs: T.ui });
      if (unit.getAttribute("data-value") !== "m") {
        await reach(unit, "viewport-create-pipe-length-unit");
        const option = await waitFor("the length unit m", () => { const list = unit.getAttribute("aria-controls"); return list ? document.getElementById(list)?.querySelector('[role="option"][data-value="m"]') ?? null : null; }, T.ui);
        await reach(option, "Length unit: m");
      }
      setValue(await control("viewport-create-pipe-yref-x"), "4");
      setValue(await control("viewport-create-pipe-yref-y"), "3");
      setValue(await control("viewport-create-pipe-yref-z"), "0");
      setValue(await control("viewport-create-pipe-provenance"), "walkthrough");
      await settle();
      await pressInView("queue-explicit-pipe-intent", "end");
      const region = await waitFor("the Route review's region", () => byTestId("viewport-draft-outcome"), T.step).catch(() => null);
      return `${regionSays(region)}; the review's line: ${shownText("viewport-draft-review-message") ?? "(none)"}; the pipe ID still entered: ${byTestId("viewport-create-pipe-id")?.value ?? "(no field)"}; ${focusSays()}; ${reviewSays()}`;
    });
    await journey.step("viewport-add-refused-details", "The Route review's region with its Details open", async () => `the Details: ${await openDetails(byTestId("viewport-draft-outcome"), "the Route review's")}`);

    // C. The reference system opened; Section RS-S270's Wall 200 in its table cell, the table's Apply.
    await journey.step("reference-opened", "File > Open Model Document… of the reference system (Discard chosen for the unsaved changes)", async () => {
      await closeOverlays();
      await call("native_smoke_choose", { path: plan.open.file });
      await menu("file.open-model");
      const prompt = await waitFor("the question or the open", () => { const asked = byTestId("unsaved-changes-prompt"); return visible(asked) ? asked : (text("local-project-message") ?? "").startsWith("Opened model document") ? "opened" : null; }, T.step);
      if (prompt !== "opened") await press("unsaved-changes-discard", { root: prompt });
      const shown = await waitFor("the open's outcome", () => { const now = text("local-project-message") ?? ""; return now.startsWith("Opened model document") ? now : null; }, T.step).catch(() => null);
      return `the Project page's line: ${shown ?? "(no outcome seen)"}; ${bandSays()}`;
    });
    await journey.step("cell-refused", "Section fields: RS-S270's Wall entered as 200 (wider than half its outside diameter), the table's Apply pressed: what the table says", async () => {
      const sections = await gridTable("sections", "section-engineering-table");
      const { was, input } = await cellApply(sections, (id) => /RS-S270.*-wall$/.test(id ?? ""), "200");
      return `the cell was ${was}; ${regionSays(sections.querySelector('[data-testid="table-apply-outcome"]'))}; the value still in the cell's editor: ${input}; ${focusSays()}; ${reviewSays()}`;
    });
    // Round one, B1: the table's Details reached by keyboard. Tab is sent to the cell's editor as a key event, which the
    // product's own key handler takes; a key sent by script is untrusted and WebKit opens no summary for it, so Details is
    // then opened by the click a browser's Enter on a focused summary makes. The record says which control had focus.
    await journey.step("cell-refused-details", "The table's region's Details reached by keyboard: Tab from the cell's editor, then Enter on Details", async () => {
      const region = byTestId("table-apply-outcome");
      const editor = byTestId("section-engineering-table")?.querySelector("input");
      if (!region || !editor) return `${regionSays(region)}; the cell's editor is ${editor ? "open" : "closed"}`;
      editor.focus();
      editor.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", code: "Tab", bubbles: true, cancelable: true }));
      await settle();
      const summary = region.querySelector("details > summary");
      const reached = document.activeElement === summary ? "Tab from the cell's editor took focus to Details" : `Tab from the cell's editor left focus on ${document.activeElement?.getAttribute("data-testid") ?? document.activeElement?.tagName ?? "nothing"}`;
      if (summary && document.activeElement === summary) {
        summary.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter", bubbles: true, cancelable: true }));
        if (!summary.parentElement.open) { acting(summary, "the table's Details").click(); await settle(); }
      }
      const editorNow = byTestId("section-engineering-table")?.querySelector("input");
      const opened = region.querySelector("details");
      // Agent 0 (after the fifth launch): the Table view's bounded table, with Details open, read for its bounds (pictured at
      // the smallest supported window, 1280 x 800, where the measuring child sets it).
      const tableNow = byTestId("section-engineering-table");
      return `${reached}; the Details: ${opened?.open ? revealedSays(opened) : "closed"}; the cell's editor is ${editorNow ? `still open with ${editorNow.value}` : "closed"}; ${regionSays(byTestId("table-apply-outcome"))}; the window ${window.innerWidth} x ${window.innerHeight}; the Table view, with Details open: ${tableNow ? tableBoundsSays(tableNow) : "no table"}; kept: ${tableKeptSays(tableNow)}`;
    });
    // Round one, B2: the compact grid (the Model view's tables drawer), where the region is beneath the footer's 28 px
    // rail at full width. The Table view's edit is first cancelled by its own Escape, as a person leaves it.
    await journey.step("cell-compact-refused", "Model view with its tables drawer open (the compact grid): RS-S270's Wall entered as 200, the table's Apply pressed: the region beneath the footer's rail, its Details open", async () => {
      const before = await closeFindings();
      const open = byTestId("section-engineering-table")?.querySelector("input");
      if (open) { open.focus(); open.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true })); await settle(); }
      await modelStage({ tree: false });
      const modelView = byTestId("view-switch-model");
      if (modelView && modelView.getAttribute("aria-pressed") !== "true") await press("view-switch-model");
      const drawer = byTestId("toggle-tree");
      if (visible(drawer) && drawer.getAttribute("aria-expanded") !== "true") await press("toggle-tree");
      await press("layout-mode-grid");
      await chooseFamily("sections");
      const sections = await control("section-engineering-table", { timeoutMs: T.ui });
      const { was, input } = await cellApply(sections, (id) => /RS-S270.*-wall$/.test(id ?? ""), "200");
      const region = sections.querySelector('[data-testid="table-apply-outcome"]');
      const rail = sections.querySelector(".table-overflow-rail");
      const placement = !region ? "no region" : `the region is ${region.closest(".table-overflow-rail") ? "INSIDE" : "outside"} the footer's rail${rail ? `, its top ${Math.round(region.getBoundingClientRect().top - rail.getBoundingClientRect().bottom)} px below the rail's bottom, ${Math.round(region.getBoundingClientRect().width)} px wide in a table ${Math.round(sections.getBoundingClientRect().width)} px wide` : ""}`;
      const said = regionSays(region);
      const details = await openDetails(region, "the compact table's");
      return `${before}the grid is ${sections.classList.contains("compact-table") ? "compact" : "NOT compact"}; the cell was ${was}; ${said}; ${placement}; its Details: ${details}; the value still in the cell's editor: ${input}; ${focusSays()}; F2, with Details open: ${tableBoundsSays(sections)}; kept: ${tableKeptSays(sections)}`;
    });

    // The window's state: the instrument loses the next reply of apply_model_operation (journey 35's); every later apply
    // is then refused INGRESS-RAW-BODY-REQUIRED. Inspector first (a node's name), then a cell (a node's X).
    await journey.step("inspector-window", "The instrument armed for apply_model_operation, then a node's Name changed in the Inspector and its Apply pressed: what the Inspector says", async () => {
      const before = await closeFindings();
      await inspectorTask(() => [...document.querySelectorAll('[data-testid^="tree-row-node-"]')].find(visible) ?? null, /node/i);
      await chooseProperty("label", "Name");
      setValue(await control("editor-intent-value", { timeoutMs: T.ui }), "Walkthrough renamed node");
      await settle();
      await log("instrument: the next reply of apply_model_operation is lost on purpose");
      const lost = loseNextReply("apply_model_operation");
      await pressInView("apply-editor-intent-inline", "end");
      const region = await waitFor("the Inspector's region", () => byTestId("inspector-apply-outcome"), T.step).catch(() => null);
      // Agent 0 (after the Inspector-step launch at ef03fe1683): with Details closed, what must be kept, read live.
      return `${before}the instrument (read from the page): sent ${lost.sent}, its reply ${JSON.stringify(lost.reply)}; kept, Details closed: ${keptSays(region, byTestId("apply-editor-intent-inline"))}; F1: ${footerBoundsSays()}; ${regionSays(region)}; the value still entered: ${byTestId("editor-intent-value")?.value ?? "(no field)"}; ${focusSays()}; ${reviewSays()}; ${bandSays()}`;
    });
    // Agent 0's ruling on commit 17: in the window's state the edit's own native sentence is behind the region's Details,
    // which a keyboard reaches (its summary takes focus); no title or description attribute carries it. Shown open.
    await journey.step("inspector-window-details", "The Inspector's region in the window's state: its Details focused, then open, showing the edit's own native sentence", async () => {
      const region = byTestId("inspector-apply-outcome");
      const summary = region?.querySelector("details > summary");
      if (!summary) return `${regionSays(region)}; no Details to reach`;
      acting(summary, "the Inspector's Details").focus();
      const reached = document.activeElement === summary ? "Details took focus" : "Details did not take focus";
      const read = await openDetails(region, "the Inspector's");
      // Agent 0 (after the fifth launch): focus moved into Details, where it once carried the first line away.
      acting(summary, "the Inspector's Details").focus();
      await settle();
      const inside = region.querySelector("details")?.contains(document.activeElement) ? "focus is in Details" : `focus is on ${document.activeElement?.getAttribute("data-testid") ?? document.activeElement?.tagName ?? "nothing"}`;
      const attribute = region.hasAttribute("title") || region.hasAttribute("aria-description") || region.querySelector("[title], [aria-description]") ? "a title or description attribute is on the region" : "no title or description attribute is on the region";
      const bound = `the region is ${Math.round(region.getBoundingClientRect().height)} px tall (max-height ${getComputedStyle(region).maxHeight}), ${region.scrollHeight > region.clientHeight ? "scrolling its own content" : "its content within it"}`;
      const apply = byTestId("apply-editor-intent-inline");
      const kept = keptSays(region, apply);
      // Focus moved to Close as well: neither the first line nor Apply may be carried out of view (3619, 3620).
      const close = region.querySelector(":scope > .apply-outcome-close");
      if (close) { acting(close, "the Inspector region's Close").focus(); await settle(); }
      const atClose = close ? `with focus on Close: ${keptSays(region, apply)}` : "no Close";
      if (summary.isConnected) { acting(summary, "the Inspector's Details").focus(); await settle(); }
      return `${reached}; the Details: ${read}; ${inside}; ${attribute}; ${bound}; ${regionSays(region)}; ${inspectorViewSays()}; F1: ${footerBoundsSays()}; kept: ${kept}; ${atClose}`;
    });
    await journey.step("cell-window", "Node fields: the first node's X changed in its table cell and the table's Apply pressed, in the same window: what the table says", async () => {
      const before = await closeFindings();
      const nodes = await gridTable("nodes", "engineering-table");
      const { was, input } = await cellApply(nodes, (id) => /-x$/.test(id ?? ""), "0.001");
      return `${before}the cell was ${was}; ${regionSays(nodes.querySelector('[data-testid="table-apply-outcome"]'))}; the value still in the cell's editor: ${input}; ${focusSays()}; ${reviewSays()}; ${bandSays()}`;
    });
    // Round two, G1 (Agent 0): the compact Node fields table (the Model view's tables drawer, its grid) has no persistent
    // editor. An X changed and its Apply pressed in the same window, then its region's Details opened (the findings'
    // popover where the room is short): the edited row must be in view and uncovered, read from the live layout.
    await journey.step("cell-window-compact", "Model view with its tables drawer open (the compact grid), Node fields: the first node's X changed and its Apply pressed in the same window, then the table's Details opened: the edited row kept", async () => {
      const before = await closeFindings();
      const open = byTestId("engineering-table")?.querySelector("input");
      if (open) { open.focus(); open.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true })); await settle(); }
      await modelStage({ tree: false });
      const modelView = byTestId("view-switch-model");
      if (modelView && modelView.getAttribute("aria-pressed") !== "true") await press("view-switch-model");
      const drawer = byTestId("toggle-tree");
      if (visible(drawer) && drawer.getAttribute("aria-expanded") !== "true") await press("toggle-tree");
      await press("layout-mode-grid");
      await chooseFamily("nodes");
      const nodes = await control("engineering-table", { timeoutMs: T.ui });
      const { was, input } = await cellApply(nodes, (id) => /-x$/.test(id ?? ""), "0.002");
      const region = nodes.querySelector('[data-testid="table-apply-outcome"]');
      const said = regionSays(region);
      const details = region ? await openDetails(region, "the Node fields table's") : "no region";
      return `${before}the grid is ${nodes.classList.contains("compact-table") ? "compact" : "NOT compact"}, ${nodes.querySelector("[data-editor-anchor]") ? "with" : "without"} a persistent editor; the cell was ${was}; ${said}; its Details: ${details}; the value still in the cell's editor: ${input}; the window ${window.innerWidth} x ${window.innerHeight}; kept: ${tableKeptSays(nodes)}`;
    });
  }

  const JOURNEYS = { "solve-and-results": solveAndResults, report, exports: exportsPage, "reference-system": referenceSystem, "mixed-standing": (journey, plan) => standingJourney(journey, plan, "the friction-sliding model"), "mixed-standing-one-way": (journey, plan) => standingJourney(journey, plan, "the one-way-pressed model"), "prepared-project": preparedProject, "refused-stored-run": refusedStoredRun, "save-and-reopen": saveAndReopen, "save-and-reopen-reference": saveAndReopen, "guard-real-store": guardRealStore, "health-one-rule-mixed": healthOneRuleMixed, "health-one-rule-stored": healthOneRuleStored, "silent-apply": silentApply, "window-cannot-write": windowCannotWrite };

  (async () => {
    const result = { nonce: null, ok: false, journey: null, user_agent: navigator.userAgent };
    let journey = null;
    try {
      const plan = await call("native_smoke_plan");
      nonce = plan.nonce;
      result.nonce = plan.nonce;
      result.journey = plan.journey;
      if (plan.timeouts) T = { ...T, ...plan.timeouts };
      const run = plan.attended === true ? attendedStart : JOURNEYS[plan.journey] ?? LOADS_CHOICES_JOURNEYS[plan.journey];
      if (!run) throw new Error(`unknown journey ${plan.journey}`);
      // An attended launch's guards, first of all: before the window is brought to the front and before the start.
      if (plan.attended === true) {
        try { installAttendedGuards(); guards.installed = ["file panels", "file drops", "file field changes", "agent start"]; guards.at = Date.now(); } catch (error) { guards.error = String(error?.message ?? error).slice(0, 300); }
      }
      await waitFor("the desktop shell", () => byTestId("desktop-preview-shell") && byTestId(`tree-row-project-${encodeURIComponent(plan.bundled_project_id)}`), T.step);
      await sleep(1000);
      if (plan.show_window) await showWindow();
      await readMenu();
      await log(`native walkthrough ${plan.journey} started`);
      journey = new Journey(plan);
      await run(journey, plan);
      result.ok = true;
    } catch (error) {
      result.error = `${error?.message ?? error}${error?.stack ? `\n${error.stack}` : ""}`;
      await log(`FAILED: ${result.error}`);
    }
    result.steps = journey?.count ?? 0;
    result.stopped_at = journey?.broken ?? null;
    await call("native_smoke_finish", { report: result });
  })();
})();
