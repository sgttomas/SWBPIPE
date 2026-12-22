import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as pause } from "node:timers/promises";
import assert from "node:assert/strict";
import test from "node:test";
import { challenge, hostUsage, measureSolve, revealResults, turnSeries, judgeFrames, distribution, regression } from "./measure.mjs";

test("host utilisation is a difference across all cores with no inference from missing counters",()=>{
  const sample=(idle,user,sys)=>({times:{idle,user,sys}});
  const first=[sample(100,80,20),sample(80,70,50)];
  const last=[sample(110,140,50),sample(120,110,70)];
  assert.equal(hostUsage(first,last),75);
  assert.equal(hostUsage(first,first),null);
  assert.equal(hostUsage(last,first),null);
  assert.equal(hostUsage(first,last.slice(1)),null);
});

test("the clock includes the stand-in worker and both displays", async () => {
  const run = (work, table, drawing) => {
    let time = 10;
    return measureSolve(() => time, () => { time++; }, async () => { time += work; },
      async () => { time += Math.max(table, drawing); });
  };
  const ordinary = await run(50, 10, 10);
  assert.equal((await run(70, 10, 10)).elapsedMs, ordinary.elapsedMs + 20);
  for (const delayed of [[50, 60, 10], [50, 10, 60]]) {
    const reading = await run(...delayed);
    assert.equal(reading.solved, ordinary.solved);
    assert.equal(reading.elapsedMs, ordinary.elapsedMs + 50);
    assert.deepEqual(await run(50, 10, 10), ordinary);
  }
  await assert.rejects(measureSolve(() => 0, () => {}, async () => {}, async () => {}));
});

function standIn(count, {delay = () => 0, unchanged = () => false, repeats = false} = {}) {
  const pen = turnSeries();
  let now = 0, angle = 0;
  for (let i = 0; i <= count; i++) {
    pen.move(i, 20, now);
    if (repeats && i % 10 === 0) {
      // Why: A compositor repeat has no render callback.
      for (let tick = 0; tick < 4; tick++) now += 16;
    }
    now += 16 + delay(i);
    if (!unchanged(i)) angle++;
    pen.submitted(now, i, 2, Array(16).fill(angle));
  }
  return pen.frames;
}

test("ordinary refresh, delayed turns, compositor repeats and slow identical redraws", () => {
  const regular = () => assert.equal(judgeFrames(standIn(100)).within, 100);
  regular();
  for (const control of [{ delay: i => i % 10 === 0 ? 50 : 0 }, { repeats: true }]) {
    const series = judgeFrames(standIn(100, control));
    assert.equal(series.within, 90);
    assert.equal(series.intervals.filter(ms => ms >= 66).length, 10);
    assert.equal(series.elapsed, series.intervals.reduce((a,b) => a+b));
    regular();
  }
  const frozen = i => i > 100 && i <= 110;
  const series = judgeFrames(standIn(111, { unchanged: frozen, delay: i => frozen(i) ? 54 : 0 }));
  assert.equal(series.within, 101);
  assert.equal(series.fraction, 101 / 111);
  assert.equal(series.verdict, "not met");
  assert.equal(series.elapsed, 101 * 16 + 10 * 70);
  const missing = standIn(111);
  missing.splice(50, 1);
  assert.throws(() => judgeFrames(missing), /Discontinuous/);
  assert.throws(() => judgeFrames(standIn(99)));
  assert.throws(() => judgeFrames(standIn(101).map(x => ({...x, input: null}))));
  regular();
});

test("median increases must exceed the range, including one-step minima", () => {
  for (const [times, spread] of [[[1, 4, 2, 7, 2], 6], [[2, 2, 2, 2, 2], 1]]) {
    const baseline = times.map(n => ({elapsedMs: n, peakBytes: n + 100}));
    const result = distribution(baseline);
    assert.deepEqual(challenge(baseline).time.over, ["time"]);
    assert.deepEqual(result.time, {median: 2, spread, limit: 2 + spread});
    assert.deepEqual(result.memory, {median: 102, spread, limit: 102 + spread});
    for (const [metric, field] of [["time","elapsedMs"], ["memory","peakBytes"]]) {
      const planted = excess => baseline.map(row => ({...row, [field]: row[field] + excess}));
      assert.deepEqual(regression(baseline, planted(spread)).failed, []);
      assert.deepEqual(regression(baseline, planted(spread + 1)).failed, [metric]);
      assert.deepEqual(regression(baseline, baseline).failed, []);
    }
    for (const invalid of [[], baseline.slice(1), [...baseline, ...baseline], baseline.map(() => ({}))]) {
      assert.throws(() => regression(baseline, invalid));
      assert.throws(() => regression(invalid, baseline));
    }
  }
});

test("a live stand-in worker and a late drawing independently extend the measurement", async () => {
  const run = async (work, drawing) => {
    const child = spawn(process.execPath, ["-e",
      'console.log("ready"); process.stdin.once("data", () => setTimeout(() => process.exit(0), Number(process.argv[1])))',
      String(work)], {timeout:3000});
    const end = once(child, "exit");
    await once(child.stdout, "data");
    return measureSolve(() => performance.now(), () => child.stdin.write("solve"), async () => {
      assert.deepEqual(await end, [0,null]);
    }, async () => { await pause(drawing); });
  };
  const ordinary = await run(0,0);
  const worker = await run(140,0);
  const display = await run(0,140);
  const restored = await run(0,0);
  assert.ok(worker.solved - worker.requested >= 125);
  assert.ok(display.ready - display.solved >= 125);
  for (const delayed of [worker,display]) {
    assert.ok(delayed.elapsedMs - Math.max(ordinary.elapsedMs,restored.elapsedMs) >= 100);
  }
});

test("reopen the table when a new job reveals Solve activity, without closing an active table", async () => {
  for (const panel of ["Solve activity", "Results"]) {
    const actions = [];
    await revealResults(name => actions.push(name), () => panel === "Results");
    assert.deepEqual(actions, panel === "Results" ? ["Show results on model"] :
      ["Show results on model", "Panels", "Results"]);
  }
});
