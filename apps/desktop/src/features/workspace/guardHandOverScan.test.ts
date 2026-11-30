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
describe("L1: the direct Apply accounts its work in hand", () => {
  it("account() is taken in handleApplyIntent only, and ended in its finally", () => {
    const root = resolve(process.cwd(), "src");
    const takers = sources(root, root).filter((file) => file !== "features/workspace/handOvers.ts").flatMap((file) => {
      const text = readFileSync(join(root, file), "utf8");
      return [...text.matchAll(/\.account\(\)/g)].map((match) => {
        const before = text.slice(0, match.index!);
        return `${file}: ${[...before.matchAll(/\n {2}(?:async )?function (\w+)\(/g)].at(-1)?.[1] ?? "(module)"}`;
      });
    });
    expect(takers).toEqual(["features/workspace/workspaceSession.ts: handleApplyIntent"]);
  });
});
