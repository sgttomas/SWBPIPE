import { strict as assert } from "node:assert";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { createWriteStream, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { pipeline } from "node:stream/promises";
import { pathToFileURL } from "node:url";
import { createGzip } from "node:zlib";

export const revision = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1";
export const digest = text => createHash("sha256").update(text).digest("hex");

export function bits(value) {
  assert(Number.isFinite(value));
  const bytes = Buffer.allocUnsafe(8);
  bytes.writeDoubleBE(value);
  return bytes.toString("hex");
}

export function source(root) {
  const cwd = realpathSync(root);
  const git = (...args) => execFileSync("git", ["--no-replace-objects", ...args], { cwd, encoding: "utf8" });
  assert.equal(git("rev-parse", "HEAD").trim(), revision);
  assert.equal(git("status", "--porcelain", "--untracked-files=no"), "");
  const paths = git("ls-tree", "-r", "-z", "--name-only", revision, "--",
    "validation/references/", "validation/benchmarks/", "validation/hand_calcs/",
    "validation/witness/", "fixtures/reference_system/", "examples/models/invented/")
    .split("\0").filter(file => file.endsWith(".json"));
  const read = file => readFileSync(join(cwd, file), "utf8");
  return { cwd, read, paths };
}

export async function engine(tree) {
  const root = join(tree.cwd, "apps/desktop/public/wasm-engine");
  const name = join(root, "open_pipe_stress_operation_applier");
  const stamp = JSON.parse(readFileSync(join(root, "source-stamp.json")));
  assert.equal(stamp.engine, "wasm-engine");
  assert.equal(stamp.crate, "core/model_operations/operation_applier");
  const module = new WebAssembly.Module(readFileSync(name + "_bg.wasm"));
  const api = await import(pathToFileURL(name + ".js"));
  const exports = api.initSync({ module });
  for (const name of ["display_number_text", "canonical_json_checked_v1", "reader_row_semantics_each_json"]) {
    assert.equal(typeof exports[name], "function");
  }
  return api;
}

export class Records {
  constructor(folder, name) {
    this.output = createGzip({ level: 6 });
    this.written = pipeline(this.output, createWriteStream(join(folder, name + ".jsonl.gz"), { flags: "wx" }));
  }

  async add(record) {
    if (!this.output.write(JSON.stringify(record) + "\n")) await once(this.output, "drain");
  }

  async close() {
    this.output.end();
    await this.written;
  }
}

export function* walk(value, pointer = "") {
  yield [pointer, value];
  if (value && typeof value === "object") {
    for (const key of Object.keys(value)) {
      const escaped = key.replaceAll("~", "~0").replaceAll("/", "~1");
      yield* walk(value[key], pointer + "/" + escaped);
    }
  }
}
