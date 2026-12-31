import assert from "node:assert/strict";
import {execFile} from "node:child_process";
import {lstat, mkdtemp, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {promisify} from "node:util";

const run = promisify(execFile);

async function helper(directory) {
  const info = await lstat(directory);
  if (!info.isDirectory() || info.uid !== process.getuid() || (info.mode & 0o077)) {
    throw new Error("Use an existing private scratch directory for window capture");
  }
  return resolve(directory, "capture-window");
}

export async function buildCapture(directory) {
  const binary = await helper(directory);
  const sources = ["capture.swift", "captureControls.swift"].map(name => fileURLToPath(new URL(name, import.meta.url)));
  await run("xcrun", ["swiftc", "-O", "-parse-as-library", ...sources, "-o", binary]);
  return binary;
}

// Why: A rightward orbit from Iso turns the header counterclockwise in image coordinates.
// Why: A line has no arrow, so its measured angle wraps every 180 degrees.
export function verdict(samples, {startMs, endMs}) {
  const visible = samples.filter(s => Number.isFinite(s.angleDeg));
  let forward = 0, backward = 0, moving = 0;
  for (let i = 1; i < visible.length; ++i) {
    const delta = (visible[i - 1].angleDeg - visible[i].angleDeg + 270) % 180 - 90;
    if (delta > 2) moving++;
    forward += Math.max(0, delta);
    backward += Math.max(0, -delta);
  }
  const third = (endMs - startMs) / 3;
  const rotates = visible.length >= 5 && visible.length >= samples.length / 2 &&
    visible[0].displayMs <= startMs + third && visible.at(-1).displayMs >= endMs - third &&
    moving >= 3 && forward - backward >= 35 && backward <= forward / 4;
  return {rotates, forwardDeg: forward, backwardDeg: backward, samples};
}

export async function startCapture(pid, directory) {
  if (!Number.isInteger(pid) || pid <= 0) throw new Error("Expected the launched app PID");
  const binary = await helper(directory);
  const path = await mkdtemp(resolve(directory, "turn-"));
  let child, inputError;
  const finished = new Promise(done => {
    child = execFile(binary, [String(pid), path], (error, stdout, stderr) => {
      done({error: error && new Error(stderr.trim() || error.message), stdout});
    });
    // Why: Window loss can close the input pipe before the driver sends its crop.
    child.stdin.on("error", error => { inputError = error; });
  });
  const ready = "ready\n";
  const timeout = setTimeout(() => child.kill("SIGKILL"), 10_000);
  try {
    await new Promise((accept, reject) => {
      let prefix = "";
      const check = chunk => {
        prefix += chunk;
        if (prefix.startsWith(ready)) {
          child.stdout.off("data", check);
          accept();
        }
      };
      child.stdout.on("data", check);
      finished.then(({error}) => reject(error ?? new Error("Capture stopped before the first image")));
    });
  } finally {
    clearTimeout(timeout);
  }

  const readyMs = Date.now();
  return async turn => {
    const timer = setTimeout(() => child.kill("SIGKILL"), 30_000);
    try {
      if (child.stdin.writable) child.stdin.end(JSON.stringify(turn) + "\n");
      const {error, stdout} = await finished;
      if (turn === null) return;
      if (error) throw error;
      if (inputError) throw inputError;
      const result = {...verdict(JSON.parse(stdout.slice(ready.length)), turn), readyMs, region:turn};
      if (!result.rotates) {
        throw Object.assign(new Error(`Window images do not establish rack rotation. See ${path}`), {result});
      }
      return result;
    } finally {
      clearTimeout(timer);
    }
  };
}

export async function captureControls(directory, {frames,region}) {
  const binary = await helper(directory);
  const path = await mkdtemp(resolve(directory, "stand-in-"));
  const moves = Array.from({length:17}, (_,i) => frames[Math.round(i*(frames.length-1)/16)].input.x);
  await writeFile(resolve(path,"motion.json"), JSON.stringify({region,moves}), {flag:"wx"});
  const {stdout} = await run(binary, ["--controls", path]);
  const images = JSON.parse(stdout);
  const results = {};
  for (const mode of ["rotate", "still", "pan", "reverse", "blank"]) {
    const samples = images[mode];
    assert.deepEqual(samples.map(s => s.displayMs), Array.from({length: 17}, (_, i) => region.startMs + i * (region.endMs-region.startMs)/16));
    const result = {...verdict(samples, region), region, readyMs:region.inputStartMs-1};
    assert.equal(result.rotates, mode === "rotate", mode);
    if (mode !== "blank") assert.ok(samples.every(s => Number.isFinite(s.angleDeg)), mode);
    results[mode] = result;
  }
  return results;
}

if (import.meta.main) {
  if (process.argv.length !== 3 || process.argv[2] !== "--preflight") throw Error("Expected --preflight");
  const scratch = await mkdtemp(resolve(tmpdir(), "rack-preflight-"));
  try {
    const binary = await buildCapture(scratch);
    const {stdout} = await run(binary, ["--preflight"]);
    const result = JSON.parse(stdout);
    if (typeof result.screenCaptureAccess !== "boolean") throw Error("No screen recording access status");
    console.log(JSON.stringify(result));
  } finally {
    await rm(scratch, {recursive:true});
  }
}
