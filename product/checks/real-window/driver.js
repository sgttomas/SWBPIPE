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

  const named = (element) => (element.getAttribute("aria-label") ?? element.textContent ?? "").trim();

  function single(found, what) {
    if (found.length !== 1) throw new Error(`expected one ${what}, found ${found.length}`);
    return found[0];
  }

  async function click(name) {
    const button = single([...document.querySelectorAll("button")].filter((b) => named(b) === name), `button "${name}"`);
    if (button.disabled) throw new Error(`button "${name}" is disabled`);
    button.click();
    await pause();
    await until(() => !button.disabled, SETTLE_MS, `button "${name}" to settle`);
  }

  function read(label) {
    const term = single([...document.querySelectorAll("[id]")].filter((e) => e.textContent.trim() === label && !e.children.length),
      `label "${label}"`);
    const value = single([...document.querySelectorAll("[aria-labelledby]")]
      .filter((e) => e.getAttribute("aria-labelledby").split(/\s+/).includes(term.id)), `value labelled "${label}"`);
    return { label, value: value.textContent.trim() };
  }

  async function perform(step) {
    const outcome = { id: step.id, observed: [] };
    try {
      if (step.click !== undefined) await click(step.click);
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
