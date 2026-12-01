// C1 slice 4: folds the requests recorded by `src/test/nativeReplayStore.ts`
// (NATIVE_REPLAY_RECORD=<dir>) into `src/test-support/native-replay/native_replay_requests.json`,
// one entry per key, sorted; a held source that is no committed fixture file is kept once, in
// `sources` by its digest. `src-tauri/src/native_replay_tests.rs` then answers each with its
// actual command (NATIVE_REPLAY_OUTCOMES_WRITE=1 writes the replies).
// Usage: node scripts/native-replay-merge.mjs <recorded-dir> [--replace]
// With --replace the file holds only what the directory holds, and each request it removes is
// printed (key, command, source) with their count: a key printed is one the recording did not send.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const [dir, mode] = process.argv.slice(2);
if (!dir) throw new Error("usage: node scripts/native-replay-merge.mjs <recorded-dir> [--replace]");
const target = resolve(import.meta.dirname, "../src/test-support/native-replay/native_replay_requests.json");
const entries = new Map();
const sources = new Map();
if (mode !== "--replace") {
  try {
    const document = JSON.parse(readFileSync(target, "utf8"));
    for (const [sha, text] of Object.entries(document.sources ?? {})) sources.set(sha, text);
    for (const item of document.requests) entries.set(item.key, item);
  } catch { /* new file */ }
}
for (const name of readdirSync(dir).filter((file) => file.endsWith(".json"))) {
  const { source_text: text, ...item } = JSON.parse(readFileSync(resolve(dir, name), "utf8"));
  if (text !== undefined) sources.set(item.source_sha256, text);
  entries.set(item.key, item);
}
let removed = [];
if (mode === "--replace") {
  try { removed = JSON.parse(readFileSync(target, "utf8")).requests.filter((item) => !entries.has(item.key)); } catch { /* new file */ }
}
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
