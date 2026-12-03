// DEL-07-07, PR 689 round one's B7 (Agent 0): the embedded agent's provider writes the person presses, Save provider,
// Clear provider, Retry credential cleanup and Choose (the selected installation, kept with the provider settings), are the
// person's act, so a refusal of one after the fault says
// the closed notice again. Its poll and its status and settings reads stay the product's own. The native host is mocked
// at the invoke boundary; no provider, credential or agent is started.
import { afterEach, expect, it, vi } from "vitest";

const host = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: host }));

import { EmbeddedAgentSession } from "./embeddedAgentSession";
import { invokeWithIngress, subscribeWindowCannotWrite, type CannotWriteRefusal } from "./nativeIngress";

const raw = (command: string) => ({ code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` });
afterEach(() => host.mockReset());

it("the provider's writes the person presses are told as the person's act; its snapshot and availability reads are not", async () => {
  host.mockImplementation(async (command: string) => { throw raw(command); });
  const told: CannotWriteRefusal[] = [];
  subscribeWindowCannotWrite((_fact, refusal) => told.push(refusal));
  // The fault, met first by another call.
  await invokeWithIngress("save_local_project", { request: {} }, { act: true }).catch(() => undefined);
  const session = new EmbeddedAgentSession({} as never);
  for (const kind of ["provider_save", "provider_clear", "provider_recover", "provider_snapshot"]) {
    await expect(session.provider({ kind })).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
  }
  await expect(session.chooseInstallation()).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
  // Availability reaches the host only inside the Tauri shell; outside it the session answers unsupported itself.
  Object.assign(window, { __TAURI_INTERNALS__: {} });
  try {
    await expect(session.availability()).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
  } finally {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  }
  expect(told.slice(1).map((refusal) => refusal.background)).toEqual([false, false, false, true, false, true]);
});
