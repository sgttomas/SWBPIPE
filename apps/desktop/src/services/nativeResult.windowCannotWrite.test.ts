// DEL-07-07, PR 689 round one's S2: a held group's Export CSV reads its result pages and their row semantics before the
// native stream begins, so those reads carry the person's act; a view's own reads do not. The native result transport
// passes the mark to the raw-body ingress. The native host is mocked at the invoke boundary.
import { afterEach, expect, it, vi } from "vitest";

const host = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: host }));

import { tauriNativeResultInvoke } from "./nativeResult";
import { invokeWithIngress, subscribeWindowCannotWrite, type CannotWriteRefusal } from "./nativeIngress";

const raw = (command: string) => ({ code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` });
afterEach(() => host.mockReset());

it("the result transport carries the person's act to the ingress where it is given, and is the product's own otherwise", async () => {
  host.mockImplementation(async (command: string) => { throw raw(command); });
  const told: CannotWriteRefusal[] = [];
  subscribeWindowCannotWrite((_fact, refusal) => told.push(refusal));
  await invokeWithIngress("save_local_project", { request: {} }, { act: true }).catch(() => undefined);
  await tauriNativeResultInvoke("query_preview_mechanics_job_rows", { jobId: "job:invented" }, { act: true }).catch(() => undefined);
  await tauriNativeResultInvoke("read_preview_mechanics_job_row_semantics", { jobId: "job:invented" }, { act: true }).catch(() => undefined);
  await tauriNativeResultInvoke("query_preview_mechanics_job_rows", { jobId: "job:invented" }).catch(() => undefined);
  expect(told.slice(1).map((refusal) => refusal.background)).toEqual([false, false, true]);
});
