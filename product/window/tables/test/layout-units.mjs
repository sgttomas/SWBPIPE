import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { field } from "./layout-fields.mjs";
import { checkRecords } from "./layout-records.mjs";

const conversion = '  return convertLengths(host,sheet.revision,vector,required(input,prefix+"unit",label+" unit"));';

function dropUnits(source, retainMillimetres) {
  assert.equal(source.split(conversion).length, 2, "Expected one layout length conversion");
  const condition = retainMillimetres ? 'prefix==="d" && input.dunit!=="mm"' : 'prefix==="d"';
  return source.replace(conversion, '  if (' + condition + ') return vector;\n' + conversion);
}

function rowSteps(steps, row) {
  const start = steps.findIndex(step => step.id === row + "-begin");
  const commit = steps.findIndex(step => step.id === row + "-commit");
  assert.ok(start >= 0 && commit > start, row);
  // Why: Each control starts at the origin in an independent window with fresh numbering.
  return steps.slice(start, commit + 1).filter(step => step.id !== row + "-number");
}

export async function challengeUnits(product, connections, commands, build, launch) {
  const file = join(product, "window/tables/src/runSheet/runSheetBatch.ts");
  const source = readFileSync(file, "utf8");
  for (const metric of [false, true]) {
    let app;
    try {
      writeFileSync(file, dropUnits(source, metric));
      app = build();
    } finally {
      writeFileSync(file, source);
    }
    for (const [row, unit, axis, typed] of [["r1","mm","x",3000],["r12","in","x",5000],["r13","ft","y",1250]]) {
      if (!metric && row !== "r1") continue;
      // Why: The branches inherit the material and section entered on the first pipe at the origin.
      const steps = rowSteps(connections.steps, "r1");
      if (row !== "r1") steps.push(...rowSteps(connections.steps, row));
      const report = await launch(app, connections.setup, steps);
      const {before, form, after} = report.steps.at(-1);
      assert.equal(form["Offset unit"], unit);
      assert.equal(form["Offset " + axis.toUpperCase()], String(typed));
      assert.equal(after.revision, before.revision + 1, row);
      const id = form["End node ID"];
      const node = after.document.records.find(record => record.kind === "node" && record.id === id);
      assert.ok(node, id);
      const compare = () => checkRecords(steps, report, commands, new Map());
      if (metric && unit === "mm") {
        assert.deepEqual(field(node,axis), {value:3, unit:"m"});
        assert.equal(compare().edits, 1);
      } else {
        assert.deepEqual(field(node,axis), {value:typed, unit:"m"});
        const problem = row + "-commit change for " + id;
        assert.throws(compare, error => error instanceof assert.AssertionError && error.message.includes(problem), problem);
        console.log("Rejected an offset displayed in " + unit + " and submitted as metres for " + id);
      }
    }
  }
}

if (import.meta.main) test("the unit challenge cannot miss or duplicate the table conversion", () => {
  for (const source of ["", conversion + conversion]) {
    assert.throws(() => dropUnits(source, true), assert.AssertionError);
  }
  assert.notEqual(dropUnits(conversion, true), dropUnits(conversion, false));
  assert.throws(() => rowSteps([], "r1"), assert.AssertionError);
});
