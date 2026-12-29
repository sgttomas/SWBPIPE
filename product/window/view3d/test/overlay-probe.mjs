import assert from "node:assert/strict";
import { test } from "node:test";

const done = "report.completed = report.steps.length === plan.steps.length && report.steps.every((s) => !s.error);";

export function sampleDriver(source, commands) {
  assert.equal(source.split(done).length, 2);
  const run = "await (" + observeDrawing.toString() + ")(report," + JSON.stringify(commands) + ");";
  return source.replace(done, () => done + "\nif (report.completed) " + run);
}

if (import.meta.main) test("the overlay trial needs exactly one completed step sequence", () => {
  assert.match(sampleDriver(done, []), /if \(report.completed\) await/);
  for (const source of ["", done + done]) assert.throws(() => sampleDriver(source, []), assert.AssertionError);
});

// Why: The observation runs only inside the disposable driver, where the window helpers are in scope.
async function observeDrawing(report, commands) {
  window.observeRevision=true;
  const request = (name, args = {}, expected) => call(name, new TextEncoder().encode(JSON.stringify({
    id: "drawing", request: "drawing", arguments: args, expected,
  })));
  const canvas = () => single(elements(".figure-canvas canvas"), "submitted drawing");
  const latest = () => elements(".figure-canvas canvas")[0];
  async function settle() {
    await pause();
    await until(windowSettled, SETTLE_MS, "the drawing");
  }
  const mark = () => ({
    keys: canvas().drawnKeys, selected: window.selectionTrial.selected,
    points: canvas().selectionPoints,
    revision: canvas().drawingObservation.revision, sequence: canvas().drawingObservation.sequence,
    pressed: elements('.figure-labels button[aria-pressed="true"]').map(nameOf),
  });
  async function highlighted(kind, id) {
    const key = JSON.stringify([kind, id]);
    await until(() => latest()?.drawnKeys?.length === 1 && canvas().drawnKeys[0] === key, SETTLE_MS, key);
    return mark();
  }
  async function choose(label, text) {
    await change({label, text}, true);
    await settle();
  }
  function readFields() {
    const result = {};
    for (const element of elements(".view-legend .view-reading output")) {
      const label = labelOf(element);
      if (!label || Object.hasOwn(result, label)) throw Error("Missing or duplicate drawing label " + label);
      element.scrollIntoView({block:"center", inline:"nearest", behavior:"instant"});
      result[label] = read(label, element).value;
    }
    return result;
  }
  async function inspect() {
    const labels = readFields();
    const body = elements(".view-components").map(text);
    const details = elements(".view-legend details");
    for (const part of details) part.open = true;
    await settle();
    const legend = text(single(elements(".view-legend"), "result sources"));
    const definitions = elements(".view-legend details fieldset").map(part =>
      [...part.children].filter(drawn).map(text));
    const sources = elements(".view-components details li").map(row =>
      [...row.querySelectorAll("code")].filter(drawn).map(text));
    const peak = elements(".drawing-key details code").map(text);
    const boxes = elements(".view-components details input[type=checkbox]");
    const switchUnits = async () => {
      for (const box of boxes) {
        reachable(box, "SI values");
        box.click();
      }
      await settle();
    };
    await switchUnits();
    const si = readFields();
    await switchUnits();
    for (const part of details) part.open = false;
    await settle();
    const {sequence,image}=canvas().revisionFrame;
    const support = single(fields("Drawing support"), "support picker").value;
    return {mark:mark(), support, labels, si, body, legend, definitions, sources, peak, scene:canvas().drawingObservation,sequence,image};
  }
  async function pickSymbol(kind, id) {
    await click("Labels");
    await settle();
    // Why: Labels can be hidden in a crowded view. Pick the pipe midpoint or a point inside the anchor.
    const c = canvas(), scene = c.drawingObservation;
    const mesh = single(scene.meshes.filter(m => m.layer === "model" && m.key === JSON.stringify([kind, id])), id);
    const target = mesh.matrix.slice(12);
    if (kind === "support") target[1] -= .2;
    const transform = (m, v) => [0,1,2,3].map(i => v.reduce((s, k, j) => s + m[i + j*4]*k, 0));
    const [x,y,,w] = transform(scene.projection, transform(scene.view, target));
    const rect = c.getBoundingClientRect();
    const pointer = {pointerId:1, isPrimary:true, bubbles:true, button:0,
      clientX:rect.left + rect.width*(1+x/w)/2, clientY:rect.top + rect.height*(1-y/w)/2};
    if (document.elementFromPoint(pointer.clientX, pointer.clientY) !== c) throw Error("Covered drawing target " + id);
    for (const type of ["pointerdown", "pointerup"]) c.parentElement.dispatchEvent(new PointerEvent(type, pointer));
    await settle();
    await click("Labels");
  }
  function readPixels() {
    const frame = canvas().drawingObservation;
    const {sequence, pixels} = canvas().sampleImage;
    if (sequence !== frame.sequence || pixels.length !== frame.width*frame.height*4) {
      throw Error("Image does not match the submitted frame");
    }
    return {frame, pixels};
  }
  async function compareImages() {
    // Why: A wheel gesture holds the camera still while support arrows are hidden and restored.
    window.samplePixels = true;
    const frame = canvas().drawingObservation.sequence;
    canvas().dispatchEvent(new WheelEvent("wheel", {deltaY:-60, bubbles:true, cancelable:true}));
    await choose("Drawing support", "s12");
    await until(() => canvas().drawingObservation.sequence > frame, SETTLE_MS, "zoomed drawing");
    const regular = await toggleLoads();
    await choose("Drawing support", "s11");
    await highlighted("support", "s11");
    const selected = await toggleLoads();
    window.samplePixels = false;
    return {...regular, selected};
  }
  async function toggleLoads() {
    const toggle = single(elements(".view-legend label").filter(e => text(e) === "Support loads"), "load visibility");
    const images = [];
    for (const visible of [true, false, true]) {
      if (toggle.querySelector("input").checked !== visible) {
        reachable(toggle, "Support loads");
        toggle.click();
        await settle();
      }
      await until(() => canvas().drawingObservation.meshes.some(m => m.name.startsWith("viewport-reaction-")) === visible,
        SETTLE_MS, "reaction visibility");
      images.push(readPixels());
    }
    const [before, hidden, restored] = images;
    const pixels = new Set();
    for (let i=0; i<before.pixels.length; i++) {
      if (before.pixels[i] !== restored.pixels[i]) throw Error("Restoring support loads changed the image");
      if (before.pixels[i] !== hidden.pixels[i]) pixels.add(Math.floor(i/4));
    }
    const columns = new Set([...pixels].map(i => i % before.frame.width));
    return {frames:images.map(image => image.frame), columns:[...columns], pixels:[...pixels], mark:mark()};
  }

  report.open = await request("read_model");
  const solve = await call("native_smoke_supplied");
  report.job = await request("solve_status", {solve});
  await settle();
  if (controls().some(button => nameOf(button) === "Close panel")) await click("Close panel");
  await click("Top");
  await settle();
  report.selections = [];
  for (const kind of ["node", "pipe", "support"]) {
    const id = kind[0] + "10";
    window.selectionTrial.select({kind, id});
    const given = await highlighted(kind, id);
    const other = kind[0] + (kind === "support" ? "14" : "13");
    if (kind === "pipe") await pickSymbol(kind, other);
    else await click("Select " + kind + " " + other + " in drawing");
    await settle();
    report.selections.push({given, returned:await highlighted(kind, other)});
  }

  await click("Show results on model");
  await settle();
  await click("Front");
  await settle();
  report.supports = {};
  for (const id of ["s10","s11","s12","s13","s14","s15"]) {
    await choose("Drawing support", id);
    await highlighted("support", id);
    // Why: The partial force at s14 leaves a moment almost end-on from the front.
    if (id === "s14" || id === "s15") {
      await click("Fit load arrows");
      await settle();
    }
    report.supports[id] = await inspect();
  }
  const menu=single(controls().filter(button=>nameOf(button).startsWith("More view controls")), "view controls");
  await click(nameOf(menu));
  await click("Show all");
  await settle();
  report.revealed={mark:mark(),scene:canvas().drawingObservation};
  await click("Front");
  await settle();
  report.images = await compareImages();
  report.groups = {};
  for (const id of ["load_case:west","combination:sum","combination:abs","combination:rss","combination:nested",
    "envelope:peak","load_case:east"]) {
    await choose("Drawing case", id);
    await choose("Drawing support", "s10");
    await choose("Drawing node", "n15");
    report.groups[id] = await inspect();
  }
  await click("Return to model");
  await settle();
  window.selectionTrial.select({kind:"node", id:"n11"});
  await highlighted("node", "n11");
  report.changes = [];
  for (const [name, args] of commands) {
    const before = await request("read_model");
    await request(name, args, {model:before.revision});
    await until(() => latest()?.drawingObservation?.revision === before.revision + 1, SETTLE_MS, "edit revision");
    await settle();
    const current = await request("read_model");
    const live = await highlighted("node", "n11");
    await click("Show results on model");
    await settle();
    await choose("Drawing support", "s11");
    await highlighted("support", "s11");
    const spring = await inspect();
    await pickSymbol("support", "s10");
    await settle();
    await highlighted("support", "s10");
    const snapshot = await inspect();
    await choose("Drawing case", "combination:nested");
    const nested = await inspect();
    const inspected = await request("read_model");
    await click("Return to model");
    await settle();
    const back = await highlighted("node", "n11");
    const scene = canvas().drawingObservation;
    const after = await request("read_model");
    report.changes.push({current, live, spring, snapshot, nested, inspected, back, scene, after});
  }
}
