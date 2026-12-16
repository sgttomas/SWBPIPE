import { createHash } from "node:crypto";
import { lstatSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function validateChoice(step, saved) {
  const choice = step.choose;
  const keys = Object.keys(choice ?? {});
  const kind = keys[0], name = choice?.[kind];
  if (!step.click || step.call || step.solve || keys.length !== 1 ||
      !["fixture", "save", "reopen"].includes(kind) || typeof name !== "string" ||
      !/^[A-Za-z0-9][A-Za-z0-9 _-]*\.json$/.test(name)) {
    throw Error("A file choice needs a click and one model file name");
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
  if (!stat.isFile() || stat.nlink !== 1 || realpathSync(path) !== path) {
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
  for (const step of steps) {
    if (!Object.hasOwn(step, "choose")) continue;
    validateChoice(step, saved);
    const [[kind, name]] = Object.entries(step.choose);
    const path = join(folder, name);
    if (realpathSync(folder) !== folder) throw Error("Invalid test downloads folder");
    if (kind === "fixture") {
      const data = regular(join(fixtures, name));
      writeFileSync(path, data, {flag:"wx"});
      known.set(name, digest(data));
    } else if (kind === "save" && lstatSync(path, {throwIfNoEntry:false})) {
      throw Error("A save must start with an absent destination");
    }
    actions.set(step.id, {kind, name, path});
  }
  return {
    action(id) { return actions.get(id); },
    receipt(id, observed) {
      const action = actions.get(id);
      if (!action) return undefined;
      const {kind, name, path} = action;
      const sha256 = digest(regular(path));
      if (kind === "save") known.set(name, sha256);
      if (known.get(name) !== sha256) throw Error("The selected model changed between steps");
      return {...observed, sha256};
    },
  };
}
