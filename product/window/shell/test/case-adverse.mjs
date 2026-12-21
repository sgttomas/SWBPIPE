import assert from "node:assert/strict";
import {test} from "node:test";

// Why: Restoring the original field lets the same trial continue with a real entry.
export async function inspectOpening(step, variants, {readingTarget, reachable, perform, session, pause}) {
  const field = readingTarget(step.read);
  const hint = target => {
    if (!target.matches("input:placeholder-shown")) return "";
    const style = getComputedStyle(target, "::placeholder");
    return style.visibility === "hidden" || style.display === "none" || style.opacity === "0"
      ? "" : target.placeholder;
  };
  const result = {hint:hint(field), variants:[]};
  for (const [kind,value] of variants) {
    const trial = kind === "button" ? document.createElement("button") : field.cloneNode(true);
    if (kind === "button") {
      trial.type = "button";
      trial.textContent = value;
    } else if (kind === "placeholder") {
      trial.placeholder = value;
    } else {
      trial.value = value;
      if (kind === "attribute") trial.dataset.default = "true";
    }
    field.replaceWith(trial);
    try {
      await pause();
      reachable(trial, "planted " + step.read);
      const reading = await perform(step,session);
      const seen = kind === "button" ? trial.innerText : kind === "placeholder" ? hint(trial) : trial.value;
      result.variants.push({...reading, kind, seen, hint:hint(trial)});
    } finally {
      trial.replaceWith(field);
    }
  }
  return result;
}

export const openings = {
  "thrust-blank-x":[["filled","250"],["placeholder","250"],["attribute","250"]],
  "thrust-blank-target-node":[["filled","n1"],["button","n1"],["attribute","n1"]],
  "turn-blank-x":[["carried","33.625"]],
  "turn-blank-target-node":[["carried","n4"]],
};

export function rejectOpenings(step, row, blank) {
  const expected = openings[step.id] ?? [];
  assert.deepEqual(row.variants.map(v => [v.kind,v.seen]), expected, step.id + ": missing field trial");
  for (const variant of row.variants) {
    if (variant.kind === "button") assert.match(variant.error, /expected one label "Target node"/);
    else assert.equal(variant.error, undefined);
    assert.throws(() => blank(step, variant), assert.AssertionError, step.id + ": " + variant.kind);
  }
}

// Why: Substituting inputs at submission exercises the installed panel and the native revision check.
const trials = [
  ["first-node", "pull", {"Target node":"n1"}],
  ["last-case", "pull", {"Load case":"cold"}],
  ["previous-case", "thrust", {"Load case":"tidal"}],
  ["drop-sign", "pull", {Y:"13.25"}],
  ["swap-axes", "pull", {Y:"21",Z:"-13.25"}],
  ["force-as-moment", "pull", {Action:"Moment","X unit":"N*m","Y unit":"N*m","Z unit":"N*m"}],
  ["fixed-newtons", "pull", {"X unit":"N","Y unit":"N","Z unit":"N"}],
  ["fixed-pounds", "thrust", {"X unit":"lbf","Z unit":"lbf"}],
  ["fixed-newton-metres", "twist", {"X unit":"N*m","Z unit":"N*m"}],
  ["fixed-kilonewton-metres", "turn", {"Y unit":"kN*m"}],
  ["wrong-factor", "pull", {"X unit":"N",X:String(4.5*4.4)}],
  ["invent-component", "empty", {X:"250","X unit":"N"}],
  ["every-case", "pull", {}],
  ["window-only", "pull", {}],
];

export const substitutions = Object.fromEntries([
  ...trials.map(([name,,patch]) => ["probe-"+name,patch]),
  ["probe-pressure", {"Pressure regions":"No pressure regions"}],
]);

export function plantSubmission(step, patch, readingTarget) {
  const form = readingTarget(step.click === "Define case" ? "Case ID" : "Load ID").form;
  const data = {};
  if (step.id === "probe-window-only") {
    form.addEventListener("submit", event => {
      event.preventDefault();
      event.stopImmediatePropagation();
      const result = readingTarget("Case tidal");
      result.textContent = "pull";
      data.drawn = result.innerText;
    }, {once:true, capture:true});
  } else {
    form.addEventListener("formdata", event => {
      for (const [name,value] of Object.entries(patch)) event.formData.set(name,value);
      data.sent = Object.fromEntries(event.formData);
    }, {once:true});
  }
  return data;
}

export async function challengeSubmissions(plans, launch, add, compare) {
  const {setup,steps} = plans.find(p => p.file.endsWith("/cases.json"));
  const sample = plans.find(p => p.file.endsWith("/corrections.json")).setup.find(op => op.id === "live");
  const cases = ["tidal","cold"].map((id,i) => ({
    ...sample, id, arguments:{...sample.arguments, target:id, position:setup.length+i},
  }));
  for (const [name,load,patch] of trials) {
    const fields = steps.filter(step => step.id.startsWith((load === "empty" ? "pull" : load)+"-") &&
      (step.enter || step.select) && (load !== "empty" || ["Load ID","Load case","Target node","Action","Axes"]
        .includes((step.enter ?? step.select).label)));
    const enter = [...steps.slice(0,2), steps.find(step => step.id === "load-entry"), ...fields];
    if (name === "previous-case") {
      const index = enter.findIndex(step => step.select?.label === "Load case");
      const previous = steps.find(step => step.id === "pull-load-case");
      enter.splice(index,0,previous);
    }
    const submit = {id:"probe-"+name, click:"Add point load", read:"Revision"};
    const report = await launch([...setup,...cases], enter, submit);
    const sent = report.steps.at(-1);
    const intended = structuredClone(report.initial.document);
    const inputs = Object.fromEntries(fields.map(step => {
      const {label,text} = step.enter ?? step.select;
      return [label,text];
    }));
    if (load !== "empty") add(intended, inputs, true);
    const changed = structuredClone(report.initial.document);
    if (name === "window-only") {
      assert.equal(sent.fault.drawn, "pull");
      assert.equal(sent.native.revision, report.initial.revision);
    } else {
      const altered = {...inputs,...patch};
      for (const [field, value] of Object.entries(altered)) assert.equal(sent.fault.sent[field],value,name);
      add(changed, altered, true);
      if (name === "every-case") add(changed,{...inputs,"Load ID":"extra","Load case":"cold"},true);
      assert.equal(sent.native.revision, report.initial.revision+(name === "every-case" ? 2 : 1), name);
    }
    compare(sent.native.document,changed,name);
    assert.throws(() => compare(sent.native.document,intended,name),assert.AssertionError,name);
    console.log("Detected planted entry " + name);
  }
  const tip = plans.find(p => p.file.endsWith("/cantilever.json"));
  const until = tip.steps.findIndex(step => step.id === "tip-load-pressure-refused");
  assert.ok(until>0);
  const trial = await launch(tip.setup, tip.steps.slice(0,until),
    {id:"probe-pressure", click:"Define case", read:"Revision"});
  const end = trial.steps.at(-1);
  assert.equal(end.fault.sent["Pressure regions"],"No pressure regions");
  assert.equal(end.native.revision,trial.initial.revision+1);
  const last = end.native.document.records.at(-1);
  assert.equal(last.kind,"case");
  assert.deepEqual(last.fields.pressure_regions, {entered:{value:[],source:last.source}});
  assert.throws(() => compare(end.native.document,trial.initial.document,"implicit absence"),assert.AssertionError);
  console.log("Detected a silent pressure declaration in the cantilever");
}

if (import.meta.main) {
  test("every planted field must be drawn and refused for its value", () => {
    const step = {id:"turn-blank-x"};
    const trial = {kind:"carried",seen:"33.625"};
    rejectOpenings(step, {variants:[trial]}, () => assert.fail("changed"));
    for (const variants of [[],[{...trial,seen:""}],[{...trial,error:"window failed"}]]) {
      assert.throws(() => rejectOpenings(step, {variants}, () => assert.fail("changed")), assert.AssertionError);
    }
    assert.throws(() => rejectOpenings(step, {variants:[trial]}, () => {}), assert.AssertionError);
    assert.equal(new Set(Object.keys(substitutions)).size, trials.length+1);
  });
}
