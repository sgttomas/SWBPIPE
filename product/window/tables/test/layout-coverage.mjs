import assert from "node:assert/strict";
import { test } from "node:test";

export function checkCoverage(plans, coverage, assignments, launches) {
  const links = new Map(assignments.map(row => [row.item, row.requirements]));
  for (const plan of plans) checkLinks(plan, links);
  const steps = name => plans.find(plan => plan.file === "steps/DEL-10-02/" + name + ".json").steps;
  const blank=steps("cantilever").find(step=>step.id==="support-draft");
  assert.deepEqual(blank.requirements,["REQ-001"]);
  assert.deepEqual(blank.items,["SOW-010"]);
  assert.equal(blank.expect,"Choose…");
  const connections = steps("connections");
  const runs=launches(connections);
  assert.equal(runs.length,2,"Reopen the entered run before placing the supports");
  const [entered,reopened]=runs.map(run=>run.steps);
  checkMembers(coverage, entered);
  checkSupports(coverage, reopened);
  const saved=entered.at(-1);
  assert.equal(saved.choose.save,"Entered run.json");
  assert.equal(saved.expect,saved.choose.save);
  const open=reopened.find(step=>step.choose?.reopen);
  assert.equal(open.choose.reopen,saved.expect);
  assert.equal(open.expect,saved.expect);
  assert.ok(reopened.indexOf(open)<reopened.findIndex(step=>step.click==="Add support"));
  const joint = evidence(coverage, "SOW-025", "Across the expansion joint", connections);
  assert.equal(joint["Insulation thickness"].expect,"7 mm");
  assert.equal(joint["Wind exposure"].expect,"false");
  for (const name of ["Wind exposure", "Insulation thickness", "Material"]) {
    assert.equal(joint[name+" source"].expect,"Carried from r8");
  }
  const past = evidence(coverage, "SOW-026", "Material across the expansion joint", connections);
  assert.equal(past["Inspected element"].expect,"r7");
  assert.equal(past["Traced field"].expect,"Material");
  assert.equal(past["Carried into"].expect,"r8, r9");
  const wrongBranch = connections.map(step => step.id === "s10-start" ? { ...step, expect: "n9" } : step);
  assert.throws(() => checkSupports(coverage, wrongBranch), /Start of r10/);
  checkCarries(coverage, steps("carries"));
  checkTraces(coverage, steps, launches);
}

function checkLinks({ file, target, steps }, links) {
  assert.equal(target, "product", file);
  assert.ok(steps.some(step => step.requirements?.length), file);
  for (const step of steps) {
    if (step.restart) continue;
    const items = step.items.map(entry => entry.item ?? entry);
    const linked = (item, requirement) => links.get(item)?.includes(requirement);
    for (const requirement of step.requirements) {
      assert.ok(items.some(item => linked(item, requirement)), file + " " + step.id + " " + requirement);
    }
    for (const item of items) {
      assert.ok(step.requirements.some(requirement => linked(item, requirement)), file + " " + step.id + " " + item);
    }
  }
}

// Why: Cell labels repeat on different rows and on both sides of a restart.
function evidence(coverage, item, part, rows, requirement = "REQ-090") {
  const selected = rows.filter(row => row.requirements?.includes(requirement) &&
    row.items.some(entry => entry.item === item && entry.part === part));
  const labels = coverage[item]?.parts?.[part];
  assert.ok(labels?.length, part);
  assert.deepEqual(selected.map(row => row.read).sort(), labels.toSorted(), part);
  return Object.fromEntries(selected.map(row => [row.read, row]));
}

const members = [
  ["SOW-004", "Straight pipe"], ["SOW-004", "Bend"], ["SOW-005", "Tee"], ["SOW-006", "Reducer"],
  ["SOW-009", "Rigid element"], ["SOW-007", "Valve", "Valve with section"],
  ["SOW-007", "Flange", "Flange with section"], ["SOW-008", "Expansion joint"],
  ["SOW-007", "Valve", "Valve without section"], ["SOW-005", "Straight pipe", "Branch from n2"],
  ["SOW-007", "Flange", "Flange without section"],
];

function checkMembers(coverage, rows) {
  const changed = evidence(coverage, "SOW-018", "Change the proposed number", rows, "REQ-006");
  assert.equal(changed["End number"].enter.text, "912");
  assert.equal(changed["End number source"].expect, "Entered");
  assert.equal(changed["Last element"].click, "Enter row");
  assert.equal(changed["Last element"].expect, "r5");
  assert.equal(changed["Inspected element"].expect, "r5");
  assert.equal(changed["Stored end number"].expect, "912");
  for (const [index, [item, kind, part = kind]] of members.entries()) {
    const number = index + 1;
    const member = evidence(coverage, item, part, rows, "REQ-001");
    const layout = evidence(coverage, "SOW-018", part, rows, "REQ-006");
    assert.equal(member["Element kind"].select.text, kind);
    assert.equal(member["Element ID"].enter.text, "r" + number);
    assert.equal(member["Last element"].click, "Enter row");
    assert.equal(member["Last element"].expect, "r" + number);
    assert.equal(layout.Elements.expect, String(number));
    assert.equal(member["Inspected element"].expect, "r" + number);
    assert.equal(member["Row kind"].expect, kind);
    assert.equal(member["Start node"].expect, number === 1 ? "origin" : number === 10 ? "n2" : "n" + index);
    assert.equal(member["End node"].expect, "n" + number);
    assert.equal(layout["From node"].expect, member["Start node"].expect);
    assert.equal(layout["End node ID"].enter.text, member["End node"].expect);
    assert.equal(layout["End number source"].expect, "Offered");
    assert.equal(layout["Stored end number"].expect, number===5 ? "912" : layout["End number"].expect);
    if (kind==="Tee") assert.equal(member["Stored branch node"].expect, member["Branch node"].enter.text);
    assert.equal(layout["Offset unit"].expect, "mm");
    for (const axis of ["X", "Y", "Z"]) {
      const offset=layout["Offset " + axis].enter.text;
      assert.ok(offset);
      assert.equal(layout["Δ"+axis+" (m)"].expect, String(Number(offset)/1000));
    }
    if (item === "SOW-007") {
      const selected = evidence(coverage, item, part, rows, "REQ-044");
      assert.equal(selected["Row section"].expect, number < 9 ? "S" : "Without section");
      assert.equal(selected["Pipe section"].select.text, number < 9 ? "Use section" : "Without section");
    }
  }
}

function checkSupports(coverage, rows) {
  const kinds = ["Anchor", "Guide", "Line stop", "Rest with lift-off", "Gap", "Friction support",
    "Linear spring", "Variable spring", "Constant-effort hanger", "Snubber"];
  const description = n => n ? "s" + n + " · " + kinds[n - 1] : "—";
  for (const [index, kind] of kinds.entries()) {
    const number = index + 1;
    const from = number === 10 ? 2 : index;
    const support = evidence(coverage, "SOW-010", kind, rows, "REQ-001");
    assert.equal(support["Support kind"].select.text, kind);
    assert.equal(support["Support node"].select.text, "n" + number);
    assert.equal(support["Support ID"].enter.text, "s" + number);
    assert.equal(support["Supports"].click, "Place support");
    assert.equal(support["Supports"].expect, String(number));
    assert.equal(support["Inspected element"].click, "Inspect r" + number);
    assert.equal(support["Inspected element"].expect, "r" + number);
    assert.equal(support["Start node"].expect, from ? "n" + from : "origin", "Start of r" + number);
    assert.equal(support["End node"].expect, "n" + number);
    assert.equal(support["Supports at end"].expect, description(number));
    assert.equal(support["Supports at start"].expect, description(from));
  }
}

const fields = ["Material", "Section", "Installation temperature", "Wind exposure",
  ...["Insulation", "Lining", "Coating"].flatMap(layer => [layer + " thickness", layer + " density"]),
  ...["Cold", "Hot"].flatMap(condition => ["Temperature", "Gauge pressure", "Contents", "Contents density"]
    .map(field => field + " · " + condition))];

function checkCarries(coverage, rows) {
  const cells = part => evidence(coverage, "SOW-025", part, rows);
  const first = cells("Entered on r1");
  const second = cells("Entered on r2");
  const offered = cells("Offered from r2");
  const changed = cells("Pressure changed on r3");
  const stored = cells("Offered from the entered r3");
  const branch = cells("Branch from r1");
  const third = cells("Stored on r3"), fourth = cells("Stored on r4");
  assert.equal(third["Inspected element"].expect,"r3");
  assert.equal(fourth["Inspected element"].expect,"r4");
  assert.equal(second.Revision.expect,"8");
  assert.equal(offered.Revision.expect,second.Revision.expect);
  assert.equal(changed.Revision.expect,"11");
  assert.equal(stored.Revision.expect,changed.Revision.expect);
  for (const [part, id] of [[first, "r1"], [second, "r2"], [changed, "r3"], [branch, "r4"]]) {
    assert.equal(part["Last element"].click, "Enter row");
    assert.equal(part["Last element"].expect, id);
  }
  assert.equal(stored["From node"].expect, "n3");
  assert.equal(branch["From node"].expect, "n1");
  assert.equal(changed["Gauge pressure · Hot source"].expect, "Entered");
  assert.notEqual(changed["Gauge pressure · Hot"].expect, offered["Gauge pressure · Hot"].expect);
  for (const label of fields) {
    const mark = label + " source";
    const condition = label.includes(" · ") ? "." + label.split(" · ")[1] : "";
    assert.equal(first[mark].expect, "Entered");
    assert.equal(second[mark].expect, "Entered");
    assert.notEqual(first[label].expect, second[label].expect, label);
    assert.equal(offered[label].expect, second[label].expect);
    assert.equal(offered[mark].expect, "Carried from r2" + condition);
    assert.equal(stored[label].expect, (label === "Gauge pressure · Hot" ? changed : offered)[label].expect);
    assert.equal(stored[mark].expect, "Carried from r3" + condition);
    assert.equal(branch[label].expect, first[label].expect);
    assert.equal(branch[mark].expect, "Carried from r1" + condition);
    assert.equal(third[label].expect,stored[label].expect);
    assert.equal(fourth[label].expect,branch[label].expect);
  }
}

function checkTraces(coverage, steps, launches) {
  const cases = {
    material: ["Material"], section: ["Section"], wind: ["Wind exposure"],
    temperature: ["Installation temperature", "Temperature · Hot", "Temperature · Cold"],
    pressure: ["Gauge pressure · Hot","Gauge pressure · Cold"],
    contents: ["Contents · Hot", "Contents density · Hot","Contents · Cold","Contents density · Cold"],
    insulation: ["Insulation thickness", "Insulation density"], lining: ["Lining thickness", "Lining density"],
    coating: ["Coating thickness", "Coating density"],
  };
  for (const [name, labels] of Object.entries(cases)) {
    const runs = launches(steps("trace-" + name));
    assert.equal(runs.length, 2, name);
    const saved = evidence(coverage, "SOW-026", "Save " + name, runs[0].steps)["File name"];
    const opened = evidence(coverage, "SOW-026", "Reopen " + name, runs[1].steps)["File name"];
    assert.equal(saved.choose.save, saved.expect);
    assert.equal(opened.choose.reopen, saved.expect);
    assert.equal(opened.expect, saved.expect);
    for (const [index, run] of runs.entries()) {
      for (const [origin, reached] of [["r1", "r2, r3, r4"], ["r7", "r8"], ["r9", "r10"]]) {
        for (const label of labels) {
          const part = label + " from " + origin + (index ? " after reopening" : "");
          const proof = evidence(coverage, "SOW-026", part, run.steps);
          assert.equal(proof["Inspected element"].click, "Inspect " + origin);
          assert.equal(proof["Inspected element"].expect, origin);
          assert.equal(proof["Carried into"].click, "Trace " + label);
          assert.equal(proof["Traced field"].expect, label);
          const at=run.steps.indexOf(proof["Carried into"]);
          assert.equal(run.steps[at+1],proof["Traced field"]);
          const cold = {r1:label.startsWith("Contents density") ? "r2, r3" : "r2",r7:"r8, r9, r10",r9:"r10"};
          assert.equal(proof["Carried into"].expect, label.endsWith(" · Cold") ? cold[origin] : reached);
        }
      }
    }
  }
}

if (import.meta.main) {
  test("each item and requirement on the same step needs a matching ledger link", () => {
    const links = new Map([["SOW-004", ["REQ-001"]], ["SOW-018", ["REQ-006"]]]);
    const read = { id: "pipe", items: ["SOW-004"], requirements: ["REQ-001"] };
    const plan = row => ({ file: "rows", target: "product", steps: [read, { restart: "quit" }, row] });
    checkLinks(plan({ id: "menu", items: [], requirements: [] }), links);
    checkLinks(plan({ ...read, items: [{ item: "SOW-004", part: "Bend" }] }), links);
    for (const change of [
      { items: [] }, { requirements: [] }, { items: ["SOW-018"] },
      { items: ["SOW-004", "SOW-018"] }, { requirements: ["REQ-001", "REQ-006"] },
    ]) assert.throws(() => checkLinks(plan({ ...read, ...change }), links), /rows pipe/);
  });

  test("a matching label on a different row cannot stand in for the carried cell", () => {
    const coverage = { "SOW-025": { parts: { second: ["Material", "Material source"] } } };
    const cell = (read, part) => ({ read, requirements: ["REQ-090"], items: [{ item: "SOW-025", part }] });
    const value = cell("Material", "second");
    const source = cell("Material source", "second");
    const cells = rows => evidence(coverage, "SOW-025", "second", rows);
    assert.equal(cells([value, source])["Material source"], source);
    assert.throws(() => cells([value, cell("Material source", "first")]), /second/);
    assert.throws(() => cells([value, source, source]), /second/);
  });
}
