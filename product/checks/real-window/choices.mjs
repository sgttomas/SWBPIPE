import { createHash } from "node:crypto";
import { lstatSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { refusedPlanPaths } from "./launch-env.mjs";

export function validateChoice(step, saved) {
  const choice = step.choose;
  const keys = Object.keys(choice ?? {});
  const kind = keys[0], name = choice?.[kind];
  const csv = kind === "csv";
  if (typeof step.click !== "string" || !step.click.trim() || keys.length !== 1 ||
      ["call", "solve", "enter", "select", "scroll"].some(key => Object.hasOwn(step, key)) ||
      !["fixture", "save", "reopen", "csv"].includes(kind) || typeof name !== "string" ||
      !/^[A-Za-z0-9][A-Za-z0-9 _-]*\.(json|csv)$/.test(name) || name.endsWith(".csv") !== csv ||
      (csv && (step.click !== "Save CSV" || step.read !== "CSV save"))) {
    throw Error("A file choice needs a click and one matching file name");
  }
  const key = name.toLowerCase();
  if (kind === "reopen") {
    if (saved.get(key) !== name) throw Error("Reopen requires a preceding save in the same scenario");
  } else {
    if (saved.has(key)) throw Error("Each fixture and save needs its own name");
    saved.set(key, kind === "save" ? name : null);
  }
}

function regular(path) {
  const stat = lstatSync(path);
  // Why: A case-insensitive volume can resolve a misspelled name to the intended file.
  if (!stat.isFile() || stat.nlink !== 1 || realpathSync(path) !== path ||
      !readdirSync(dirname(path)).includes(basename(path))) {
    throw Error("Expected an ordinary model file inside the test directory");
  }
  const bytes = readFileSync(path);
  if (!bytes.length) throw Error("Empty model file");
  return bytes;
}

const digest = data => createHash("sha256").update(data).digest("hex");

/** A scenario owns its home across restarts. No input can name a host path. */
export function choices(home, fixtures, steps) {
  const folder = join(home, "Downloads");
  const known = new Map();
  const actions = new Map();
  const saved = new Map();
  function checkFolder() {
    if (realpathSync(folder) !== folder || !readdirSync(home).includes("Downloads")) {
      throw Error("Invalid test downloads folder");
    }
  }
  function checkDestination(path) {
    if (lstatSync(path, {throwIfNoEntry:false})) throw Error("A save must start with an absent destination");
  }
  function checkContents(name, path) {
    const sha256 = digest(regular(path));
    if (known.get(name) !== sha256) throw Error("The selected model changed between steps");
    return sha256;
  }
  for (const step of steps) {
    if (!Object.hasOwn(step, "choose")) continue;
    validateChoice(step, saved);
    const [[kind, name]] = Object.entries(step.choose);
    const path = join(folder, name);
    checkFolder();
    if (kind === "fixture") {
      const data = regular(join(fixtures, name));
      writeFileSync(path, data, {flag:"wx"});
      known.set(name, digest(data));
    } else if (kind === "save" || kind === "csv") checkDestination(path);
    actions.set(step.id, {kind, name, path});
  }
  return {
    action(id) {
      const action = actions.get(id);
      if (!action) return undefined;
      checkFolder();
      const {name, path} = action;
      const refused = refusedPlanPaths({path}, home);
      if (refused.length) throw Error(refused.join("; "));
      // Why: A same-launch reopen follows a save that has yet to run.
      if (known.has(name)) checkContents(name, path);
      else checkDestination(path);
      return action;
    },
    receipt(id, observed) {
      const action = actions.get(id);
      if (!action) return undefined;
      const {kind, name, path} = action;
      checkFolder();
      if (kind === "csv") {
        const data = regular(path);
        return {...observed, sha256:digest(data), csv:data.toString("base64")};
      }
      const sha256 = kind === "save" ? digest(regular(path)) : checkContents(name, path);
      if (kind === "save") known.set(name, sha256);
      return {...observed, sha256};
    },
  };
}
