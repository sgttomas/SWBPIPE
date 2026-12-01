// @vitest-environment node
// The recorder of the native replay corpus (`nativeReplayStore.ts`). Without NATIVE_REPLAY_RECORD a
// recorded request is answered from its reply and nothing is written; an unrecorded one throws. With
// it every request asked is written once, with a reply or without, and the bytes for a key are the
// committed entry's and the same whichever path wrote them. Committed requests are only read; the
// recordings go to throwaway temporary directories. The merge (`scripts/native-replay-merge.mjs`)
// is run from a copy in a throwaway tree, where the requests file it writes is the tree's own.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, afterEach, describe, expect, it, vi } from "vitest";

const fsState = vi.hoisted(() => ({ hideOutcomes: false, writes: [] as string[] }));
vi.mock("node:fs", async (importOriginal) => {
  const actual = await importOriginal<typeof import("node:fs")>();
  const writing = <K extends "writeFileSync" | "renameSync" | "mkdirSync" | "appendFileSync" | "copyFileSync" | "rmSync" | "unlinkSync">(name: K) =>
    ((...args: unknown[]) => {
      fsState.writes.push(`${name} ${String(args[0])}`);
      return (actual[name] as (...a: unknown[]) => unknown)(...args);
    }) as (typeof actual)[K];
  return {
    ...actual,
    // The store's replies read as absent, so that the same request takes the unrecorded path.
    readFileSync: ((path: unknown, ...rest: unknown[]) => {
      if (fsState.hideOutcomes && String(path).endsWith("native_replay_outcomes.json")) throw new Error("hidden for the test");
      return (actual.readFileSync as (...a: unknown[]) => unknown)(path, ...rest);
    }) as typeof actual.readFileSync,
    writeFileSync: writing("writeFileSync"),
    renameSync: writing("renameSync"),
    mkdirSync: writing("mkdirSync"),
    appendFileSync: writing("appendFileSync"),
    copyFileSync: writing("copyFileSync"),
    rmSync: writing("rmSync"),
    unlinkSync: writing("unlinkSync"),
  };
});

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const ROOT = resolve(__dirname, "../../../..");
const CORPUS = resolve(__dirname, "../test-support/native-replay");
const requests = JSON.parse(readFileSync(join(CORPUS, "native_replay_requests.json"), "utf8")) as { sources: Record<string, string>; requests: Json[] };
const replies = new Map<string, Json>((JSON.parse(readFileSync(join(CORPUS, "native_replay_outcomes.json"), "utf8")).outcomes as Json[]).map((item) => [item.key, item.reply]));
const sha256 = (text: string) => createHash("sha256").update(text, "utf8").digest("hex");
const sourceOf = (entry: Json): string => (entry.source_path ? readFileSync(resolve(ROOT, entry.source_path), "utf8") : requests.sources[entry.source_sha256]);

/** One committed request of each kind, with a reply that is not a refusal: a held source that is a
 * fixture file, the same under a recorded table, and a kept source text (each the smallest). */
const answered = requests.requests.filter((entry) => replies.get(entry.key)?.ok === true);
const smallest = (pick: (entry: Json) => boolean) => answered.filter(pick).sort((a, b) => sourceOf(a).length - sourceOf(b).length)[0];
const CASES: { name: string; entry: Json }[] = [
  { name: "a fixture source", entry: smallest((entry) => !!entry.source_path && !entry.recorded_table) },
  { name: "a fixture source under a recorded table", entry: smallest((entry) => !!entry.source_path && !!entry.recorded_table) },
  { name: "a kept source text", entry: smallest((entry) => !entry.source_path) },
];

const JOB = "job-replay-store-test";
const withJob = (value: unknown): unknown =>
  value === "$JOB" ? JOB : Array.isArray(value) ? value.map(withJob) : value && typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, withJob(v)])) : value;
/** The bytes the recorder writes for a committed entry: the entry as the merge keeps it, with the
 * kept source text the merge moved into `sources` put back last. */
const fileBytes = (entry: Json) => JSON.stringify(entry.source_path ? entry : { ...entry, source_text: requests.sources[entry.source_sha256] });

const directories: string[] = [];
const scratch = () => {
  const dir = mkdtempSync(join(tmpdir(), "native-replay-store-test-"));
  directories.push(dir);
  return dir;
};
async function freshStore(record: string | null, hideOutcomes = false) {
  if (record) process.env.NATIVE_REPLAY_RECORD = record;
  else delete process.env.NATIVE_REPLAY_RECORD;
  fsState.hideOutcomes = hideOutcomes;
  vi.resetModules();
  return import("./nativeReplayStore");
}
const ask = (store: typeof import("./nativeReplayStore"), entry: Json, extra: Record<string, unknown> = {}) =>
  store.nativeReplayReply(entry.command, { ...(withJob(entry.args) as Record<string, unknown>), ...extra }, JOB, sourceOf(entry), entry.recorded_table ?? null);
const caught = (run: () => unknown): Error => {
  try {
    run();
  } catch (error) {
    return error as Error;
  }
  throw new Error("expected the request to throw");
};

const saved = process.env.NATIVE_REPLAY_RECORD;
afterEach(() => {
  fsState.hideOutcomes = false;
  fsState.writes = [];
});
afterAll(() => {
  if (saved === undefined) delete process.env.NATIVE_REPLAY_RECORD;
  else process.env.NATIVE_REPLAY_RECORD = saved;
  for (const dir of directories) rmSync(dir, { recursive: true, force: true });
});

describe("the native replay recorder", () => {
  it("found a committed request of each kind", () => {
    for (const { name, entry } of CASES) expect(entry, name).toBeTruthy();
  });

  it.each(CASES)("without the variable: $name is answered and nothing is written; an unrecorded request throws", async ({ entry }) => {
    const store = await freshStore(null);
    fsState.writes = [];
    const reply = ask(store, entry);
    expect(reply).toBeDefined();
    const unrecorded = caught(() => ask(store, entry, { unrecorded_for_the_test: true }));
    expect(unrecorded).toBeInstanceOf(store.NativeReplayUnrecorded);
    expect(unrecorded.message).toMatch(new RegExp(`^NATIVE_REPLAY_REQUEST_UNRECORDED: ${entry.command} [0-9a-f]{16}… has no reply`));
    expect(fsState.writes).toEqual([]);
  });

  it.each(CASES)("with the variable: $name is answered and written as the unrecorded path writes it, once", async ({ entry }) => {
    const unset = ask(await freshStore(null), entry);

    // With its reply: answered as without the variable, and its file written.
    const answeredDir = scratch();
    const store = await freshStore(answeredDir);
    fsState.writes = [];
    expect(ask(store, entry)).toEqual(unset);
    const file = join(answeredDir, `${entry.key}.json`);
    const bytes = readFileSync(file, "utf8");
    expect(bytes).toBe(fileBytes(entry)); // the committed entry, byte for byte
    expect(readdirSync(answeredDir)).toEqual([`${entry.key}.json`]); // no temporary file is left

    // Asked again, by this worker and by another: the same bytes, written once.
    const writesAfterFirst = [...fsState.writes];
    expect(writesAfterFirst.filter((w) => w.startsWith("renameSync"))).toHaveLength(1);
    expect(ask(store, entry)).toEqual(unset);
    expect(ask(await freshStore(answeredDir), entry)).toEqual(unset);
    expect(fsState.writes).toEqual(writesAfterFirst);
    expect(readFileSync(file, "utf8")).toBe(bytes);

    // The same request without its reply: the unrecorded path writes the same key and bytes, and throws.
    const unrecordedDir = scratch();
    const bare = await freshStore(unrecordedDir, true);
    const error = caught(() => ask(bare, entry));
    expect(error).toBeInstanceOf(bare.NativeReplayUnrecorded);
    expect(error.message).toContain(`${entry.key.slice(0, 16)}…`);
    expect(readdirSync(unrecordedDir)).toEqual([`${entry.key}.json`]);
    expect(readFileSync(join(unrecordedDir, `${entry.key}.json`), "utf8")).toBe(bytes);
  });

  it.each(CASES)("with the variable: an unrecorded request near $name is written and throws as before", async ({ entry }) => {
    const dir = scratch();
    const store = await freshStore(dir);
    const extra = { unrecorded_for_the_test: true };
    const args = { ...(entry.args as Record<string, unknown>), ...extra };
    const table = entry.recorded_table ?? null;
    const key = sha256(`${entry.source_sha256}\u0000${entry.command}\u0000${JSON.stringify(args)}${table ? `\u0000${JSON.stringify(table)}` : ""}`);
    expect(replies.has(key)).toBe(false);
    const error = caught(() => ask(store, entry, extra));
    expect(error).toBeInstanceOf(store.NativeReplayUnrecorded);
    expect(error.message).toBe(`NATIVE_REPLAY_REQUEST_UNRECORDED: ${entry.command} ${key.slice(0, 16)}… has no reply from the actual command; record it (NATIVE_REPLAY_RECORD=<dir>), merge it and run native_replay_tests with NATIVE_REPLAY_OUTCOMES_WRITE=1.`);
    expect(readdirSync(dir)).toEqual([`${key}.json`]);
    const bytes = readFileSync(join(dir, `${key}.json`), "utf8");
    expect(bytes).toBe(fileBytes({ ...entry, key, args }));
    caught(() => ask(store, entry, extra));
    expect(readFileSync(join(dir, `${key}.json`), "utf8")).toBe(bytes);
    expect(existsSync(join(dir, `${entry.key}.json`))).toBe(false); // only what was asked
  });

  it.each(CASES)("with the variable: a temporary file a stopped worker left does not stop $name being written", async ({ entry }) => {
    const dir = scratch();
    const leftover = join(dir, `${entry.key}.json.stopped-worker.tmp`);
    writeFileSync(leftover, fileBytes(entry).slice(0, 40)); // a write cut off part way
    const store = await freshStore(dir);
    ask(store, entry);
    expect(readFileSync(join(dir, `${entry.key}.json`), "utf8")).toBe(fileBytes(entry));
    expect(readdirSync(dir).sort()).toEqual([`${entry.key}.json`, `${entry.key}.json.stopped-worker.tmp`].sort());
  });
});

describe("the merge of a recording", () => {
  const [a, b, c] = CASES.map(({ entry }) => entry);
  const sorted = (...entries: Json[]) => entries.map((entry) => entry.key).sort();
  /** A tree shaped as the script expects, whose requests file holds `held`, and a directory that
   * recorded `recorded`. */
  function tree(held: Json[], recorded: Json[]) {
    const root = scratch();
    for (const dir of ["scripts", "src/test-support/native-replay", "recorded"]) mkdirSync(join(root, dir), { recursive: true });
    const script = join(root, "scripts/native-replay-merge.mjs");
    copyFileSync(resolve(__dirname, "../../scripts/native-replay-merge.mjs"), script);
    const target = join(root, "src/test-support/native-replay/native_replay_requests.json");
    const kept = Object.fromEntries(held.filter((entry) => !entry.source_path).map((entry) => [entry.source_sha256, requests.sources[entry.source_sha256]]));
    writeFileSync(target, JSON.stringify({ sources: kept, requests: held }));
    for (const entry of recorded) writeFileSync(join(root, "recorded", `${entry.key}.json`), fileBytes(entry));
    const read = () => JSON.parse(readFileSync(target, "utf8")) as { sources: Record<string, string>; requests: Json[] };
    return {
      target,
      run: (...flags: string[]) => spawnSync(process.execPath, [script, join(root, "recorded"), ...flags], { encoding: "utf8" }),
      keys: () => read().requests.map((entry) => entry.key),
      sources: () => Object.keys(read().sources),
    };
  }

  it("has three different requests to merge", () => {
    expect(new Set(sorted(a, b, c)).size).toBe(3);
    expect(c.source_path).toBeUndefined();
  });

  it("with --replace refuses a directory that holds a key the file lacks, and writes nothing", () => {
    const { target, run } = tree([a, b], [a, c]);
    const before = readFileSync(target, "utf8");
    const done = run("--replace");
    expect(done.status).toBe(1);
    expect(done.stdout).toBe("1 recorded keys the file lacks, 1 keys of the file not recorded\n");
    expect(done.stderr).toMatch(/^REFUSED, nothing written: .* holds 1 keys that native_replay_requests\.json lacks/);
    expect(done.stderr).toContain("Merge it without --replace, write the replies");
    expect(readFileSync(target, "utf8")).toBe(before);
  });

  it("with --replace refuses a directory that holds no request at all, and writes nothing", () => {
    const { target, run } = tree([a, b], []);
    const before = readFileSync(target, "utf8");
    const done = run("--replace");
    expect(done.status).toBe(1);
    expect(done.stdout).toBe("0 recorded keys the file lacks, 2 keys of the file not recorded\n");
    expect(done.stderr).toMatch(/^REFUSED, nothing written: .* holds no recorded request, so --replace would remove every request/);
    expect(done.stderr).toContain("Nothing was removed.");
    expect(readFileSync(target, "utf8")).toBe(before);
  });

  it("without --replace adds what the directory holds and removes nothing", () => {
    const { run, keys, sources } = tree([a, b], [a, c]);
    const done = run();
    expect(done.status).toBe(0);
    expect(done.stdout).toBe("1 recorded keys the file lacks, 1 keys of the file not recorded\n3 requests, 1 kept sources\n");
    expect(keys()).toEqual(sorted(a, b, c));
    expect(sources()).toEqual([c.source_sha256]);
  });

  it("with --replace and no key the file lacks removes what the directory lacks and prints each", () => {
    const { run, keys, sources } = tree([a, b, c], [a, c]);
    const done = run("--replace");
    expect(done.status).toBe(0);
    expect(done.stdout).toBe(
      `0 recorded keys the file lacks, 1 keys of the file not recorded\n2 requests, 1 kept sources\nremoved ${b.key} ${b.command} ${b.source_path} table ${b.recorded_table.sha256}\n1 requests removed\n`
    );
    expect(done.stderr).toBe("");
    expect(keys()).toEqual(sorted(a, c));
    expect(sources()).toEqual([c.source_sha256]);
  });
});
