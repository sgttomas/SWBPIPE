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

  function layoutRows(viewport) {
    const grid = single(elements('table[aria-label="Layout rows"]'), "layout table");
    return [...single([...grid.tBodies], "layout body").rows].filter(drawn).map(row => {
      const cells = [...row.cells].slice(0, 8);
      if (cells.length !== 8 || !cells.every(drawn)) throw Error("Incomplete layout row");
      // Why: A scrolled-off row and a row behind the sticky header both have client rectangles.
      if (viewport) for (const cell of cells) {
        const rect = cell.getBoundingClientRect();
        if (rect.top < viewport.top || rect.bottom > viewport.bottom ||
            rect.left < viewport.left || rect.right > viewport.right) throw Error("Clipped layout row");
        for (const x of [rect.left+1, rect.left+rect.width/2, rect.right-1]) {
          for (const y of [rect.top+1, rect.top+rect.height/2, rect.bottom-1]) {
            if (!cell.contains(document.elementFromPoint(x,y))) throw Error("Covered layout row");
          }
        }
      }
      return cells.map(text);
    });
  }

  function resultViewport(grid) {
    const root = document.documentElement;
    let left = 0, top = 0, right = root.clientWidth, bottom = root.clientHeight;
    // The border box includes the horizontal scrollbar. Intersect the usable
    // grid with any clipping panels between it and the window.
    for (let node = grid; node && node !== root; node = node.parentElement) {
      const box = node.getBoundingClientRect();
      const style = window.getComputedStyle(node);
      if (node === grid || style.overflowX !== "visible") {
        const x = box.left + node.clientLeft;
        left = Math.max(left, x);
        right = Math.min(right, x + node.clientWidth);
      }
      if (node === grid || style.overflowY !== "visible") {
        const y = box.top + node.clientTop;
        top = Math.max(top, y);
        bottom = Math.min(bottom, y + node.clientHeight);
      }
    }
    return { left, right, top, bottom };
  }

  function resultText(grid, row, headers, cell) {
    const view = resultViewport(grid);
    const before = cell.getBoundingClientRect();
    if (before.left < view.left || before.right > view.right) {
      if (!["auto", "scroll"].includes(window.getComputedStyle(grid).overflowX)) throw Error("Cannot scroll results");
      grid.scrollBy({ left: (before.left + before.right - view.left - view.right) / 2, behavior: "instant" });
    }
    const box = cell.getBoundingClientRect();
    const body = row.getBoundingClientRect();
    // The sticky cells themselves can move independently of the header row.
    const top = Math.max(view.top, ...headers.map(header => header.getBoundingClientRect().bottom));
    if (!(body.top >= top && body.bottom <= view.bottom && box.top >= body.top && box.bottom <= body.bottom)) {
      throw Error("Clipped result row");
    }
    const value = cell.innerText;
    if (!value.trim() || cell.children.length || value !== cell.textContent) throw Error("Missing result text");
    const range = document.createRange();
    range.selectNodeContents(cell);
    const lines = [...range.getClientRects()];
    if (!lines.length) throw Error("Missing result lines");
    const objects = elements("body *").map(item => ({
      item, rect: item.getBoundingClientRect(), passive: window.getComputedStyle(item).pointerEvents === "none",
    }));
    for (const line of lines) {
      if (!(line.width > 0 && line.height > 0 && line.left >= Math.max(view.left, box.left)
          && line.right <= Math.min(view.right, box.right) && line.top >= box.top && line.bottom <= box.bottom)) {
        throw Error("Clipped result text");
      }
      visibleArea(cell, (x, y) => document.elementFromPoint(x, y) === cell, objects, line);
    }
    return value;
  }

  function resultRow() {
    const table = single(elements('table[aria-label="Solved results"]'), "results table");
    const grid = table.closest(".results-grid");
    const body = single([...table.tBodies], "results body");
    const row = body.rows[0];
    const headers = [...single([...(table.tHead?.rows ?? [])], "results heading").cells];
    if (!grid || !row || ![grid, body, row, ...headers, ...row.cells].every(drawn)
        || !headers.length || headers.length !== row.cells.length) throw Error("Incomplete result row");
    displayedSolve();
    const cells = [["component", "Component"], ["sign_convention", "Sign convention"]].map(([key, label]) => {
      const cell = single([...row.cells].filter(c => c.dataset.column === key), key);
      if (!cell.matches("td") || text(headers[cell.cellIndex]).replace(/\s*[↑↓↕]$/, "") !== label) {
        throw Error("Mislabelled result column");
      }
      return cell;
    });
    const start = grid.scrollLeft;
    const initial = cells.map(cell => cell.innerText);
    try {
      const values = cells.map(cell => resultText(grid, row, headers, cell));
      if (body.rows[0] !== row || cells.some((cell, i) => !cell.isConnected || cell.innerText !== initial[i] || values[i] !== initial[i])) {
        throw Error("Result row changed while scrolling");
      }
      return values;
    } finally {
      grid.scrollLeft = start;
    }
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

  function visibleArea(element, visible, objects, box = element.getBoundingClientRect()) {
    const { clientWidth, clientHeight } = document.documentElement;
    if (!(box.width > 0 && box.height > 0 && box.left >= 0 && box.top >= 0
      && box.right <= clientWidth && box.bottom <= clientHeight)) throw Error("Work area outside window");
    for (const x of [.05, .5, .95]) for (const y of [.05, .5, .95]) {
      if (!visible(box.left + box.width * x, box.top + box.height * y)) throw Error("Covered work area");
    }
    // Why: A floating panel can fit entirely between the regular samples.
    for (const {item,rect,passive,caption} of objects) {
      if (item.contains(element)) continue;
      const left = Math.max(rect.left,box.left), right = Math.min(rect.right,box.right);
      const top = Math.max(rect.top,box.top), bottom = Math.min(rect.bottom,box.bottom);
      if (left >= right || top >= bottom) continue;
      if (passive && !(caption && element.matches("canvas"))) throw Error("Covered work area");
      if (!visible((left+right)/2,(top+bottom)/2)) throw Error("Covered work area");
    }
    return box;
  }

  function drawingFillsView() {
    // Why: Closing a row editor can finish before the canvas has resized and presented the next frame.
    const canvas = single(elements(".figure-canvas canvas"), "drawing canvas");
    const area = single(elements(".figure"), "3D view").getBoundingClientRect();
    const box = canvas.getBoundingClientRect();
    return ["left","top","right","bottom"].every(edge => Math.abs(area[edge] - box[edge]) <= 1)
      && canvas.drawingObservation?.width === canvas.width && canvas.drawingObservation?.height === canvas.height;
  }

  function drawingSpans(canvas, scene) {
    const figure = single(elements(".figure"), "3D view");
    const grid = single(elements(".sheet-scroll"), "layout grid");
    // Why: A cover can be outside both work areas and allow clicks through to the obscured controls.
    const objects = elements("body *").filter(item =>
      !item.matches(".figure-labels") && !item.closest(".figure-labels button")
    ).map(item => ({
      item, rect:item.getBoundingClientRect(), passive:window.getComputedStyle(item).pointerEvents === "none",
      caption:!!item.closest(".drawing-revision"),
    }));
    function onDrawing(x, y, pipe = false) {
      // Why: The revision caption belongs in the work area but cannot cover a pipe end.
      if (pipe && objects.some(({rect:r, caption}) => caption
        && x >= r.left && x < r.right && y >= r.top && y < r.bottom)) return false;
      const hit = document.elementFromPoint(x,y);
      if (hit === canvas) return true;
      if (!hit || !figure.contains(hit)) return false;
      // Why: The view puts selectable labels over the geometry, including at a pipe end.
      const label = hit.closest(".figure-labels button");
      return label ? nameOf(label).endsWith(" in drawing") : !pipe && !!hit.closest(".drawing-revision output");
    }
    const box = visibleArea(canvas, onDrawing, objects);
    const table = single(elements('table[aria-label="Layout rows"]'), "layout table");
    const frame = visibleArea(grid, (x,y) => {
      const hit = document.elementFromPoint(x,y);
      return hit === grid || table.contains(hit);
    }, objects);
    const left = frame.left + grid.clientLeft, top = frame.top + grid.clientTop;
    const rows = layoutRows({left,top,right:left+grid.clientWidth,bottom:top+grid.clientHeight});
    const [revision, ...nodes] = drawingNodes(scene);
    const transform = (matrix, vector) => {
      if (matrix.length !== 16 || !matrix.every(Number.isFinite)) throw Error("Invalid drawing matrix");
      return [0, 1, 2, 3].map(i => vector.reduce((sum, v, j) => sum + v * matrix[i + 4 * j], 0));
    };
    function end(matrix, y) {
      const point = transform(matrix, [0, y, 0, 1]);
      const [x, v, z, w] = transform(scene.projection, transform(scene.view, point));
      if (!(w > 0 && Math.abs(x) < w && Math.abs(v) < w && Math.abs(z) < w)) {
        throw Error("Pipe end outside the camera");
      }
      if (!onDrawing(box.left + (1 + x / w) * box.width / 2,
        box.top + (1 - v / w) * box.height / 2, true)) throw Error("Covered pipe end");
      // Why: The tube matrices use Float32. The short test spans have distinct ends in metres.
      const matches = nodes.filter(node => ["x", "y", "z"].every((axis, i) =>
        Math.abs(point[i] + scene.origin[axis] - Number(node[i + 1])) < 1e-6));
      return single(matches, "drawn node at pipe end")[0];
    }
    const spans = [];
    for (const mesh of scene.meshes) {
      if (mesh.layer !== "model") continue;
      const [kind, id] = JSON.parse(mesh.key);
      if (kind === "node" || kind === "support") continue;
      if (kind !== "pipe" || mesh.role !== "pipe") throw Error("Expected straight pipe instances");
      spans.push([id, end(mesh.matrix, -.5), end(mesh.matrix, .5)]);
    }
    const entered = rows.map(([id, , from, to]) => [id, from, to]);
    if (JSON.stringify(entered.sort()) !== JSON.stringify(spans.sort())) throw Error("Layout and drawing differ");
    return [revision, ...spans];
  }

  function drawingInventory(list) {
    const canvas = single(elements(".figure-canvas canvas"), "drawing canvas");
    const frame = canvas.drawingObservation;
    if (!Number.isSafeInteger(frame?.revision) || !(frame.calls > 0)) throw Error("Missing submitted drawing");
    if (!(frame.width > 2 && frame.height > 2)) throw Error("Empty drawing surface");
    const meshes = frame.meshes.filter(({matrix}) => {
      if (matrix.length !== 16 || !matrix.every(Number.isFinite)) throw Error("Invalid drawing instance");
      // Why: Hidden objects retain the final one and a collapsed pipe can retain both ends.
      const [a,b,c,, d,e,f,, g,h,i] = matrix;
      const volume = a*(e*i-f*h) - d*(b*i-c*h) + g*(b*f-c*e);
      return matrix[15] === 1 && Number.isFinite(volume) && volume !== 0;
    });
    const scene = {...frame, meshes};
    if (list === "drawing nodes") return drawingNodes(scene);
    if (list === "drawing spans") return drawingSpans(canvas, scene);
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
      if (!id) throw Error("Invalid drawing instance");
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
          const part = name.slice("viewport-reaction-".length).replace(/-dimmed$/, "");
          rows.push([id, part, ...matrix.slice(4, 7).map(sign)]);
        }
      }
    }
    return rows.sort();
  }

  function inventory(list) {
    if (list === "inspector editor") {
      // Why: A later click would scroll the button into view and hide a clipped editor.
      const form = single(elements(".record-inspector form.record-edit"), "open property editor");
      const inputs = elements("input, select, textarea", form);
      if (!inputs.includes(document.activeElement)) throw Error("Property editor did not take focus");
      const entries = [...inputs, ...elements("button", form)].map(control => {
        visibleArea(control, (x, y) => control.contains(document.elementFromPoint(x, y)), []);
        return [control.localName, nameOf(control)];
      });
      return { label: "Window inspector editor", value: JSON.stringify(entries) };
    }
    if (list === "model records") {
      const entries = elements(".record-list [data-record-id]").map(e => [e.dataset.recordKind, e.dataset.recordId]);
      return {label:"Window model records", value:JSON.stringify(entries.sort())};
    }
    if (list === "model selection") {
      const entries = [];
      for (const [name, selector] of [
        ["layout", '.run-grid tbody tr[aria-selected="true"] th'],
        ["browser", '.record-list [data-record-id][aria-pressed="true"]'],
        ["drawing", '.figure-labels button[aria-pressed="true"]'],
        ["cases", '.case-link[aria-pressed="true"]'],
      ]) {
        for (const item of elements(selector)) {
          exposed(item, name + " selection");
          entries.push([name, name === "layout" ? text(item) : nameOf(item)]);
        }
      }
      return {label:"Window model selection", value:JSON.stringify(entries)};
    }
    if (list === "results messages") {
      const body = single(elements('aside[aria-label="Results"] .panel-body'), "Results panel");
      return { label: "Window results messages", value: JSON.stringify(text(body).split(/\n+/)) };
    }
    if (list === "result row") return { label: "Window result row", value: JSON.stringify(resultRow()) };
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

  function reachable(element, what, block = "nearest") {
    if (element.matches(":disabled") || element.closest('[aria-disabled="true"],[inert]')) throw new Error(`${what} is disabled`);
    element.scrollIntoView({ behavior: "instant", block, inline: "nearest" });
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
    // Why: A second scroll on focus can move a field at the panel edge before the reading.
    reachable(field, `field "${label}"`, "center");
    field.focus({ preventScroll: true });
    exposed(field, `focused field "${label}"`);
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

  function displayedSolve() {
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
    return { solve, revision };
  }

  function displayedTable() {
    const { solve, revision } = displayedSolve();
    const { columns, rows } = tableContents();
    return { solve, revision, columns, rows: rows.map(row => row.map(text)), range: read("Result rows").value };
  }

  function displayedPage(id) {
    const table = displayedTable();
    const grid = single(elements('table[aria-label="Solved results"]'), "results table");
    const panel = grid.closest(".result-detail");
    const headers = elements("thead th", grid);
    const keys = [...grid.tBodies[0].rows[0].cells].map(cell => cell.dataset.column);
    if (headers.length !== 12 || keys.length !== 12 || headers.some((header, i) => {
      const button = single(elements("button", header), "column button");
      return nameOf(button) !== "Sort by " + table.columns[i] || text(button).replace(/\s*[↑↓↕]$/, "") !== table.columns[i];
    })) {
      throw Error("Missing or mislabelled result header");
    }
    const sorted = headers.filter(header => header.hasAttribute("aria-sort"));
    const key = sorted.length ? single(sorted, "sorted column") : null;
    const filters = [...panel.querySelectorAll(".result-filters output")].map(output => {
      if (!drawn(output)) throw Error("Hidden result filter");
      return [labelOf(output), output.textContent];
    });
    if (new Set(filters.map(([label]) => label)).size !== filters.length) throw Error("Repeated result filter");
    const field = name => single(fields(name, panel), name).value;
    const view = { text: field("Search results"), family: field("Result family"), filters: Object.fromEntries(filters),
      units: field("Display units"), sort: key ? [keys[key.cellIndex], key.getAttribute("aria-sort")] : null };
    const details = single(elements(".result-selection details", panel), "source and identity");
    const summary = single(elements("summary", details), "identity control");
    if (text(summary) !== "Source and identity") throw Error("Missing identity label");
    const closed = !details.open;
    if (closed) summary.click();
    try {
      const term = single(elements("dt", details).filter(label => text(label) === "State"), "state label");
      const state = term.nextElementSibling;
      if (!state?.matches("dd") || !drawn(state)) throw Error("Missing result state");
      return { ...table, id, state: text(state), view, keys };
    } finally {
      if (closed) summary.click();
    }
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

  function windowSettled() {
    // Why: The key or camera can change before the renderer submits the corresponding drawing.
    return !document.querySelector('[aria-busy="true"]')
      && !document.querySelector(".figure-canvas canvas")?.drawingPending;
  }

  function enabledControl(target, name) {
    if (target.matches(":disabled") || target.closest('[aria-disabled="true"],[inert]')) {
      throw Error(name + " is disabled");
    }
    return target;
  }

  async function minimumFrame() {
    const button = name => enabledControl(single(controls().filter(b => nameOf(b) === name), name), name);
    for (const name of ["Panels", "Model entry"]) {
      const target = button(name);
      exposed(target, name);
      target.click();
      await pause();
      await until(windowSettled, SETTLE_MS, name);
    }
    const panel = single(elements("aside .panel-body"), "Model entry scroll area");
    const settings = await reachControl(panel, button("Set shear model"), "Set shear model");
    const forms = [];
    for (const [text, name] of [["Pressure and elasticity", "Pressure case"], ["Project units", "Set angle unit"]]) {
      panel.scrollBy({top: -panel.scrollHeight, behavior: "instant"});
      await pause();
      exposed(single(fields("Entry form"), "Entry form"), "Entry form");
      await change({label: "Entry form", text}, true);
      await until(windowSettled, SETTLE_MS, text);
      const target = name === "Pressure case" ? enabledControl(single(fields(name, panel), name), name) : button(name);
      forms.push(await reachControl(panel, target, name));
    }
    return { ...settings, forms };
  }

  async function reachControl(panel, target, name) {
    const bounds = panel.getBoundingClientRect();
    if (!panel.contains(target)) throw Error(name + " is outside Model entry");
    const before = target.getBoundingClientRect();
    const start = panel.scrollTop;
    if (before.bottom > bounds.bottom || before.top < bounds.top) {
      // Why: A forced reveal can scroll through overflow:hidden even when the person cannot.
      if (!["auto", "scroll"].includes(window.getComputedStyle(panel).overflowY)) throw Error("Model entry cannot scroll");
      panel.scrollBy({top: before.top - bounds.top - (bounds.height - before.height) / 2, behavior: "instant"});
      await pause();
      if (panel.scrollTop === start) throw Error("Model entry did not scroll");
    }
    const box = target.getBoundingClientRect();
    if (box.top < bounds.top || box.bottom > bounds.bottom
        || box.left < bounds.left || box.right > bounds.right) throw Error(name + " clipped after scrolling");
    const checkHits = () => visibleArea(target, (x, y) => target.contains(document.elementFromPoint(x, y)), []);
    checkHits();
    target.focus({preventScroll: true});
    if (document.activeElement !== target) throw Error(name + " cannot take focus");
    const reached = { control: name, scrolled: panel.scrollTop - start };
    if (name !== "Set shear model") return reached;
    // Why: A centre hit alone would pass a button whose lower edge is cut off.
    const original = target.style.clipPath;
    try {
      target.style.clipPath = "inset(0 0 30% 0)";
      checkHits();
      throw Error("The clipped button passed hit testing");
    } catch (error) {
      if (error.message !== "Covered work area") throw error;
    } finally {
      target.style.clipPath = original;
    }
    checkHits();
    return reached;
  }

  const previousPages = [];
  async function perform(step, session) {
    const outcome = { id: step.id, observed: [] };
    try {
      if (!step.capturePage) previousPages.length = 0;
      else if (!step.choice) {
        if (step.click !== "Next" || previousPages.length >= 31) throw Error("Invalid CSV walk");
        const page = displayedPage(step.id);
        if (page.rows.length !== 8) throw Error("Incomplete intermediate page");
        previousPages.push(page);
      }
      const before = step.starts || (step.solve && !step.solve.delayed) ? await session.before() : null;
      if (step.holdOutcome) await session.hold(step.id);
      if (step.call) outcome.tool = await session.tool(step.call);
      if (step.choice) {
        if (step.choice.kind === "csv") {
          outcome.table = step.capturePage
            ? { ...displayedPage(step.id), previous: previousPages.splice(0) } : displayedTable();
        }
        if (await call("native_smoke_clear_choices") !== 0) throw Error("A previous file choice was not used");
        const declined = ["cancel", "keep"].includes(step.choice.kind);
        await call("native_smoke_choose", declined ? {keep: step.choice.kind === "keep"} : {path: step.choice.path});
      }
      if (step.click !== undefined) await click(step.click);
      if (step.holdOutcome) outcome.held = await session.pending();
      if (step.quit) {
        let question;
        await call("native_smoke_press_quit", {how: step.quit, keep: true});
        const end = Date.now() + SETTLE_MS;
        while (!(question = await call("native_smoke_question"))) {
          if (Date.now() > end) throw Error("No question after a quit by " + step.quit);
          await pause();
        }
        outcome.quit = {how: step.quit, question};
      }
      if (step.starts) outcome.started = await session.started(step.id, before);
      if (step.ended) outcome.ended = await session.ended(step.ended);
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
        const native = await session.solution(before, step.solve.delayed);
        await until(() => !document.querySelector('[aria-busy="true"]'), SETTLE_MS, "solve output to settle");
        const labels = step.solve;
        // Why: Earlier solves can have the same revision and progress labels. Bind every reading to this outcome.
        card = readingTarget(labels.outcome + native.id).closest("article");
        if (!card) throw Error("Solve outcome outside its job");
        const list = single(elements("ol,ul,[role=list]", card).filter(e => nameOf(e) === labels.progress), "progress list");
        exposed(list, "progress list");
        const value = label => read(label, undefined, card).value;
        const job = value(labels.job);
        outcome.solve = { native, job, ...(step.solve.delayed && {preview:value("Preview")}), panel: solvePanel(list), revision: value(labels.revision),
          progress: [...list.children].filter(drawn).map(text), outcome: value(labels.outcome + job) };
      }
      await until(windowSettled, SETTLE_MS, "the window to settle");
      if (step.read?.list === "drawing spans") {
        await until(drawingFillsView, SETTLE_MS, "the drawing to fill its work area");
      }
      if (step.choice) {
        const remaining = await call("native_smoke_clear_choices");
        if (remaining !== 0) throw Error("The product did not use the file choice");
        const question = await call("native_smoke_question") ?? null;
        outcome.choice = { kind: step.choice.kind, name: step.choice.name, remaining, question };
      }
      if (step.read !== undefined) outcome.observed.push(read(step.read, scrolled, card));
      if (step.read === "Shown value" && step.call?.arguments.arguments.solve === "@last") {
        outcome.tool.tableJob = tableJob();
      }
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
    if (plan.window === "product" || plan.window === "minimum-frame") pause = () => call("native_smoke_pause");
    const report = { nonce: plan.nonce, head: plan.head, launch: plan.launch, steps: [] };
    try {
      await until(() => document.body?.dataset.ready === "true", READY_MS, "the page to be ready");
      if (plan.window === "minimum-frame") {
        report.size = [window.innerWidth, window.innerHeight];
        report.reached = await minimumFrame();
      }
      let session;
      if (plan.window === "product") {
        report.size = [window.innerWidth, window.innerHeight];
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
