// Rule R1 of the second round of pull request 639: a draft belongs to one document; the drafts of the
// Hydrostatic test section and the Conditions control also belong to one case, one stored value and one mode
// of their control. Through the mounted application (the first reviewer's File > Open transactions,
// with the native file reply emulated): an unqueued test mark, an unqueued contents key and a load's unqueued
// magnitude typed in one model document do not survive opening another document with the same case and the
// same stored values, nor creating a new document (File > New blank); Save as New Local Project keeps the
// session's document, its pending changes and its drafts. Within one document, those two forms' drafts
// are reseeded when their mode changes and kept across a change that leaves their case and stored value alone.
// Invented reference-system data.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import base from "../../../../../fixtures/reference_system/reference_system.json";
import { App } from "../../App";
import type { PreviewModel } from "../../types";
import { ConditionUseControl } from "../condition-sets/ConditionUseControl";
import { HydrostaticTestControl } from "./HydrostaticTestControl";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const HYD = "load:RS-HYD";
const menu = (command: string) => act(() => window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: command })));

afterEach(() => {
  cleanup();
  invokeMock.mockReset();
  delete (window as Json).__TAURI_INTERNALS__;
});

/** The reference system as project `id`, with RS-HYD unmarked (or marked) and without its contents use. */
function documentNamed(id: string, marked: boolean): PreviewModel {
  const model = structuredClone(base) as Json;
  model.project.id = id;
  model.project.name = id;
  const hyd = model.load_cases.find((item: Json) => item.id === HYD);
  if (!marked) delete hyd.test_condition;
  delete hyd.condition_use;
  return model;
}

/** The application with File > Open answering with `current()`; returns `open`, which opens it and shows RS-HYD. */
async function application(current: () => PreviewModel) {
  invokeMock.mockImplementation((command: string) => {
    if (command === "open_model_document_file") return Promise.resolve({ outcome: "opened", file_name: `${current().project.name}.json`, byte_count: 1, schema_status: "current", document: current() });
    if (command === "sync_native_shell_state") return Promise.resolve(null);
    return Promise.reject(new Error(`not answered by this test: ${command}`));
  });
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  (window as Json).__TAURI_INTERNALS__ = {};
  return async function open() {
    menu("file.open-model");
    await waitFor(() => expect(screen.getByTestId("local-project-message")).toHaveTextContent(`Opened model document ${current().project.name}.json`));
    return showCase();
  };
}
async function showCase() {
  menu("view.section.loads");
  const manager = within(await screen.findByTestId("workspace-section-loads")).getByTestId("load-case-manager");
  fireEvent.click(within(manager).getByTestId(`load-manager-case-${HYD}`));
  await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
  return within(manager);
}

describe("rule R1: no unqueued draft crosses a document", () => {
  it("drops an unqueued test mark when another model document with the same case and stored test is opened", async () => {
    let current = documentNamed("open:First", false);
    const open = await application(() => current);
    let page = await open();
    fireEvent.click(page.getByTestId("load-hydrostatic-test-mark"));
    fireEvent.click(page.getByTestId("load-hydrostatic-test-held-none"));
    expect(page.getByTestId("load-hydrostatic-test-queue")).toBeEnabled();
    current = documentNamed("open:Second", false);
    page = await open();
    expect(page.getByTestId("load-hydrostatic-test-current")).toHaveTextContent("is not marked as a hydrostatic test case");
    expect(page.getByTestId("load-hydrostatic-test-mark")).not.toBeChecked();
    expect(page.getByTestId("load-hydrostatic-test-held-none")).not.toBeChecked();
    expect(page.getByTestId("load-hydrostatic-test-queue")).toBeDisabled();
  }, 120000);

  it("drops an unqueued contents key when another model document with the same case and stored use is opened", async () => {
    let current = documentNamed("open:First", true);
    const open = await application(() => current);
    let page = await open();
    fireEvent.change(page.getByTestId("load-condition-use-contents"), { target: { value: "RS-HYD-TEST" } });
    expect(page.getByTestId("load-condition-use-contents")).toHaveValue("RS-HYD-TEST");
    current = documentNamed("open:Second", true);
    page = await open();
    expect(page.getByTestId("load-condition-use-current")).toHaveTextContent("This case uses no conditions.");
    expect(page.getByTestId("load-condition-use-contents")).toHaveValue("");
    expect(page.getByTestId("load-condition-use-queue")).toBeDisabled();
  }, 120000);

  it("drops a load's unqueued magnitude, one of the panel's own drafts, when another model document is opened", async () => {
    let current = documentNamed("open:First", true);
    const open = await application(() => current);
    let page = await open();
    const loadId = String((current.load_cases.find((item) => item.id === HYD)!.primitive_loads![0] as Json).id);
    fireEvent.click(page.getByTestId(`load-manager-primitive-${loadId}`));
    const stored = (page.getByTestId("load-manager-magnitude-value") as HTMLInputElement).value;
    fireEvent.change(page.getByTestId("load-manager-magnitude-value"), { target: { value: "-123" } });
    expect(page.getByTestId("load-manager-magnitude-value")).toHaveValue("-123");
    current = documentNamed("open:Second", true);
    page = await open();
    fireEvent.click(page.getByTestId(`load-manager-primitive-${loadId}`));
    expect(page.getByTestId("load-manager-magnitude-value")).toHaveValue(stored);
  }, 120000);

  it("drops an unqueued test mark when a new document is created (File > New blank), so reopening the first shows none", async () => {
    const current = documentNamed("open:First", false);
    const open = await application(() => current);
    let page = await open();
    fireEvent.click(page.getByTestId("load-hydrostatic-test-mark"));
    fireEvent.click(page.getByTestId("load-hydrostatic-test-held-none"));
    // The blank document is made in the browser path.
    delete (window as Json).__TAURI_INTERNALS__;
    menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("project-units-create"));
    await waitFor(() => expect(screen.getByTestId("toolbar-project-name")).toHaveTextContent("Blank Local Model"));
    (window as Json).__TAURI_INTERNALS__ = {};
    page = await open();
    expect(page.getByTestId("load-hydrostatic-test-mark")).not.toBeChecked();
    expect(page.getByTestId("load-hydrostatic-test-queue")).toBeDisabled();
  }, 120000);

  it("keeps an unqueued test mark through Save as New Local Project, which keeps the session's document and its pending changes", async () => {
    const current = documentNamed("open:First", false);
    const open = await application(() => current);
    let page = await open();
    fireEvent.click(page.getByTestId("load-hydrostatic-test-mark"));
    fireEvent.click(page.getByTestId("load-hydrostatic-test-held-none"));
    delete (window as Json).__TAURI_INTERNALS__;
    menu("file.new-local");
    await waitFor(() => expect(screen.getByTestId("local-project-message")).toHaveTextContent("Created local browser-preview project snapshot"), { timeout: 20000 });
    page = await showCase();
    expect(page.getByTestId("load-hydrostatic-test-mark")).toBeChecked();
    expect(page.getByTestId("load-hydrostatic-test-held-none")).toBeChecked();
  }, 120000);
});

describe("rule R1 within one document", () => {
  const model = () => documentNamed("within", true);
  it("keeps an unqueued draft across a change that leaves its case and stored value alone", () => {
    const first = model();
    const caseOf = (doc: PreviewModel) => doc.load_cases.find((item) => item.id === HYD)!;
    const view = render(<HydrostaticTestControl model={first} loadCase={caseOf(first)} onQueueIntent={() => undefined} />);
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-held-none"));
    // Another case's label changed: a new model, the same case and stored test.
    const second = structuredClone(first);
    second.load_cases.find((item) => item.id === "load:RS-SUS")!.label = "renamed";
    view.rerender(<HydrostaticTestControl model={second} loadCase={caseOf(second)} onQueueIntent={() => undefined} />);
    expect(screen.getByTestId("load-hydrostatic-test-held-none")).toBeChecked();
  });
  it("reseeds the contents key when the test is cleared and marked again with the use unchanged (reviewer D's D6c)", () => {
    const first = model();
    const caseOf = (doc: PreviewModel) => doc.load_cases.find((item) => item.id === HYD)!;
    const view = render(<ConditionUseControl model={first} loadCase={caseOf(first)} onQueueIntent={() => undefined} />);
    fireEvent.change(screen.getByTestId("load-condition-use-contents"), { target: { value: "RS-HYD-TEST" } });
    const cleared = structuredClone(first);
    delete caseOf(cleared).test_condition;
    view.rerender(<ConditionUseControl model={cleared} loadCase={caseOf(cleared)} onQueueIntent={() => undefined} />);
    expect(screen.queryByTestId("load-condition-use-contents")).toBeNull();
    const marked = structuredClone(cleared);
    caseOf(marked).test_condition = { kind: "hydrostatic", held_supports: "none" };
    view.rerender(<ConditionUseControl model={marked} loadCase={caseOf(marked)} onQueueIntent={() => undefined} />);
    expect(screen.getByTestId("load-condition-use-contents")).toHaveValue("");
  });
});
