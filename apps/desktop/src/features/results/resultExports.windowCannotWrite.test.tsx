// DEL-07-07, PR 689 round two (Astra's S1, Gemini's should-fixes 2 and 3; adapted from Gemini's probe): the endpoint
// pair's Export CSV and the Stress and ratio table's Export CSV read the held result before their save, on the person's
// press, so those reads carry the person's act and a closed notice is said again. The native host is mocked at the invoke
// boundary over the committed replay; nothing is solved.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock)
}));

import {
  invokeWithIngress,
  resetWindowCannotWriteForTests,
  subscribeWindowCannotWrite,
  windowCannotWrite,
  type CannotWriteRefusal
} from "../../services/nativeIngress";
import { DisplayUnitsProvider } from "../display-units";
import { NativeResultsPanel } from "./NativeResultsPanel";
import { StressRatioTablePanel } from "./StressRatioTablePanel";
import {
  awaitPreviewMechanicsJob,
  readNativeFreshResult,
  resetSessionResultCustodyForTests,
  startPreviewMechanicsJob
} from "../../services/previewService";
import { forgetNativeJob, nativeCustody, resetNativeResultsForTests } from "../../services/nativeResult";
import { createSolveJobTransport, nativeMechanicsReplayPair, REPLAY_COMMANDS } from "../../test/nativeMechanicsReplay";
import type { MechanicsResult } from "../../types";

const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" });

const RAW_ERR = (cmd: string) => ({
  code: "INVALID_REQUEST",
  message: `INGRESS-RAW-BODY-REQUIRED: send \`${cmd}\`'s arguments as raw UTF-8 JSON bytes.`
});

const HEADROOM_ERR = {
  code: "RESOURCE_UNAVAILABLE",
  refusal: {
    kind: "headroom_insufficient",
    required_bytes: 1024,
    available_bytes: 0
  },
  pool: null
};

describe("a result export pressed after the window can no longer write is the person's act (PR 689 round two)", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    resetWindowCannotWriteForTests();
    resetNativeResultsForTests();
    resetSessionResultCustodyForTests();
    (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = {};
  });

  afterEach(() => {
    resetWindowCannotWriteForTests();
    resetNativeResultsForTests();
    resetSessionResultCustodyForTests();
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  });

  it("the endpoint pair's Export CSV reads its row semantics as the person's act", async () => {
    const transport = createSolveJobTransport(() => pair.bytes, { jobIdPrefix: "r2-ep" });
    const full = JSON.parse(pair.bytes) as MechanicsResult;
    const endI = full.results.findIndex((r) =>
      r.metadata?.location === "end_i" &&
      /force|moment|stress/.test(r.kind) &&
      full.results.some((other) =>
        other.entity_ref === r.entity_ref &&
        other.metadata?.location === "end_j" &&
        other.metadata?.component === r.metadata?.component &&
        other.metadata?.coordinate_system === r.metadata?.coordinate_system &&
        other.metadata?.basis === r.metadata?.basis
      )
    );
    expect(endI).toBeGreaterThanOrEqual(0);
    const endRow = full.results[endI]!;
    const endJ = full.results.findIndex((other) =>
      other.entity_ref === endRow.entity_ref &&
      other.metadata?.location === "end_j" &&
      other.metadata?.component === endRow.metadata?.component &&
      other.metadata?.coordinate_system === endRow.metadata?.coordinate_system &&
      other.metadata?.basis === endRow.metadata?.basis
    );
    expect(endJ).toBeGreaterThanOrEqual(0);

    const enc = new TextEncoder();
    const packDetail = (header: Record<string, unknown>, rawTexts: string[]) => {
      const textBytes = rawTexts.map((t) => enc.encode(t));
      const hBytes = enc.encode(JSON.stringify({ ...header, version: 1, lengths: textBytes.map((b) => b.length) }));
      const total = 16 + hBytes.length + textBytes.reduce((s, b) => s + b.length, 0);
      const out = new Uint8Array(total);
      out.set(enc.encode("SWBDETv1"), 0);
      new DataView(out.buffer).setBigUint64(8, BigInt(hBytes.length), true);
      out.set(hBytes, 16);
      let at = 16 + hBytes.length;
      for (const b of textBytes) { out.set(b, at); at += b.length; }
      return out.buffer;
    };

    let failRaw = false;
    const calls: string[] = [];

    invokeMock.mockImplementation(async (command: string, args?: unknown, options?: unknown) => {
      calls.push(command);
      if (failRaw) throw RAW_ERR(command);
      const decoded = (args as Record<string, unknown>) ?? {};
      if (command === "lookup_preview_mechanics_job_rows" && Array.isArray(decoded.ids)) {
        const ids = decoded.ids as string[];
        if (ids.includes(endRow.id)) {
          return packDetail(
            {
              document_kind: "swbpipe.desktop.result_detail_lookup",
              row_count: full.results.length,
              match: decoded.match,
              ordinals: [],
              ids: [{ id: endRow.id, row: { ordinal: endI, text: 0 } }],
              kinds: []
            },
            [JSON.stringify(endRow)]
          );
        }
      }
      if (command === "query_preview_mechanics_job_rows" && (decoded.filter as Record<string, unknown>)?.station) {
        const station = (decoded.filter as Record<string, unknown>).station as string;
        const offset = Number(decoded.offset ?? 0);
        if (offset > 0) {
          return packDetail(
            {
              document_kind: "swbpipe.desktop.result_detail_rows",
              total: 1,
              offset,
              returned: 0,
              truncated: false,
              ordinals: []
            },
            []
          );
        }
        const ord = station === "end_i" ? endI : endJ;
        const row = full.results[ord]!;
        return packDetail(
          {
            document_kind: "swbpipe.desktop.result_detail_rows",
            total: 1,
            offset: 0,
            returned: 1,
            truncated: false,
            ordinals: [ord]
          },
          [JSON.stringify(row)]
        );
      }
      if (command === "read_preview_mechanics_job_row_semantics") {
        const ords = (decoded.ordinals as number[]) ?? [];
        const body = JSON.stringify(ords.map(() => ({
          ok: true,
          signature: { category: "physical_quantity", family: "force", dimension_id: "force" },
          complete_metadata: true,
          canonical_metadata: {}
        })));
        return enc.encode(body).buffer;
      }
      if (REPLAY_COMMANDS.includes(command)) return transport.invoke(command, args, options);
      throw new Error(`unexpected ${command}`);
    });

    const started = await startPreviewMechanicsJob(pair.model, "sparse_interactive", { custody: "native" });
    if (started.mode !== "backend_job") throw new Error("not a backend job");
    const terminal = await awaitPreviewMechanicsJob(started.job_id);
    const reading = await readNativeFreshResult(started.job_id, terminal.result_bytes ?? 0, {
      standingModel: pair.model,
      summaryModel: pair.model
    });

    render(
      <DisplayUnitsProvider initialPreference="entered">
        <NativeResultsPanel
          result={reading.result}
          knowledge={null}
          analysisRun={null}
          selectedResultId={endRow.id}
          onSelectResult={() => {}}
          model={pair.model}
        />
      </DisplayUnitsProvider>
    );

    const exportBtn = await screen.findByTestId("endpoint-pair-export-csv");

    // Now the fault happens on another command; person closes notice.
    failRaw = true;
    await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "sha256:0" }).catch(() => {});
    expect(windowCannotWrite()).not.toBeNull();

    const refusals: CannotWriteRefusal[] = [];
    const unsub = subscribeWindowCannotWrite((_fact, refusal) => refusals.push(refusal));
    calls.length = 0;

    fireEvent.click(exportBtn);
    await waitFor(() => {
      expect(screen.getByTestId("endpoint-pair-export-csv-status").textContent).toMatch(/CSV export did not complete/);
    });
    unsub();

    // The press's read is the person's act: a closed notice is said again.
    expect(calls).toEqual(["read_preview_mechanics_job_row_semantics"]);
    expect(refusals).toHaveLength(1);
    expect(refusals[0].background).toBe(false);
    forgetNativeJob(nativeCustody(reading.result).jobId);
  });


  it("the Stress and ratio table's Export CSV looks up its published ids as the person's act", async () => {
    const transport = createSolveJobTransport(() => pair.bytes, { jobIdPrefix: "r2-sr" });
    let failRaw = false;
    const calls: string[] = [];

    invokeMock.mockImplementation(async (command: string, args?: unknown, options?: unknown) => {
      calls.push(command);
      if (failRaw) throw RAW_ERR(command);
      if (REPLAY_COMMANDS.includes(command)) return transport.invoke(command, args, options);
      throw new Error(`unexpected ${command}`);
    });

    const started = await startPreviewMechanicsJob(pair.model, "sparse_interactive", { custody: "native" });
    if (started.mode !== "backend_job") throw new Error("not a backend job");
    const terminal = await awaitPreviewMechanicsJob(started.job_id);
    const reading = await readNativeFreshResult(started.job_id, terminal.result_bytes ?? 0, {
      standingModel: pair.model,
      summaryModel: pair.model
    });

    render(
      <StressRatioTablePanel
        model={pair.model}
        result={reading.result}
        standing={null}
      />
    );

    const exportBtn = await screen.findByTestId("stress-ratio-export-csv");
    await waitFor(() => expect(calls).toContain("lookup_preview_mechanics_job_rows"));

    failRaw = true;
    await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "sha256:0" }).catch(() => {});
    expect(windowCannotWrite()).not.toBeNull();

    const refusals: CannotWriteRefusal[] = [];
    const unsub = subscribeWindowCannotWrite((_fact, refusal) => refusals.push(refusal));
    calls.length = 0;

    fireEvent.click(exportBtn);
    await waitFor(() => {
      expect(screen.getByTestId("stress-ratio-export-csv-status").textContent).toMatch(/CSV export did not complete/);
    });
    unsub();

    // The press's lookup is the person's act: a closed notice is said again.
    expect(calls).toEqual(["lookup_preview_mechanics_job_rows"]);
    expect(refusals).toHaveLength(1);
    expect(refusals[0].background).toBe(false);
    forgetNativeJob(nativeCustody(reading.result).jobId);
  });

});
