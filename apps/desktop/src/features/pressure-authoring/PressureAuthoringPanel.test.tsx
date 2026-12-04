import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MaterialConstitutiveForm, PRESSURE_REGION_DEFINITION, PressureAuthoringPanel, pressureOpenItems, pressureProfileLine, pressureRegionsCountLine, pressureRegionsFact } from "./PressureAuthoringPanel";
import { pressureProfileTarget, SHEAR_MODEL_CHOICES, SHEAR_MODEL_LABEL } from "./pressureContract";
import { MaterialTemperatureForm } from "../material-temperature/MaterialTemperatureForm";
import type { PreviewModel, EditorOperationIntent } from "../../types";
import fixture from "../../../../../fixtures/model_operations/exact_pressure_authoring_model.json";
vi.mock("../../services/hashService", () => ({ canonicalJsonString: vi.fn(async (value: unknown) => JSON.stringify(value)) }));
import { canonicalJsonString } from "../../services/hashService";
import { createHandOvers, HandOverContext } from "../workspace/handOvers";
afterEach(cleanup);
// B7b: the fixture is the current exact-contract document (0.9.0, 3.0.0/exact_pressure_v3
// with an explicit euler_bernoulli selection); a pressure-free document is the same 0.8.0
// without the contract. T4-U8 (D-6/O3): new authoring writes Timoshenko by default.
const model = fixture as PreviewModel;
const V3_EB = { version: "3.0.0", mode: "exact_pressure_v3", shear_model: "euler_bernoulli" as const };
const V3 = { version: "3.0.0", mode: "exact_pressure_v3", shear_model: "timoshenko_annulus_energy_v1" as const };
const pressureFree = () => {
  const free = structuredClone(model);
  delete free.pressure_contract;
  // The pressure elongation setting needs the contract; a pressure-free document carries neither.
  if (free.model_settings) {
    delete free.model_settings.pressure_elongation;
    if (Object.keys(free.model_settings).length === 0) delete free.model_settings;
  }
  return free;
};
const withContract = (contract: unknown) => { const current = structuredClone(model); current.pressure_contract = contract as PreviewModel["pressure_contract"]; return current; };
const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
/** Select the profile, optionally a shear model, queue it and return the queued after. */
async function queuedProfile(current: PreviewModel, shear?: string) {
  const queue = vi.fn(); render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  change("Pressure profile", "exact_pressure_v3");
  if (shear) change("Shear deformation in straight members", shear);
  fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const after = JSON.parse((queue.mock.calls[0][0] as EditorOperationIntent).change.after);
  cleanup();
  return after;
}
it("requires explicit profile choice and queues only the profile projection", async () => {
  const legacy = pressureFree();
  const queue = vi.fn(); render(<PressureAuthoringPanel model={legacy} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  expect((screen.getByRole("button", { name: "Queue pressure profile" }) as HTMLButtonElement).disabled).toBe(true);
  change("Pressure profile", "exact_pressure_v3"); fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const intent = queue.mock.calls[0][0] as EditorOperationIntent;
  expect(intent.target).toEqual({ object_type: "Model", ref: model.project.id });
  expect(JSON.parse(intent.change.after)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
  expect(legacy.load_cases).toEqual(model.load_cases);
});
it("shows the retired legacy label and re-authors it to the exact profile (U3)", async () => {
  const labelled = structuredClone(model); labelled.pressure_contract = { version: "1.0.0", mode: "legacy_pressure_v1" };
  const queue = vi.fn(); render(<PressureAuthoringPanel model={labelled} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  expect(screen.getByText(/pressure mode: 1\.0\.0\/legacy_pressure_v1 \(retired; solves are refused until the model is re-authored to exact_pressure_v3\)/)).toBeInTheDocument();
  change("Pressure profile", "exact_pressure_v3"); fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const intent = queue.mock.calls[0][0] as EditorOperationIntent;
  expect(JSON.parse(intent.change.before)).toEqual({ schema_version: "0.9.0", pressure_contract: { version: "1.0.0", mode: "legacy_pressure_v1" } });
  expect(JSON.parse(intent.change.after)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
});
it("shows a model without a pressure contract as pressure-free (U3)", () => {
  const free = pressureFree();
  render(<PressureAuthoringPanel model={free} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(screen.getByText(/pressure mode: none \(pressure-free namespace; legacy pressure primitives are refused\)/)).toBeInTheDocument();
  expect(screen.queryByTestId("pressure-profile-line")).toBeNull();
  expect(screen.queryByText(/pressure mode: legacy\b/)).toBeNull();
});
it("says when a model without a contract still carries legacy pressure primitives, and when a contract is unsupported (U3, RV127 N-5)", () => {
  const carrying = pressureFree();
  carrying.load_cases[0].primitive_loads = [...(carrying.load_cases[0].primitive_loads ?? []),
    { id: "load:legacy-p", category: "pressure", target: { type: "element", pipe: carrying.pipe_segments[0].id }, direction: "global_x", dimension: "pressure", magnitude: { value: 0, unit: "Pa" }, provenance: "legacy" }];
  render(<PressureAuthoringPanel model={carrying} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(screen.getByText(/pressure mode: none \(pressure-free namespace; this model carries 1 legacy pressure primitive, which is refused: remove it or re-author the model to exact_pressure_v3\)/)).toBeInTheDocument();
  cleanup();
  const unsupported = structuredClone(model); unsupported.pressure_contract = { version: "1.0.1", mode: "legacy_pressure_v1" };
  render(<PressureAuthoringPanel model={unsupported} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(screen.getByText(/pressure mode: 1\.0\.1\/legacy_pressure_v1 \(unsupported; solves are refused/)).toBeInTheDocument();
  expect(screen.queryByText(/\(retired;/)).toBeNull();
});
it("offers only exact_pressure_v3 and re-authors a retired v2 contract explicitly (T4-U2; B7b: v2 no longer solves)", async () => {
  const v2 = structuredClone(model); v2.pressure_contract = { version: "2.0.0", mode: "exact_straight_pressure_v2" } as never;
  const queue = vi.fn(); render(<PressureAuthoringPanel model={v2} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  expect(screen.getByText(/pressure mode: 2\.0\.0\/exact_straight_pressure_v2 \(unsupported; solves are refused until the model is re-authored to exact_pressure_v3\)/)).toBeInTheDocument();
  const options = [...(screen.getByLabelText("Pressure profile") as HTMLSelectElement).options].map(o => o.value).filter(Boolean);
  expect(options).toEqual(["exact_pressure_v3"]);
  change("Pressure profile", "exact_pressure_v3"); fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect(JSON.parse(queue.mock.calls[0][0].change.before)).toEqual({ schema_version: "0.9.0", pressure_contract: { version: "2.0.0", mode: "exact_straight_pressure_v2" } });
  expect(JSON.parse(queue.mock.calls[0][0].change.after)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
});
/** The status line's clause for a choice, read from the constants the controls show. */
const clause = (value: string) => {
  const lower = (text: string) => text.charAt(0).toLowerCase() + text.slice(1);
  return `${lower(SHEAR_MODEL_LABEL)} is ${lower(SHEAR_MODEL_CHOICES.find(choice => choice.value === value)!.label)}`;
};
it("names the selection in the status line in the control's own words", () => {
  expect(clause("timoshenko_annulus_energy_v1")).toBe("shear deformation in straight members is included (Timoshenko)");
  expect(clause("euler_bernoulli")).toBe("shear deformation in straight members is not included (Euler–Bernoulli)");
});
it("says on a document carrying the profile that pressure is activated, with its theory, and lists no families (T4-U2)", () => {
  const v3 = structuredClone(model); v3.pressure_contract = V3;
  const view = render(<PressureAuthoringPanel model={v3} selection={{ type: "load", id: model.load_cases[0].id }} loadCaseId={model.load_cases[0].id} onQueueIntent={vi.fn()} />);
  expect(screen.getByTestId("pressure-profile-line").textContent).toBe(
    "Load cases can carry pressure regions. Shear deformation in straight members is included (Timoshenko).");
  // A complete document lists nothing open.
  expect(screen.queryByTestId("pressure-profile-open")).toBeNull();
  // No enumeration of families and no outputs sentence anywhere in the panel.
  for (const gone of ["realized bends and linear restraints", "other families are refused by name", "admit a numerically eligible result", "pressure mode:"]) {
    expect(view.container.textContent).not.toContain(gone);
  }
  expect(screen.queryByText(/solves are refused/)).toBeNull();
  expect(screen.getByText(PRESSURE_REGION_DEFINITION)).toBeInTheDocument();
  expect(screen.getByText(/signed \(a negative value is a net external differential; external-pressure stability and collapse are not assessed\)/)).toBeInTheDocument();
  cleanup();
  // A document not on the current contract (here the retired v2 label) keeps the non-negative hint.
  const v2 = structuredClone(model); v2.pressure_contract = { version: "2.0.0", mode: "exact_straight_pressure_v2" } as never;
  render(<PressureAuthoringPanel model={v2} selection={{ type: "load", id: model.load_cases[0].id }} loadCaseId={model.load_cases[0].id} onQueueIntent={vi.fn()} />);
  expect(screen.getByText(/Expected dimension: pressure; p >= 0\./)).toBeInTheDocument();
});
it("writes the Timoshenko default and Euler–Bernoulli only as an explicit choice (T4-U8, D-6/O3)", async () => {
  const free = pressureFree();
  render(<PressureAuthoringPanel model={free} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  const selector = screen.getByLabelText("Shear deformation in straight members") as HTMLSelectElement;
  expect([...selector.options].map(o => [o.value, o.textContent])).toEqual([
    ["timoshenko_annulus_energy_v1", "Included (Timoshenko)"],
    ["euler_bernoulli", "Not included (Euler–Bernoulli)"],
  ]);
  expect(selector.value).toBe("timoshenko_annulus_energy_v1");
  expect(screen.getByText("Realized arcs are Euler–Bernoulli under either choice.")).toBeInTheDocument();
  cleanup();
  // The default write, without touching the selector.
  expect(await queuedProfile(free)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
  // The explicit Euler–Bernoulli write.
  expect(await queuedProfile(free, "euler_bernoulli")).toEqual({ schema_version: "0.9.0", pressure_contract: V3_EB });
  // Activation writes only the profile: no allowance is supplied for a section missing one.
  const missing = pressureFree(); delete missing.pipe_segments[0].section.corrosion_allowance;
  render(<PressureAuthoringPanel model={missing} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  change("Pressure profile", "exact_pressure_v3"); change("Shear deformation in straight members", "euler_bernoulli");
  expect(screen.getByRole("button", { name: "Queue pressure profile" })).toBeDisabled();
  expect(missing.pipe_segments[0].section.corrosion_allowance).toBeUndefined();
});
it("preserves a document's shear selection on re-queue unless the user changes it (T4-U8)", async () => {
  // Euler–Bernoulli stays Euler–Bernoulli, and the selector shows it.
  const eb = withContract(V3_EB);
  render(<PressureAuthoringPanel model={eb} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect((screen.getByLabelText("Shear deformation in straight members") as HTMLSelectElement).value).toBe("euler_bernoulli");
  expect(screen.getByTestId("pressure-profile-line").textContent).toBe(
    "Load cases can carry pressure regions. Shear deformation in straight members is not included (Euler–Bernoulli).");
  cleanup();
  expect(await queuedProfile(eb)).toEqual({ schema_version: "0.9.0", pressure_contract: V3_EB });
  expect(eb.pressure_contract).toEqual(V3_EB);
  // Timoshenko stays Timoshenko.
  expect(await queuedProfile(withContract(V3))).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
  // The user's explicit change is written, in both directions.
  expect(await queuedProfile(eb, "timoshenko_annulus_energy_v1")).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
  expect(await queuedProfile(withContract(V3), "euler_bernoulli")).toEqual({ schema_version: "0.9.0", pressure_contract: V3_EB });
  // No admitted selection (absent or unknown) is shown as such; the queued profile then
  // carries the default, which the before/after review shows explicitly.
  for (const contract of [{ version: "3.0.0", mode: "exact_pressure_v3" }, { ...V3, shear_model: "cowper" }]) {
    const current = withContract(contract);
    // The line says only that pressure is activated, and the open items say the choice is missing.
    expect(pressureProfileLine(current)).toBe("Load cases can carry pressure regions.");
    const view = render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
    expect(screen.getByTestId("pressure-profile-line").textContent).toBe("Load cases can carry pressure regions.");
    expect(within(screen.getByTestId("pressure-profile-open")).getAllByRole("listitem").map(item => item.textContent)).toEqual(
      ["whether shear deformation is included is chosen"]);
    expect(view.container.textContent).not.toContain("no admitted shear model");
    // The item is a press to the selector.
    fireEvent.click(screen.getByRole("button", { name: "whether shear deformation is included is chosen" }));
    expect(document.activeElement).toBe(screen.getByLabelText("Shear deformation in straight members"));
    cleanup();
    expect(pressureProfileTarget(current)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
    expect(await queuedProfile(current)).toEqual({ schema_version: "0.9.0", pressure_contract: V3 });
  }
  // The target itself: the explicit choice, else the document's selection, else the default.
  expect(pressureProfileTarget(eb).pressure_contract).toEqual(V3_EB);
  expect(pressureProfileTarget(eb, "timoshenko_annulus_energy_v1").pressure_contract).toEqual(V3);
  expect(pressureProfileTarget(pressureFree()).pressure_contract).toEqual(V3);
  expect(pressureProfileTarget(pressureFree(), "euler_bernoulli").pressure_contract).toEqual(V3_EB);
  // A pressure-free selection is carried: the selector shows it and the queued profile names it.
  for (const [stated, contract] of [["euler_bernoulli", V3_EB], ["timoshenko_annulus_energy_v1", V3]] as const) {
    const free = pressureFree(); free.model_settings = { ...free.model_settings, shear_model: stated };
    expect(pressureProfileTarget(free).pressure_contract).toEqual(contract);
    render(<PressureAuthoringPanel model={free} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
    expect((screen.getByLabelText("Shear deformation in straight members") as HTMLSelectElement).value).toBe(stated);
    cleanup();
    expect(await queuedProfile(free)).toEqual({ schema_version: "0.9.0", pressure_contract: contract });
  }
});
it("labels realized-bend members with k and geometry-only bend spans as needing realization (T4-U2)", () => {
  const v3 = structuredClone(model); v3.pressure_contract = V3;
  const first = v3.pipe_segments[0];
  const second = { ...structuredClone(first), id: "pipe:second", label: "Second" };
  v3.pipe_segments.push(second);
  v3.components = [
    { id: "component:realized", label: "Realized", kind: "bend", node: first.from, provenance: "invented", geometry: { bend_pipe_ref: first.id }, modifiers: { flexibility_factor_user_value: { value: 2, unit: "none" } }, mechanics_interface: { solver_consumption: "curved_bend_macro_element" } },
    { id: "component:chord", label: "Chord", kind: "bend", node: second.from, provenance: "invented", geometry: { bend_pipe_ref: second.id } },
  ];
  render(<PressureAuthoringPanel model={v3} selection={{ type: "load", id: model.load_cases[0].id }} loadCaseId={model.load_cases[0].id} onQueueIntent={vi.fn()} />);
  expect(screen.getAllByText(/realized bend component:realized, k = 2/).length).toBeGreaterThan(0);
  expect(screen.getAllByText(/geometry-only bend span component:chord: realize this bend first/).length).toBeGreaterThan(0);
});
it("retains regions and ordered terminal declarations through an edit", async () => {
  const queue = vi.fn(); render(<PressureAuthoringPanel model={model} selection={{ type: "load", id: model.load_cases[0].id }} loadCaseId={model.load_cases[0].id} onQueueIntent={queue} />);
  change("Region 1 terminal 2 closure transfer", "separately_supported_or_compensated");
  fireEvent.click(screen.getByRole("button", { name: "Queue pressure regions" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const intent = queue.mock.calls[0][0] as EditorOperationIntent; const after = JSON.parse(intent.change.after);
  expect(after[0].pressure).toEqual({ value: 2000, unit: "kPa" });
  expect(after[0].terminals.map((t: { node_ref: string }) => t.node_ref)).toEqual(model.load_cases[0].pressure_regions![0].terminals.map(t => t.node_ref));
  expect(after[0].terminals[1].closure_transfer).toBe("separately_supported_or_compensated");
  expect(after[0].provenance).toBe(model.load_cases[0].pressure_regions![0].provenance);
});
it("queues explicit empty regions for an undeclared case without changing its loads", async () => {
  const input = structuredClone(model); delete input.load_cases[1].pressure_regions;
  const queue = vi.fn(); render(<PressureAuthoringPanel model={input} selection={{ type: "load", id: input.load_cases[1].id }} loadCaseId={input.load_cases[1].id} onQueueIntent={queue} />);
  fireEvent.click(screen.getByRole("button", { name: "Queue no pressure regions for this case" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect(queue.mock.calls[0][0].change.before).toBe("not_present"); expect(queue.mock.calls[0][0].change.after).toBe("[]");
  expect(input.load_cases[1].primitive_loads).toEqual(model.load_cases[1].primitive_loads);
});
it("preserves explicit connector membership on 0.9.0 and never offers it on old documents", async () => {
  const current = structuredClone(model); current.schema_version = "0.9.0"; current.pressure_contract = V3;
  current.load_cases[0].pressure_regions![0].member_connector_ids = ["component:J"];
  const queue = vi.fn();
  render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: current.load_cases[0].id }} loadCaseId={current.load_cases[0].id} onQueueIntent={queue} />);
  expect(screen.getByLabelText("Region 1 member connectors")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Queue pressure regions" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect(JSON.parse(queue.mock.calls[0][0].change.after)[0].member_connector_ids).toEqual(["component:J"]);
  cleanup();
  // B7b: an old (retired-version) document is never offered it.
  const old = structuredClone(model); old.schema_version = "0.4.0";
  render(<PressureAuthoringPanel model={old} selection={{ type: "load", id: model.load_cases[0].id }} loadCaseId={model.load_cases[0].id} onQueueIntent={queue} />);
  expect(screen.queryByLabelText("Region 1 member connectors")).toBeNull();
});
it("allows explicit negative nu and does not synthesize G", async () => {
  const queue = vi.fn(); render(<MaterialConstitutiveForm model={model} selection={{ type: "material", id: model.materials![0].id }} onQueueIntent={queue} />);
  change("Poisson ratio nu value", "-0.2"); fireEvent.click(screen.getByRole("button", { name: "Queue constitutive properties" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const after = JSON.parse(queue.mock.calls[0][0].change.after); expect(after.poisson_ratio).toEqual({ value: -0.2, unit: "1" }); expect(after.shear_modulus).toBeUndefined();
});
it("preserves explicitly authored temperature-point nu", async () => {
  const input = structuredClone(model); input.materials![0].temperature_points = [{ id: "point:a", elastic_modulus: { value: 200, unit: "GPa" }, poisson_ratio: { value: -0.2, unit: "1" }, provenance: "synthetic" }];
  const queue = vi.fn(); render(<MaterialTemperatureForm model={input} selection={{ type: "material", id: input.materials![0].id }} onQueueIntent={queue} />);
  fireEvent.click(screen.getByRole("button", { name: "Queue temperature points" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect(JSON.parse(queue.mock.calls[0][0].change.after)[0].poisson_ratio).toEqual({ value: -0.2, unit: "1" });
});
/** G5 (DEL-07-03): the E/nu create form's optional material-level thermal expansion coefficient. */
function enterExactMaterial() {
  change("Exact material ID", "material:new"); change("Exact material label", "New");
  change("Constitutive basis", "homogeneous_isotropic_E_nu_v1");
  change("Elastic modulus E value", "200"); change("Elastic modulus E unit", "GPa");
  change("Poisson ratio nu value", "0.3"); change("Poisson ratio nu unit", "1");
  change("Constitutive provenance", "synthetic");
}
it("creates an E/nu material with an entered thermal expansion coefficient", async () => {
  const queue = vi.fn(); render(<PressureAuthoringPanel model={model} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  enterExactMaterial();
  change("Thermal expansion coefficient value", "1.2e-5"); change("Thermal expansion coefficient unit", "1/K");
  fireEvent.click(screen.getByRole("button", { name: "Queue exact material" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const intent = queue.mock.calls[0][0] as EditorOperationIntent;
  expect(intent.change.change_kind).toBe("create_material");
  expect(JSON.parse(intent.change.after).thermal_expansion_coefficient).toEqual({ value: 1.2e-5, unit: "1/K" });
});
it("leaves the coefficient absent when blank and refuses a half-entered one", async () => {
  const queue = vi.fn(); render(<PressureAuthoringPanel model={model} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  enterExactMaterial();
  change("Thermal expansion coefficient value", "1.2e-5"); change("Thermal expansion coefficient value", "");
  fireEvent.click(screen.getByRole("button", { name: "Queue exact material" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect(Object.hasOwn(JSON.parse(queue.mock.calls[0][0].change.after), "thermal_expansion_coefficient")).toBe(false);
  change("Exact material ID", "material:second"); change("Thermal expansion coefficient value", "1.2e-5");
  fireEvent.click(screen.getByRole("button", { name: "Queue exact material" }));
  expect(await screen.findByText(/thermal expansion coefficient unit is required/i)).toBeTruthy();
  expect(queue).toHaveBeenCalledOnce();
});
/** G5b (DEL-07-03): an existing E/nu material's coefficient is added, changed or removed with its constitutive inputs. */
it("adds, changes and removes an existing material's thermal expansion coefficient", async () => {
  const id = model.materials![0].id;
  expect(Object.hasOwn(model.materials![0], "thermal_expansion_coefficient")).toBe(false);
  const queue = vi.fn(); render(<MaterialConstitutiveForm model={model} selection={{ type: "material", id }} onQueueIntent={queue} />);
  change("Thermal expansion coefficient value", "1.2e-5"); change("Thermal expansion coefficient unit", "1/K");
  fireEvent.click(screen.getByRole("button", { name: "Queue constitutive properties" })); await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  const added = queue.mock.calls[0][0] as EditorOperationIntent;
  expect(added.change.field_path).toBe("constitutive_properties");
  expect(Object.hasOwn(JSON.parse(added.change.before), "thermal_expansion_coefficient")).toBe(false);
  expect(JSON.parse(added.change.after).thermal_expansion_coefficient).toEqual({ value: 1.2e-5, unit: "1/K" });
  cleanup();
  const withAlpha = structuredClone(model); withAlpha.materials![0].thermal_expansion_coefficient = { value: 1.2e-5, unit: "1/K" };
  const second = vi.fn(); render(<MaterialConstitutiveForm model={withAlpha} selection={{ type: "material", id }} onQueueIntent={second} />);
  expect((screen.getByLabelText("Thermal expansion coefficient value") as HTMLInputElement).value).toBe("0.000012");
  change("Thermal expansion coefficient value", "6.5e-6"); change("Thermal expansion coefficient unit", "1/degF");
  fireEvent.click(screen.getByRole("button", { name: "Queue constitutive properties" })); await waitFor(() => expect(second).toHaveBeenCalledOnce());
  const replaced = second.mock.calls[0][0] as EditorOperationIntent;
  expect(JSON.parse(replaced.change.before).thermal_expansion_coefficient).toEqual({ value: 1.2e-5, unit: "1/K" });
  expect(JSON.parse(replaced.change.after).thermal_expansion_coefficient).toEqual({ value: 6.5e-6, unit: "1/degF" });
  second.mockClear();
  fireEvent.click(screen.getByRole("button", { name: "Clear thermal expansion coefficient" }));
  fireEvent.click(screen.getByRole("button", { name: "Queue constitutive properties" })); await waitFor(() => expect(second).toHaveBeenCalledOnce());
  const removed = second.mock.calls[0][0] as EditorOperationIntent;
  expect(JSON.parse(removed.change.before).thermal_expansion_coefficient).toEqual({ value: 1.2e-5, unit: "1/K" });
  expect(Object.hasOwn(JSON.parse(removed.change.after), "thermal_expansion_coefficient")).toBe(false);
});
it("queues a single profile change as the Pressure profile, and says so", async () => {
  const queue = vi.fn();
  render(<PressureAuthoringPanel model={pressureFree()} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} />);
  change("Pressure profile", "exact_pressure_v3");
  fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  await waitFor(() => expect(queue).toHaveBeenCalledOnce());
  expect((queue.mock.calls[0][0] as EditorOperationIntent).change.field_label).toBe("Pressure profile");
  expect(await screen.findByText("Pressure profile queued for validation and review.")).toBeInTheDocument();
});
it("lists, under the activated line, what the document lacks before it will solve, by the names the tree shows", () => {
  const open = () => screen.queryByTestId("pressure-profile-open");
  const items = () => within(screen.getByTestId("pressure-profile-open")).getAllByRole("listitem").map(item => item.textContent);
  const current = withContract(V3);
  delete current.pipe_segments[0].section.corrosion_allowance;
  current.pipe_segments[0].label = "Riser";
  delete current.load_cases[1].pressure_regions;
  const caseName = current.load_cases[1].label || current.load_cases[1].id;
  expect(pressureOpenItems(current).map(item => [item.kind, item.id])).toEqual([
    ["allowance", current.pipe_segments[0].id], ["regions", current.load_cases[1].id]]);
  render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(screen.getByTestId("pressure-profile-line").textContent).toBe(
    "Load cases can carry pressure regions. Shear deformation in straight members is included (Timoshenko).");
  expect(within(open()!).getByText("This model will not solve until:")).toBeInTheDocument();
  expect(items()).toEqual(["Riser has not been given a corrosion allowance", `${caseName} has not been given pressure regions`]);
  cleanup();
  // An explicit zero allowance and an explicit empty regions list are given: nothing is open.
  const given = withContract(V3);
  given.pipe_segments[0].section.corrosion_allowance = { value: 0, unit: "m" };
  given.load_cases[1].pressure_regions = [];
  expect(pressureOpenItems(given)).toEqual([]);
  render(<PressureAuthoringPanel model={given} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(open()).toBeNull();
  cleanup();
  // A document without a pressure contract has no activated line and no open items.
  expect(pressureOpenItems(pressureFree())).toEqual([]);
  render(<PressureAuthoringPanel model={pressureFree()} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(open()).toBeNull();
  expect(screen.queryByTestId("pressure-profile-line")).toBeNull();
});
it("states the change of theory under the selector only where the pick differs, and queues a stated model's change with the activation", async () => {
  const line = () => screen.queryByTestId("pressure-shear-selection-line")?.textContent ?? null;
  const mount = (current: PreviewModel, onQueueBatch = vi.fn(async (_batch: unknown) => true), queue = vi.fn()) => {
    render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={queue} onQueueBatch={onQueueBatch} />);
    return { onQueueBatch, queue };
  };
  // A stated model: nothing at rest; a differing pick names both.
  for (const [stated, pick, said] of [
    ["euler_bernoulli", "timoshenko_annulus_energy_v1", "Model settings state Euler–Bernoulli. Queuing this changes it to Timoshenko."],
    ["timoshenko_annulus_energy_v1", "euler_bernoulli", "Model settings state Timoshenko. Queuing this changes it to Euler–Bernoulli."],
  ] as const) {
    const free = pressureFree(); free.model_settings = { ...free.model_settings, shear_model: stated };
    const { onQueueBatch, queue } = mount(free);
    expect(line()).toBeNull();
    change("Pressure profile", "exact_pressure_v3");
    change("Shear deformation in straight members", pick);
    expect(line()).toBe(said);
    fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
    await waitFor(() => expect(onQueueBatch).toHaveBeenCalledOnce());
    const batch = onQueueBatch.mock.calls[0][0] as { operations: EditorOperationIntent[] };
    expect(batch.operations.map(op => [op.change.field_path, op.change.after])).toEqual([
      ["model_settings.shear_model", pick], ["pressure_profile", JSON.stringify({ schema_version: "0.9.0", pressure_contract: pick === "euler_bernoulli" ? V3_EB : V3 })]]);
    expect(queue).not.toHaveBeenCalled();
    expect(await screen.findByTestId("pressure-shear-batch-notice")).toHaveTextContent(/^Shear deformation change and pressure profile queued for validation and review\.$/);
    change("Shear deformation in straight members", stated);
    expect(line()).toBeNull();
    cleanup();
  }
  // No stated model: the selector starts at Timoshenko and says what activation changes; Euler–Bernoulli says nothing.
  mount(pressureFree());
  expect(line()).toBe("This document solves as Euler–Bernoulli today. Activating the pressure contract changes its straight members to Timoshenko.");
  change("Shear deformation in straight members", "euler_bernoulli");
  expect(line()).toBeNull();
  cleanup();
  // A document on the exact route says nothing.
  mount(withContract(V3_EB));
  change("Shear deformation in straight members", "timoshenko_annulus_energy_v1");
  expect(line()).toBeNull();
});
it("is the region named by its heading, Pressure, with the profile field still Pressure profile", () => {
  const view = render(<PressureAuthoringPanel model={model} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  const region = screen.getByRole("region", { name: "Pressure" });
  expect(within(region).getByRole("heading", { level: 3 }).textContent).toBe("Pressure");
  expect(within(region).getByLabelText("Pressure profile")).toBeInTheDocument();
  expect(view.container.textContent).not.toContain("Pressure mechanics profile");
  expect(screen.queryByRole("region", { name: "Exact pressure authoring" })).toBeNull();
});
it("counts the load cases with pressure regions by the solve's own test, and says nothing when every case has some", () => {
  const count = () => screen.queryByTestId("pressure-regions-count")?.textContent ?? null;
  const mount = (current: PreviewModel) => { cleanup(); render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />); };
  // One case with a region, one stating none.
  const some = withContract(V3);
  expect(pressureRegionsCountLine(some)).toBe("1 of 2 load cases have pressure regions.");
  mount(some);
  expect(count()).toBe("1 of 2 load cases have pressure regions.");
  // None: a case not given regions and a case stating none count alike.
  const none = withContract(V3); none.load_cases[0].pressure_regions = []; delete none.load_cases[1].pressure_regions;
  mount(none);
  expect(count()).toBe("No load case has a pressure region yet.");
  // A region at zero pressure counts, as it does for the solve.
  const all = withContract(V3);
  all.load_cases[1].pressure_regions = [{ ...structuredClone(all.load_cases[0].pressure_regions![0]), id: "region:zero", pressure: { value: 0, unit: "kPa" } }];
  expect(pressureRegionsCountLine(all)).toBeNull();
  mount(all);
  expect(count()).toBeNull();
  // A document without the current profile says nothing.
  expect(pressureRegionsCountLine(pressureFree())).toBeNull();
  mount(pressureFree());
  expect(count()).toBeNull();
});
it("makes each case the open items name a press that selects the case, where the load manager gives one", () => {
  const current = withContract(V3); delete current.load_cases[1].pressure_regions;
  const name = `${current.load_cases[1].label || current.load_cases[1].id} has not been given pressure regions`;
  const onSelect = vi.fn();
  render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} onSelect={onSelect} />);
  fireEvent.click(screen.getByRole("button", { name }));
  expect(onSelect).toHaveBeenCalledExactlyOnceWith({ type: "load", id: current.load_cases[1].id });
  cleanup();
  // Without one, the item is text.
  render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: model.load_cases[0].id }} onQueueIntent={vi.fn()} />);
  expect(screen.queryByRole("button", { name })).toBeNull();
  expect(screen.getByText(name)).toBeInTheDocument();
});
it("states under the regions heading what the case has and what a region is, and offers to state none only where it is not stated", async () => {
  const mount = (current: PreviewModel, index: number, queue = vi.fn()) => {
    cleanup();
    render(<PressureAuthoringPanel model={current} selection={{ type: "load", id: current.load_cases[index].id }} loadCaseId={current.load_cases[index].id} onQueueIntent={queue} />);
    const regions = within(screen.getByRole("region", { name: "Case pressure regions" }));
    const paragraphs = screen.getByRole("region", { name: "Case pressure regions" }).querySelectorAll(":scope > p");
    return { queue, regions, paragraphs: [...paragraphs].map(p => p.textContent) };
  };
  // Not given: the fact, the definition, and an enabled press that states none.
  const unstated = structuredClone(model); delete unstated.load_cases[1].pressure_regions;
  expect(pressureRegionsFact(unstated.load_cases[1])).toBe("This case has not been given pressure regions.");
  let view = mount(unstated, 1);
  expect(view.paragraphs).toEqual(["This case has not been given pressure regions.", PRESSURE_REGION_DEFINITION]);
  expect(PRESSURE_REGION_DEFINITION).toBe("A region is one unbranched, equal-bore run of pipe (and any inline expansion-joint connector) between its two terminals, changing direction only at realized bends.");
  fireEvent.click(view.regions.getByRole("button", { name: "Queue no pressure regions for this case" }));
  await waitFor(() => expect(view.queue).toHaveBeenCalledOnce());
  // Stated none: the fact, and nothing to press.
  view = mount(model, 1);
  expect(view.paragraphs[0]).toBe("This case carries no pressure: it has no pressure regions.");
  expect(view.regions.getByRole("button", { name: "Queue no pressure regions for this case" })).toBeDisabled();
  // Regions: the count; removing the last row offers to state none.
  view = mount(model, 0);
  expect(view.paragraphs[0]).toBe("1 pressure region.");
  expect(pressureRegionsFact({ ...model.load_cases[0], pressure_regions: [model.load_cases[0].pressure_regions![0], model.load_cases[0].pressure_regions![0]] })).toBe("2 pressure regions.");
  expect(view.regions.getByRole("button", { name: "Queue pressure regions" })).toBeEnabled();
  fireEvent.click(view.regions.getByRole("button", { name: "Remove region 1" }));
  expect(view.regions.getByRole("button", { name: "Queue no pressure regions for this case" })).toBeEnabled();
  // The old rules paragraph is gone.
  for (const gone of ["Terminal order and closure transfer are user-authored.", "The solver checks continuity", "refused as a mitre", "No pressure-region declaration has been applied.", "applied regions."]) {
    expect(screen.getByRole("region", { name: "Case pressure regions" }).textContent).not.toContain(gone);
  }
});
/** The batch path's guards: a pick that differs from the stated model, with canonicalization held until released. */
describe("the shear change and activation batch", () => {
  const stated = () => { const free = pressureFree(); free.model_settings = { ...free.model_settings, shear_model: "euler_bernoulli" }; return free; };
  let release: () => void = () => undefined;
  beforeEach(() => {
    const gate = new Promise<void>(resolve => { release = resolve; });
    vi.mocked(canonicalJsonString).mockImplementation(async (value: unknown) => { await gate; return JSON.stringify(value); });
  });
  afterEach(() => {
    release();
    vi.mocked(canonicalJsonString).mockImplementation(async (value: unknown) => JSON.stringify(value));
  });
  const props = (model: PreviewModel, onQueueBatch: (batch: unknown) => Promise<boolean | undefined>, epoch = 1) =>
    ({ model, selection: { type: "load" as const, id: model.load_cases[0].id }, onQueueIntent: vi.fn(), onQueueBatch, preparationEpoch: epoch });
  const pick = () => { change("Pressure profile", "exact_pressure_v3"); change("Shear deformation in straight members", "timoshenko_annulus_energy_v1"); };
  const press = () => fireEvent.click(screen.getByRole("button", { name: "Queue pressure profile" }));
  const notice = () => screen.queryByTestId("pressure-shear-batch-notice");

  it("submits once when pressed twice while the batch is formed, and is disabled meanwhile", async () => {
    const onQueueBatch = vi.fn(async () => true);
    const model = stated();
    render(<PressureAuthoringPanel {...props(model, onQueueBatch)} />);
    pick();
    press();
    expect(screen.getByRole("button", { name: "Queue pressure profile" })).toBeDisabled();
    press();
    await act(async () => { release(); });
    await waitFor(() => expect(onQueueBatch).toHaveBeenCalledTimes(1));
    expect(await screen.findByTestId("pressure-shear-batch-notice")).toHaveTextContent("Shear deformation change and pressure profile queued for validation and review.");
    expect(screen.getByRole("button", { name: "Queue pressure profile" })).toBeEnabled();
  });

  it("submits nothing after unmount with its document replaced, or once the preparation epoch moved, while the batch was formed", async () => {
    const onQueueBatch = vi.fn(async () => true);
    const model = stated();
    // DEL-07-11 repair d: a closed form's batch is refused where the form cannot tell that it still stands (its
    // document replaced); the session's project generation moves when the form unmounts.
    let generation = 0;
    const session = createHandOvers(() => false, () => {}, () => generation, () => model);
    const view = render(<HandOverContext.Provider value={session}><PressureAuthoringPanel {...props(model, onQueueBatch)} /></HandOverContext.Provider>);
    pick();
    press();
    view.unmount();
    generation += 1;
    await act(async () => { release(); });
    expect(onQueueBatch).not.toHaveBeenCalled();
    // The epoch moves before the batch is formed: refused, and said.
    const gate = new Promise<void>(resolve => { release = resolve; });
    vi.mocked(canonicalJsonString).mockImplementation(async (value: unknown) => { await gate; return JSON.stringify(value); });
    const second = render(<PressureAuthoringPanel {...props(model, onQueueBatch, 1)} />);
    pick();
    press();
    second.rerender(<PressureAuthoringPanel {...props(model, onQueueBatch, 2)} />);
    await act(async () => { release(); });
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("The model or pending changes changed. Review this choice and queue it again."));
    expect(onQueueBatch).not.toHaveBeenCalled();
    expect(notice()).toBeNull();
  });

  it("says the batch was queued only when it was registered, and a later single change clears that", async () => {
    const model = stated();
    for (const answer of [false, undefined]) {
      const refused = vi.fn(async () => answer);
      render(<PressureAuthoringPanel {...props(model, refused)} />);
      pick();
      press();
      await act(async () => { release(); });
      await waitFor(() => expect(refused).toHaveBeenCalledOnce());
      expect(notice()).toBeNull();
      cleanup();
    }
    const registered = vi.fn(async () => true);
    const queue = vi.fn();
    render(<PressureAuthoringPanel {...props(model, registered)} onQueueIntent={queue} />);
    pick();
    press();
    await act(async () => { release(); });
    expect(await screen.findByTestId("pressure-shear-batch-notice")).toBeInTheDocument();
    // Back to the stated model: a single profile change, and the batch notice goes.
    change("Shear deformation in straight members", "euler_bernoulli");
    press();
    expect(notice()).toBeNull();
    await waitFor(() => expect(queue).toHaveBeenCalledOnce());
    expect(await screen.findByText("Pressure profile queued for validation and review.")).toBeInTheDocument();
    // And a batch clears the single change's notice: one notice at a time.
    change("Shear deformation in straight members", "timoshenko_annulus_energy_v1");
    press();
    expect(screen.queryByText("Pressure profile queued for validation and review.")).toBeNull();
    await waitFor(() => expect(registered).toHaveBeenCalledTimes(2));
    expect(await screen.findByTestId("pressure-shear-batch-notice")).toBeInTheDocument();
  });
});
