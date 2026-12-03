// DEL-07-07, PR 689's final repair, item 3 (Astra's round-three probe): the bundled reference's full-result panel converts
// for its group's and its endpoint pair's Export CSV before their save, so those conversions are the person's act, and a
// refusal of the first of them says a closed notice again. The native host is mocked at the invoke boundary; the bundled
// reference is the product's own committed fixture.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";

const host = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(host) }));

import { DisplayUnitsProvider } from "../display-units";
import { loadBundledMechanicsReference } from "../../services/previewService";
import { invokeWithIngress, subscribeWindowCannotWrite } from "../../services/nativeIngress";
import { buildBundledReferenceContext, HistoricalRunPanel } from "./HistoricalRunContext";

const fault = (command: string) => ({ code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` });

it.each(["group", "endpoint pair"])("the bundled reference's %s Export CSV converts as the person's act", async (kind) => {
  const context = buildBundledReferenceContext(await loadBundledMechanicsReference());
  let fallen = false;
  const calls: string[] = [];
  const background: boolean[] = [];
  const internals = window as unknown as { __TAURI_INTERNALS__?: unknown };
  internals.__TAURI_INTERNALS__ = {};
  const off = subscribeWindowCannotWrite((_fact, refusal) => { background.push(refusal.background); });
  try {
    host.mockImplementation((command: string, args: { input?: { items: { id: string; to_unit: string; value: number }[] } }) => {
      if (fallen) { calls.push(command); throw fault(command); }
      if (command === "convert_display_quantities") return { items: args.input!.items.map((item) => ({ id: item.id, status: "converted", unit: item.to_unit, value: item.value })) };
      throw new Error(command);
    });
    render(<DisplayUnitsProvider initialPreference="SI"><HistoricalRunPanel context={context} /></DisplayUnitsProvider>);
    const id = "result:force:pipe-P-100:axial";
    fireEvent.change(screen.getByTestId("result-filter-input"), { target: { value: id } });
    fireEvent.click(await screen.findByTestId(`result-row-${id}`));
    const button = kind === "endpoint pair" ? await screen.findByTestId("endpoint-pair-export-csv")
      : screen.getAllByRole("button", { name: /^Export CSV: .* results$/ }).find((candidate) => candidate.getAttribute("data-testid")?.startsWith("result-group-"))!;
    await waitFor(() => expect(document.querySelectorAll('[data-display-status="pending"]')).toHaveLength(0));
    fallen = true;
    await act(async () => { await invokeWithIngress("write_project_autosave", {}).catch(() => undefined); });
    background.length = 0;
    calls.length = 0;
    fireEvent.click(button);
    await waitFor(() => expect(calls).toContain("save_local_result_json"));
    expect(calls[0]).toBe("convert_display_quantities");
    expect(background[0]).toBe(false);
  } finally {
    off();
    delete internals.__TAURI_INTERNALS__;
  }
});
