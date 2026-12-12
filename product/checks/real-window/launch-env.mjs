import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readlinkSync, realpathSync, statSync } from "node:fs";
import path from "node:path";

// Why: the window reads only HOME and the runner's own variables, so the parent passes nothing.
export const PARENT_ALLOWLIST = Object.freeze([]);

export const RUNNER_KEYS = Object.freeze([
  "SWBPIPE_NATIVE_SMOKE_DRIVER",
  "SWBPIPE_NATIVE_SMOKE_PLAN",
  "SWBPIPE_NATIVE_SMOKE_REPORT",
]);

export const HOME_KEYS = Object.freeze(["HOME", "CFFIXED_USER_HOME", "TMPDIR"]);

const TMP_NAME = "tmp";

/**
 * A new empty folder under `homeRoot` to serve as the launched window's HOME, with TMPDIR's folder inside it,
 * both resolved so the window and the runner judge the same names.
 */
export function createThrowawayHome(homeRoot, { mkdtemp = mkdtempSync } = {}) {
  let root;
  try {
    root = realpathSync(homeRoot);
  } catch {
    throw new Error(`real-window: --home-root ${homeRoot} does not exist`);
  }
  if (!statSync(root).isDirectory()) throw new Error(`real-window: --home-root ${homeRoot} is not a folder`);
  const home = realpathSync(mkdtemp(path.join(root, "swbpipe-real-window-home-")));
  const found = readdirSync(home);
  if (found.length > 0) throw new Error(`real-window: HOME-NOT-EMPTY: the new home ${home} already holds ${found.length} entr${found.length === 1 ? "y" : "ies"} at creation; nothing is launched`);
  const tmpdir = path.join(home, TMP_NAME);
  mkdirSync(tmpdir);
  return { home, tmpdir };
}

export function buildLaunchEnv({ parent, home, tmpdir, runner }) {
  const env = {};
  for (const key of PARENT_ALLOWLIST) if (Object.hasOwn(parent, key)) env[key] = parent[key];
  env.HOME = home;
  env.CFFIXED_USER_HOME = home;
  env.TMPDIR = tmpdir;
  for (const [key, value] of Object.entries(runner)) env[key] = value;
  return env;
}

// Every reason not to launch with `env`, each a named line; empty when it may
// be used.
export function refusedLaunchEnv(env) {
  const reasons = [];
  const allowed = new Set([...PARENT_ALLOWLIST, ...HOME_KEYS, ...RUNNER_KEYS]);
  const extra = Object.keys(env).filter((key) => !allowed.has(key)).sort();
  if (extra.length > 0) reasons.push(`LAUNCH-ENV-REFUSED: variables outside the allowlist and the runner's own: ${extra.join(", ")}`);
  if (typeof env.HOME !== "string" || env.HOME === "" || !path.isAbsolute(env.HOME)) {
    reasons.push("LAUNCH-ENV-REFUSED: HOME is not an absolute path");
  }
  if (env.HOME !== env.CFFIXED_USER_HOME) reasons.push("LAUNCH-ENV-REFUSED: HOME and CFFIXED_USER_HOME differ");
  if (!insideFolder(env.TMPDIR, env.HOME)) reasons.push("LAUNCH-ENV-REFUSED: TMPDIR is not inside HOME");
  return reasons;
}

function insideFolder(child, parent) {
  if (typeof child !== "string" || typeof parent !== "string" || !path.isAbsolute(child) || !path.isAbsolute(parent)) return false;
  const relative = path.relative(parent, child);
  return relative !== "" && !relative.startsWith("..") && !path.isAbsolute(relative);
}

/**
 * The processes running `executable`, the run's private copy of the window: { ok: true, pids }, or
 * { ok: false, reason } when the census cannot be taken. macOS asks `lsof` about the file; Linux reads /proc.
 */
export function censusOf(executable, { platform = process.platform, run = spawnSync, self = process.pid, lsof = ["/usr/sbin/lsof", "/usr/bin/lsof"].find((candidate) => existsSync(candidate)) } = {}) {
  if (platform === "linux") return procCensus(executable, self);
  if (!lsof) return { ok: false, reason: "lsof was not found" };
  const result = run(lsof, ["-w", "-F", "p", "--", executable], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 30000 });
  if (result.error) return { ok: false, reason: `lsof could not run (${result.error.code ?? result.error.message})` };
  const stderr = String(result.stderr ?? "").trim();
  const pids = String(result.stdout ?? "").split("\n").filter((line) => /^p\d+$/.test(line)).map((line) => Number(line.slice(1))).filter((pid) => pid !== self);
  if (result.status === 0 && stderr === "") return { ok: true, pids };
  // lsof exits 1 with no output when no process has the file open.
  if (result.status === 1 && stderr === "" && String(result.stdout ?? "").trim() === "") return { ok: true, pids: [] };
  return { ok: false, reason: `lsof exited ${result.status ?? result.signal}${stderr ? `: ${stderr.split("\n")[0]}` : ""}` };
}

function procCensus(executable, self) {
  let target;
  try {
    target = realpathSync(executable);
  } catch (error) {
    return { ok: false, reason: `the executable cannot be resolved (${error.code})` };
  }
  let entries;
  try {
    entries = readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  } catch (error) {
    return { ok: false, reason: `/proc cannot be read (${error.code})` };
  }
  const pids = [];
  for (const name of entries) {
    let link;
    try {
      link = readlinkSync(`/proc/${name}/exe`);
    } catch {
      continue; // gone meanwhile, or another user's
    }
    if ((link === target || link === `${target} (deleted)`) && Number(name) !== self) pids.push(Number(name));
  }
  return { ok: true, pids };
}

// Wait, up to `boundMs`, for a census with no process. { resolved: true } once
// one is seen; otherwise { resolved: false, reason } naming the processes left
// or why the census could not be taken: unresolved termination, never "zero
// processes". `sleep(ms)` is awaited between censuses.
export async function awaitNoProcesses(executable, { boundMs, pollMs = 250, census = censusOf, sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)) }) {
  const deadline = Date.now() + boundMs;
  for (;;) {
    const result = census(executable);
    if (!result.ok) return { resolved: false, reason: `the census could not be taken: ${result.reason}` };
    if (result.pids.length === 0) return { resolved: true };
    if (Date.now() >= deadline) return { resolved: false, reason: `process ${result.pids.join(", ")} still ran ${executable} after ${boundMs} ms` };
    await sleep(pollMs);
  }
}

