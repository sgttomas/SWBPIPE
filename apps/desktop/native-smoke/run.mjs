#!/usr/bin/env node
// Native smoke test of the desktop walking skeleton (DEL-07-11 VER-003), macOS.
//
//   node apps/desktop/native-smoke/run.mjs [--skip-build] [--keep] [--home-root DIR]
//   node apps/desktop/native-smoke/run.mjs --print-launch-env [--home-root DIR] [--keep]
//   node apps/desktop/native-smoke/run.mjs --control-killed-after-report [--skip-build]
//
// Checks each WebAssembly engine's content stamp (`scripts/engineSourceStamp.mjs`)
// and rebuilds a stale or unstamped engine, even under --skip-build; builds the
// frontend and the app with the `native-smoke` cargo feature (under
// --skip-build, whatever a stale engine, dist/ copy, frontend or app source or
// app binding requires) and binds the executable cargo reported
// (`scripts/appBinaryBinding.mjs`), then runs a private copy of that executable
// twice against a throwaway HOME (so the project store and Downloads are
// isolated from the user's own):
//
//   1. open-solve-save: File > Save Model Document… on the bundled demo, re-open
//      the saved file and save it again (W-6a); three named refusals; then for the milestone model and
//      the demo model, File > Open Model Document…, solve sparse and dense,
//      read standing, rows, N1 displacement and the solve proof, export the
//      result JSON where the product offers it (W-18: and File > Save Report
//      Package… for the demo, re-read with the product's reader), and save as a
//      local project; the demo's local-private report is rendered and printed
//      through the native print path, whose system dialog this build replaces
//      with a record of the print document (`report-print-evidence.mjs`);
//   2. reopen: a fresh process opens each saved project and solves it again,
//      then File > Save Handoff… on the stored demo twice: a new handoff-basis
//      state and package, then the same package replaced (W-6b).
//
// It then checks the observations against `expected.json`, the model hash
// against an RFC 8785 JCS SHA-256 of the files it opened, the saved projects
// in the SQLite store, and the exported file. It prints one line per check and
// exits non-zero on any failure. This is evidence, not the owner's witness.
//
// Each launch is judged by the one rule of `launch-outcome.mjs`: it passes only when the app ended with
// status 0, no signal and no timeout, the census found no process of the private copy, and the run's root holds
// a report carrying the nonce this runner put in the launch's plan. A failed launch is its own named FAIL; its
// report stays readable for the checks that follow, and the run never reads as a pass. summary.json records each
// launch's outcome.
//
// --control-killed-after-report is the rule's control: the first launch runs the app as usual, under a shell
// that kills itself with SIGKILL after the app has returned, having written its report. The app is not killed: the
// runner sees a signalled ending beside this run's valid report, the condition the judge must reject. The control
// asserts that ending, that report and the judge's named failure, stops after that launch, and exits 1 whatever its
// checks find, so its exit status proves nothing. judged-launch.test.mjs shows an app's own signal reaching the judge.
//
// What the engine stamps and the app binding guard against. In scope, and to be
// closed: accidental staleness or mis-binding in our own environments: ordinary
// edits (including ones that keep a file's modification time), branch switches,
// reused worktrees, the environment our wrappers set and the smoke inherits
// (CARGO_TARGET_DIR, CARGO_BUILD_BUILD_DIR and the like: every cargo build,
// clean and target-reporting metadata the smoke tooling runs has its output and
// build directories set to its own dedicated directory), and shared or linked
// target directories. Out of scope, documented
// limits: local cargo configuration or filesystem tricks deliberately
// constructed to defeat the check (for example a linker program whose
// contents change under the same name, or a file swapped between the check and
// cargo's read). Some refusals (cargo configuration keys in any TOML spelling)
// also stop such constructions where that was cheap; that does not bring them in
// scope. DEL-07-11 Design `model-document-open-and-native-smoke.md` lists the
// remaining limits.
//
// Build lock and lock order. The whole smoke, from the engine and app check,
// build and binding through the end of its last app launch, runs under the
// per-worktree build lock (`scripts/worktreeBuildLock.mjs`,
// `apps/desktop/target/build.lock`), which `build:wasm` also takes (inherited
// here through OPENPIPESTRESS_BUILD_LOCK_TOKEN), so two smokes, or a smoke and
// a direct `npm run build:wasm`, in one worktree never interleave. One build or
// smoke per worktree at a time is the supported use: a second is refused at
// once, not queued. The smoke releases the lock only after its last launch
// ends, on every exit path. The lock fails closed and is never broken
// automatically: the refusal names the holder (pid, purpose, start and acquired
// times), gives an informational liveness hint from `ps`, and prints the
// commands that confirm no build is running in this worktree and then remove
// the lock (`rm -f` of its path), so a crashed run costs a minute. One order:
// the host slot first (`t3_slot.sh`, `t3_cargo.sh` or `t3_exclusive.sh`, taken
// by the wrapper that launches this script), then the worktree lock. While
// holding it, no command that would acquire a host slot runs: such a command,
// or an inherited compiler wrapper (RUSTC_WRAPPER, RUSTC_WORKSPACE_WRAPPER,
// CARGO_BUILD_RUSTC_WRAPPER, CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER) before any
// cargo, is refused by name. Every build and launch runs through
// `runUnderLock`, in its own process group: on SIGINT, SIGTERM or SIGHUP the
// smoke stops and reaps it (SIGKILL after a bounded wait), releases the lock,
// and exits 128 + the signal number, removing its private app copy as it
// exits; a process that cannot be confirmed gone keeps the lock and the copy,
// and the removal steps are printed.
// Under the lock, the bound executable is copied into a private per-run
// directory (`target/native-smoke/run-<token>/`, about 115 MB) and the copy's
// SHA-256 checked against the binding; each launch runs that copy, its identity
// checked again first, and the copy is removed when the run ends, normally or
// by signal. SIGKILL of the smoke, or a power loss, leaves the lock and that
// directory; the refusal the next run prints names both, and recovery removes
// that one directory, once the lock is removed and nothing runs from it, never
// every `run-*`.
//
// What a launch is given, and how a run is closed (`launch-env.mjs`). The app's
// environment is built from nothing: HOME and CFFIXED_USER_HOME, both a
// throwaway home created empty under --home-root (default: os.tmpdir());
// TMPDIR, a folder inside it; SWBPIPE_NATIVE_SMOKE_STRICT_CHOOSER=1, under which
// a chooser with no queued answer or an answer outside HOME ends the app before
// any native dialog; the runner's own SWBPIPE_NATIVE_SMOKE_* variables; and
// whatever the allowlist carries from this process (nothing, at present). Every
// chooser answer the plan queues lies inside the home (`chooserLayout`). A built
// environment with any other key, differing home variables, TMPDIR outside the
// home or the strict switch unset, or a plan path that does not resolve inside
// the home, is refused by name and nothing is launched.
// After each phase the runner takes a census of the processes running its
// private app copy (the solve worker included) and waits up to
// TERMINATION_BOUND_MS for none. A process left at the bound, or a census that
// cannot be taken, is UNRESOLVED TERMINATION: the run fails, no further phase
// starts, and the home, the private copy, the worktree lock and the run marker
// are retained. On every exit the runner can catch (the normal end, a failed
// check, an exception, SIGINT, SIGTERM or SIGHUP) `closeRun` decides: the
// tripwire's comparison of a fixed list of product-named paths under the real
// user's Library with its snapshot before the first launch (it may turn a
// success into a failure, never the reverse; taken while a process of the run
// may be alive, it is recorded but is not the after-last observation); then,
// with termination resolved, the files the checks read back are copied out of
// the home into the evidence root (kept when the run failed or --keep is given),
// and the home (unless --keep), the private copy and the marker are removed.
// The marker (`target/native-smoke-run.json`) exists from the first launch to
// completed cleanup: a later invocation that finds it refuses, naming the
// recorded runner, home, private copy and a fresh census. Limits: a runner
// killed outright (SIGKILL, power loss) cleans up nothing, and leaves the marker
// and the lock for the next invocation to find; helper processes the system
// starts for the web view are not tracked by the runner.
// --print-launch-env builds and checks that environment and the chooser layout,
// prints the variables' names (never their values) and the home and temporary
// paths, and exits before any lock, build or launch, on any platform. The
// builds above the launches still inherit this process's environment: they
// need the toolchain.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync, writeSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { ENGINE_BUILDS } from "../scripts/build-wasm-engine.mjs";
import { fileIdentity, prepareSmokeApp, privateLaunchCopy } from "../scripts/appBinaryBinding.mjs";
import { checkEngine, engineStampContext } from "../scripts/engineSourceStamp.mjs";
import {
  PARENT_ALLOWLIST, awaitNoProcesses, awaitNoProcessesSync, buildLaunchEnv, censusOf, chooserLayout, closeRun, createThrowawayHome, keepOutOfHome, keptRelativePaths,
  readRunMarker, refusedLaunchEnv, refusedPlanPaths, runMarkerRefusal, statWatched, tripwireChanges, watchedLibraryPaths, writeRunMarker,
  refusedSmokeWindows, smokeWindows
} from "./launch-env.mjs";
import { newNonce } from "./launch-outcome.mjs";
import { judgedPhase, phaseContinuation } from "./judged-launch.mjs";
import { NO_STANDING_LINE, judgeReportPrint } from "./report-print-evidence.mjs";
import { BUILD_LOCK_TOKEN_ENV, acquireBuildLock, exitAfterSignals, processStartTime, refuseCompilerWrapperEnv, refuseHostSlotCommand, runUnderLock } from "../scripts/worktreeBuildLock.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const desktop = path.resolve(here, "..");
const project = path.resolve(desktop, "..", "..");
const tauriDir = path.join(desktop, "src-tauri");
const args = new Set(process.argv.slice(2));
const expected = JSON.parse(readFileSync(path.join(here, "expected.json"), "utf8"));
const PHASE_TIMEOUT_MS = 25 * 60 * 1000;
const TAURI_CONF = JSON.parse(readFileSync(path.join(tauriDir, "tauri.conf.json"), "utf8"));
const IDENTIFIER = TAURI_CONF.identifier;
// macOS suspends the timers of a webview that is not on screen (display asleep,
// screen locked, window occluded), which would stall the driver. The smoke build
// alone turns that throttling off, through Tauri's TAURI_CONFIG build-time merge;
// tauri.conf.json and product builds are unchanged.
// The same merge selects a non-persistent data store for the smoke build's web view (`smokeWindows`).
// That is the whole of the claim: what the system's web view framework and its helper processes may
// keep besides that store is not established here.
const SMOKE_WINDOWS = smokeWindows(TAURI_CONF.app.windows);
const SMOKE_TAURI_CONFIG = JSON.stringify({ app: { windows: SMOKE_WINDOWS } });

// --home-root DIR: the one folder the throwaway home is created under.
const argv = process.argv.slice(2);
const homeRootAt = argv.indexOf("--home-root");
if (homeRootAt >= 0 && (argv[homeRootAt + 1] === undefined || argv[homeRootAt + 1].startsWith("--"))) {
  console.error("native smoke: --home-root needs a folder");
  process.exit(2);
}
const homeRoot = homeRootAt >= 0 ? path.resolve(argv[homeRootAt + 1]) : os.tmpdir();
// The marker of a run between its first launch and its completed cleanup. An
// earlier run that left it (interrupted, killed outright, or its termination
// unresolved) is recognised here, before anything else, and refused by name.
const RUN_MARKER = path.join(desktop, "target", "native-smoke-run.json");
// How long, after a phase, the census waits for no process of the private copy.
const TERMINATION_BOUND_MS = 20 * 1000;
{
  const record = readRunMarker(RUN_MARKER);
  if (record !== null) {
    const alive = !record.unreadable && Number.isInteger(record.pid) && typeof record.started === "string" && processStartTime(record.pid) === record.started;
    const census = !record.unreadable && typeof record.executable === "string" ? censusOf(record.executable) : { ok: false, reason: "the marker records no executable" };
    for (const line of runMarkerRefusal(RUN_MARKER, record, { alive, census })) console.error(line);
    process.exit(2);
  }
}
// The throwaway home and TMPDIR inside it.
let home;
let tmpdir;
function makeHome() {
  try {
    ({ home, tmpdir } = createThrowawayHome(homeRoot));
  } catch (error) {
    console.error(error.message);
    process.exit(2);
  }
}
// The launched app's whole environment, and every reason it must not be used.
const DRIVER = path.join(here, "driver.js");
function launchEnv(plan, report) {
  const env = buildLaunchEnv({
    parent: process.env,
    home,
    tmpdir,
    runner: { SWBPIPE_NATIVE_SMOKE_DRIVER: DRIVER, SWBPIPE_NATIVE_SMOKE_PLAN: JSON.stringify(plan), SWBPIPE_NATIVE_SMOKE_REPORT: report }
  });
  return { env, refused: refusedLaunchEnv(env) };
}
// The tripwire's paths under the real user's Library (the account's home, not
// this process's HOME).
const WATCHED = watchedLibraryPaths(path.join(os.userInfo().homedir, "Library"), { identifier: IDENTIFIER, names: [TAURI_CONF.productName, "openpipestress-desktop"] });
if (args.has("--print-launch-env")) {
  makeHome();
  process.on("exit", () => {
    if (args.has("--keep")) console.log(`native smoke: home kept at ${home}`);
    else rmSync(home, { recursive: true, force: true });
  });
  // The chooser answers every launch's plan queues, from the same layout; only names are printed.
  const layout = chooserLayout(home);
  const plan = { phase: "print-launch-env", model_document: layout.modelDocumentSave, handoff: layout.handoffSave, report_package: layout.reportPackageSave, exact_report_package: layout.exactReportPackageSave, models: layout.models };
  const planRefused = refusedPlanPaths(plan, home);
  const { env, refused } = launchEnv(plan, path.join(tmpdir, "report-print-launch-env.json"));
  const windowsRefused = refusedSmokeWindows(SMOKE_WINDOWS);
  for (const line of [...refused, ...planRefused, ...windowsRefused]) console.error(`native smoke: ${line}`);
  console.log(`launch environment variable names: ${Object.keys(env).sort().join(" ")}`);
  console.log(`carried from this process (allowlist): ${PARENT_ALLOWLIST.length === 0 ? "none" : PARENT_ALLOWLIST.join(" ")}`);
  console.log(`HOME and CFFIXED_USER_HOME: ${home}`);
  console.log(`TMPDIR: ${tmpdir}`);
  console.log(`chooser answers: ${planRefused.length === 0 ? "every one resolves inside the home" : "REFUSED"}, under ${layout.area}`);
  console.log(`web view store: ${windowsRefused.length === 0 ? "non-persistent in every window of the smoke build" : "REFUSED"}`);
  console.log(`tripwire paths (stated, not examined in this mode):\n${WATCHED.map((file) => `  ${file}`).join("\n")}`);
  process.exit(refused.length === 0 && planRefused.length === 0 && windowsRefused.length === 0 ? 0 : 2);
}

if (process.platform !== "darwin") {
  console.error("native smoke: macOS only");
  process.exit(2);
}

// A failed command, as execFileSync named one.
const commandFailed = (command, commandArgs, result) =>
  new Error(`Command failed: ${command} ${commandArgs.join(" ")}${result.error ? ` (${result.error.message})` : ""}`);

async function run(command, commandArgs, cwd, env = {}) {
  refuseHostSlotCommand(command, commandArgs);
  console.log(`$ (${path.relative(project, cwd) || "."}) ${command} ${commandArgs.join(" ")}`);
  const result = await runUnderLock(command, commandArgs, { cwd, stdio: ["ignore", "inherit", "inherit"], env: { ...process.env, CARGO_NET_OFFLINE: "true", ...env } });
  if (result.error !== null || result.status !== 0) throw commandFailed(command, commandArgs, result);
}

// A stale engine is never acceptable: each engine's stamp is recomputed from
// its sources, with or without --skip-build, and `build:wasm` (which builds
// each missing, unstamped or stale engine, clean) runs when any is.
const skipBuild = args.has("--skip-build");
let buildLock;
try {
  buildLock = acquireBuildLock({ purpose: "native smoke" });
} catch (error) {
  console.error(`native smoke: ${error.message}`);
  process.exit(2);
}
// `build:wasm` and the other builds below run under this lock.
process.env[BUILD_LOCK_TOKEN_ENV] = buildLock.token;
let stampContext;
try {
  // Refuses an inherited compiler wrapper before any cargo runs.
  stampContext = engineStampContext(desktop);
} catch (error) {
  console.error(`native smoke: ${error.message}`);
  await exitAfterSignals(2);
}
const engineStates = () =>
  ENGINE_BUILDS.map(({ crateDirectory, destination }) => ({
    name: path.basename(destination),
    ...checkEngine({ projectRoot: project, crateDirectory, outDir: destination, context: stampContext })
  }));
const enginesBefore = engineStates();
const staleEngines = enginesBefore.filter((engine) => engine.action === "rebuild");
console.log(`native smoke: checking engine stamps${skipBuild ? " (--skip-build given; a stale engine is rebuilt regardless)" : ""}`);
if (staleEngines.length > 0) {
  await run("npm", ["run", "build:wasm"], desktop);
  for (const engine of engineStates()) {
    if (engine.action !== "current") {
      console.error(`native smoke: engine ${engine.name} still does not match its sources after build:wasm (${engine.reason})`);
      await exitAfterSignals(2);
    }
    const before = enginesBefore.find((entry) => entry.name === engine.name);
    if (before.action === "rebuild") console.log(`engine rebuilt: ${engine.name} (${before.reason}; stamp ${engine.hash})`);
    else console.log(`engine current, stamp ${engine.hash} (${engine.name}; build:wasm did not build it)`);
  }
} else {
  for (const engine of enginesBefore) console.log(`engine current, stamp ${engine.hash} (${engine.name})`);
}
// The app embeds dist/ when cargo builds it. What is rebuilt, the binding record
// and the executable launched: scripts/appBinaryBinding.mjs.
const APP_BUILD = {
  command: ["cargo", "build", "--locked", "--offline", "--manifest-path", path.join(tauriDir, "Cargo.toml"), "--message-format=json-render-diagnostics", "--features", "native-smoke,tauri/custom-protocol"],
  tauri_config: SMOKE_TAURI_CONFIG
};
let app;
try {
  app = await prepareSmokeApp({
    projectRoot: project,
    desktopRoot: desktop,
    tauriDir,
    binName: "openpipestress-desktop",
    skipBuild,
    staleEngines: staleEngines.map((engine) => engine.name),
    engineFolders: ENGINE_BUILDS.map(({ destination }) => path.basename(destination)),
    engineHashes: () => Object.fromEntries(engineStates().map((engine) => [engine.name, engine.hash])),
    build: APP_BUILD,
    context: engineStampContext(tauriDir),
    runFrontend: () => run("npm", ["run", "build"], desktop),
    runCargo: async ([command, ...commandArgs], env) => {
      refuseHostSlotCommand(command, commandArgs);
      refuseCompilerWrapperEnv({ ...process.env, ...env });
      console.log(`$ (${path.relative(project, tauriDir)}) ${command} ${commandArgs.join(" ")}`);
      const result = await runUnderLock(command, commandArgs, {
        cwd: tauriDir,
        stdio: ["ignore", "pipe", "inherit"],
        env: { ...process.env, CARGO_NET_OFFLINE: "true", ...env }
      });
      if (result.error !== null || result.status !== 0) throw commandFailed(command, commandArgs, result);
      return result.stdout;
    }
  });
} catch (error) {
  console.error(error.message.startsWith("native smoke:") ? error.message : `native smoke: app build failed: ${error.message}`);
  await exitAfterSignals(2);
}
// Checked, built and bound. The bound executable is copied to this run's
// private directory and the copy checked against the binding; the launches run
// the copy, still under the lock, which is released after the last one ends.
let launchCopy;
try {
  launchCopy = privateLaunchCopy({ desktopRoot: desktop, binary: app.binary, identity: app.identity, token: buildLock.token });
} catch (error) {
  console.error(error.message.startsWith("native smoke:") ? error.message : `native smoke: could not copy the app for launch: ${error.message}`);
  await exitAfterSignals(2);
}
// What closing the run needs, on whichever exit (`closeOnExit`), registered
// before anything below can exit.
const state = { launched: false, termination: null, watchedBefore: null, tripwireDone: false, passed: false, root: null, closed: false };
process.on("exit", closeOnExit);
// The home, created empty, and the chooser folders inside it.
makeHome();
const layout = chooserLayout(home);
for (const folder of layout.folders) mkdirSync(folder);
// No build runs from here; the launches still hold the lock.
delete process.env[BUILD_LOCK_TOKEN_ENV];
const binary = launchCopy.executable;
console.log(`native smoke: launching ${binary}, a private copy of ${app.binary} (${app.identity.sha256})`);

// RFC 8785 JCS for JSON documents (finite numbers; ECMAScript number text).
function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value && typeof value === "object") {
    return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
  }
  return JSON.stringify(value);
}
const modelSha256 = (document) => `sha256:${createHash("sha256").update(canonical(document), "utf8").digest("hex")}`;

// The evidence root: reports and summary.json, and the files kept out of the home.
const root = mkdtempSync(path.join(os.tmpdir(), "swbpipe-native-smoke-"));
state.root = root;
// Every chooser answer lies inside the home (`chooserLayout`), so the strict
// chooser admits it; none is in HOME's Documents, so the files are the ones
// this run wrote. The models the open chooser is answered with:
const models = layout.models;
// W-6a. Where the save chooser is answered.
const MODEL_DOCUMENT_SAVE = layout.modelDocumentSave;
// W-6b. Where the handoff folder chooser is answered.
const savedHandoffs = layout.savedHandoffs;
const HANDOFF_SAVE = layout.handoffSave;
// W-18 (b2). Where the report-package save chooser is answered, outside HOME's Downloads.
const REPORT_PACKAGE_SAVE = layout.reportPackageSave;
// W-11 (DEL-08-01 Design exact-route-report-sections.md §5.1): the exact route's package.
const EXACT_REPORT_PACKAGE_SAVE = layout.exactReportPackageSave;
const documents = expected.cases.map((entry) => {
  const source = path.join(project, entry.fixture);
  const target = path.join(models, path.basename(entry.fixture));
  copyFileSync(source, target);
  const document = JSON.parse(readFileSync(target, "utf8"));
  return { ...entry, path: target, document, project_id: document.project.id, modes: Object.keys(entry.observations) };
});
const demo = JSON.parse(readFileSync(path.join(project, "fixtures/product_preview/invented_demo_model.json"), "utf8"));
const request = JSON.parse(readFileSync(path.join(project, "fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.request.json"), "utf8"));
writeFileSync(path.join(models, "newer-schema.json"), JSON.stringify({ ...demo, schema_version: "9.0.0" }));
writeFileSync(path.join(models, "solve-request-model.json"), JSON.stringify(request.model));
writeFileSync(path.join(models, "not-json.json"), "{ this is not JSON");

// W-4. An exact-route (pressure-3) document for the output gates, and the model
// the driver authors from blank. Neither needs a pinned value: the blank
// cantilever's tip deflection is checked against PL^3/3EI from these inputs.
const exactFixture = "fixtures/model_operations/exact_pressure_authoring_model.json";
const exactPath = path.join(models, path.basename(exactFixture));
copyFileSync(path.join(project, exactFixture), exactPath);
const exactDocument = JSON.parse(readFileSync(exactPath, "utf8"));
const BLANK = {
  anchor: "node:W4-A", tip: "node:W4-B", material: "material:w4-steel", pipe: "pipe:W4-1", support: "support:W4-A",
  load_case: "load:W4", provenance: "invented_synthetic_native_smoke_input",
  // The blank is an exact-route document (cleanup C1): the material is entered by E and Poisson's ratio. nu is
  // E/(2G) - 1 for the G of 77e9 Pa this smoke entered before, so the model is the one Lane A solved on the exact
  // route (cleanup-plan part B, the W-4 cantilever); the pipe's corrosion allowance and mill tolerance are applied
  // as the form prefills them (0), which do not enter stiffness (DEL-05-03, section bases).
  elastic_modulus_pa: 200e9, poisson_ratio: 0.2987012987012987, length_m: 3, outside_diameter_m: 0.168, wall_m: 0.007, force_n: 350,
  probe: "result:disp:node-W4-B"
};
// The shear modulus the exact route derives from the entered E and nu (DEL-05-03): G = E / (2(1 + nu)).
const blankShearModulusPa = BLANK.elastic_modulus_pa / (2 * (1 + BLANK.poisson_ratio));
// Euler-Bernoulli cantilever tip deflection in mm (a straight member with shear deformation not included).
const blankInertia = (Math.PI / 64) * (BLANK.outside_diameter_m ** 4 - (BLANK.outside_diameter_m - 2 * BLANK.wall_m) ** 4);
const blankTipMm = (BLANK.force_n * BLANK.length_m ** 3) / (3 * BLANK.elastic_modulus_pa * blankInertia) * 1000;
// The same tip with shear deformation included, as a new document states it (Timoshenko):
// PL^3/3EI + PL/(kappa_E G A), with the energy-matched annular shear factor kappa_E as DEL-05-03
// defines it, in its operation order, from the section's radii and the member's entered nu (n1 = 1 + nu).
const blankShearFactor = (() => {
  const ro = BLANK.outside_diameter_m / 2, ri = BLANK.outside_diameter_m / 2 - BLANK.wall_m;
  const nu = BLANK.poisson_ratio, n1 = 1 + nu;
  const m = ri / ro, m2 = m * m, a = 1 + m2, b = 1 - m2;
  const c = (8 * nu + 14) * nu + 7;
  const D = c * (b * b) + 48 * (m2 * (n1 * n1));
  return (6 * (n1 * n1)) * (a * a) / D;
})();
const blankArea = Math.PI * ((BLANK.outside_diameter_m / 2) ** 2 - (BLANK.outside_diameter_m / 2 - BLANK.wall_m) ** 2);
const blankTimoshenkoTipMm = blankTipMm + (BLANK.force_n * BLANK.length_m) / (blankShearFactor * blankShearModulusPa * blankArea) * 1000;
// Analysis settings' line on the exact-route blank (apps/desktop/src/services/exactModelWords.ts PRESSURE_PROFILE_LEAD
// with the shear model's clause), before and after the person changes the shear model.
const BLANK_PROFILE_LINE = {
  included: "Load cases can carry pressure regions. Shear deformation in straight members is included (Timoshenko).",
  notIncluded: "Load cases can carry pressure regions. Shear deformation in straight members is not included (Euler–Bernoulli)."
};
const UNIT_KEYS = ["length", "force", "moment", "pressure", "stress", "temperature", "angle"];

// Each launch's recorded outcome and judged failures, for summary.json.
const launches = {};
const CONTROL_KILLED_AFTER_REPORT = args.has("--control-killed-after-report");
function launch(phase, extra = {}) {
  const report = path.join(root, `report-${phase}.json`);
  const nonce = newNonce();
  const plan = {
    phase,
    nonce,
    bundled_project_id: expected.bundled_project_id,
    refusals: expected.refusals.map((item) => ({ path: path.join(models, item.file) })),
    // The first case also exercises the replace prompt (HELP_HUMAN ruling 2026-10-10).
    documents: documents.map(({ case: name, path: file, project_id, modes, probe }, index) => ({ case: name, path: file, project_id, modes, probe: probe ?? null, replace_flows: index === 0 })),
    exact: { path: exactPath, project_id: exactDocument.project.id, ...(extra.exact_report_package ? { report_package: extra.exact_report_package } : {}) },
    blank: BLANK,
    model_document: MODEL_DOCUMENT_SAVE,
    ...extra
  };
  console.log(`\n== phase ${phase} (HOME=${home})`);
  const { env, refused } = launchEnv(plan, report);
  const refusedPaths = [...refusedPlanPaths(plan, home), ...refusedSmokeWindows(SMOKE_WINDOWS)];
  if (refused.length > 0 || refusedPaths.length > 0) {
    for (const line of [...refused, ...refusedPaths]) console.error(`native smoke: ${line}; not launched`);
    return exitAfterSignals(2);
  }
  if (JSON.stringify(fileIdentity(binary)) !== JSON.stringify(app.identity)) {
    console.error(`native smoke: ${binary}, the private copy of the bound app, changed since it was checked; not launched`);
    return exitAfterSignals(2);
  }
  // caffeinate keeps the display and system awake for the app's lifetime. It
  // runs under the lock in its own process group: on timeout the whole group,
  // caffeinate and the app under it, is killed; on interruption the lock's
  // handler stops and reaps it before the lock is released.
  // The control runs the same app under a shell that kills itself with SIGKILL after the app has returned.
  const [command, commandArgs] = CONTROL_KILLED_AFTER_REPORT
    ? ["/bin/sh", ["-c", '/usr/bin/caffeinate -di "$1"; kill -KILL $$', "native-smoke-control", binary]]
    : ["/usr/bin/caffeinate", ["-di", binary]];
  // The marks directly before the start, the start, the census and the one rule (`judged-launch.mjs`). A mark
  // present, or an unresolved census, saves the summary and stops the run: no further phase starts.
  return judgedPhase({
    phase, checkName: `phase ${phase}: the launch ended cleanly and its report is this run's`, launches, check,
    summaryPath: path.join(root, "summary.json"), summary: () => ({ checks }),
    executable: binary, command, commandArgs, cwd: root, env, timeoutMs: PHASE_TIMEOUT_MS, reportPath: report, nonce,
    censusBoundMs: TERMINATION_BOUND_MS,
    beforeStart: () => {
      if (!state.launched) writeRunMarker(RUN_MARKER, { pid: process.pid, started: processStartTime(process.pid), home, executable: binary, evidence_root: root, created: new Date().toISOString() });
      state.launched = true;
      state.termination = null;
    }
  }).then(phaseContinuation({ prefix: "native smoke", phase, state }));
}

const checks = [];
function check(name, ok, detail) {
  checks.push({ name, ok: Boolean(ok), detail });
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail === undefined ? "" : `  [${typeof detail === "string" ? detail : JSON.stringify(detail)}]`}`);
}
function observation(report, name, mode) {
  return report.observations?.find((item) => item.case === name && item.mode === mode);
}
function checkObservation(prefix, seen, want, modelHash, supportCount) {
  if (!seen) return check(`${prefix}: observed`, false, "no observation");
  check(`${prefix}: rows`, seen.proof_rows === want.rows && seen.result_filter_summary?.endsWith(`of ${want.rows} results match filter`), `${seen.proof_rows}; ${seen.result_filter_summary}`);
  if (want.probe_entered) check(`${prefix}: ${seen.probe}`, seen.probe_entered === want.probe_entered, seen.probe_entered);
  if (want.standing_prefix) check(`${prefix}: standing`, seen.standing?.startsWith(want.standing_prefix), seen.standing?.slice(0, 80));
  check(`${prefix}: solve proof model_sha256`, seen.proof_model_sha256 === modelHash, seen.proof_model_sha256);
  check(`${prefix}: solve proof identity`, seen.solve_proof?.includes("identity=match") && seen.proof_project === seen.project_id, seen.proof_project);
  check(`${prefix}: no retained-precision diagnostics`, seen.retained_precision_codes.length === 0 && seen.retained_precision_elements === 0, seen.retained_precision_codes);
  // A2 (DEL-07-05 Design support-load-summary.md): structure only; the support count is the opened model's.
  const loads = seen.support_load;
  check(`${prefix}: support load summary, one support of the model's ${supportCount} with every row stated and the extreme rows`,
    loads?.table && new RegExp(`^Support \\d+ of ${supportCount}$`).test(loads.position ?? "") && loads.rows > 0 && loads.rows_stated === loads.rows && loads.extreme_rows === 2, loads);
  // A3 (DEL-07-05 Design stress-ratio-table.md): structure only. With no rule-check run the table
  // lists emitted stress kinds, sorted by magnitude, and offers no ratio.
  const table = seen.stress_ratio;
  check(`${prefix}: stress and ratio table lists emitted stresses with no ratio while no rule-check run is held`,
    table?.table && table.mode === "stress" && table.ratio_disabled && table.rule_groups === 0 && table.stress_groups > 0 && table.rows > 0, table);
  // A8 (DEL-07-05 Design displacement-extremes.md): structure only. Either the admitted cases are
  // chosen and one page of node rows lists twelve extreme cells each, or no case is admitted and
  // the panel says so with every case disabled. A model with supports offers support filters.
  const extremes = seen.displacement_extremes;
  check(`${prefix}: displacement extremes list one page of nodes with twelve extremes each, or state that no case is admitted`,
    extremes && extremes.cases > 0 && extremes.filters >= (supportCount > 0 ? 2 : 1) && (extremes.table
      ? extremes.cases_chosen > 0 && extremes.rows > 0 && extremes.rows <= 50 && extremes.cells_per_row.every((count) => count === 12)
        && /^Nodes 1–\d+ of \d+$/.test(extremes.page ?? "") && !extremes.no_case
      : extremes.no_case && extremes.cases_chosen === 0 && extremes.cases_disabled === extremes.cases), extremes && { ...extremes, cells_per_row: [...new Set(extremes.cells_per_row)] });
  // A9 (DEL-07-05 Design weight-cog-summary.md): structure only. With an entered gravity the summary
  // either lists its three category rows, with a centre of gravity or the reason none is formed, and
  // either every pipe counted or the pipes not counted; or it states the generator's refusal.
  const weight = seen.weight_summary;
  check(`${prefix}: weight summary lists pipes, components and total with a centre of gravity or its absence, or states a refusal`,
    weight && weight.scopes >= 1 && !weight.error && (weight.table
      ? weight.rows === 3 && (weight.cog_cells === 3) !== weight.no_cog && weight.not_counted !== weight.all_counted && !weight.unavailable
      : weight.unavailable), weight);
}
// A3: after the demo pack's rule checks (every outcome RULE_INPUTS_INCOMPLETE), the table opens on
// the pack's category in ratio mode and lists every outcome pinned as incomplete (FR-RULE-003).
function checkStressRatioAfterRuleChecks(prefix, rules) {
  const table = rules?.stress_ratio;
  check(`${prefix}: stress and ratio table lists the run's outcomes pinned as incomplete, none ranked`,
    table?.table && table.rule_groups > 0 && table.group?.startsWith("rule:") && table.mode === "ratio" && table.rows > 0 && table.pinned_incomplete === table.rows && table.ranked === 0, table);
}

state.watchedBefore = statWatched(WATCHED);
const first = await launch("open-solve-save", { report_package: REPORT_PACKAGE_SAVE, exact_report_package: EXACT_REPORT_PACKAGE_SAVE });
check("phase open-solve-save completed", first.ok, first.error);
if (CONTROL_KILLED_AFTER_REPORT) {
  // The control's own assertions, each of which fails if its adverse state was not reached: the supervising shell
  // was killed after the app returned, so the runner recorded a signalled ending; this run's valid report is beside
  // it; the judge named the launch failed. Its exit status is 1 whatever happens, so it proves nothing by itself.
  // That an app's own signal reaches the runner through the wrapper is shown by judged-launch.test.mjs, not here.
  const judged = launches["open-solve-save"];
  const launchCheck = checks.find((item) => item.name === "phase open-solve-save: the launch ended cleanly and its report is this run's");
  check("control: the recorded outcome is the adverse one: ended on SIGKILL, with no exit status", judged.outcome?.signal === "SIGKILL" && judged.outcome?.status === null && judged.outcome?.timed_out === false, judged.outcome && { signal: judged.outcome.signal, status: judged.outcome.status, timed_out: judged.outcome.timed_out });
  check("control: this run's valid report is beside it (ok, carrying the plan's nonce)", first.ok === true && typeof judged.outcome?.nonce === "string" && first.nonce === judged.outcome.nonce, { nonce: first.nonce ?? null, ok: first.ok });
  check("control: the judge named the launch failed (LAUNCH-SIGNALLED) and its launch check failed", judged.failures.some((line) => line.startsWith("LAUNCH-SIGNALLED")) && launchCheck?.ok === false, judged.failures);
  state.tripwireDone = true;
  const controlChanges = tripwireChanges(state.watchedBefore, statWatched(WATCHED));
  check(`control: the real user's Library, after the launch: none of the ${WATCHED.length} product-named paths changed`, controlChanges.length === 0, controlChanges.length === 0 ? undefined : controlChanges);
  writeFileSync(path.join(root, "summary.json"), JSON.stringify({ control: "killed-after-report", checks, launches, first }, null, 2));
  console.log(`\nnative smoke control: ${checks.filter((item) => item.ok).length}/${checks.length} checks passed; the run exits non-zero because its launch failed, as the control requires`);
  state.passed = false;
  buildLock.release();
  await exitAfterSignals(1);
}
// Nothing here is pinned:
// the expected bytes and hash are computed from the bundled demo fixture.
{
  const saved = first.model_document?.saved;
  const resaved = first.model_document?.resaved;
  const demoText = canonical(demo);
  const demoHash = modelSha256(demo);
  const fileOf = (file) => (existsSync(file) ? readFileSync(file) : null);
  const firstBytes = fileOf(MODEL_DOCUMENT_SAVE.first);
  const secondBytes = fileOf(MODEL_DOCUMENT_SAVE.second);
  const sha = (bytes) => `sha256:${createHash("sha256").update(bytes).digest("hex")}`;
  const reported = (shown) => shown?.match(/^Saved model document (\S+) \((\d+) bytes; model hash (sha256:[0-9a-f]{64})\)\.$/);
  check("save model document: the dialog asks for the explicit intent before the chooser (unchecked; Save disabled; Cancel focused)",
    saved && !saved.intent_checked_initially && saved.confirm_disabled_before_intent && saved.cancel_focused
      && saved.intent_label === "Save my model document, including private project data, to a file I choose", saved && { ...saved, message: undefined });
  check("save model document: the file is the demo's RFC 8785 text, with no trailing newline",
    firstBytes && firstBytes.toString("utf8") === demoText && firstBytes.at(-1) !== 0x0a, firstBytes?.length);
  check("save model document: SHA-256 of the file is the demo's model hash, as the status line reports",
    firstBytes && sha(firstBytes) === demoHash && reported(saved?.message)?.[3] === demoHash
      && Number(reported(saved?.message)?.[2]) === firstBytes.length && reported(saved?.message)?.[1] === path.basename(MODEL_DOCUMENT_SAVE.first), saved?.message);
  check("save model document: the saved file re-opens through Open Model Document…",
    first.model_document?.reopened?.startsWith(`Opened model document ${path.basename(MODEL_DOCUMENT_SAVE.first)} (${firstBytes?.length} bytes; `), first.model_document?.reopened);
  check("save model document: the re-opened session saves identical bytes under an equal model hash",
    firstBytes && secondBytes && Buffer.compare(firstBytes, secondBytes) === 0 && reported(resaved?.message)?.[3] === demoHash, resaved?.message);
}
for (const want of expected.refusals) {
  const seen = first.refusals?.find((item) => item.file === want.file);
  check(`refusal ${want.file}: ${want.code}`, seen?.message?.includes(`refused (${want.file}): ${want.code}`) && seen.prior_model_kept, seen?.message);
}
for (const doc of documents) {
  const hash = modelSha256(doc.document);
  for (const mode of doc.modes) checkObservation(`${doc.case}/${mode}`, observation(first, doc.case, mode), doc.observations[mode], hash, doc.document.supports.length);
}

// HELP_HUMAN ruling (2026-10-10): the app never silently replaces a stored project.
const promptCase = documents[0];
const promptFor = (report, label) => report.prompts?.find((item) => item.label === label);
function checkPrompt(name, prompt, storedName, storedId) {
  check(`${name}: prompt shown, naming the stored project and when it was last saved`,
    prompt?.detail?.includes(`"${storedName}" (${storedId}), last saved `), prompt?.detail);
  check(`${name}: Cancel is the default (focused)`, prompt?.cancel_focused === true);
}
{
  const cancel = promptFor(first, `${promptCase.case}/second-save`);
  checkPrompt("second save of the same document", cancel, promptCase.document.project.name, promptCase.project_id);
  check("second save, Cancel: the stored project is kept", cancel?.message?.startsWith("Not saved: the stored project "), cancel?.message);
  const copy = promptFor(first, `${promptCase.case}/save-as-new`);
  checkPrompt("save as a new project", copy, promptCase.document.project.name, promptCase.project_id);
  check("save as a new project: a new project id", copy?.new_project_id?.startsWith(`${promptCase.project_id}:copy-`) && !copy.original_kept_in_tree, copy?.new_project_id);
  const seen = observation(first, `${promptCase.case}/copy`, promptCase.modes[0]);
  const original = observation(first, promptCase.case, promptCase.modes[0]);
  const own = promptFor(first, `${promptCase.case}/copy/own-save`);
  check("own project, Save Local Project: saved in place without a prompt", own && !own.prompted && own.message?.includes("Saved current project model snapshot"), own?.message);
  const stale = promptFor(first, `${promptCase.case}/copy/stale-base`);
  check("own project saved elsewhere since: the save asks, naming the stored copy",
    stale?.detail?.includes(`has been saved since this session last saw it`) && stale.detail.includes(`(${copy?.new_project_id}), last saved `), stale?.detail);
  check("own project saved elsewhere since: Cancel is the default (focused)", stale?.cancel_focused === true);
  check("own project saved elsewhere since, Cancel: the stored copy is kept", stale?.message?.startsWith("Not saved: the stored project "), stale?.message);
  const staleReplace = promptFor(first, `${promptCase.case}/copy/stale-base-replace`);
  check("own project saved elsewhere since, Replace: written only after confirmation", staleReplace?.message?.includes("Saved current project model snapshot"), staleReplace?.message);
  check("save as a new project: same rows and probed value", seen && original && seen.proof_rows === original.proof_rows && seen.probe_entered === original.probe_entered, `${seen?.proof_rows}; ${seen?.probe_entered}`);
  // The stored original holds its run of this same model and the reopened file carries no
  // result: the confirmed replacement is refused by name (DEL-02-05 REQ-028).
  const replace = promptFor(first, `${promptCase.case}/replace`);
  checkPrompt("save over the stored project", replace, promptCase.document.project.name, promptCase.project_id);
  check("Replace with no result over the stored run of this same model: refused by name", replace?.message?.includes("STORED-RUN-NOT-REPLACED: Not saved. "), replace?.message);
}

// W-4. The bundled demo pack's two inputs are named missing on every model the smoke checks.
const DEMO_PACK_INPUTS = ["demo_actual_quantity", "demo_limit_quantity"];
const namesMissingInputs = (rules) => Boolean(rules?.aggregate?.includes("RULE_INPUTS_INCOMPLETE")
  && DEMO_PACK_INPUTS.every((input) => rules.outcomes?.includes(`${input}=MISSING`)));
// W-4. The demo's local-private report and rule checks.
{
  const render = first.report_render;
  check("demo local-private report: rendered unblocked in the local-private context", render?.redaction?.includes("context=local_private") && render.redaction.includes("blocked=false"), render?.redaction ?? render?.error);
  check("demo local-private report: canonical HTML SHA-256 shown", /^Canonical HTML SHA-256: [0-9a-f]{64}$/.test(render?.hash ?? ""), render?.hash);
  check("demo local-private report: export gates passed", render?.gate === "export gates passed", render?.gate);
  check("demo local-private report: local-private warning, save and the document's notice", render?.local_private_warning && render.save_offered && render.preview_local_private_notice, render && { warning: render.local_private_warning, save: render.save_offered, notice: render.preview_local_private_notice });
  // DEL-08-01 REQ-022: Print… of that report reaches the native print path with the admitted document
  // (`report-print-evidence.mjs`). The native-smoke build substitutes the system dialog with a record of the print
  // document: no dialog appearance, preview composition or job outcome is observed or claimed.
  const printed = first.report_print;
  // The demonstration model states no shear selection and solves as the pressure-free Euler-Bernoulli kind, whose
  // report carries no numerical standing record, so its document is rightly without a standing line: stated here as
  // the expectation, not left unsaid. A change that gives this report a standing line changes this to the line's lead.
  for (const item of judgeReportPrint("demo local-private report print", printed, { canonicalHtml: printed?.canonical_html, shownHash: printed?.shown_hash, expectStanding: NO_STANDING_LINE }))
    check(item.name, item.ok, item.detail);
  check("demo local-private report print: the document printed is the one rendered and shown", printed?.shown_hash === render?.hash, { printed: printed?.shown_hash ?? null, rendered: render?.hash ?? null });
  const rules = first.rule_checks;
  check("demo rule checks: refused as RULE_INPUTS_INCOMPLETE, naming the missing inputs", namesMissingInputs(rules), rules?.outcomes);
  check("demo rule checks: run by the result's handle, with no full copy offered", rules?.gate?.full_copy_offered === false, rules?.gate);
  checkStressRatioAfterRuleChecks("demo rule checks", rules);
}
// W-4. Exact-route (pressure-3) gates, by name.
{
  const exact = first.exact;
  const solved = exact?.solve;
  check("exact route: solved, its proof bound to the opened document", solved?.solve_job_summary?.includes("state=completed") && solved.proof_model_sha256 === modelSha256(exactDocument) && solved.solve_proof?.includes("identity=match"), solved?.proof_model_sha256);
  check("exact route: the standing names the route", solved?.standing?.includes("3.0.0/exact_pressure_v3"), solved?.standing?.slice(0, 80));
  // W-11 (DEL-08-01 Design exact-route-report-sections.md §5.1 item 7; owner, 2026-10-26):
  // admission checks of what the driver did. Nothing here is pinned: the shown hash's
  // form, the gate line, and the saved file against its receipt and the product reader.
  const exactRender = exact?.report_render;
  check("exact route: rendered report offered by its own gate (no refusal), and rendered unblocked in the local-private context",
    exact?.rendered_report_panel && exact.render_control_present && exact.render_refusal === null
      && exactRender?.redaction?.includes("context=local_private") && exactRender.redaction.includes("blocked=false"), exactRender?.redaction ?? exactRender?.error ?? exact?.render_refusal);
  check("exact route: rendered report's canonical HTML SHA-256 shown and export gates passed",
    /^Canonical HTML SHA-256: [0-9a-f]{64}$/.test(exactRender?.hash ?? "") && exactRender.gate === "export gates passed" && exactRender.preview_local_private_notice, exactRender && { hash: exactRender.hash, gate: exactRender.gate, error: exactRender.error });
  // DEL-17-04 (4b.2b's follow-up): the model batch file export carries no result data and has no result-output gate.
  check("exact route: MBF not gated by the result (no refusal), its Export MBF… action offered, no download link",
    exact?.mbf_panel && exact.mbf_refusal === null && exact.mbf_export_action === true && exact.mbf_download_links === 0,
    exact && { refusal: exact.mbf_refusal, action: exact.mbf_export_action, links: exact.mbf_download_links });
  check("exact route: result JSON export offered", exact?.result_export_link === true);
  const exactPackage = exact?.report_package;
  const exactRead = exactPackage?.read;
  const exactFile = existsSync(EXACT_REPORT_PACKAGE_SAVE.path) ? readFileSync(EXACT_REPORT_PACKAGE_SAVE.path) : null;
  const exactShown = (pattern) => exactPackage?.status?.match(pattern)?.[1] ?? null;
  let exactMember = null;
  try { exactMember = typeof exactRead?.result_member_text === "string" ? JSON.parse(exactRead.result_member_text) : null; } catch { exactMember = null; }
  const exactIdentity = exactMember?.result_envelope?.producer?.semantic_contract_id ?? null;
  check("exact route: report package saved (REPORT-PACKAGE-SAVED), its file the receipt's, re-read by the product reader as an unblocked 2.0.0 desktop package with an exact-identity result member",
    exact?.report_package_refusal === null && exact.report_package_controls === true
      && exactPackage?.status?.startsWith("outcome=saved; code=REPORT-PACKAGE-SAVED; file=") && exactFile !== null
      && exactShown(/container_sha256=([0-9a-f]{64})/) === createHash("sha256").update(exactFile).digest("hex")
      && exactRead && !exactRead.error && exactRead.schema_version === "2.0.0" && exactRead.export_profile_id === "desktop_local_private_report_package_1"
      && exactRead.export_blocked === false && exactRead.package_identity_sha256_hex === exactShown(/package_identity=([0-9a-f]{64})/)
      && ["openpipestress.result_semantics/0.3.0/pressure-3", "openpipestress.result_semantics/0.3.0/pressure-source-1"].includes(exactIdentity),
    exactRead?.error ?? exactPackage?.status ?? exact?.report_package_refusal ?? { identity: exactIdentity });
  check("exact route: rule checks refused as RULE_INPUTS_INCOMPLETE, naming the missing inputs", namesMissingInputs(exact?.rule_checks), exact?.rule_checks?.outcomes);
  check("exact route: rule checks run by the result's handle, with no full copy offered", exact?.rule_checks?.gate?.full_copy_offered === false, exact?.rule_checks?.gate);
  checkStressRatioAfterRuleChecks("exact route: rule checks", exact?.rule_checks);
}
// W-4. The model authored from blank in the GUI.
const blankId = first.blank?.project_id ?? null;
const enteredMm = (shown) => {
  const match = shown?.match(/^Entered: (\S+) mm$/);
  return match ? Number(match[1]) : NaN;
};
const tipMm = (observed) => enteredMm(observed?.probe_entered);
const withinCriterion = (observedMm) => Math.abs(observedMm - blankTipMm) <= 1e-9 * Math.abs(blankTipMm); // DEC-024/026 criterion
// The +Y tip force deflects the tip by +PL^3/3EI along Y and nowhere else.
const signedTip = (observed) => {
  const [ux, uy, uz] = ["ux", "uy", "uz"].map((axis) => enteredMm(observed?.components?.[axis]));
  return withinCriterion(uy) && Math.abs(ux) <= 1e-9 * blankTipMm && Math.abs(uz) <= 1e-9 * blankTipMm;
};
// The same criterion and direction against the Timoshenko tip.
const withinTimoshenko = (observedMm) => Math.abs(observedMm - blankTimoshenkoTipMm) <= 1e-9 * Math.abs(blankTimoshenkoTipMm);
const signedTimoshenkoTip = (observed) => {
  const [ux, uy, uz] = ["ux", "uy", "uz"].map((axis) => enteredMm(observed?.components?.[axis]));
  return withinTimoshenko(uy) && Math.abs(ux) <= 1e-9 * blankTimoshenkoTipMm && Math.abs(uz) <= 1e-9 * blankTimoshenkoTipMm;
};
{
  const blank = first.blank;
  check("from blank: New Blank Project opens the units dialog (SI, US customary, custom)", ["si", "us_customary", "custom"].every((preset) => blank?.unit_presets?.includes(preset)), blank?.unit_presets);
  check("from blank: node, material, pipe, support, load case and force authored through the GUI", blank?.steps?.length === 10, blank?.steps);
  // As authored, a new document includes shear deformation in straight members (Timoshenko); Loads › Analysis settings
  // then sets it to not included (Euler-Bernoulli), as a person chooses it, and the solve below is that document's.
  const asAuthored = blank?.solve_as_authored;
  check("from blank, as authored: native solve completed, its proof bound to the session's project", asAuthored?.solve_job_summary?.includes("state=completed") && asAuthored.proof_project === blankId && asAuthored.solve_proof?.includes("identity=match"), asAuthored?.solve_job_summary);
  check(`from blank, as authored: tip deflection magnitude equals PL^3/3EI + PL/(kappa_E G A) = ${blankTimoshenkoTipMm} mm (kappa_E = ${blankShearFactor}) within 1e-9 relative`, withinTimoshenko(tipMm(asAuthored)), asAuthored?.probe_entered);
  check("from blank, as authored: tip uy = +(PL^3/3EI + PL/(kappa_E G A)), ux and uz zero", signedTimoshenkoTip(asAuthored), asAuthored?.components);
  const notIncluded = blank?.shear_not_included;
  check("from blank: a new document states shear deformation included, and Loads › Analysis settings sets it to not included",
    notIncluded?.before === BLANK_PROFILE_LINE.included && notIncluded.pressed === "Not included (Euler–Bernoulli)"
      && notIncluded.after === BLANK_PROFILE_LINE.notIncluded, notIncluded);
  const solved = blank?.solve;
  check("from blank: native solve completed, its proof bound to the session's project", solved?.solve_job_summary?.includes("state=completed") && solved.proof_project === blankId && solved.solve_proof?.includes("identity=match"), solved?.solve_job_summary);
  check("from blank: solver checks found no problem", solved?.standing?.startsWith("Numerical health: solver checks found no problem."), solved?.standing?.slice(0, 60));
  check("from blank: the unfiltered results count every solved row", solved && solved.proof_rows > 0 && solved.all_rows_summary === `${solved.proof_rows} of ${solved.proof_rows} results match filter`, `${solved?.proof_rows}; ${solved?.all_rows_summary}`);
  check("from blank: deformation overlay available for both nodes", solved?.deformation?.startsWith("available; nodes=2;"), solved?.deformation);
  check(`from blank: tip deflection magnitude equals PL^3/3EI = ${blankTipMm} mm within 1e-9 relative`, withinCriterion(tipMm(solved)), solved?.probe_entered);
  check("from blank: tip uy = +PL^3/3EI, ux and uz zero", signedTip(solved), solved?.components);
  check("from blank: Save Local Project saves in place without a prompt", blank?.save && !blank.save.prompted && blank.save.message?.includes("Saved current project model snapshot"), blank?.save?.message);
}

// The store under the throwaway HOME holds both projects.
const storePath = path.join(home, "Library", "Application Support", IDENTIFIER, "openpipestress-projects.sqlite3");
const stored = {};
const storedRuns = {};
const storedRecords = {};
if (existsSync(storePath)) {
  const { DatabaseSync } = await import("node:sqlite");
  const db = new DatabaseSync(storePath, { readOnly: true });
  for (const row of db.prepare("SELECT project_id, model_json, mechanics_result_json, analysis_run_json FROM local_projects").all()) {
    stored[row.project_id] = JSON.parse(row.model_json);
    storedRuns[row.project_id] = JSON.parse(row.mechanics_result_json);
    storedRecords[row.project_id] = JSON.parse(row.analysis_run_json);
  }
  db.close();
}
// The app's own copy of the store, taken after the stale-base Cancel and before the
// Replaces that follow it (driver.js, checkpoint "stale-cancel").
const staleCancelPath = path.join(root, "report-open-solve-save.json.stale-cancel.store.sqlite3");
const staleCancelRuns = {};
const staleCancelRecords = {};
if (existsSync(staleCancelPath)) {
  const { DatabaseSync } = await import("node:sqlite");
  const db = new DatabaseSync(staleCancelPath, { readOnly: true });
  for (const row of db.prepare("SELECT project_id, mechanics_result_json, analysis_run_json FROM local_projects").all()) {
    staleCancelRuns[row.project_id] = row.mechanics_result_json;
    staleCancelRecords[row.project_id] = row.analysis_run_json;
  }
  db.close();
}
check("project store isolated under the throwaway HOME", existsSync(storePath), storePath);
for (const doc of documents) {
  const envelope = stored[doc.project_id];
  const model = envelope?.model ?? envelope;
  const { schema_version: savedVersion, ...savedRest } = model ?? {};
  const { schema_version: fileVersion, ...fileRest } = doc.document;
  check(`${doc.case}: saved project's model is the opened document (schema_version ${fileVersion} -> ${savedVersion})`,
    model && canonical(savedRest) === canonical(fileRest), doc.project_id);
  doc.saved_model = model;
}
{
  const copyId = promptFor(first, `${promptCase.case}/save-as-new`)?.new_project_id;
  const copyModel = stored[copyId];
  const { schema_version: copyVersion, project: copyProject, ...copyRest } = copyModel ?? {};
  const { schema_version: fileVersion, project: fileProject, ...fileRest } = promptCase.document;
  void copyVersion; void fileVersion;
  check("save as a new project: stored under the new id, the document otherwise unchanged",
    copyModel && canonical(copyRest) === canonical(fileRest) && canonical({ ...copyProject, id: fileProject.id }) === canonical(fileProject), copyId);
  // The session had adopted the first save's normalized document, so the copy is
  // that document renamed: it differs from the stored original in project.id
  // alone, and the proof of its solve carries its own hash.
  const originalModel = stored[promptCase.project_id];
  const copySeen = observation(first, `${promptCase.case}/copy`, promptCase.modes[0]);
  check("save as a new project: the stored copy differs from the stored original in project.id alone",
    copyModel && originalModel && canonical({ ...copyModel, project: { ...copyModel.project, id: originalModel.project.id } }) === canonical(originalModel), copyId);
  check("save as a new project: the solve proof's model hash is the copy's, not the original's",
    copyModel && copySeen?.proof_model_sha256 === modelSha256(copyModel) && modelSha256(copyModel) !== modelSha256(originalModel), copySeen?.proof_model_sha256);
  check("own project saved elsewhere since, Cancel: the other writer's revision (no run) is what the store holds", copyId in staleCancelRuns && JSON.parse(staleCancelRuns[copyId]) === null, staleCancelPath);
  check("own project saved elsewhere since, Replace: the session's run of the copy is what the store holds",
    copyModel && storedRuns[copyId] != null && storedRecords[copyId] != null);
  const keptRun = (runs, records) => [runs, records].every((column) => typeof column[promptCase.project_id] === "string" && JSON.parse(column[promptCase.project_id]) !== null);
  check("Replace refused: the stored original's run is kept unchanged", keptRun(staleCancelRuns, staleCancelRecords)
    && canonical(storedRuns[promptCase.project_id]) === canonical(JSON.parse(staleCancelRuns[promptCase.project_id]))
    && canonical(storedRecords[promptCase.project_id]) === canonical(JSON.parse(staleCancelRecords[promptCase.project_id])));
  check("store holds exactly the expected projects", canonical(Object.keys(stored).sort()) === canonical([...documents.map((doc) => doc.project_id), copyId, ...(blankId ? [blankId] : [])].sort()), Object.keys(stored));
}
// W-4. The stored blank project is the model the GUI authored and solved.
const blankStored = blankId ? (stored[blankId]?.model ?? stored[blankId]) : null;
{
  const ids = (key) => (blankStored?.[key] ?? []).map((item) => item.id);
  check("from blank: stored with all seven unit keys", blankStored && UNIT_KEYS.every((key) => typeof blankStored.project?.units?.[key] === "string"), blankStored?.project?.units);
  check("from blank: stored model holds the authored entities",
    blankStored && [BLANK.anchor, BLANK.tip].every((id) => ids("nodes").includes(id)) && ids("pipe_segments").includes(BLANK.pipe)
      && ids("supports").includes(BLANK.support) && ids("materials").includes(BLANK.material) && ids("load_cases").includes(BLANK.load_case), blankId);
  const force = (blankStored?.load_cases ?? []).find((item) => item.id === BLANK.load_case)?.primitive_loads?.find((item) => item.id === `${BLANK.load_case}-FY`);
  check("from blank: stored tip force is 350 N along global_y at the tip node",
    force?.category === "concentrated_force" && force.target?.node === BLANK.tip && force.direction === "global_y"
      && force.magnitude?.value === BLANK.force_n && force.magnitude?.unit === "N", force && { target: force.target, direction: force.direction, magnitude: force.magnitude });
  const fixed = (blankStored?.supports ?? []).find((item) => item.id === BLANK.support);
  check("from blank: stored support fixes all six DOF at the anchor", fixed?.node === BLANK.anchor
    && ["UX", "UY", "UZ", "RX", "RY", "RZ"].every((dof) => fixed.restraints?.includes(dof)), fixed && { node: fixed.node, restraints: fixed.restraints });
  check("from blank: the stored model is the model that was solved", blankStored && first.blank?.solve?.proof_model_sha256 === modelSha256(blankStored), first.blank?.solve?.proof_model_sha256);
}

const downloads = path.join(home, "Downloads");
const exported = existsSync(downloads) ? readdirSync(downloads).filter((name) => name.endsWith(".json")) : [];
for (const item of first.exports ?? []) {
  if (!item.available) { console.log(`INFO  ${item.case ?? item.label}: result export not offered: ${item.reason}`); continue; }
  const name = item.status.match(/^Saved (.+) \(\d+ bytes\)\.$/)?.[1];
  check(`${item.label}: exported result JSON in Downloads`, name && exported.includes(name), item.status);
  if (!name || !exported.includes(name)) continue;
  // The file is the solved run's: its model ref is the case's project, and its
  // row count is the one the export panel showed for the current result.
  const packet = JSON.parse(readFileSync(path.join(downloads, name), "utf8"));
  const doc = documents.find((entry) => entry.case === item.label);
  const envelope = packet.result_envelope ?? {};
  const rows = envelope.result_sets?.[0]?.values?.length;
  // Every solved row is accounted for as an exported value, review evidence or
  // a disclosure; the export follows the case's last solve.
  const accounted = (envelope.result_sets ?? []).reduce((n, set) => n + set.values.length, 0)
    + (envelope.review_evidence?.length ?? 0) + (envelope.row_disclosures?.length ?? 0);
  const solvedRows = observation(first, item.label, doc?.modes.at(-1))?.proof_rows;
  check(`${item.label}: exported file is bound to the solved model`, envelope.model_ref?.ref_id === doc?.project_id, envelope.model_ref?.ref_id);
  check(`${item.label}: exported rows match the export panel`, rows !== undefined && item.summary?.includes(`rows=${rows};`), `${rows}; ${item.summary}`);
  check(`${item.label}: export accounts for every solved row`, accounted === solvedRows, `${accounted} accounted; ${solvedRows} solved`);
}
// Each case's export is offered and written, or not offered, as `expected.json`
// says: a case that declares no `result_export` (the demo) is expected to offer
// its export, which is written; the milestone declares it not offered, and its
// line must begin with its `panel_text_prefix`.
for (const doc of documents) {
  const item = first.exports?.find((entry) => entry.label === doc.case);
  const want = doc.result_export ?? { offered: true };
  if (want.offered) check(`${doc.case}: result export offered`, item?.available, item?.reason);
  else check(`${doc.case}: result export not offered (${want.panel_text_prefix})`, item && !item.available && item.reason?.startsWith(want.panel_text_prefix), item?.reason);
  const integrity = doc.stored_run_integrity;
  if (!integrity) continue;
  const run = storedRuns[doc.project_id];
  const named = (run?.diagnostics ?? []).filter((item) => item.code === integrity.code);
  check(`${doc.case}: saved run is ${integrity.status}, its rows published (K-D5 §5)`,
    run?.numerical_quality?.status === integrity.status && run.results?.length === observation(first, doc.case, doc.modes.at(-1))?.proof_rows, `${run?.numerical_quality?.status}; ${run?.results?.length} rows`);
  check(`${doc.case}: saved run names the refusal: ${integrity.count} ${integrity.severity} ${integrity.code} with the route's sentence, none blocking`,
    named.length === integrity.count && named.every((item) => item.severity === integrity.severity && item.message?.includes(integrity.sentence))
      && !(run?.diagnostics ?? []).some((item) => item.severity === "blocking" || item.severity === "error"), named.map((item) => item.severity));
}
// File > Save
// Report Package… on the demo's Current pressure-free result. Nothing here is
// pinned: the receipt, the file and the product reader's re-read are compared with
// each other and with the result JSON the same session exported.
{
  const pkg = first.report_package;
  const read = pkg?.read;
  const fileBytes = existsSync(REPORT_PACKAGE_SAVE.path) ? readFileSync(REPORT_PACKAGE_SAVE.path) : null;
  const hex = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const shown = (pattern) => pkg?.status?.match(pattern)?.[1] ?? null;
  check("save report package: offered for the demo's Current pressure-free result, after its own local-private selection (unchecked first)",
    pkg && pkg.unavailable === null && pkg.intent_checked_initially === false && pkg.intent_label === "Include known private values in this local package", pkg && { ...pkg, read: undefined });
  check("save report package: saved (REPORT-PACKAGE-SAVED) to the chosen file", pkg?.status?.startsWith("outcome=saved; code=REPORT-PACKAGE-SAVED; file=") && fileBytes !== null, pkg?.status);
  check("save report package: the file's SHA-256 and length are the receipt's",
    fileBytes && shown(/container_sha256=([0-9a-f]{64})/) === hex(fileBytes) && Number(shown(/bytes=(\d+);/)) === fileBytes.length && read?.file_sha256_hex === hex(fileBytes), shown(/container_sha256=([0-9a-f]{64})/));
  check("save report package: the product reader re-reads an unblocked version 2.0.0 desktop package, its identity the receipt's",
    read && !read.error && read.schema_version === "2.0.0" && read.export_profile_id === "desktop_local_private_report_package_1" && read.export_blocked === false
      && read.package_identity_sha256_hex === shown(/package_identity=([0-9a-f]{64})/), read?.error ?? (read && { schema_version: read.schema_version, export_blocked: read.export_blocked }));
  const inventory = Array.isArray(read?.inventory) ? read.inventory : [];
  const members = Array.isArray(read?.members) ? read.members.filter((member) => member.role !== "package_manifest") : [];
  check("save report package: every member's recomputed SHA-256 and length match the manifest inventory",
    inventory.length > 0 && inventory.length === members.length && inventory.every((entry, index) => members[index]?.role === entry.role && members[index].file_name === entry.file_name
      && members[index].sha256_hex === entry.sha256_hex && members[index].byte_length === entry.byte_length), members.map((member) => member.role));
  const demoExport = (first.exports ?? []).find((item) => item.label === "demo");
  const exportName = demoExport?.status?.match(/^Saved (.+) \(\d+ bytes\)\.$/)?.[1];
  let exportedDocument = null;
  try { exportedDocument = exportName ? JSON.parse(readFileSync(path.join(downloads, exportName), "utf8")) : null; } catch { exportedDocument = null; }
  check("save report package: the result member is the RFC 8785 text of the Export Result JSON document the same session saved",
    exportedDocument && typeof read?.result_member_text === "string" && read.result_member_text === canonical(exportedDocument), exportName);
}
if (documents.some((doc) => (doc.result_export ?? { offered: true }).offered)) check("at least one result export written", exported.length > 0, exported);
else check("no result export written: no case offers one", exported.length === 0, exported);

const second = await launch("reopen", { handoff: HANDOFF_SAVE, ...(blankId ? { blank: { ...BLANK, project_id: blankId } } : {}) });
check("phase reopen completed", second.ok, second.error);
{
  const bundled = promptFor(second, "bundled-demo/save");
  const demoDoc = documents.find((doc) => doc.project_id === expected.bundled_project_id);
  checkPrompt("bundled demo, Save Local Project", bundled, demoDoc?.document.project.name, expected.bundled_project_id);
  check("bundled demo, Cancel: the stored demo is kept", bundled?.message?.startsWith("Not saved: the stored project "), bundled?.message);
}
for (const doc of documents) {
  const hash = doc.saved_model ? modelSha256(doc.saved_model) : null;
  for (const mode of doc.modes) {
    const seen = observation(second, doc.case, mode);
    checkObservation(`${doc.case}/${mode}/reopened`, seen, doc.observations[mode], hash, doc.document.supports.length);
    const before = observation(first, doc.case, mode);
    check(`${doc.case}/${mode}/reopened: same rows and probed value as before save`, seen && before && seen.proof_rows === before.proof_rows && seen.probe_entered === before.probe_entered);
  }
}

// W-4. The blank project, reopened in a fresh process, solves to the same rows and value.
{
  const before = first.blank?.solve;
  const after = second.blank?.solve;
  check("from blank, reopened: solved, its proof bound to the stored model", after?.solve_job_summary?.includes("state=completed") && blankStored && after.proof_model_sha256 === modelSha256(blankStored) && after.solve_proof?.includes("identity=match"), after?.proof_model_sha256 ?? after?.solve_job_summary);
  check("from blank, reopened: same rows, tip value and model hash as before save", after && before && after.proof_rows === before.proof_rows && after.probe_entered === before.probe_entered && after.proof_model_sha256 === before.proof_model_sha256, `${after?.proof_rows}; ${after?.probe_entered}`);
  check("from blank, reopened: tip deflection still equals PL^3/3EI, along +Y only", withinCriterion(tipMm(after)) && signedTip(after), after?.components);
  check("from blank, reopened: the unfiltered results count every solved row", after && after.all_rows_summary === `${after.proof_rows} of ${after.proof_rows} results match filter`, after?.all_rows_summary);
}

// W-4, appended: the authored default (shear deformation included, Timoshenko) survives a save and a reopen.
// Set back to included through Model settings after the reopened checks above, solved, saved in place,
// reopened from the store in the same process and solved again, against the Timoshenko closed form.
{
  const included = second.blank?.included;
  const solvedIncluded = included?.solve;
  const reopenedIncluded = included?.solve_reopened;
  check("from blank, included: Loads › Analysis settings sets shear deformation from not included back to included",
    included?.shear?.before === BLANK_PROFILE_LINE.notIncluded && included.shear.pressed === "Included (Timoshenko)"
      && included.shear.after === BLANK_PROFILE_LINE.included, included?.shear);
  check("from blank, included: native solve completed, its proof bound to the session's project", solvedIncluded?.solve_job_summary?.includes("state=completed") && solvedIncluded.proof_project === blankId && solvedIncluded.solve_proof?.includes("identity=match"), solvedIncluded?.solve_job_summary);
  check(`from blank, included: tip deflection magnitude equals PL^3/3EI + PL/(kappa_E G A) = ${blankTimoshenkoTipMm} mm within 1e-9 relative, along +Y only`, withinTimoshenko(tipMm(solvedIncluded)) && signedTimoshenkoTip(solvedIncluded), solvedIncluded?.components);
  check("from blank, included: Save Local Project saves in place without a prompt", included?.save && !included.save.prompted && included.save.message?.includes("Saved current project model snapshot"), included?.save?.message);
  check("from blank, included, reopened: the stored document still states shear deformation included", included?.reopened_effective === BLANK_PROFILE_LINE.included, included?.reopened_effective);
  check("from blank, included, reopened: solved, with the same rows, tip value and model hash as before the save", reopenedIncluded?.solve_job_summary?.includes("state=completed") && reopenedIncluded.solve_proof?.includes("identity=match") && solvedIncluded
    && reopenedIncluded.proof_rows === solvedIncluded.proof_rows && reopenedIncluded.probe_entered === solvedIncluded.probe_entered && reopenedIncluded.proof_model_sha256 === solvedIncluded.proof_model_sha256, `${reopenedIncluded?.proof_rows}; ${reopenedIncluded?.probe_entered}`);
  check(`from blank, included, reopened: tip deflection equals PL^3/3EI + PL/(kappa_E G A) = ${blankTimoshenkoTipMm} mm within 1e-9 relative, along +Y only`, withinTimoshenko(tipMm(reopenedIncluded)) && signedTimoshenkoTip(reopenedIncluded), reopenedIncluded?.components);
}

// File > Save Handoff… on
// the stored demo, twice. Nothing here is pinned: the bytes and hashes are
// computed from the stored demo model and from the saved package itself.
{
  const handoff = second.handoff;
  const firstSave = handoff?.first;
  const replaced = handoff?.second;
  const demoDoc = documents.find((doc) => doc.project_id === expected.bundled_project_id);
  const demoModel = demoDoc?.saved_model ?? null;
  const reported = (shown) => shown?.match(/^Saved handoff package (\S+) \(model hash (sha256:[0-9a-f]{64}); export hash (sha256:[0-9a-f]{64}); basis state (\S+)\)\./);
  const sha = (bytes) => `sha256:${createHash("sha256").update(bytes).digest("hex")}`;
  const packageDir = HANDOFF_SAVE.path;
  const listing = (dir) => (existsSync(dir) ? readdirSync(dir).sort() : null);
  check("save handoff: the dialog asks for the explicit intent and confirms the new basis state before the chooser",
    firstSave && !firstSave.intent_checked_initially && firstSave.confirm_disabled_before_intent && firstSave.cancel_focused
      && firstSave.new_state && firstSave.confirm_disabled_before_state_confirmed && /^Handoff \d{4}-\d{2}-\d{2}$/.test(firstSave.state_name ?? "")
      && firstSave.intent_label === "Save my handoff package, including private project data, to a folder I choose", firstSave && { ...firstSave, message: undefined, verified: undefined });
  const shown = reported(firstSave?.message);
  check("save handoff: saved with a new handoff-basis model state", shown && firstSave.message.includes(`Saved model state "${firstSave.state_name}" (${shown[4]}) as the handoff basis`), firstSave?.message);
  check("save handoff: the package folder holds exactly handoff_package.json and model/model.json",
    canonical(listing(packageDir)) === canonical(["handoff_package.json", "model"]) && canonical(listing(path.join(packageDir, "model"))) === canonical(["model.json"]), listing(packageDir));
  check("save handoff: the folder beside it holds only the package (no staging folder, the replaced package removed)",
    canonical(listing(savedHandoffs)) === canonical([path.basename(packageDir)]), listing(savedHandoffs));
  const modelBytes = existsSync(path.join(packageDir, "model", "model.json")) ? readFileSync(path.join(packageDir, "model", "model.json")) : null;
  const manifestBytes = existsSync(path.join(packageDir, "handoff_package.json")) ? readFileSync(path.join(packageDir, "handoff_package.json")) : null;
  const finalShown = reported(replaced?.message);
  check("save handoff: model/model.json is the stored demo's RFC 8785 text, its SHA-256 the model hash the status line and the verifier report",
    modelBytes && demoModel && modelBytes.toString("utf8") === canonical(demoModel) && sha(modelBytes) === modelSha256(demoModel)
      && finalShown?.[2] === sha(modelBytes) && replaced?.verified?.model_hash === sha(modelBytes), finalShown?.[2] ?? replaced?.message);
  let manifest = null;
  try { manifest = manifestBytes ? JSON.parse(manifestBytes.toString("utf8")) : null; } catch { manifest = null; }
  const inner = manifest?.handoff_package_manifest;
  const { checksums: _checksums, ...unsealed } = inner ?? {};
  void _checksums;
  const exportHash = inner ? `sha256:${createHash("sha256").update(canonical(unsealed), "utf8").digest("hex")}` : null;
  check("save handoff: handoff_package.json is its own RFC 8785 text, and its recomputed export hash is the verifier's and the status line's",
    manifest && manifestBytes.toString("utf8") === canonical(manifest) && exportHash === replaced?.verified?.export_hash && exportHash === finalShown?.[3], exportHash);
  check("save handoff: the manifest binds model/model.json by its SHA-256 and claims nothing embedded",
    inner && inner.checksums?.[0]?.value === sha(modelBytes ?? Buffer.alloc(0)).slice(7) && inner.model_hash?.value === inner.checksums[0].value
      && inner.privacy?.private_payload_embedded === false && inner.professional_boundary?.human_review_required === true, inner?.checksums);
  check("save handoff: the manifest's basis is the new handoff_basis state the status line names",
    inner && shown && inner.model_state_refs?.[0]?.model_state_ref?.ref === shown[4] && inner.model_state_refs[0].state_kind === "handoff_basis"
      && inner.model_basis?.basis_state_ref?.ref === shown[4], inner?.model_state_refs?.[0]?.model_state_ref);
  check("save handoff: the product's verifier verified both saves", firstSave?.verified?.model_hash && !firstSave.verified.error && replaced?.verified?.export_hash && !replaced.verified.error,
    { first: firstSave?.verified, second: replaced?.verified });
  check("save handoff again: the dialog names the saved basis state, the same package is replaced, the state reused",
    replaced && !replaced.new_state && replaced.basis?.includes(`(${shown?.[4]})`) && finalShown?.[4] === shown?.[4]
      && finalShown?.[1] === path.basename(packageDir) && replaced.verified?.export_hash !== firstSave?.verified?.export_hash, replaced && { basis: replaced.basis, message: replaced.message });
  let storedState = null;
  if (existsSync(storePath) && shown) {
    const { DatabaseSync } = await import("node:sqlite");
    const db = new DatabaseSync(storePath, { readOnly: true });
    storedState = db.prepare("SELECT state_kind, model_hash FROM model_states WHERE project_id = ? AND state_id = ?").get(expected.bundled_project_id, shown[4]) ?? null;
    db.close();
  }
  check("save handoff: the basis state is in the local store as handoff_basis with the package's model hash",
    storedState?.state_kind === "handoff_basis" && storedState.model_hash === sha(modelBytes ?? Buffer.alloc(0)), storedState);
}

// The tripwire's after-last observation: the last phase's census found no
// process of the run (otherwise the run has already ended, unresolved).
{
  const changes = tripwireChanges(state.watchedBefore, statWatched(WATCHED));
  state.tripwireDone = true;
  for (const line of changes) console.error(`native smoke: ${line}`);
  check(`the real user's Library, after the last launch: none of the ${WATCHED.length} product-named paths appeared, disappeared or changed`, changes.length === 0, changes.length === 0 ? undefined : changes);
}

const failed = checks.filter((item) => !item.ok);
writeFileSync(path.join(root, "summary.json"), JSON.stringify({ checks, launches, first, second }, null, 2));
console.log(`\nnative smoke: ${checks.length - failed.length}/${checks.length} checks passed`);
state.passed = failed.length === 0;
// The last launch has ended: release the lock (kept if a process of it may
// still run); the private copy is removed as the process exits.
buildLock.release();
await exitAfterSignals(failed.length === 0 ? 0 : 1);

// Close the run, on every exit the runner can catch: the census when a launch
// has not been censused, the tripwire through `closeRun`, then either retention
// (unresolved termination) or the files kept out of the home and the removals.
function closeOnExit(code) {
  if (state.closed) return;
  state.closed = true;
  const say = (line) => {
    try { writeSync(2, `${line}\n`); } catch { /* nothing more to do */ }
  };
  try {
    const executable = launchCopy.executable;
    const termination = state.launched && state.termination === null ? awaitNoProcessesSync(executable, { boundMs: TERMINATION_BOUND_MS }) : (state.launched ? state.termination : null);
    const tripwire = state.watchedBefore === null ? null : { before: state.watchedBefore, after: state.tripwireDone ? null : statWatched(WATCHED), done: state.tripwireDone };
    const closed = closeRun({ exitCode: code ?? process.exitCode ?? 0, termination, lockKept: buildLock.kept(), tripwire });
    for (const line of closed.lines) say(`native smoke: ${line}`);
    process.exitCode = closed.exitCode;
    if (closed.retain) {
      retain(termination?.reason ?? "the worktree build lock was kept");
      return;
    }
    const keep = args.has("--keep");
    const passed = state.passed && closed.exitCode === 0;
    if (!passed || keep) {
      if (state.root !== null && home !== undefined) {
        const copied = keepOutOfHome(home, state.root, keptRelativePaths(IDENTIFIER));
        say(`native smoke: evidence kept in ${state.root}${copied.length > 0 ? ` (copied out of the home: ${copied.join(", ")})` : ""}`);
      }
    } else if (state.root !== null) rmSync(state.root, { recursive: true, force: true });
    if (home !== undefined) {
      if (keep) say(`native smoke: home kept at ${home}`);
      else rmSync(home, { recursive: true, force: true });
    }
    launchCopy.remove();
    rmSync(RUN_MARKER, { force: true });
  } catch (error) {
    if ((process.exitCode ?? 0) === 0) process.exitCode = 1;
    say(`native smoke: closing the run failed: ${error.message}`);
    retain(`closing the run failed: ${error.message}`);
  }
  // Unresolved: nothing is removed. The marker records why; the worktree lock,
  // released by its own exit handler when no tracked group remained, is taken
  // again under a purpose naming the marker.
  function retain(reason) {
    try {
      writeRunMarker(RUN_MARKER, { pid: process.pid, started: processStartTime(process.pid), home, executable: launchCopy.executable, evidence_root: state.root, reason, retained: new Date().toISOString() });
    } catch (error) {
      say(`native smoke: the run marker ${RUN_MARKER} could not be written: ${error.message}`);
    }
    if (!buildLock.kept()) {
      try {
        acquireBuildLock({ purpose: `native smoke: unresolved termination, see ${RUN_MARKER}` });
        say("native smoke: the worktree build lock is retained for the unresolved run");
      } catch (error) {
        say(`native smoke: the worktree build lock could not be retained: ${error.message.split("\n")[0]}`);
      }
    }
    say(`native smoke: cleanup NOT completed; retained: home ${home ?? "(not created)"}, private app copy ${launchCopy.executable}, run marker ${RUN_MARKER}`);
  }
}
