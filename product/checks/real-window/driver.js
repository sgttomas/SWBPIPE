(() => {
  const ipc = window.__TAURI_INTERNALS__;
  const call = (command, args) => ipc.invoke(command, args ?? {});
  const READY_MS = 15000;
  const SETTLE_MS = 15000;

  const pause = () => new Promise((resolve) => setTimeout(resolve, 25));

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
  const elements = selector => [...document.querySelectorAll(selector)].filter(drawn);
  const buttons = new Set(["button", "menuitem", "tab"]);
  const regions = new Set(["region", "dialog", "tabpanel", "complementary"]);

  function nameOf(element) {
    const by = element.getAttribute("aria-labelledby");
    if (by) return by.trim().split(/\s+/).map(id => document.getElementById(id)?.textContent.trim() ?? "").join(" ");
    if (element.hasAttribute("aria-label")) return element.getAttribute("aria-label").trim();
    if (element.labels?.length) return [...element.labels].map(text).join(" ");
    if (element.matches("input[type=button],input[type=submit],input[type=reset]")) return element.value;
    if (element.matches("section[title]")) return element.title.trim();
    return text(element);
  }

  function role(element) {
    const explicit = element.getAttribute("role");
    if (explicit) return explicit.trim().split(/\s+/)[0];
    if (element.matches("button,input[type=button],input[type=submit],input[type=reset]")) return "button";
    if (element.matches("aside")) return "complementary";
    if (element.matches("dialog")) return "dialog";
    if (element.matches("section[aria-label],section[aria-labelledby],section[title]")) return "region";
    return "";
  }

  const controls = () => elements("button,input,[role]").filter(e => buttons.has(role(e)));

  function inventory(list) {
    const entries = list === "controls" ? controls()
      : list === "regions" ? elements("aside,dialog,section,[role]").filter(e => regions.has(role(e)))
      : elements("body > *,main > *").filter(e => !regions.has(role(e)));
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

  const fields = label => elements("input,textarea,select").filter(e => nameOf(e) === label);

  async function change({ label, text }, select) {
    const field = single(fields(label), `field "${label}"`);
    reachable(field, `field "${label}"`);
    field.focus();
    if (select) {
      if (!field.matches("select") || field.multiple) throw new Error(`expected a single choice for "${label}"`);
      const option = single([...field.options].filter(o => o.label === text), `option "${text}"`);
      if (option.matches(":disabled") || option.closest("[hidden]")) throw new Error(`option "${text}" is unavailable`);
      field.selectedIndex = option.index;
    } else {
      if (!field.matches("textarea,input:not([type]),input[type=text],input[type=number],input[type=search]") || field.readOnly) {
        throw new Error(`expected an editable field for "${label}"`);
      }
      field.value = text;
      if (field.value !== text) throw new Error(`field "${label}" refused the entry`);
    }
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
    field.blur();
    await pause();
  }

  function read(label) {
    if (label.list) return inventory(label.list);
    const targets = fields(label);
    const terms = elements("[id]").filter(e => !e.children.length && text(e) === label);
    if (terms.length || !targets.length) {
      const term = single(terms, `label "${label}"`);
      targets.push(...elements("[aria-labelledby]").filter(e => e.getAttribute("aria-labelledby").split(/\s+/).includes(term.id)));
    }
    const target = single([...new Set(targets)], `value labelled "${label}"`);
    exposed(target, `value labelled "${label}"`);
    if (target.matches("select")) return { label, value: single([...target.selectedOptions], "selected option").label };
    return { label, value: target.matches("input,textarea") ? target.value : text(target) };
  }

  async function perform(step) {
    const outcome = { id: step.id, observed: [] };
    try {
      if (step.click !== undefined) await click(step.click);
      if (step.enter !== undefined) await change(step.enter, false);
      if (step.select !== undefined) await change(step.select, true);
      await until(() => !document.querySelector('[aria-busy="true"]'), SETTLE_MS, "the window to settle");
      if (step.read !== undefined) outcome.observed.push(read(step.read));
    } catch (error) {
      outcome.error = String(error?.message ?? error);
    }
    return outcome;
  }

  async function run() {
    const plan = await call("native_smoke_plan");
    const report = { nonce: plan.nonce, head: plan.head, launch: plan.launch, steps: [] };
    try {
      await until(() => document.body?.dataset.ready === "true", READY_MS, "the page to be ready");
      for (const step of plan.steps) {
        const outcome = await perform(step);
        report.steps.push(outcome);
        if (outcome.error) break;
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
