// Cleanup C1 (C9; DEL-07-03 REQ-010): on an exact-route document the pipe tool (and the route tool, the same form)
// asks for the pipe's corrosion allowance and mill tolerance, prefilled with 0, each label carrying the section's
// length unit as ruled ("Corrosion allowance ({length unit})"), read live from the form's Length unit select.
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PreviewModel } from "../../types";
import type { UnitCatalogRoute } from "../../services/unitCatalogService";
import { buildBlankModelDocument } from "../../services/projectService";
import { SECTION_ALLOWANCE_FORM_NOTE } from "../../services/exactModelWords";
import { unitCatalogFixture } from "../../test-support/unitCatalogFixture";
import { changeFormControl } from "../../test-support/workspaceTestControls";
import { DisplayUnitsProvider } from "../display-units";
import { PipeViewport } from "./PipeViewport";

const route = vi.hoisted(() => ({ current: null as UnitCatalogRoute | null }));
vi.mock("../../services/unitCatalogService", async (original) => ({
  ...await original<typeof import("../../services/unitCatalogService")>(),
  loadUnitCatalog: async () => route.current
}));
const CATALOG: UnitCatalogRoute = { route: "tauri_unit_catalog", catalog: unitCatalogFixture() };

afterEach(() => { cleanup(); route.current = null; });

const byId = (testId: string) => screen.getByTestId(testId);
const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../../..");

async function mount(document: PreviewModel) {
  route.current = CATALOG;
  render(
    <DisplayUnitsProvider initialPreference="SI">
      <PipeViewport model={document} selection={{ type: "project", id: document.project.id }} onSelect={vi.fn()} onQueueIntent={vi.fn()} />
    </DisplayUnitsProvider>
  );
  await waitFor(() => expect(byId("viewport-create-pipe-unit-basis")).not.toHaveTextContent(/unavailable|pending/i));
}

describe("the pipe tool's corrosion allowance and mill tolerance on an exact-route document", () => {
  it("labels carry the section's length unit and follow the Length unit select; both start at 0 with the note", async () => {
    await mount(buildBlankModelDocument(new Date("2026-01-01T00:00:00Z")));
    expect(byId("viewport-create-pipe-corrosion-allowance-label")).toHaveTextContent(/^Corrosion allowance \(m\)$/);
    expect(byId("viewport-create-pipe-mill-tolerance-label")).toHaveTextContent(/^Mill tolerance \(m\)$/);
    expect(byId("viewport-create-pipe-corrosion-allowance")).toHaveValue("0");
    expect(byId("viewport-create-pipe-mill-tolerance")).toHaveValue("0");
    expect(byId("viewport-create-pipe-allowance-note")).toHaveTextContent(SECTION_ALLOWANCE_FORM_NOTE);
    changeFormControl(byId("viewport-create-pipe-length-unit"), { target: { value: "mm" } });
    await waitFor(() => expect(byId("viewport-create-pipe-corrosion-allowance-label")).toHaveTextContent(/^Corrosion allowance \(mm\)$/));
    expect(byId("viewport-create-pipe-mill-tolerance-label")).toHaveTextContent(/^Mill tolerance \(mm\)$/);
  });

  it("their accessible names carry the same unit as the visible labels (PR 703 round one)", async () => {
    await mount(buildBlankModelDocument(new Date("2026-01-01T00:00:00Z")));
    expect(byId("viewport-create-pipe-corrosion-allowance")).toHaveAttribute("aria-label", "New pipe corrosion allowance (m)");
    expect(byId("viewport-create-pipe-mill-tolerance")).toHaveAttribute("aria-label", "New pipe mill tolerance (m)");
    changeFormControl(byId("viewport-create-pipe-length-unit"), { target: { value: "mm" } });
    await waitFor(() => expect(byId("viewport-create-pipe-corrosion-allowance")).toHaveAttribute("aria-label", "New pipe corrosion allowance (mm)"));
    expect(byId("viewport-create-pipe-mill-tolerance")).toHaveAttribute("aria-label", "New pipe mill tolerance (mm)");
  });

  it("are not offered on a document without the exact contract", async () => {
    await mount(JSON.parse(readFileSync(path.join(projectRoot, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel);
    expect(screen.queryByTestId("viewport-create-pipe-corrosion-allowance")).toBeNull();
    expect(screen.queryByTestId("viewport-create-pipe-mill-tolerance")).toBeNull();
    expect(screen.queryByTestId("viewport-create-pipe-allowance-note")).toBeNull();
  });
});
