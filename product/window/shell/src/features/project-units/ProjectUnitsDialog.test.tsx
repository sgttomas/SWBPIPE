import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BLANK_PRESSURE_CONTRACT, SI_PROJECT_UNITS, US_CUSTOMARY_PROJECT_UNITS, type ProjectUnitMap } from "../../services/projectService";
import type { UnitCatalogRoute } from "../../services/unitCatalogService";
import { unitCatalogFixture } from "../../test-support/unitCatalogFixture";
import { useWorkspaceSession } from "../workspace/workspaceSession";
import { ProjectUnitsDialog } from "./ProjectUnitsDialog";

// W-17 slice (a), DEL-02-02 Design `project-unit-selection.md` §3 "Units at creation".
const route = vi.hoisted(() => ({ current: null as UnitCatalogRoute | null }));
vi.mock("../../services/unitCatalogService", async (original) => ({
  ...await original<typeof import("../../services/unitCatalogService")>(),
  loadUnitCatalog: async () => route.current
}));
const CATALOG: UnitCatalogRoute = { route: "tauri_unit_catalog", catalog: unitCatalogFixture() };
const PREVIEW: UnitCatalogRoute = { route: "unavailable_browser_preview", diagnostic: "UNIT-CATALOG-DESKTOP-ONLY: fixture" };

afterEach(() => { cleanup(); route.current = null; });

function open(catalog: UnitCatalogRoute) {
  route.current = catalog;
  const create = vi.fn<(units: ProjectUnitMap) => void>();
  const cancel = vi.fn();
  render(<ProjectUnitsDialog request={{ opener: null, create, cancel }} />);
  return { create, cancel };
}

const byId = (testId: string) => screen.getByTestId(testId);
const choose = (testId: string, value: string) => fireEvent.change(byId(testId), { target: { value } });
const optionValues = (testId: string) => [...byId(testId).querySelectorAll("option")].map((option) => option.value);
const catalogLoaded = () => waitFor(() => expect(byId("project-units-length")).toBeEnabled());

describe("units at creation", () => {
  it("opens with SI selected, shows the seven keys and the storage text, and creates SI", async () => {
    const { create } = open(CATALOG);
    await catalogLoaded();
    expect(byId("project-units-dialog")).toHaveAttribute("role", "dialog");
    expect(byId("project-units-preset")).toHaveValue("si");
    expect(byId("project-units-preset")).toHaveFocus();
    for (const [key, symbol] of Object.entries(SI_PROJECT_UNITS)) expect(byId(`project-units-${key}`)).toHaveValue(symbol);
    expect(byId("project-units-detail")).toHaveTextContent(
      "Values are stored in the units you enter, and the solver converts them at its boundary. The length unit is fixed once the project has nodes."
    );
    expect(screen.queryByTestId("project-units-composed")).not.toBeInTheDocument();
    fireEvent.click(byId("project-units-create"));
    expect(create).toHaveBeenCalledWith({ ...SI_PROJECT_UNITS });
  });

  it("applies the US customary preset", async () => {
    const { create } = open(CATALOG);
    await catalogLoaded();
    choose("project-units-preset", "us_customary");
    for (const [key, symbol] of Object.entries(US_CUSTOMARY_PROJECT_UNITS)) expect(byId(`project-units-${key}`)).toHaveValue(symbol);
    fireEvent.click(byId("project-units-create"));
    expect(create).toHaveBeenCalledWith({ ...US_CUSTOMARY_PROJECT_UNITS });
  });

  it("offers a Custom choice per key from the catalog, canonical symbols only, and lists the composed defaults", async () => {
    const { create } = open(CATALOG);
    await catalogLoaded();
    expect(optionValues("project-units-temperature")).toEqual(["K", "degC", "degF", "degR"]);
    expect(optionValues("project-units-temperature")).not.toContain("C");
    expect(optionValues("project-units-moment")).toEqual(["N*m", "kN*m", "lbf*in", "lbf*ft"]);
    expect(optionValues("project-units-stress")).toContain("MPa");
    choose("project-units-length", "mm");
    expect(byId("project-units-preset")).toHaveValue("custom");
    const composed = byId("project-units-composed");
    expect(within(composed).getByTestId("project-units-composed-distributed_force")).toHaveTextContent("Distributed force: N/mm");
    expect(within(composed).getByTestId("project-units-composed-distributed_force")).toHaveAttribute("data-in-catalog", "true");
    // A mixed SI/US choice composes N/in, which the catalog lacks: a notice, not a refusal.
    choose("project-units-length", "in");
    for (const kind of ["distributed_force", "linear_stiffness"]) {
      expect(byId(`project-units-composed-${kind}`)).toHaveAttribute("data-in-catalog", "false");
      expect(byId(`project-units-composed-${kind}`)).toHaveTextContent("N/in (not a catalog unit; that field will start unselected)");
    }
    expect(byId("project-units-composed-thermal_expansion")).toHaveAttribute("data-in-catalog", "true");
    expect(byId("project-units-create")).toBeEnabled();
    fireEvent.click(byId("project-units-create"));
    expect(create).toHaveBeenCalledWith({ ...SI_PROJECT_UNITS, length: "in" });
  });

  it("offers presets only where the catalog is not exposed", async () => {
    const { create } = open(PREVIEW);
    await waitFor(() => expect(byId("project-units-catalog-status")).toHaveTextContent("Custom units need the desktop unit catalog; presets are available. UNIT-CATALOG-DESKTOP-ONLY: fixture"));
    for (const key of Object.keys(SI_PROJECT_UNITS)) expect(byId(`project-units-${key}`)).toBeDisabled();
    expect(byId("project-units-preset").querySelector('option[value="custom"]')).toBeDisabled();
    choose("project-units-preset", "us_customary");
    fireEvent.click(byId("project-units-create"));
    expect(create).toHaveBeenCalledWith({ ...US_CUSTOMARY_PROJECT_UNITS });
  });

  it("asks for units only: no starting-model choice, and no version, contract, route or pressure on its face", async () => {
    const { create } = open(CATALOG);
    await catalogLoaded();
    const dialog = byId("project-units-dialog");
    expect(within(dialog).getByRole("heading")).toHaveTextContent(/^New blank project$/);
    expect(within(dialog).queryAllByRole("radio")).toHaveLength(0);
    expect(screen.queryByTestId("project-units-kind")).not.toBeInTheDocument();
    expect(dialog).not.toHaveAttribute("data-kind");
    const face = dialog.textContent ?? "";
    for (const word of ["Starting model", "Ordinary blank model", "internal pressure", "0.9.0", "3.0.0", "load/reference", "Load/reference", "exact pressure", "pressure-free"]) expect(face).not.toContain(word);
    fireEvent.click(byId("project-units-create"));
    expect(create).toHaveBeenCalledWith({ ...SI_PROJECT_UNITS });
  });

  it("keeps Tab inside the dialog", async () => {
    open(CATALOG);
    await catalogLoaded();
    const order: string[] = [];
    for (let step = 0; step < 12; step += 1) {
      fireEvent.keyDown(window, { key: "Tab" });
      order.push((document.activeElement as HTMLElement).getAttribute("data-testid") ?? "");
      if (order.at(-1) === "project-units-preset") break;
    }
    // From the preset: the seven unit selectors, Cancel, Create, then round to the preset.
    expect(order).toContain("project-units-cancel");
    expect(order).toContain("project-units-create");
    expect(order.at(-1)).toBe("project-units-preset");
    for (const id of order) expect(byId("project-units-dialog").contains(byId(id))).toBe(true);
    fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(byId("project-units-create")).toHaveFocus();
  });

  it("cancels on Cancel and on Escape, creating nothing", async () => {
    const { create, cancel } = open(CATALOG);
    await catalogLoaded();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(cancel).toHaveBeenCalledTimes(1);
    fireEvent.click(byId("project-units-cancel"));
    expect(cancel).toHaveBeenCalledTimes(2);
    expect(create).not.toHaveBeenCalled();
  });
});

describe("the session's blank routes ask for units first", () => {
  it("New and file.new-blank open the one dialog; Create builds the one blank, an exact-route document, with the chosen map", async () => {
    route.current = PREVIEW;
    const hook = renderHook(() => useWorkspaceSession());
    await waitFor(() => expect(hook.result.current.model.model).not.toBeNull());
    act(() => hook.result.current.chrome.runMenuCommand("file.new-blank"));
    const request = hook.result.current.project.blankProjectUnitsRequest;
    expect(request).not.toBeNull();
    // Nothing is created until Create; menu commands are held while the dialog is open.
    expect(hook.result.current.model.model?.project.name).not.toBe("Blank Local Model");
    act(() => hook.result.current.chrome.runMenuCommand("file.new-local"));
    expect(hook.result.current.project.blankProjectUnitsRequest).toBe(request);
    act(() => request!.create({ ...US_CUSTOMARY_PROJECT_UNITS }));
    expect(hook.result.current.project.blankProjectUnitsRequest).toBeNull();
    await waitFor(() => expect(hook.result.current.model.model?.project.name).toBe("Blank Local Model"));
    expect(hook.result.current.model.model?.project.units).toEqual(US_CUSTOMARY_PROJECT_UNITS);
    expect(hook.result.current.model.model?.pressure_contract).toEqual(BLANK_PRESSURE_CONTRACT);

    // New (requestBlankProject()) opens the same dialog; Cancel creates nothing.
    act(() => hook.result.current.project.requestBlankProject());
    const first = hook.result.current.model.model;
    act(() => hook.result.current.project.blankProjectUnitsRequest!.cancel());
    expect(hook.result.current.project.blankProjectUnitsRequest).toBeNull();
    expect(hook.result.current.model.model).toBe(first);
    act(() => hook.result.current.project.requestBlankProject());
    act(() => hook.result.current.project.blankProjectUnitsRequest!.create({ ...SI_PROJECT_UNITS, length: "mm" }));
    await waitFor(() => expect(hook.result.current.model.model?.project.units).toEqual({ ...SI_PROJECT_UNITS, length: "mm" }));
    expect(hook.result.current.model.model?.pressure_contract).toEqual(BLANK_PRESSURE_CONTRACT);
  });

  it("File › New Blank Project creates through the same dialog: an exact-route document, not a load/reference-state one", async () => {
    route.current = PREVIEW;
    const hook = renderHook(() => useWorkspaceSession());
    await waitFor(() => expect(hook.result.current.model.model).not.toBeNull());
    act(() => hook.result.current.chrome.runMenuCommand("file.new-blank"));
    render(<ProjectUnitsDialog request={hook.result.current.project.blankProjectUnitsRequest} />);
    fireEvent.click(byId("project-units-create"));
    expect(hook.result.current.project.blankProjectUnitsRequest).toBeNull();
    await waitFor(() => expect(hook.result.current.model.model?.pressure_contract).toEqual(BLANK_PRESSURE_CONTRACT));
    expect(Object.hasOwn(hook.result.current.model.model!, "reference_configurations")).toBe(false);
    expect(Object.hasOwn(hook.result.current.model.model!, "model_settings")).toBe(false);
  });
});
