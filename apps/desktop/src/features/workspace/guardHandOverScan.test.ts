import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import ts from "typescript";
import { describe, expect, it } from "vitest";

// Rule 2 (DEL-07-11 REQ-006, `handOvers.ts`): a form that queues a change after an await (an engine check,
// a hash, a build) declares its work in hand with `useHandOver()` and does that work inside `handOver(…)`,
// so the session is busy from the press and a closed form's draft is said, not dropped. This scan finds the
// next form that queues after an await outside it.
//
// What it finds: in every source file under src (tests excepted), a call to a queue handler (a callee named
// on…Queue…/handleQueue…, such as onQueueIntent, onQueueBatch, handleQueueOperationBatch, or registerBatch
// or queueBatch, called bare or as a property) that some await in the same function precedes, and that is
// not inside the callback given to handOver(…), nor in a named function the file passes to
// handOver(…) and references nowhere else.
// What it cannot find: a handler passed or called under another name (an alias, a prop renamed `submit`); a
// wait written as a promise chain (.then) rather than await; an await in a caller before it calls a helper
// that queues synchronously (the await and the call in different functions); a queue call deferred into a
// timer or event callback. Reviews of a new producer still ask whether it declares its work in hand.

const QUEUE_HANDLER = /^(on[A-Za-z]*Queue[A-Za-z]*|handleQueue[A-Za-z]*|registerBatch|queueBatch)$/;
const HAND_OVER = new Set(["handOver"]);
// The session registers what it is handed (`registerOperationBatch` accounts for itself, nested in the
// producer's hand-over or begun at its own gate), and the agent's proposal is accounted by `BeginHandOver`.
const ACCOUNTED_ELSEWHERE = new Set(["features/workspace/workspaceSession.ts", "features/workspace/handOvers.ts", "services/embeddedAgentSession.ts"]);

type Finding = { file: string; line: number; call: string };

const calleeName = (call: ts.CallExpression): string | null => {
  const callee = call.expression;
  if (ts.isIdentifier(callee)) return callee.text;
  if (ts.isPropertyAccessExpression(callee)) return callee.name.text;
  return null;
};
const isFunction = (node: ts.Node): node is ts.FunctionLikeDeclaration =>
  ts.isFunctionDeclaration(node) || ts.isFunctionExpression(node) || ts.isArrowFunction(node) || ts.isMethodDeclaration(node);

/** The awaits a function makes itself (not those of functions nested in it). */
function ownAwaits(fn: ts.FunctionLikeDeclaration): ts.Node[] {
  const at: ts.Node[] = [];
  const visit = (node: ts.Node) => {
    if (node !== fn && isFunction(node)) return;
    if (ts.isAwaitExpression(node) || (ts.isForOfStatement(node) && node.awaitModifier)) at.push(node);
    ts.forEachChild(node, visit);
  };
  if (fn.body) visit(fn.body);
  return at;
}

/** An await the queue call waits on before it runs: one earlier in the function, or one in the call's own
 * arguments; not the await of the call's own result (`await onQueueBatch(batch)`). */
const waitsBefore = (wait: ts.Node, call: ts.Node) =>
  wait.getStart() < call.getEnd() && !(wait.getStart() <= call.getStart() && call.getEnd() <= wait.getEnd());

function insideHandOver(node: ts.Node): boolean {
  for (let at: ts.Node | undefined = node.parent; at; at = at.parent) {
    if (ts.isCallExpression(at) && HAND_OVER.has(calleeName(at) ?? "") && at.arguments.some((argument) => argument.pos <= node.pos && node.end <= argument.end)) return true;
  }
  return false;
}

/** Named functions run only as a hand-over: passed to handOver(…) by name and referenced nowhere else. */
function runOnlyAsHandOver(source: ts.SourceFile): Set<string> {
  const passed = new Set<string>();
  const uses = new Map<string, number>();
  const visit = (node: ts.Node) => {
    if (ts.isCallExpression(node) && HAND_OVER.has(calleeName(node) ?? "")) {
      for (const argument of node.arguments) if (ts.isIdentifier(argument)) passed.add(argument.text);
    }
    if (ts.isIdentifier(node) && !(node.parent && (ts.isFunctionDeclaration(node.parent) || ts.isVariableDeclaration(node.parent)) && node.parent.name === node)) {
      uses.set(node.text, (uses.get(node.text) ?? 0) + 1);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return new Set([...passed].filter((name) => uses.get(name) === 1));
}

const functionName = (fn: ts.Node): string | null =>
  ts.isFunctionDeclaration(fn) && fn.name ? fn.name.text
    : (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn)) && ts.isVariableDeclaration(fn.parent) && ts.isIdentifier(fn.parent.name) ? fn.parent.name.text : null;

export function queuesAfterAwaitWithoutHandOver(file: string, text: string): Finding[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const findings: Finding[] = [];
  const handedOver = runOnlyAsHandOver(source);
  const visit = (node: ts.Node) => {
    if (ts.isCallExpression(node)) {
      const name = calleeName(node);
      if (name && QUEUE_HANDLER.test(name) && !insideHandOver(node)) {
        let fn: ts.Node | undefined = node.parent;
        while (fn && !isFunction(fn)) fn = fn.parent;
        if (fn && !handedOver.has(functionName(fn) ?? "") && ownAwaits(fn as ts.FunctionLikeDeclaration).some((wait) => waitsBefore(wait, node))) {
          findings.push({ file, line: source.getLineAndCharacterOfPosition(node.getStart()).line + 1, call: name });
        }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return findings;
}

function sources(dir: string, root: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === "node_modules" ? [] : sources(path, root);
    return /\.(ts|tsx)$/.test(entry.name) && !/\.test\.(ts|tsx)$/.test(entry.name) && !entry.name.endsWith(".d.ts") ? [relative(root, path)] : [];
  });
}

describe("rule 2: every form that queues after an await declares its work in hand (useHandOver)", () => {
  it("finds one, and passes the same form inside handOver (the scan's own check)", () => {
    const form = `
      export function Form({ onQueueBatch }) {
        const handOver = useHandOver();
        async function bad() { const batch = await build(); onQueueBatch(batch); }
        async function propsBad(props) { await check(); props.onQueueIntent(intent); }
        async function good() { return handOver(async (attempt) => { const batch = await build(); onQueueBatch(batch); }); }
        async function before() { onQueueBatch(batch); await settle(); }
        function sync() { onQueueBatch(batch); }
        async function named() { return handOver(taken); }
        async function taken() { await build(); onQueueBatch(batch); }
        async function namedAndCalled() { await handOver(twice); await twice(); }
        async function twice() { await build(); onQueueBatch(batch); }
        async function awaitsItsOwnResult() { await onQueueBatch(batch); }
        async function argumentAwaited() { onQueueBatch(await build()); }
      }`;
    expect(queuesAfterAwaitWithoutHandOver("invented/Form.tsx", form).map(({ line, call }) => [line, call])).toEqual([[4, "onQueueBatch"], [5, "onQueueIntent"], [12, "onQueueBatch"], [14, "onQueueBatch"]]);
  });

  it("no source under src queues a change after an await outside handOver", () => {
    const root = resolve(process.cwd(), "src");
    const files = sources(root, root).filter((file) => !ACCOUNTED_ELSEWHERE.has(file));
    expect(files.length).toBeGreaterThan(100);
    const findings = files.flatMap((file) => queuesAfterAwaitWithoutHandOver(file, readFileSync(join(root, file), "utf8")));
    expect(findings).toEqual([]);
  });
});

// Repair d: whether a form is shown decides only where a refusal is said, never whether to queue. Every form on
// the hand-over reads `attempt.stands()` (document replaced, or closed with the model changed) before it queues;
// `attempt.shown()` appears only where it routes a message (in the form, or beside the review queue).
describe("repair d: shown routes a refusal; stands decides it", () => {
  const root = resolve(process.cwd(), "src");
  const files = sources(root, root).filter((file) => !ACCOUNTED_ELSEWHERE.has(file));
  const forms = files.filter((file) => /\bhandOver\(/.test(readFileSync(join(root, file), "utf8")));
  // usePreparation (the self-weight plan) drops its prepared batch once its form unmounts and says so
  // (PREPARATION_SUPERSEDED): it never queues what a closed form prepared, whatever happened meanwhile.
  const DROPS_ON_UNMOUNT = new Set(["features/self-weight-authoring/SelfWeightPlanPanel.tsx"]);

  it("every form that hands over reads stands() before it queues", () => {
    expect(forms.length).toBeGreaterThanOrEqual(13);
    const missing = forms.filter((file) => !DROPS_ON_UNMOUNT.has(file)).filter((file) => {
      const text = readFileSync(join(root, file), "utf8");
      const stands = text.indexOf(".stands()");
      const queues = text.search(/attempt\.within\(|\.within\(\(\) => current\.onQueue/);
      return stands < 0 || (queues >= 0 && stands > queues);
    });
    expect(missing).toEqual([]);
  });

  it("attempt.shown() appears only where it routes a message", () => {
    const readers = files.flatMap((file) => {
      const text = readFileSync(join(root, file), "utf8");
      return [...text.matchAll(/attempt\.shown\(\)/g)].map((match) => `${file}: ${text.slice(text.lastIndexOf("\n", match.index!) + 1, text.indexOf("\n", match.index!)).trim()}`);
    });
    expect(readers).toEqual([
      "features/geometry-tools/batchFormSupport.tsx: if (!attempt.shown() || epoch === latest.current.epoch) attempt.notQueued(error instanceof Error ? error.message : String(error), setFeedback);",
      "features/model-tree/runSheet/RunSheet.tsx: const notQueued = (message: string) => { if (attempt.shown()) announce(message); else attempt.notQueued(`the run sheet's rows: ${message}`); };"
    ]);
  });

  it("the forms on the hand-over include the hydrostatic test and condition-use controls, through the engine-checked queue", () => {
    for (const file of ["features/load-cases/HydrostaticTestControl.tsx", "features/load-cases/ConditionUseControl.tsx"]) {
      const path = files.find((candidate) => candidate.endsWith(file.split("/").at(-1)!));
      expect(path, file).toBeDefined();
      expect(readFileSync(join(root, path!), "utf8")).toMatch(/useEngineCheckedQueue\(/);
    }
    expect(forms).toContain("features/condition-sets/engineCheckedQueue.tsx");
  });
});

// L1: the direct Apply is one more producer of work in hand. It changes the model without passing a queue sink, so
// it is accounted (`account()`, ungated, counted by active and idle) rather than handed over at the gate. The scan
// finds every account() in the product's source: the direct Apply's, and no other.
// A (round four), with L1: every function that publishes a model after an await holds it from the press until the
// model holds the change: the one account (`handOvers.current.account()`, taken before its first await and ended in
// its finally), the review queue (its registration leaves the queue only in the synchronous block that publishes), or
// the project operation (a replacing command, which owns the session). The scan finds every call of `publishModel` and
// `commitModel` in the source by search. A call in a function that awaits nothing before it is synchronous there: its
// function's own callers are read in turn, by the same rule, up to a function no source calls (a press) or the first
// load. A site reached after an await that holds none of the three fails, whatever its name.
export type PublishSite = { site: string; hold: "account" | "queue" | "project operation" | "first load" | "press" | "none" };
export function publishSites(files: ReadonlyArray<{ file: string; text: string }>): PublishSite[] {
  const parsed = files.map(({ file, text }) => ({ file, text, source: ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS) }));
  const callsOf = (name: string) => parsed.flatMap(({ file, source }) => {
    const found: Array<{ file: string; source: ts.SourceFile; call: ts.CallExpression }> = [];
    const visit = (node: ts.Node) => {
      if (ts.isCallExpression(node) && calleeName(node) === name) found.push({ file, source, call: node });
      ts.forEachChild(node, visit);
    };
    visit(source);
    return found;
  });
  const enclosing = (node: ts.Node): ts.FunctionLikeDeclaration | null => {
    for (let at: ts.Node | undefined = node.parent; at; at = at.parent) if (isFunction(at)) return at as ts.FunctionLikeDeclaration;
    return null;
  };
  const bodyText = (fn: ts.FunctionLikeDeclaration) => fn.body?.getText() ?? "";
  const holds = (fn: ts.FunctionLikeDeclaration, call: ts.Node, file: string): PublishSite["hold"] => {
    const text = bodyText(fn);
    const firstAwait = ownAwaits(fn).filter((wait) => !offPath(wait, call, fn)).sort((a, b) => a.getStart() - b.getStart())[0];
    const at = (needle: string) => { const index = text.indexOf(needle); return index < 0 ? -1 : fn.body!.getStart() + index; };
    const account = at("handOvers.current.account()");
    if (account >= 0 && firstAwait && account < firstAwait.getStart() && /finally \{\s*accounted\(\);/.test(text)) return "account";
    const owner = Math.max(at("acquireProjectOperation("), file.endsWith("useModelStateHistory.ts") ? at("= begin();") : -1);
    if (owner >= 0 && owner < call.getStart()) return "project operation";
    const removal = at("setQueuedBatches((current) => current.filter((candidate) => candidate.key !== entry.key))");
    if (removal > call.getStart() && !ownAwaits(fn).some((wait) => wait.getStart() > call.getStart() && wait.getStart() < removal)) return "queue";
    return "none";
  };
  const sites: PublishSite[] = [];
  const seen = new Set<string>();
  const ASYNC_CALLBACK = new Set(["then", "catch", "finally", "setTimeout", "setInterval", "queueMicrotask", "requestAnimationFrame"]);
  const isAsyncCallback = (fn: ts.FunctionLikeDeclaration) =>
    Boolean(fn.modifiers?.some((modifier) => modifier.kind === ts.SyntaxKind.AsyncKeyword)) ||
    (ts.isCallExpression(fn.parent) && ASYNC_CALLBACK.has(calleeName(fn.parent) ?? ""));
  const nameOf = (fn: ts.FunctionLikeDeclaration) => functionName(fn) ?? (fn.name && ts.isIdentifier(fn.name) ? fn.name.text : null);
  const within = (node: ts.Node, outer: ts.Node) => outer.getStart() <= node.getStart() && node.getEnd() <= outer.getEnd();
  // An await in an if-block that ends by returning, and does not hold the publish, is not on the path to it.
  const offPath = (wait: ts.Node, at: ts.Node, fn: ts.Node) => {
    for (let node: ts.Node | undefined = wait.parent; node && node !== fn; node = node.parent) {
      if (ts.isIfStatement(node) && within(wait, node.thenStatement) && !within(at, node.thenStatement)) {
        const then = node.thenStatement;
        const last = ts.isBlock(then) ? then.statements.at(-1) : then;
        if (last && ts.isReturnStatement(last)) return true;
      }
    }
    return false;
  };
  const follow = (name: string, depth: number) => {
    for (const { file, source, call } of callsOf(name)) {
      let at: ts.Node = call;
      let fn = enclosing(call);
      // A synchronous callback (not a promise's continuation, not async) runs in its enclosing function's turn.
      while (fn && !nameOf(fn) && !isAsyncCallback(fn)) { at = fn; fn = enclosing(fn); }
      if (!fn) continue;
      const fnName = nameOf(fn);
      if (fnName === name) continue; // its own declaration
      const line = source.getLineAndCharacterOfPosition(call.getStart()).line + 1;
      const site = `${file}:${line} ${name} in ${fnName ?? "(a callback)"}`;
      if (seen.has(site)) continue;
      seen.add(site);
      if (!fnName) {
        // A promise's continuation holds by itself: the first load at mount is the one such site.
        const effect = source.text.slice(Math.max(0, fn.getStart() - 400), fn.getStart());
        sites.push({ site, hold: /Promise\.all\(\[loadPreviewModel\(\)/.test(effect) ? "first load" : holds(fn, at, file) });
        continue;
      }
      const awaited = ownAwaits(fn).some((wait) => waitsBefore(wait, at) && !offPath(wait, at, fn!));
      if (awaited) { sites.push({ site, hold: holds(fn, at, file) }); continue; }
      // Synchronous where it is: read through its own callers.
      const callers = callsOf(fnName).filter(({ call: inner }) => { const owner = enclosing(inner); return !(owner && nameOf(owner) === fnName); });
      if (callers.length === 0 || depth > 8) { sites.push({ site, hold: "press" }); continue; }
      follow(fnName, depth + 1);
    }
  };
  follow("publishModel", 0);
  follow("commitModel", 0);
  return sites;
}

describe("A and L1: every function that publishes a model after an await holds it until the model holds the change", () => {
  const root = resolve(process.cwd(), "src");
  const files = sources(root, root).map((file) => ({ file, text: readFileSync(join(root, file), "utf8") }));
  const sites = publishSites(files);
  it("no publish site reached after an await is unheld", () => {
    expect(sites.length).toBeGreaterThan(8);
    expect(sites.filter((site) => site.hold === "none")).toEqual([]);
  });
  it("the viewport's Review and Apply, the direct Apply and an editor's own commit take the account; Apply entire batch stays queued; Undo and Redo publish in the press's turn", () => {
    const holdOf = (fn: string) => sites.filter((site) => site.site.endsWith(` in ${fn}`)).map((site) => site.hold);
    expect(holdOf("handleApplyDraftReview")).toEqual(["account", "account"]);
    expect(holdOf("handleApplyIntent")).toEqual(["account"]);
    expect(holdOf("applyAndPublishEditorBatch")).toEqual(["account"]);
    expect(holdOf("handleRunOperationBatch")).toEqual(["queue"]);
    expect(sites.some((site) => site.site.includes("stepSessionHistory") || site.hold === "press")).toBe(true);
  });
  it("finds a publish site added after an await without the account (the scan's own check)", () => {
    const added = files.map(({ file, text }) => file === "features/workspace/workspaceSession.ts"
      ? { file, text: text + "\nasync function addedPublisher() { await Promise.resolve(); publishModel(prepareModelPublication(currentModel.current!)); }\n" }
      : { file, text });
    expect(publishSites(added).filter((site) => site.hold === "none").map((site) => site.site.replace(/:\d+ /, " "))).toEqual(["features/workspace/workspaceSession.ts publishModel in addedPublisher"]);
  });
});

// The gate's blockers (DEL-07-11 REQ-006, rule 2): every modal question and every project operation in the source
// raises the one gate, `createHandOvers(() => decidingRef.current > 0 || projectSessionBusy(), …)`. It is read
// through one predicate, raised through three registrations: the shared modal hold (`holdModal`, which sets
// `replacePromptOpenRef`), a dialog's own open flag, both read by `projectSessionBusy`, and the project operation's
// owner (`acquireProjectOperation`). The scan finds every modal dialog (aria-modal) and every taker of the project
// operation in the source, and fails on one that is not on the list below or does not raise the gate as listed.
describe("the gate's blockers: every modal question and every project operation raises the one gate", () => {
  const root = resolve(process.cwd(), "src");
  const read = (file: string) => readFileSync(join(root, file), "utf8");
  const WS = "features/workspace/workspaceSession.ts";
  const session = read(WS);
  const busy = session.slice(session.indexOf("function projectSessionBusy(): boolean {"), session.indexOf("async function saveLocalProjectFirst("));
  type Modal = { file: string; rendered: string; shows: Array<{ file: string; setter: string }>; registration: { hold: true } | { flag: string } | { none: string } };
  const MODALS: Modal[] = [
    { file: "features/project-storage/UnsavedChangesPrompt.tsx", rendered: "<UnsavedChangesPrompt prompt={unsavedChangesPrompt} />", shows: [{ file: "features/project-storage/unsavedChangesGuard.ts", setter: "setOpenPrompt" }], registration: { hold: true } },
    { file: "features/project-storage/UnsavedChangesPrompt.tsx", rendered: "<QuitWhileBusyPrompt prompt={quitWhileBusyPrompt} />", shows: [{ file: "features/project-storage/unsavedChangesGuard.ts", setter: "setQuitWhileBusyPrompt" }], registration: { hold: true } },
    { file: "features/project-storage/ReplaceProjectPrompt.tsx", rendered: "<ReplaceProjectPrompt prompt={replaceProjectPrompt} />", shows: [{ file: WS, setter: "setReplaceProjectPrompt" }], registration: { hold: true } },
    { file: "features/autosave/AutosaveRecoveryPrompt.tsx", rendered: "<AutosaveRecoveryPrompt prompt={autosave.recoveryPrompt} />", shows: [{ file: "features/autosave/useAutosave.ts", setter: "setRecoveryPrompt" }], registration: { hold: true } },
    { file: "features/project-units/ProjectUnitsDialog.tsx", rendered: "<ProjectUnitsDialog request={blankProjectUnitsRequest} />", shows: [{ file: WS, setter: "setBlankProjectUnitsRequest" }], registration: { flag: "projectUnitsDialogOpenRef" } },
    { file: "features/model-file/ModelDocumentSaveDialog.tsx", rendered: "<ModelDocumentSaveDialog request={modelDocumentSaveRequest} />", shows: [{ file: WS, setter: "setModelDocumentSaveRequest" }], registration: { flag: "modelDocumentSaveDialogOpenRef" } },
    { file: "features/handoff/HandoffSaveDialog.tsx", rendered: "<HandoffSaveDialog request={handoffSaveRequest} />", shows: [{ file: WS, setter: "setHandoffSaveRequest" }], registration: { flag: "handoffSaveDialogOpenRef" } },
    { file: "features/report/UserReleaseDialog.tsx", rendered: "<UserReleaseDialog request={userReleaseRequest} />", shows: [{ file: WS, setter: "setUserReleaseRequest" }], registration: { flag: "userReleaseDialogOpenRef" } },
    { file: "features/caepipe-mbf/MbfExportDialog.tsx", rendered: "<MbfExportDialog request={mbfExportRequest} />", shows: [{ file: WS, setter: "setMbfExportRequest" }], registration: { flag: "mbfExportDialogOpenRef" } },
    { file: "features/caepipe-mbf/MbfImportDialog.tsx", rendered: "<MbfImportDialog request={mbfImportRequest} />", shows: [{ file: WS, setter: "setMbfImportRequest" }], registration: { flag: "mbfImportDialogOpenRef" } },
    // Marked aria-modal, but a command palette ("Find a modeling tool"): it asks no question and holds nothing, and
    // it does not raise the gate. Named here so that a change to it is read.
    { file: "features/toolkit/ToolkitPalette.tsx", rendered: "<ToolkitPalette", shows: [], registration: { none: "a command palette; it asks no question" } }
  ];
  const OPERATIONS = [
    "createProject", "createBlankProjectFrom", "handleOpenProject", "handleOpenModelDocument", "handleStoredDocumentExport",
    "handleSaveModelDocument", "handleSaveHandoff", "saveProject", "handleListProjects"
  ];

  it("the gate reads the deciding count and projectSessionBusy, which reads the operation's owner, the shared modal flag and each dialog's flag", () => {
    expect(session).toMatch(/createHandOvers\(\(\) => decidingRef\.current > 0 \|\| projectSessionBusy\(\),/);
    expect(busy).toMatch(/projectOperationOwner\.current !== null/);
    expect(session).toMatch(/createModalHolds\(replacePromptOpenRef\)/);
    for (const flag of ["replacePromptOpenRef", ...MODALS.flatMap((modal) => "flag" in modal.registration ? [modal.registration.flag] : [])]) {
      expect({ flag, read: busy.includes(`${flag}.current`) }).toEqual({ flag, read: true });
    }
  });

  it("every modal dialog in the source is on the list, rendered as listed", () => {
    const modalFiles = sources(root, root).filter((file) => /aria-modal="true"/.test(read(file)));
    expect([...new Set(modalFiles)].sort()).toEqual([...new Set(MODALS.map((modal) => modal.file))].sort());
    const app = read("App.tsx");
    for (const modal of MODALS) expect({ rendered: modal.rendered, found: app.includes(modal.rendered) }).toEqual({ rendered: modal.rendered, found: true });
  });

  it("every time a modal question is shown, it has raised the gate first: the shared hold or its own flag", () => {
    for (const modal of MODALS) {
      for (const { file, setter } of modal.shows) {
        const lines = read(file).split("\n");
        const shown = lines.flatMap((line, index) => new RegExp(`\\b${setter}\\((?!null\\))`).test(line) ? [index] : []);
        expect({ setter, shown: shown.length > 0 }).toEqual({ setter, shown: true });
        for (const at of shown) {
          const before = lines.slice(Math.max(0, at - 12), at + 1).join("\n");
          const raised = "hold" in modal.registration ? /holdModal\(\)/.test(before)
            : "flag" in modal.registration ? before.includes(`${modal.registration.flag}.current = true;`) : false;
          expect({ setter, line: at + 1, raised }).toEqual({ setter, line: at + 1, raised: true });
        }
      }
    }
  });

  it("every taker of the project operation is on the list, and taking it raises the gate", () => {
    const acquire = session.slice(session.indexOf("function acquireProjectOperation("), session.indexOf("function releaseProjectOperation("));
    expect(acquire).toMatch(/projectOperationOwner\.current = owner;/);
    const takers = sources(root, root).flatMap((file) => {
      const text = read(file);
      return [...text.matchAll(/(?<!function )\bacquireProjectOperation\(/g)].map((match) => {
        const fn = [...text.slice(0, match.index!).matchAll(/\n {2}(?:async )?function (\w+)\(/g)].at(-1)?.[1] ?? "(module)";
        return `${file} ${fn}`;
      });
    });
    expect(takers.sort()).toEqual([
      ...OPERATIONS.map((fn) => `${WS} ${fn}`),
      // History's operations (Save Model State, Record Run, Open State, its deletions) take it through `begin()`.
      "features/history/useModelStateHistory.ts begin"
    ].sort());
  });
});
