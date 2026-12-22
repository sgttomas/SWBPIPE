// Round one of pull request 649 (both readers): the Add load form's Unit control is a native select, and a held
// unit missing from its options made it show another option while the draft, the Magnitude label and the queue
// kept the held one (kN shown, N queued; N shown, kN queued). The rule: the unit the control shows is always the
// unit the draft holds, and only a unit the form offers can be queued. For each category and direction, with the
// project's units and the unit catalog changing under an open draft in many orders, three things are compared at
// every step: what the control shows, what the Magnitude label says, and what the queued change carries.
// The unit check is the real wasm engine's (no mock of displayQuantityService); the catalog is the test fixture's,
// supplied as the desktop's get_unit_catalog returns it, or withheld, or delivered late. Invented reference-system data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { UnitCatalogRoute } from "../../services/unitCatalogService";
import { unitCatalogFixture } from "../../test-support/unitCatalogFixture";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import { LoadCaseManagerPanel } from "./LoadCaseManagerPanel";

const catalog = vi.hoisted(() => ({ route: null as unknown, pending: null as Promise<unknown> | null }));
vi.mock("../../services/unitCatalogService", async (original) => {
  const actual = await original<typeof import("../../services/unitCatalogService")>();
  return { ...actual, loadUnitCatalog: () => catalog.pending ?? (catalog.route ? Promise.resolve(catalog.route) : actual.loadUnitCatalog()) };
});
afterEach(() => { cleanup(); catalog.route = null; catalog.pending = null; });

const REFERENCE = JSON.parse(readFileSync(resolve(__dirname, "../../../../../fixtures/reference_system/reference_system.json"), "utf8")) as PreviewModel;
const CASE = { type: "load", id: "load:RS-SUS" } as const;
const UNIT = "load-manager-create-primitive-unit";
const QUEUE = "queue-create-primitive-intent";
const byId = (testId: string) => screen.getByTestId(testId);
const set = (testId: string, value: string) => fireEvent.change(byId(testId), { target: { value } });
const options = () => [...(byId(UNIT) as HTMLSelectElement).options].map((option) => option.value);
const fixture = (): UnitCatalogRoute => ({ route: "tauri_unit_catalog", catalog: unitCatalogFixture() });
const without = (symbol: string): UnitCatalogRoute => {
  const narrowed = unitCatalogFixture();
  narrowed.entries = narrowed.entries.filter((entry) => entry.symbol !== symbol);
  return { route: "tauri_unit_catalog", catalog: narrowed };
};
const withUnits = (units: Record<string, string | undefined>): PreviewModel => {
  const model = structuredClone(REFERENCE);
  model.project.units = { ...model.project.units, ...units } as PreviewModel["project"]["units"];
  for (const [key, value] of Object.entries(units)) if (value === undefined) delete (model.project.units as Record<string, unknown>)[key];
  return model;
};

type Shape = { category: string; direction: string | null; other: string; units: Record<string, string>; alt: Record<string, string> };
// Each category and direction, with a unit of its dimension other than the default, and the project keys it reads.
const SHAPES: Shape[] = [
  { category: "concentrated_force", direction: "global_y", other: "kN", units: { force: "N" }, alt: { force: "lbf" } },
  { category: "concentrated_force", direction: "global_z", other: "lbf", units: { force: "N" }, alt: { force: "kN" } },
  { category: "concentrated_moment", direction: "rotation_x", other: "kN*m", units: { moment: "N*m" }, alt: { moment: "lbf*ft" } },
  { category: "concentrated_moment", direction: "rotation_z", other: "lbf*in", units: { moment: "N*m" }, alt: { moment: "kN*m" } },
  { category: "distributed_force", direction: "global_y", other: "kN/m", units: { force: "N", length: "m" }, alt: { force: "kN", length: "mm" } },
  { category: "thermal", direction: null, other: "degF", units: { temperature: "degC" }, alt: { temperature: "K" } },
  { category: "imposed_displacement", direction: "UX", other: "mm", units: { length: "m" }, alt: { length: "in" } },
  { category: "imposed_displacement", direction: "RX", other: "deg", units: { angle: "rad" }, alt: { angle: "deg" } }
];

function mount(model: PreviewModel) {
  const queue = vi.fn<(intent: EditorOperationIntent) => void>();
  const view = render(<LoadCaseManagerPanel model={model} onQueueIntent={queue} onSelect={() => undefined} selection={CASE} />);
  fireEvent.click(byId("load-manager-add-load"));
  return { queue, rerender: (next: PreviewModel) => view.rerender(<LoadCaseManagerPanel model={next} onQueueIntent={queue} onSelect={() => undefined} selection={CASE} />) };
}
function shape(s: Shape) {
  set("load-manager-create-primitive-category", s.category);
  if (s.direction) set("load-manager-create-primitive-direction", s.direction);
  set("load-manager-create-primitive-magnitude", "714.125");
}

let observations = 0;
/** The three readings at one step: what the control shows, what the label says, and what Queue carries. */
async function observe(queue: ReturnType<typeof mount>["queue"], where: string) {
  await waitFor(() => expect(screen.queryByText(/Validating unit dimension/)).toBeNull());
  const select = byId(UNIT) as HTMLSelectElement;
  const shown = select.value;
  const label = byId("load-manager-create-primitive-magnitude").closest("label")!.textContent!;
  const labelled = label.slice(label.indexOf("(") + 1).split(", ")[0].replace(/ \(alias of .*\)$/, "");
  expect(labelled, `${where}: the label names the shown unit`).toBe(shown.trim() || "TBD");
  const button = byId(QUEUE) as HTMLButtonElement;
  const notOffered = (select.selectedOptions[0]?.textContent ?? "").includes("not among the units offered");
  if (notOffered) {
    expect(button.disabled, `${where}: a unit not offered is not queued`).toBe(true);
    expect(byId(`${QUEUE}-reason`).textContent, `${where}: the reason`).toContain(`${shown} is not among the units this form offers`);
  }
  if (!button.disabled) {
    const before = queue.mock.calls.length;
    fireEvent.click(button);
    expect(queue.mock.calls.length).toBe(before + 1);
    const intent = queue.mock.calls.at(-1)![0];
    // The queued change carries the unit trimmed; the engine reads a unit trimmed (operation_applier `.trim()`).
    expect(JSON.parse(intent.change.after).magnitude.unit, `${where}: the queued unit`).toBe(shown.trim());
    expect(intent.change.unit, `${where}: the change's unit`).toBe(shown.trim());
    fireEvent.click(byId("load-manager-add-load")); // reopened under the same case: the draft is kept
  }
  observations += 1;
  return { shown, enabled: !button.disabled, notOffered };
}

describe("Add load's unit: the control, the label and the queue agree in every order", () => {
  it.each(SHAPES)("$category $direction", async (s) => {
    // 1. A chosen unit, then the project's units changed under it, then changed back.
    catalog.route = fixture();
    let view = mount(withUnits(s.units));
    shape(s);
    await waitFor(() => expect(options()).toContain(s.other));
    await observe(view.queue, "default");
    set(UNIT, s.other);
    expect((await observe(view.queue, "chosen")).shown).toBe(s.other);
    view.rerender(withUnits(s.alt));
    expect((await observe(view.queue, "chosen, project units changed")).shown).toBe(s.other);
    view.rerender(withUnits(s.units));
    await observe(view.queue, "chosen, project units changed back");
    cleanup();

    // 2. Following the default while the default changes.
    view = mount(withUnits(s.units));
    shape(s);
    await observe(view.queue, "default, before");
    view.rerender(withUnits(s.alt));
    await observe(view.queue, "default, after the default changed");
    cleanup();

    // 3. An option removed and added back: the chosen unit offered only as the project's own (model metadata),
    // where the form offers one (a force, a temperature, a length or an angle; a moment or a distributed force
    // takes no default the catalog lacks), then the project's unit changed away from it and back.
    if (!["distributed_force", "concentrated_moment"].includes(s.category)) {
      catalog.route = without(s.other);
      const key = Object.keys(s.units)[0];
      view = mount(withUnits({ [key]: s.other }));
      shape(s);
      await waitFor(() => expect(options().length).toBeGreaterThan(1));
      expect(options()).toContain(s.other);
      set(UNIT, s.other);
      expect(await observe(view.queue, "metadata option chosen")).toMatchObject({ shown: s.other, notOffered: false });
      view.rerender(withUnits(s.units));
      expect(await observe(view.queue, "metadata option removed")).toEqual({ shown: s.other, enabled: false, notOffered: true });
      view.rerender(withUnits({ [key]: s.other }));
      expect(await observe(view.queue, "metadata option added back")).toMatchObject({ shown: s.other, notOffered: false });
      cleanup();
    }

    // 5. The catalog arriving late, after a unit was chosen from the model metadata alone.
    let arrive: (route: UnitCatalogRoute) => void = () => undefined;
    catalog.pending = new Promise((resolveRoute) => { arrive = resolveRoute as typeof arrive; });
    view = mount(withUnits(s.units));
    shape(s);
    await observe(view.queue, "before the catalog");
    expect(options()).toHaveLength(1);
    set(UNIT, options()[0]);
    await observe(view.queue, "metadata unit chosen before the catalog");
    arrive(without(options()[0].trim()));
    await waitFor(() => expect(options().length).toBeGreaterThan(1));
    await observe(view.queue, "after a catalog that lacks the chosen unit");
    view.rerender(withUnits(s.alt));
    await observe(view.queue, "after the catalog, project units changed");
    cleanup();

    // 6. Padded and undeclared project units.
    catalog.route = fixture();
    const padded = Object.fromEntries(Object.entries(s.units).map(([key, value]) => [key, ` ${value} `]));
    view = mount(withUnits(padded));
    shape(s);
    await observe(view.queue, "padded default");
    set(UNIT, s.other);
    await observe(view.queue, "padded, other chosen");
    view.rerender(withUnits(s.units));
    await observe(view.queue, "padded, project trimmed");
    cleanup();
    view = mount(withUnits(Object.fromEntries(Object.keys(s.units).map((key) => [key, undefined]))));
    shape(s);
    await observe(view.queue, "undeclared");
    set(UNIT, s.other);
    expect((await observe(view.queue, "undeclared, other chosen")).shown).toBe(s.other);
  }, 120000);

  it("reader A's sequence: a padded project force unit chosen, then the project set to N under the open form", async () => {
    // The native catalog lists kN before N (core/units), so a fallback would show kN.
    const native = unitCatalogFixture();
    const forces = native.entries.filter((entry) => entry.dimension_id === "force");
    native.entries = [...forces.filter((entry) => entry.symbol === "kN"), ...native.entries.filter((entry) => entry.symbol !== "kN" || entry.dimension_id !== "force")];
    catalog.route = { route: "tauri_unit_catalog", catalog: native };
    const view = mount(withUnits({ force: " N " }));
    set("load-manager-create-primitive-magnitude", "714.125");
    await waitFor(() => expect(options()).toContain("kN"));
    set(UNIT, "kN");
    await observe(view.queue, "kN chosen");
    set(UNIT, options().find((value) => value.trim() === "N" && value !== "N") ?? "N");
    await observe(view.queue, "padded N chosen");
    view.rerender(withUnits({ force: "N" }));
    const after = await observe(view.queue, "project set to N");
    expect(after.shown.trim()).toBe("N");
  });

  it("reader B's sequences: a chosen unit the options stop offering, and the placeholder", async () => {
    catalog.route = without("kN");
    let view = mount(withUnits({ force: "kN" }));
    set("load-manager-create-primitive-magnitude", "714.125");
    await waitFor(() => expect(options()).toEqual(["kN", "N", "lbf"]));
    set(UNIT, "N");
    set(UNIT, "kN");
    view.rerender(withUnits({ force: "N" }));
    const kept = await observe(view.queue, "kN no longer offered");
    expect(kept).toEqual({ shown: "kN", enabled: false, notOffered: true });
    set(UNIT, "N");
    expect(await observe(view.queue, "N chosen")).toMatchObject({ shown: "N", notOffered: false });
    cleanup();

    // The placeholder returns the unit to the project's default: a default that arrives later is taken.
    catalog.route = fixture();
    view = mount(withUnits({ force: "lbf", length: "m" }));
    set("load-manager-create-primitive-category", "distributed_force");
    await waitFor(() => expect(options()).toContain(""));
    set(UNIT, "kN/m");
    set(UNIT, "");
    await observe(view.queue, "placeholder chosen");
    view.rerender(withUnits({ force: "N", length: "m" }));
    expect((await observe(view.queue, "a default that is in the catalog")).shown).toBe("N/m");
    expect(observations).toBeGreaterThan(100);
  });
});
