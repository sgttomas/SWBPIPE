(() => {
  const ipc = window.__TAURI_INTERNALS__;
  const call = (command, args) => ipc.invoke(command, args ?? {});
  const READY_MS = 15000;
  const SETTLE_MS = 15000;

  let pause = () => new Promise((resolve) => setTimeout(resolve, 25));

  async function until(test, limit, what) {
    const end = Date.now() + limit;
    while (!test()) {
      if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
      await pause();
    }
  }

  const text = element => element.innerText.trim();
  const drawn = element => [...element.getClientRects()].some(rect => rect.width > 0 && rect.height > 0)
    && element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  const elements = (selector, scope = document) => [...scope.querySelectorAll(selector)].filter(drawn);
  const buttons = new Set(["button", "menuitem", "tab"]);
  const regions = new Set(["region", "dialog", "tabpanel", "complementary"]);

  function labelText(element) {
    const words = [...element.childNodes].map(node => {
      if (node.nodeType === 3) return node.textContent;
      if (node.nodeType !== 1 || node.matches("input,textarea,select,button,output") || !drawn(node)) return "";
      return labelText(node);
    });
    return words.join("").trim().replace(/\s+/g, " ");
  }

  function labelOf(element) {
    const by = element.getAttribute("aria-labelledby")?.trim();
    const references = by ? by.split(/\s+/).map(id => document.getElementById(id)).filter(e => e && drawn(e)) : [];
    return references.map(labelText).filter(Boolean).join(" ") || element.getAttribute("aria-label")?.trim()
      || [...(element.labels ?? [])].filter(drawn).map(labelText).filter(Boolean).join(" ");
  }

  function nameOf(element) {
    if (element.matches("section[title]")) return labelOf(element) || element.title.trim();
    if (element.matches("input[type=button],input[type=submit],input[type=reset]")) return labelOf(element) || element.value.trim();
    return labelOf(element) || text(element);
  }

  function role(element) {
    const explicit = element.getAttribute("role")?.trim();
    if (explicit) return explicit.split(/\s+/)[0];
    if (element.matches("button,input[type=button],input[type=submit],input[type=reset]")) return "button";
    if (element.matches("aside")) return "complementary";
    if (element.matches("dialog")) return "dialog";
    if (element.matches("section") && (labelOf(element) || element.title.trim())) return "region";
    return "";
  }

  const controls = () => elements("button,input,[role]").filter(e => buttons.has(role(e)));

  function unclassified() {
    const result = [];
    function visit(container) {
      for (const node of container.children) {
        if (node.matches("script,style,template") || regions.has(role(node))) continue;
        const wrapper = node.matches("div") && node.children.length && !role(node) && !labelOf(node)
          && ![...node.childNodes].some(child => child.nodeType === 3 && child.textContent.trim());
        if (drawn(node) && !wrapper) result.push(node);
        if (wrapper || node.matches('main,[role="main"]')) visit(node);
      }
    }
    visit(document.body);
    return result;
  }

  function layoutRows() {
    const grid = single(elements('table[aria-label="Layout rows"]'), "layout table");
    return [...single([...grid.tBodies], "layout body").rows].filter(drawn).map(row => {
      const cells = [...row.cells].slice(0, 8);
      if (cells.length !== 8 || !cells.every(drawn)) throw Error("Incomplete layout row");
      return cells.map(text);
    });
  }

  function drawingNodes(scene) {
    const positions = new Map();
    for (const mesh of scene.meshes) {
      if (mesh.layer !== "model") continue;
      const [kind, id] = JSON.parse(mesh.key);
      if (kind !== "node") continue;
      if (!id || positions.has(id)) throw Error("Missing or duplicate drawn node");
      const xyz = ["x", "y", "z"].map((axis, i) => {
        const local = mesh.matrix[12 + i], origin = scene.origin[axis];
        if (!Number.isFinite(local) || !Number.isFinite(origin)) throw Error("Missing drawn coordinate");
        return String(local + origin);
      });
      positions.set(id, xyz);
    }
    const rows = [...positions.keys()].sort().map(id => [id, ...positions.get(id)]);
    return [["revision", String(scene.revision)], ...rows];
  }

  function drawingInventory(list) {
    const canvas = single(elements(".figure-canvas canvas"), "drawing canvas");
    const scene = canvas.drawingObservation;
    if (!Number.isSafeInteger(scene?.revision) || !(scene.calls > 0)) throw Error("Missing submitted drawing");
    if (list === "drawing nodes") return drawingNodes(scene);
    if (!(scene.width > 2 && scene.height > 2)) throw Error("Empty drawing surface");
    const rows = [];
    const original = new Map();
    const sign = n => {
      if (!Number.isFinite(n)) throw Error("Invalid drawing coordinate");
      return n > 0 ? "+" : n < 0 ? "-" : "0";
    };
    let peak;
    if (list === "drawing peak") {
      const token = window.getComputedStyle(canvas).getPropertyValue("--result-scale-7").trim();
      if (!/^#[0-9a-f]{6}$/i.test(token)) throw Error("Missing drawing scale");
      peak = parseInt(token.slice(1), 16);
    }
    for (const mesh of scene.meshes) {
      const [kind, id] = JSON.parse(mesh.key);
      const {matrix, name, role, layer} = mesh;
      if (!id || matrix.length !== 16 || !matrix.every(Number.isFinite)) throw Error("Invalid drawing instance");
      // Why: Hidden objects keep an instance slot with a zero matrix.
      if (!matrix[15]) continue;
      if (layer === "model") {
        if (kind === "node") original.set(id, matrix);
        if (list === "drawing symbols") {
          if (kind === "pipe" && role === "pipe") rows.push([id, kind]);
          if (name.startsWith("symbol-")) rows.push([id, name.slice(7)]);
        }
        if (list === "drawing peak" && mesh.colour === peak) rows.push([kind, id]);
      } else if (layer === "result") {
        if (list === "drawing shape" && role === "deformedShape" && kind === "node") {
          const before = original.get(id);
          if (!before) throw Error("Displacement without its model node");
          rows.push([id, ...[12, 13, 14].map(i => sign(matrix[i] - before[i]))]);
        }
        if (list === "drawing reactions" && kind === "support" && name.startsWith("viewport-reaction-")) {
          rows.push([id, name.slice("viewport-reaction-".length), ...matrix.slice(4, 7).map(sign)]);
        }
      }
    }
    return rows.sort();
  }

  function inventory(list) {
    if (list === "layout rows") return { label: "Window layout rows", value: JSON.stringify(layoutRows()) };
    if (list.startsWith("drawing ")) return { label: "Window " + list, value: JSON.stringify(drawingInventory(list)) };
    const entries = list === "controls" ? controls()
      : list === "regions" ? elements("aside,dialog,section,[role]").filter(e => regions.has(role(e)))
      : unclassified();
    return { label: `Window ${list}`, value: JSON.stringify(entries.map(e => [role(e) || e.localName, nameOf(e)])) };
  }

  function single(found, what) {
    if (found.length !== 1) throw new Error(`expected one ${what}, found ${found.length}`);
    return found[0];
  }

  function exposed(element, what) {
    const rect = element.getBoundingClientRect();
    const hit = document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2);
    if (!element.contains(hit)) throw new Error(`${what} is covered or off screen`);
  }

  function reachable(element, what) {
    if (element.matches(":disabled") || element.closest('[aria-disabled="true"],[inert]')) throw new Error(`${what} is disabled`);
    element.scrollIntoView({ block: "nearest", inline: "nearest" });
    exposed(element, what);
  }

  async function click(name) {
    const button = single(controls().filter(b => nameOf(b) === name), `button "${name}"`);
    reachable(button, `button "${name}"`);
    button.click();
    await pause();
    await until(() => !button.isConnected || !button.disabled, SETTLE_MS, `button "${name}" to settle`);
  }

  const editable = "textarea,input:not([type]),input[type=text],input[type=number],input[type=search]";
  const fields = (label, scope) => elements("input,textarea,select", scope)
    .filter(e => (e.matches(editable) || e.matches("select")) && labelOf(e) === label);

  // Why: A local edit needs the page to process its events. A separate native timer can stall under load.
  function pageTurn() {
    return new Promise(resolve => {
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = () => {
        port1.close();
        port2.close();
        resolve();
      };
      port2.postMessage(null);
    });
  }

  async function change({ label, text }, select, read, local) {
    const field = single(fields(label), `field "${label}"`);
    reachable(field, `field "${label}"`);
    field.focus();
    if (select) {
      if (!field.matches("select") || field.multiple) throw new Error(`expected a single choice for "${label}"`);
      const option = single([...field.options].filter(o => o.label === text), `option "${text}"`);
      if (option.matches(":disabled") || option.closest("[hidden]")) throw new Error(`option "${text}" is unavailable`);
      field.selectedIndex = option.index;
    } else {
      if (!field.matches(editable) || field.readOnly) {
        throw new Error(`expected an editable field for "${label}"`);
      }
      const prototype = field.matches("textarea") ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(prototype, "value").set.call(field, text);
      if (field.value !== text) throw new Error(`field "${label}" refused the entry`);
    }
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
    field.blur();
    if (read === label) await local();
    else await pause();
  }

  function readingTarget(label, scope) {
    const targets = fields(label, scope);
    const terms = elements("[id]", scope).filter(e => !e.children.length && !buttons.has(role(e)) && text(e) === label);
    if (terms.length || !targets.length) {
      const term = single(terms, `label "${label}"`);
      targets.push(...elements("[aria-labelledby]", scope).filter(e => !e.matches("input,select,textarea,button")
        && !buttons.has(role(e)) && e.getAttribute("aria-labelledby").split(/\s+/).includes(term.id)));
    }
    return single([...new Set(targets)], `value labelled "${label}"`);
  }

  function read(label, scrolled, scope) {
    if (label.list) return inventory(label.list);
    const target = readingTarget(label, scope);
    if (scrolled && target !== scrolled) throw new Error(`value labelled "${label}" changed while scrolling`);
    exposed(target, `value labelled "${label}"`);
    if (target.matches("select")) return { label, value: single([...target.selectedOptions], "selected option").label };
    return { label, value: target.matches("input,textarea") ? target.value : text(target) };
  }

  function tableContents() {
    const grid = single(elements('table[aria-label="Solved results"]'), "results table");
    const columns = [...grid.querySelectorAll("th button")].filter(drawn).map(cell => cell.firstChild.textContent.trim());
    const rows = [...grid.querySelectorAll("tbody tr")].filter(drawn).map(row => [...row.cells].filter(drawn));
    return { columns, rows };
  }

  function displayedTable() {
    // Why: An edit can advance the open model while this table still shows an earlier solve.
    const picker = single(elements('select[aria-label="Result solve"]'), "result picker");
    const heading = single(elements(".result-state > span[title]"), "displayed solve");
    const solve = text(heading);
    const selected = single([...picker.selectedOptions], "selected solve");
    const number = /^Revision ([1-9]\d*) · /.exec(selected.label);
    const revision = Number(number?.[1]);
    if (!solve || solve !== selected.value || !Number.isSafeInteger(revision)
        || !heading.previousElementSibling || !drawn(heading.previousElementSibling)
        || text(heading.previousElementSibling) !== `Revision ${revision}`) {
      throw Error("The displayed solve and revision disagree with the selection");
    }
    const { columns, rows } = tableContents();
    return { solve, revision, columns, rows: rows.map(row => row.map(text)), range: read("Result rows").value };
  }

  function tableJob() {
    const job = single(elements(".result-state span[title]"), "job above the table");
    exposed(job, "the job above the table");
    if (!text(job) || job.getAttribute("title") !== text(job)) throw Error("The visible job and its title differ");
    return text(job);
  }

  function suppliedReading(id) {
    const { columns, rows } = tableContents();
    const row = single(rows, "filtered result row");
    if (columns.length !== row.length) throw Error("Missing result header or cell");
    const rounding = single(elements(".result-count > span:not(.result-reading)"), "rounding rule");
    return { id, job: tableJob(), rounding: text(rounding), cells: row.map(text),
      columns: columns.map((label, i) => [row[i].getAttribute("data-column"), label]) };
  }

  function solvePanel(list) {
    const panel = list.closest('aside,[role="complementary"]');
    if (!panel || !drawn(panel)) throw Error("Progress outside the solve panel");
    const labels = panel.querySelectorAll("[aria-label],[aria-labelledby],[title],[alt]");
    // Why: A badge can be drawn by the stylesheet without appearing in the panel's innerText.
    const generated = [panel, ...panel.querySelectorAll("*")].filter(drawn).flatMap(element =>
      ["::before", "::after"].map(pseudo => window.getComputedStyle(element, pseudo).content)
        .filter(value => value && value !== "none" && value !== "normal"));
    return [text(panel), labelOf(panel), ...generated, ...[...labels].filter(drawn).flatMap(element =>
      [labelOf(element), element.getAttribute("title"), element.getAttribute("alt")])].filter(Boolean).join("\n");
  }

  async function perform(step, session) {
    const outcome = { id: step.id, observed: [] };
    try {
      if (step.call) outcome.tool = await session.tool(step.call);
      const before = step.solve ? await session.before() : null;
      if (step.choice) {
        if (step.choice.kind === "csv") outcome.table = displayedTable();
        if (await call("native_smoke_clear_choices") !== 0) throw Error("A previous file choice was not used");
        await call("native_smoke_choose", {path: step.choice.path});
      }
      if (step.click !== undefined) await click(step.click);
      const local = session ? pageTurn : pause;
      if (step.enter !== undefined) await change(step.enter, false, step.read, local);
      if (step.select !== undefined) await change(step.select, true, step.read, local);
      let scrolled;
      if (step.scroll !== undefined) {
        scrolled = readingTarget(step.scroll);
        scrolled.scrollIntoView({ behavior: "instant", block: "center", inline: "nearest" });
        await local();
      }
      if (step.call) await pause();
      let card;
      if (step.solve) {
        const native = await session.solution(before);
        await until(() => !document.querySelector('[aria-busy="true"]'), SETTLE_MS, "solve output to settle");
        const labels = step.solve;
        // Why: Earlier solves can have the same revision and progress labels. Bind every reading to this outcome.
        card = readingTarget(labels.outcome + native.id).closest("article");
        if (!card) throw Error("Solve outcome outside its job");
        const list = single(elements("ol,ul,[role=list]", card).filter(e => nameOf(e) === labels.progress), "progress list");
        exposed(list, "progress list");
        const value = label => read(label, undefined, card).value;
        const job = value(labels.job);
        outcome.solve = { native, job, panel: solvePanel(list), revision: value(labels.revision),
          progress: [...list.children].filter(drawn).map(text), outcome: value(labels.outcome + job) };
      }
      await until(() => !document.querySelector('[aria-busy="true"]'), SETTLE_MS, "the window to settle");
      if (step.choice) {
        const remaining = await call("native_smoke_clear_choices");
        if (remaining !== 0) throw Error("The product did not use the file choice");
        outcome.choice = { kind: step.choice.kind, name: step.choice.name, remaining };
      }
      if (step.read !== undefined) outcome.observed.push(read(step.read, scrolled, card));
    } catch (error) {
      outcome.error = String(error?.message ?? error);
    }
    return outcome;
  }

  async function run() {
    const plan = await call("native_smoke_plan");
    if (plan.window === "product" && plan.steps.some(step => step.read?.list?.startsWith("drawing "))) {
      window.observeDrawingNodes = true;
    }
    // Why: WebKit can postpone a short timer for over a second in a covered window.
    if (plan.window === "product") pause = () => call("native_smoke_pause");
    const report = { nonce: plan.nonce, head: plan.head, launch: plan.launch, steps: [] };
    try {
      await until(() => document.body?.dataset.ready === "true", READY_MS, "the page to be ready");
      let session;
      if (plan.window === "product") {
        const request = new TextEncoder().encode(JSON.stringify({ id: "identify", request: "window-check", arguments: {} }));
        const list = await call("read_capabilities", request);
        report.identity = { title: document.title, capabilities: Object.keys(list).sort() };
        session = await productSession(call, plan, report, until, pause);
      }
      for (const step of plan.steps) {
        if (plan.window === "product") await call("native_smoke_log", { line: "Step " + JSON.stringify(step.id) });
        const outcome = await perform(step, session);
        report.steps.push(outcome);
        if (outcome.error) break;
        if (report.supplied && step.read === "Shown value") {
          (report.supplied.drawn ??= []).push(suppliedReading(step.id));
        }
      }
      if (report.supplied && !report.steps.some(step => step.error)) {
        report.supplied.visible = tableJob();
      }
      report.completed = report.steps.length === plan.steps.length && report.steps.every((s) => !s.error);
    } catch (error) {
      report.error = String(error?.message ?? error);
      report.completed = false;
    }
    await call("native_smoke_finish", { report, hold: plan.ending === "kill" });
  }

  run().catch((error) => call("native_smoke_finish", { report: { error: String(error?.message ?? error), completed: false } }));
})();
