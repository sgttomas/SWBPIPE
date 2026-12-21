import assert from "node:assert/strict";
import {readFileSync,writeFileSync} from "node:fs";
import {test} from "node:test";

function instrumented(source) {
  const start = "for (const step of plan.steps) {";
  const action = "const outcome = await perform(step, session);";
  for (const marker of [start, action]) assert.equal(source.split(marker).length, 2, marker);
  return source.replace(start, `
      const snapshot = async () => {
        const payload = new TextEncoder().encode(JSON.stringify({id:"inspect", request:"layout", arguments:{}}));
        const {document,revision} = await call("read_model",payload);
        const history = await call("read_history",payload);
        return {document,revision,history};
      };
      const cells = () => {
        const form = single(elements("form"),"row editor");
        const seen = {};
        const marked = [...form.querySelectorAll("input,select,output")].filter(drawn);
        for (const input of marked) {
          const label = labelOf(input);
          if (!label || Object.hasOwn(seen,label)) throw Error("Missing or duplicate layout label " + label);
          input.scrollIntoView({behavior:"instant",block:"center",inline:"nearest"});
          seen[label] = read(label,input).value;
        }
        return seen;
      };
      report.changes = [];
      const handler = window.__TAURI_INTERNALS__.transformCallback(({payload})=>{
        if (["change","history"].includes(payload.event)) report.changes.push(payload);
      });
      await call("plugin:event|listen",{event:"session-change",target:{kind:"WebviewWindow",label:"main"},handler});
      report.initial = await snapshot();
      ${start}`).replace(action, `
        const submits = ["Enter row","Place support"].includes(step.click);
        const form = submits ? cells() : null;
        const before = submits ? await snapshot() : null;
        let ignored;
        if (step.click?.startsWith("Trace ") && elements(".layout-trace").length) {
          const button = single(controls().filter(b => nameOf(b) === step.click), "trace button");
          let blocked = false;
          button.addEventListener("click", event => {
            blocked = true;
            event.preventDefault();
            event.stopImmediatePropagation();
          }, {capture:true,once:true});
          await click(step.click);
          if (!blocked) throw Error("The trace control did not intercept its click");
          ignored = [read("Traced field").value, read("Carried into").value];
        }
        ${action}
        if (step.click?.startsWith("Trace ") && !outcome.error) {
          outcome.activeTrace = [read("Traced field").value, read("Carried into").value];
        }
        if (ignored) outcome.ignoredTrace = ignored;
        if (submits) Object.assign(outcome,{form,before});
        if (step.call || step.click) outcome.after = await snapshot();
      `);
}

export function observe(driver) {
  writeFileSync(driver,instrumented(readFileSync(driver,"utf8")));
}

if (import.meta.main) test("the observer refuses a missing or ambiguous driver insertion point",()=>{
  const loop = "for (const step of plan.steps) {";
  const action = "const outcome = await perform(step, session);";
  for (const text of [loop,action,loop+loop+action,loop+action+action]) {
    assert.throws(()=>instrumented(text),assert.AssertionError);
  }
});
