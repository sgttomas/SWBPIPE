import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// Why: The window verifier compares observations to the plan. An omission in both can agree.
function checkRoundTrip({window, steps}) {
  assert.equal(window, "product");
  let cursor = -1;
  function observation(id, read) {
    const index = steps.findIndex(step => step.id === id);
    assert.ok(index > cursor, "Missing or out of order: " + id);
    const step = steps[index];
    assert.ok(Array.isArray(step.requirements) && step.requirements.includes("REQ-080"), id + " must name REQ-080");
    assert.ok(step.items.some(item => (item.item ?? item) === "SOW-163"), id + " must name SOW-163");
    assert.deepEqual(step.read, read, id);
    cursor = index;
    return step;
  }

  const start = observation("row-begin", "Start node ID");
  const begin = cursor;
  assert.equal(start.click, "Add row", "Start the saved row");
  const entered = observation("row-entered", {list:"layout rows"});
  assert.equal(entered.click, "Enter row", "Enter the layout row");
  const fields = steps.slice(begin + 1, cursor);
  assert.ok(!fields.some(step => ["Add row", "Cancel"].includes(step.click)), "Finish the same row");
  function input(label) {
    const field = fields.find(step => (step.enter ?? step.select)?.label === label);
    const text = (field?.enter ?? field?.select)?.text;
    assert.ok(text?.trim(), "Missing input " + label);
    assert.equal(field.read, label);
    assert.equal(field.expect, text, label);
    return text;
  }
  const id = input("Element ID");
  const number = fields.find(step => step.read === "End number")?.expect;
  assert.ok(number?.trim(), "Missing end number");
  assert.equal(input("Offset unit"), "mm");
  const offsets = ["X", "Y", "Z"].map(axis => {
    const mm = Number(input("Offset " + axis));
    assert.ok(Number.isFinite(mm), "Offset " + axis);
    return String(mm / 1000);
  });
  const row = [id, input("Element kind"), input("Start node ID"), input("End node ID"), number, ...offsets];
  assert.deepEqual(entered.expect, [row], "Entered row differs from its inputs");

  const save = observation("row-save", "File action");
  assert.equal(save.click, "Save model as…");
  assert.match(save.expect, /^Saved revision [1-9]\d*$/);
  assert.ok(save.choose?.save?.trim(), "Choose a model file");
  assert.equal(observation("row-name", "File name").expect, save.choose.save, "Wrong saved file");
  const removed = observation("row-removed", "Elements");
  assert.equal(removed.click, "Undo", "Change the open model after saving");
  assert.equal(removed.expect, "0", "The saved row must be absent before reopening");
  const reopen = observation("row-reopen", "File action");
  assert.equal(reopen.click, "Open model");
  assert.match(reopen.expect, /^Opened revision [1-9]\d*$/);
  assert.equal(reopen.choose?.reopen, save.choose.save, "Reopen the chosen file");
  assert.deepEqual(observation("row-reopened", {list:"layout rows"}).expect, [row], "Wrong reopened row");
  const inspected = observation("row-inspect", "Inspected element");
  assert.equal(inspected.click, "Inspect " + id);
  assert.equal(inspected.expect, id);
  assert.equal(observation("row-reopened-label", "Row label").expect, input("Element label"), "Wrong row label");
  assert.equal(observation("row-reopened-section", "Row section").expect, input("Section"), "Wrong row section");
  const roundTrip = steps.slice(begin, cursor + 1);
  assert.ok(!roundTrip.some(step => step.restart), "Change the open model in the same session");
  assert.deepEqual(roundTrip.filter(step => step.choose), [save, reopen], "Unexpected file choice");
}

const plan = JSON.parse(readFileSync("product/checks/real-window/steps/DEL-06-04/properties.json", "utf8"));
checkRoundTrip(plan);
const controls = [
  ["row-begin", step => { delete step.click; }, /Start the saved row/],
  ["row-suggested", step => { step.click = "Cancel"; }, /Finish the same row/],
  ["row-suggested", step => { step.expect = "25"; }, /Entered row differs/],
  ["row-reopened", step => { step.requirements = []; }, /must name REQ-080/],
  ["row-reopened-label", step => { step.read = "Row section"; }, /row-reopened-label/],
  ["row-removed", step => { delete step.click; }, /Change the open model/],
  ["row-removed", step => { step.expect = "1"; }, /must be absent/],
  ["row-reopen", step => { step.choose.reopen = plan.steps.find(s => s.choose?.save).choose.save; }, /Reopen the chosen file/],
  ["row-entered", step => { step.expect[0][0] += " changed"; }, /Entered row differs/],
  ["row-reopened", step => { step.expect[0][5] += "0"; }, /Wrong reopened row/],
  ["row-reopened-label", step => { step.expect += " changed"; }, /Wrong row label/],
];
for (const [id, change, reason] of controls) {
  const altered = structuredClone(plan);
  change(altered.steps.find(step => step.id === id));
  assert.throws(() => checkRoundTrip(altered), reason, id);
}
console.log(JSON.stringify({passed:1 + controls.length, failed:0, skipped:0}));
