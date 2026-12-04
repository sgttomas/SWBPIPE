/** C1 slice 4: the native result commands' replies for the webview's tests come from the actual Rust
 * commands. Each request the webview sends (its command, its raw-ingress argument object with the job
 * id written `$JOB`, and the bytes the job holds) is keyed; `native_replay_outcomes.json`, written by
 * `src-tauri/src/native_replay_tests.rs` from the commands themselves, holds the reply for each
 * recorded key: the verdict's JSON value as Tauri delivers it parsed, byte bodies as an ArrayBuffer,
 * refusals as their serialized rejection. An unrecorded request fails the test (never a permissive
 * reply). With `NATIVE_REPLAY_RECORD=<dir>` every request a test sends, with a reply or without, is
 * also written to `<dir>/<key>.json`, once per key, for `scripts/native-replay-merge.mjs` to fold
 * into `native_replay_requests.json`; a request with a reply is still answered from it, so a chain of
 * requests runs on through the recorded replies. The file is written whole under a temporary name and
 * renamed into place: workers asked the same request leave the same bytes, and a worker stopped
 * mid-write leaves at most a `.tmp` file, which the merge does not read; the key is written again
 * the next time it is asked.
 *
 * To re-record the corpus, from `apps/desktop`:
 * 1. `NATIVE_REPLAY_RECORD=<empty dir> npx vitest run > <log> 2>&1`, with the replies in place.
 * 2. See whether the pass met a request with no recorded reply: it did if the directory holds a key
 *    that `native_replay_requests.json` lacks (the merge prints how many). (The log names
 *    NATIVE_REPLAY_REQUEST_UNRECORDED only where the window did not catch the failure, so its
 *    absence from the log shows nothing.) Such a pass does not decide the corpus. The window never
 *    asks what follows an unanswered request in its chain, so the directory lacks keys that the
 *    tests do send: they are unreached, not unsent. Merge the directory WITHOUT `--replace`
 *    (`node scripts/native-replay-merge.mjs <dir>`, which only adds), write the replies (step 5),
 *    and begin again at step 1 with a new empty directory. Never run `--replace` on a directory
 *    that holds a key the requests file lacks: the merge refuses it and writes nothing.
 * 2a. A request whose recorded source_sha256 is not the current digest of the file it names can never be
 *    recorded again, and step 5 refuses it. Remove exactly those requests, by that criterion, listing each
 *    key, before step 3. No other request is removed by hand.
 * 3. On a pass that met none, account for every key of `native_replay_requests.json` that the
 *    directory lacks. A test that fails or times out sends nothing after its failure: run each file
 *    the log lists as failed again alone, into the same directory
 *    (`NATIVE_REPLAY_RECORD=<dir> npx vitest run <file>`), until it passes, and make step 2's check
 *    again. Each key still missing must be shown unsent with every reply in place: a request no
 *    test sends, or a fallback (one the window sends only after an earlier reply failed, recorded
 *    by a pass in which that reply was missing). A request missing with every reply in place may
 *    also be one that only a rewritten reply leads to: if step 5 changes a reply, the next pass
 *    asks it again and adds it back, which is why the re-record ends only at the pass that changes
 *    neither file (step 6). The merge with `--replace` deletes every key the directory lacks: never
 *    run it before each one is accounted for. The merge's refusal in step 2 does not make this
 *    check: a directory with no new key can still lack requests the tests send, and only this
 *    accounting finds them.
 * 4. `node scripts/native-replay-merge.mjs <dir> --replace`. It prints each request it removes:
 *    each must be one step 3 accounted for. It refuses a directory that holds no request at all
 *    (a mistyped path) and removes nothing.
 * 5. `NATIVE_REPLAY_OUTCOMES_WRITE=1 cargo test --manifest-path src-tauri/Cargo.toml native_replay_tests`
 *    writes the reply of every request.
 * 6. A pass that changed the requests file or the replies is followed by another, from step 1 with
 *    a new empty directory: new replies can lead the window to requests it did not send before.
 *    The re-record is done on the pass that meets no request without a reply, whose step 4 prints
 *    "0 requests removed" and leaves the requests file unchanged, and whose step 5 leaves the
 *    replies unchanged. That is also the check that the keys are stable. Then `npx vitest run`,
 *    without the variable, is the result. */
import { createHash, randomUUID } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const OUTCOMES = resolve(__dirname, "../test-support/native-replay/native_replay_outcomes.json");
const FIXTURE_ROOT = resolve(__dirname, "../../../..");
export const NATIVE_REPLAY_JOB = "$JOB";

type Reply = { ok: true; body: "json"; value: unknown } | { ok: true; body: "raw"; base64: string } | { ok: false; error: unknown };
let outcomes: Map<string, Reply> | null = null;
function loaded(): Map<string, Reply> {
  if (!outcomes) {
    outcomes = new Map();
    try {
      const document = JSON.parse(readFileSync(OUTCOMES, "utf8")) as { outcomes: { key: string; reply: Reply }[] };
      for (const item of document.outcomes) outcomes.set(item.key, item.reply);
    } catch { /* no replies recorded yet */ }
  }
  return outcomes;
}

function withJob(value: unknown, jobId: string): unknown {
  if (value === jobId) return NATIVE_REPLAY_JOB;
  if (Array.isArray(value)) return value.map((item) => withJob(item, jobId));
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, withJob(item, jobId)]));
  return value;
}
const sha256 = (text: string) => createHash("sha256").update(text, "utf8").digest("hex");

/** The committed fixture file a held source is, by digest, so a recorded request names a path, not
 * a copy. Read only when recording: the producer and result fixtures. */
// fixtures/reports holds the DEL-08-01 report-standing witnesses' producer results.
const KNOWN_SOURCE_ROOTS = ["fixtures/results", "fixtures/product_preview", "fixtures/reports"];
let known: Map<string, string> | null = null;
function knownPath(sha: string): string | null {
  if (!known) {
    known = new Map();
    const visit = (relative: string) => {
      for (const entry of readdirSync(resolve(FIXTURE_ROOT, relative), { withFileTypes: true })) {
        const path = `${relative}/${entry.name}`;
        if (entry.isDirectory()) visit(path);
        else if (entry.name.endsWith(".json")) known!.set(createHash("sha256").update(readFileSync(resolve(FIXTURE_ROOT, path))).digest("hex"), path);
      }
    };
    for (const root of KNOWN_SOURCE_ROOTS) visit(root);
  }
  return known.get(sha) ?? null;
}

export class NativeReplayUnrecorded extends Error {
  constructor(command: string, key: string) {
    super(`NATIVE_REPLAY_REQUEST_UNRECORDED: ${command} ${key.slice(0, 16)}… has no reply from the actual command; record it (NATIVE_REPLAY_RECORD=<dir>), merge it and run native_replay_tests with NATIVE_REPLAY_OUTCOMES_WRITE=1.`);
    this.name = "NativeReplayUnrecorded";
  }
}

/** The reply the actual command gave for this request, delivered as Tauri delivers it. RT-A4 §10.4:
 * `recordedTable` is the registry table a restored handle holds (`nativeReopenEmulation.ts`); the
 * request is then answered on a restored handle read under it (`native_replay_tests.rs`), and the
 * table is part of its key. Without one the key is the request's alone. */
export function nativeReplayReply(command: string, args: Record<string, unknown>, jobId: string, sourceText: string, recordedTable: Readonly<{ id: string; sha256: string }> | null = null): unknown {
  const sourceSha = sha256(sourceText);
  const recordedArgs = withJob(args, jobId);
  const table = recordedTable ? { id: recordedTable.id, sha256: recordedTable.sha256 } : null;
  const key = sha256(`${sourceSha}\u0000${command}\u0000${JSON.stringify(recordedArgs)}${table ? `\u0000${JSON.stringify(table)}` : ""}`);
  const reply = loaded().get(key);
  const dir = process.env.NATIVE_REPLAY_RECORD;
  if (dir && !existsSync(resolve(dir, `${key}.json`))) {
    mkdirSync(dir, { recursive: true });
    const path = knownPath(sourceSha);
    const temporary = resolve(dir, `${key}.json.${randomUUID()}.tmp`);
    writeFileSync(temporary, JSON.stringify({ key, command, args: recordedArgs, ...(table ? { recorded_table: table } : {}), source_sha256: sourceSha, ...(path ? { source_path: path } : { source_text: sourceText }) }));
    renameSync(temporary, resolve(dir, `${key}.json`));
  }
  if (!reply) throw new NativeReplayUnrecorded(command, key);
  if (!reply.ok) throw reply.error;
  if (reply.body === "json") {
    const value = structuredClone(reply.value) as Record<string, unknown>;
    if (value?.document_kind === "swbpipe.desktop.result_route_header" || value?.document_kind === "swbpipe.desktop.report_frame_statements") {
      if (value.job_id !== NATIVE_REPLAY_JOB) throw new Error("NATIVE_REPLAY_ROUTE_HANDLE_INVALID");
      value.job_id = jobId;
    }
    return value;
  }
  const bytes = Buffer.from(reply.base64, "base64");
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
}
