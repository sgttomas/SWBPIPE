// C1 slice 4: folds the requests recorded by `src/test/nativeReplayStore.ts`
// (NATIVE_REPLAY_RECORD=<dir>) into `src/test-support/native-replay/native_replay_requests.json`,
// one entry per key, sorted; a held source that is no committed fixture file is kept once, in
// `sources` by its digest. `src-tauri/src/native_replay_tests.rs` then answers each with its
// actual command (NATIVE_REPLAY_OUTCOMES_WRITE=1 writes the replies).
// Usage: node scripts/native-replay-merge.mjs <recorded-dir> [--replace]
// It first prints how many recorded keys the file lacks and how many keys of the file were not
// recorded. With --replace the file holds only what the directory holds, and each request it
// removes is printed (key, command, source) with their count: a key printed is one the recording
// did not send. A directory that holds a key the file lacks is the recording of a pass that met a
// request with no recorded reply, which leaves the requests after it in their chains unasked: with
// --replace it is refused, nothing is written and the exit status is 1. So is a directory that
// holds no request at all (a mistyped path), which --replace would answer by removing every
// request. The refusals are not the whole safeguard: a directory with no new key can still lack
// requests the tests send, and accounting for each one before --replace
// (`src/test/nativeReplayStore.ts`, step 3) is a person's.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const [dir, mode] = process.argv.slice(2);
if (!dir) throw new Error("usage: node scripts/native-replay-merge.mjs <recorded-dir> [--replace]");
const target = resolve(import.meta.dirname, "../src/test-support/native-replay/native_replay_requests.json");
const entries = new Map();
const sources = new Map();
let held = [];
try {
  const document = JSON.parse(readFileSync(target, "utf8"));
  held = Array.isArray(document.requests) ? document.requests : [];
  if (mode !== "--replace") {
    for (const [sha, text] of Object.entries(document.sources ?? {})) sources.set(sha, text);
    for (const item of held) entries.set(item.key, item);
  }
} catch { /* new file */ }
const heldKeys = new Set(held.map((item) => item.key));
const recorded = new Set();
for (const name of readdirSync(dir).filter((file) => file.endsWith(".json"))) {
  const { source_text: text, ...item } = JSON.parse(readFileSync(resolve(dir, name), "utf8"));
  if (text !== undefined) sources.set(item.source_sha256, text);
  entries.set(item.key, item);
  recorded.add(item.key);
}
const lacked = [...recorded].filter((key) => !heldKeys.has(key)).length;
const unrecorded = held.filter((item) => !recorded.has(item.key));
console.log(`${lacked} recorded keys the file lacks, ${unrecorded.length} keys of the file not recorded`);
if (mode === "--replace" && lacked > 0) {
  console.error(`REFUSED, nothing written: ${dir} holds ${lacked} keys that native_replay_requests.json lacks, so its pass met requests with no recorded reply and the requests after them in their chains were never asked. --replace would delete them. Merge it without --replace, write the replies (NATIVE_REPLAY_OUTCOMES_WRITE=1, native_replay_tests) and record again into a new empty directory (src/test/nativeReplayStore.ts, step 2).`);
  process.exit(1);
}
if (mode === "--replace" && recorded.size === 0) {
  console.error(`REFUSED, nothing written: ${dir} holds no recorded request, so --replace would remove every request of native_replay_requests.json. Nothing was removed. Give the directory the recording wrote to (NATIVE_REPLAY_RECORD).`);
  process.exit(1);
}
const removed = mode === "--replace" ? unrecorded : [];
const requests = [...entries.values()].sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
const named = new Set(requests.filter((item) => !item.source_path).map((item) => item.source_sha256));
const kept = Object.fromEntries([...sources].filter(([sha]) => named.has(sha)).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
for (const sha of named) if (!(sha in kept)) throw new Error(`a request names source ${sha} without a path or a kept text`);
writeFileSync(target, `${JSON.stringify({ document_kind: "swbpipe.desktop.native_replay_requests", note: "Recorded from the webview's tests (src/test/nativeReplayStore.ts); answered by src-tauri/src/native_replay_tests.rs.", sources: kept, requests }, null, 1)}\n`);
console.log(`${requests.length} requests, ${Object.keys(kept).length} kept sources`);
if (mode === "--replace") {
  for (const item of removed) console.log(`removed ${item.key} ${item.command} ${item.source_path ?? `kept text ${item.source_sha256}`}${item.recorded_table ? ` table ${item.recorded_table.sha256}` : ""}`);
  console.log(`${removed.length} requests removed`);
}
