import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import ts from "typescript";
import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply } from "../../test-support/workLossHost";

// Repair b, the stored base cannot be left stale (DEL-07-11 REQ-006, C3). The base a save in place names is retired
// where its write is dispatched and recorded again only from that write's verified reply. The family:
// 1. a scan: the base is written in four places only (recorded from a verified reply, retired at dispatch, cleared
//    when the session's project changes, bound to a stored state's project), and a write names only the base it
//    retired;
// 2. every way a write in place can end, on the native-shaped host (the next request's base) and on the browser
//    preview's own store (the next save is admitted, or asks in words that claim no other writer).
// The reviewers' cases are given below: C's finding 2 (both stores), D's F1 (P4b), C's finding 4 (a null second
// hash, from both entries), D's F2 (P12: an Apply, Undo or Redo while a copy is written) and D's F3 (P4a: a
// selection while a save or a create fails).
const g = guardHarness(invokeMock);
const { h } = g;
type Reply = Awaited<ReturnType<typeof verifiedSaveReply>>;

// B (round four): every site that records a stored base records it only from a verified reply, and every dispatch of a
// save or create refuses an empty hash. Both are found by search of the source (the TypeScript parse of the workspace
// session), not from a list: a recording site, or a dispatch, added without its guard fails here.
const DISPATCHES = new Set(["createLocalProject", "saveLocalProject", "saveNativeLocalProject", "saveRestoredLocalProject", "saveLocalProjectKeepingStoredProposal"]);
type Found = { site: string; guard: string };
function functionsOf(source: ts.SourceFile) {
  const calls: Array<{ call: ts.CallExpression; name: string }> = [];
  const visit = (node: ts.Node) => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)) calls.push({ call: node, name: node.expression.text });
    ts.forEachChild(node, visit);
  };
  visit(source);
  return calls;
}
const namedEnclosing = (node: ts.Node): ts.FunctionDeclaration | null => {
  for (let at: ts.Node | undefined = node.parent; at; at = at.parent) if (ts.isFunctionDeclaration(at) && at.name) return at;
  return null;
};
export function storedBaseRecords(file: string, text: string): Found[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  return functionsOf(source).filter(({ name }) => name === "recordStoredBase").map(({ call }) => {
    const fn = namedEnclosing(call);
    const line = source.getLineAndCharacterOfPosition(call.getStart()).line + 1;
    const site = `${fn?.name?.text ?? "(module)"}:${line}`;
    const bodyText = fn?.body?.getText() ?? "";
    const before = bodyText.slice(0, call.getStart() - (fn?.body?.getStart() ?? 0));
    // The open records the revision it read and adopted (what the store handed over), not a write's reply: there is no
    // write of this window's to confirm.
    if (/await openStoredProject\(/.test(before) && call.arguments[0]?.getText() === "opened") return { site, guard: "the revision read and adopted" };
    // A site that follows a write records only from a reply of this write (readers G and G2): the recording call's own
    // condition, the if whose branch it is, calls `replyIsOfThisWrite(` (reader H's H-N2: not a test somewhere earlier).
    let own: ts.IfStatement | null = null;
    for (let at: ts.Node | undefined = call.parent; at && at !== fn; at = at.parent) {
      if (ts.isIfStatement(at) && at.thenStatement.getStart() <= call.getStart() && call.getEnd() <= at.thenStatement.getEnd()) { own = at; break; }
    }
    const condition = own?.expression.getText() ?? "";
    return { site, guard: /\breplyIsOfThisWrite\(/.test(condition) ? "a reply of this write" : /\bverified\w*/.test(condition) ? "verified, not of this write" : "none" };
  });
}
export function dispatchesWithoutHashRefusal(file: string, text: string): string[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  return functionsOf(source).filter(({ name }) => DISPATCHES.has(name)).flatMap(({ call, name }) => {
    const fn = namedEnclosing(call);
    if (!fn?.body) return [`${name} at module level`];
    const before = fn.body.getText().slice(0, call.getStart() - fn.body.getStart());
    return /if \(!\w*[Hh]ash\) return hashRefused\(/.test(before) ? [] : [`${name} in ${fn.name!.text}`];
  });
}

describe("B: the stored base is recorded only from a reply of this write, and no save or create is dispatched on an empty hash", () => {
  const file = "features/workspace/workspaceSession.ts";
  const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
  it("every site that records a stored base after a write is guarded, in its own condition, by a reply of this write (the open: the revision it read)", () => {
    const records = storedBaseRecords(file, session);
    expect(records.map((record) => record.site.replace(/:\d+$/, "")).sort()).toEqual(["createBlankProjectFrom", "createProject", "handleOpenProject", "saveProject"]);
    expect(records.filter((record) => record.guard !== "a reply of this write" && record.guard !== "the revision read and adopted")).toEqual([]);
    expect(records.filter((record) => record.guard === "the revision read and adopted").map((record) => record.site.replace(/:\d+$/, ""))).toEqual(["handleOpenProject"]);
  });
  it("every dispatch of a save or create refuses an empty hash before it", () => {
    expect(dispatchesWithoutHashRefusal(file, session)).toEqual([]);
  });
  it("finds a recording site added without the guard, with a verified guard only, or with the helper only earlier in its function, and a dispatch added without the refusal (the scan's own check)", () => {
    const added = session + "\nasync function addedRecorder(envelope: LocalProjectEnvelope) { await Promise.resolve(); recordStoredBase(envelope); }\nasync function addedVerifiedOnly(envelope: LocalProjectEnvelope, verifiedResponse: boolean) { await Promise.resolve(); if (verifiedResponse) recordStoredBase(envelope); }\nasync function addedHelperEarlier(envelope: LocalProjectEnvelope, verifiedResponse: boolean) { const ok = replyIsOfThisWrite(envelope, null, verifiedResponse, true); await Promise.resolve(); if (ok) recordStoredBase(envelope); }\nasync function addedDispatch(model: PreviewModel) { await createLocalProject(model, [], null, null, null, null, null, null); }\n";
    expect(storedBaseRecords(file, added).filter((record) => record.guard === "none").map((record) => record.site.replace(/:\d+$/, "")).sort()).toEqual(["addedHelperEarlier", "addedRecorder"]);
    expect(storedBaseRecords(file, added).filter((record) => record.guard === "verified, not of this write").map((record) => record.site.replace(/:\d+$/, ""))).toEqual(["addedVerifiedOnly"]);
    expect(dispatchesWithoutHashRefusal(file, added)).toEqual(["createLocalProject in addedDispatch"]);
  });
});

/** Agent 0 (PR 644): every place in a write's own ending (saveProject, createProject, createBlankProjectFrom) where its
 * reply is taken as that write's own, found by search of the source: the stored base, the copy's and New Blank's take-up,
 * the saved model basis, the backup request, the integrity record, the continuation's ground (projectSaveLanded's
 * `verified`), the store's "Saved"/"Created" words, New Blank's superseded words, the saved state taken up (the summary,
 * the proposal, the review target, the envelope hash, the document version, the history), the success operation and
 * the autosave's after-save. Each reads the helper (`replyIsOfThisWrite`) or the one value computed from it (`ownReply`,
 * `blankOwnReply`, or `verifiedBasis` where it is `verifiedWriteBasis(ownReply, …)`): in its own arguments, in the
 * condition of the if it is in, or after returns on that value's negation that stand before it on every path to it
 * (reader I's finding 4): a return counts only where it is an earlier statement of a block the site is in, and
 * `!copy && !ownReply` covers the in-place path only, `if (copy) { … }` the copy path only through its own returns. A site
 * that takes a reply as its write's own without it fails. */
export type OwnSite = { site: string; kind: string; reads: string };
export function ownReplySites(file: string, text: string): OwnSite[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const functions = new Map<string, ts.FunctionDeclaration>();
  const walk = (node: ts.Node) => { if (ts.isFunctionDeclaration(node) && node.name && ["saveProject", "createProject", "createBlankProjectFrom"].includes(node.name.text)) functions.set(node.name.text, node); ts.forEachChild(node, walk); };
  walk(source);
  const found: OwnSite[] = [];
  for (const [name, fn] of functions) {
    const body = fn.body!;
    const bodyText = body.getText();
    const values = ["ownReply", "blankOwnReply", ...(/verifiedBasis = verifiedWriteBasis\(ownReply,/.test(bodyText) ? ["verifiedBasis"] : [])];
    const own = new RegExp(`\\b(${values.join("|")})\\b|\\breplyIsOfThisWrite\\(`);
    const at = (node: ts.Node) => `${name}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
    const reads = (node: ts.Node, args: string): string => {
      if (own.test(args)) return "in its arguments";
      for (let up: ts.Node | undefined = node.parent; up && up !== fn; up = up.parent) {
        if (ts.isIfStatement(up) && up.thenStatement.getStart() <= node.getStart() && node.getEnd() <= up.thenStatement.getEnd()) { if (own.test(up.expression.getText())) return "in its condition"; break; }
      }
      // After returns on the value's negation that stand before it on every path to it (reader I's finding 4).
      return guaranteedAt(body.statements, node, { copy: false, inPlace: false }, false) ? "after a return on its negation" : "none";
    };
    // Whether the value holds at `site` on every path to it: walked statement by statement through the blocks the site
    // is in. Two paths are told apart in a write function, the copy's and the write in place's (`copy` is the copy).
    type Paths = { copy: boolean; inPlace: boolean };
    const within = (outer: ts.Node, inner: ts.Node) => outer.getStart() <= inner.getStart() && inner.getEnd() <= outer.getEnd();
    const listOf = (statement: ts.Statement) => (ts.isBlock(statement) ? statement.statements : [statement]) as readonly ts.Statement[];
    const endsInReturn = (statement: ts.Statement) => { const list = listOf(statement); return list.length > 0 && ts.isReturnStatement(list[list.length - 1]); };
    const valueNames = "ownReply|blankOwnReply";
    const after = (statement: ts.Statement, paths: Paths): Paths => {
      if (ts.isIfStatement(statement) && !statement.elseStatement) {
        const condition = statement.expression.getText().replace(/\s+/g, " ").trim();
        if (endsInReturn(statement.thenStatement)) {
          if (new RegExp(`^!(${valueNames})( \\|\\|.*)?$`).test(condition)) return { copy: true, inPlace: true };
          if (new RegExp(`^!copy && !(${valueNames})$`).test(condition)) return { ...paths, inPlace: true };
        }
        if (condition === "copy") {
          // The copy path through its block: guaranteed after the block where the block's own returns guarantee it, or
          // where the block always returns (no copy continues past it).
          let inside = { ...paths, inPlace: true };
          for (const each of listOf(statement.thenStatement)) inside = after(each, inside);
          return { copy: endsInReturn(statement.thenStatement) || inside.copy, inPlace: paths.inPlace };
        }
      }
      return paths;
    };
    const guaranteedAt = (statements: readonly ts.Statement[], site: ts.Node, start: Paths, copyOnly: boolean): boolean => {
      let paths = start;
      for (const statement of statements) {
        if (within(statement, site)) {
          if (ts.isBlock(statement)) return guaranteedAt(statement.statements, site, paths, copyOnly);
          if (ts.isTryStatement(statement) && within(statement.tryBlock, site)) return guaranteedAt(statement.tryBlock.statements, site, paths, copyOnly);
          if (ts.isIfStatement(statement)) {
            const branch = within(statement.thenStatement, site) ? statement.thenStatement : statement.elseStatement && within(statement.elseStatement, site) ? statement.elseStatement : null;
            if (branch) return guaranteedAt(listOf(branch), site, paths, copyOnly || (branch === statement.thenStatement && statement.expression.getText().trim() === "copy"));
          }
          break;
        }
        if (statement.getStart() >= site.getStart()) break;
        paths = after(statement, paths);
      }
      return copyOnly ? paths.copy : paths.copy && paths.inPlace;
    };
    const visit = (node: ts.Node) => {
      if (ts.isCallExpression(node)) {
        const callee = node.expression.getText();
        const args = node.arguments.map((arg) => arg.getText()).join(", ");
        const kinds: Record<string, string> = { recordStoredBase: "the stored base", adoptSavedAsNewModel: "the copy's take-up", verifiedWriteBasis: "the saved model basis", setSavedModelBasis: "the saved model basis", "autosave.backupProjectSaved": "the backup request" };
        if (kinds[callee]) found.push({ site: at(node), kind: kinds[callee], reads: reads(node, callee === "verifiedWriteBasis" ? node.arguments[0]?.getText() ?? "" : callee === "recordStoredBase" || callee === "adoptSavedAsNewModel" || callee === "autosave.backupProjectSaved" ? "" : args) });
        if (callee === "recordPersistenceObservation") {
          const verified = node.arguments[6]?.getText() ?? "";
          found.push({ site: at(node), kind: "the integrity record", reads: verified === "false" ? "not taken as its own (false)" : reads(node, verified) });
        }
        if (callee === "commitModel" && name === "createBlankProjectFrom") found.push({ site: at(node), kind: "New Blank's take-up", reads: reads(node, "") });
        // Reader I's finding 4: the places the scan did not read, each its own kind.
        if (callee === "superseded" && name === "createBlankProjectFrom") found.push({ site: at(node), kind: "New Blank's superseded words", reads: reads(node, "") });
        if (["setProjectSummary", "setProposal", "setSelectedReviewTarget", "setProjectEnvelopeHash", "setModelDocumentVersion", "setHistoricalRun"].includes(callee)) found.push({ site: at(node), kind: "the saved state taken up", reads: reads(node, "") });
        // DEL-07-11 REQ-011: the operation is published with the words in one call, which takes the command's ownership of
        // the status first: `publish(owner, operation, …)`, Save Local Project's `say(operation, …)` (the same call, which
        // also records the kind said for a stage that ran it first), `settleLate(owner, seen, operation, …)`.
        const operationAt: Record<string, number> = { publish: 1, say: 0, settleLate: 2 };
        const publishes = callee in operationAt;
        const operation = publishes ? node.arguments[operationAt[callee]]?.getText() ?? "" : "";
        if (/^"(save|create|create_blank)"$/.test(operation)) found.push({ site: at(node), kind: "the success operation", reads: reads(node, "") });
        if (callee === "autosave.afterProjectSaved") found.push({ site: at(node), kind: "the autosave's after-save", reads: reads(node, "") });
        if (publishes && /summary\.message|createdSummary\.message/.test(args)) found.push({ site: at(node), kind: "the words", reads: reads(node, "") });
      }
      if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.EqualsToken && node.left.getText() === "projectSaveLanded.current" && ts.isObjectLiteralExpression(node.right)) {
        const verified = node.right.properties.find((property) => ts.isPropertyAssignment(property) && property.name.getText() === "verified") as ts.PropertyAssignment | undefined;
        const value = verified?.initializer.getText() ?? "";
        found.push({ site: at(node), kind: "the continuation's ground", reads: value === "false" ? "not taken as its own (false)" : own.test(value) ? "in its value" : "none" });
      }
      ts.forEachChild(node, visit);
    };
    visit(body);
  }
  return found;
}

describe("a reply is taken as its write's own only through the helper (Agent 0, PR 644): every place, by enumeration", () => {
  const file = "features/workspace/workspaceSession.ts";
  const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
  it("every place in the three write functions that takes a reply as its write's own reads the helper's value", () => {
    const sites = ownReplySites(file, session);
    const kinds = new Set(sites.map((item) => item.kind));
    expect([...kinds].sort()).toEqual(["New Blank's superseded words", "New Blank's take-up", "the autosave's after-save", "the backup request", "the continuation's ground", "the copy's take-up", "the integrity record", "the saved model basis", "the saved state taken up", "the stored base", "the success operation", "the words"]);
    expect(sites.filter((item) => item.reads === "none")).toEqual([]);
  });
  it("finds a take-up that reads verified and confirmed instead (the scan's own check, at a copy branch)", () => {
    const mutated = session.replace("if (!ownReply || !sameProjectSession() || entered || moved) {", "if (!(verifiedResponse && confirmed) || !sameProjectSession() || entered || moved) {");
    expect(mutated).not.toBe(session);
    const none = ownReplySites(file, mutated).filter((item) => item.reads === "none").map((item) => `${item.kind} @ ${item.site.replace(/:\d+$/, "")}`);
    expect(none).toContain("the copy's take-up @ createProject");
  });
  // Reader I's finding 4 (Agent 0: the removal must fail something committed): a return counts for a site only where it
  // stands before it on every path, so the copy branch's own return does not stand in for the write in place's.
  it.each(["createProject", "saveProject"])("finds the write in place's own return removed from %s (the copy's return does not stand in for it)", (fn) => {
    const start = session.indexOf(`async function ${fn}(`);
    const at = session.indexOf("      if (!copy && !ownReply) {", start);
    const end = session.indexOf("\n      }\n", at) + "\n      }\n".length;
    expect(at).toBeGreaterThan(start);
    const mutated = session.slice(0, at) + session.slice(end);
    const none = ownReplySites(file, mutated).filter((item) => item.reads === "none" && item.site.startsWith(`${fn}:`)).map((item) => item.kind);
    expect(none.length).toBeGreaterThan(0);
    expect(none).toContain("the words");
  });
  // Agent 0, after reader I: the helper compares the two envelope hashes this window computed, never a claim. Every call's
  // first two arguments are names whose every assignment is a hash the window computed (or null), never `envelopeHash`,
  // a claim, or a reply's carried hash.
  it("every call of the helper compares the hashes the window computed, never the claim sent or carried", () => {
    expect(helperArguments(file, session)).toEqual([]);
    const claimBack = session.replace("const sentComputed = kept ? null : computedEnvelopeHash;", "const sentComputed = kept ? null : envelopeHash;");
    expect(claimBack).not.toBe(session);
    // Both of the save's calls (its ownReply and its recording condition) read `sentComputed`: both are named.
    expect(helperArguments(file, claimBack).map((item) => `${item.site.replace(/:\d+$/, "")} ${item.argument} <- ${item.from}`)).toEqual(["saveProject sentComputed <- kept ? null : envelopeHash", "saveProject sentComputed <- kept ? null : envelopeHash"]);
    // And a claim passed directly, or the reply's carried hash, is named too.
    const direct = session.replace("replyIsOfThisWrite(blankSentComputed, returnedEnvelopeHash, verifiedBlankResponse, blankConfirmed)) recordStoredBase", "replyIsOfThisWrite(blankSentComputed, created.project_envelope_hash ?? null, verifiedBlankResponse, blankConfirmed)) recordStoredBase");
    expect(direct).not.toBe(session);
    expect(helperArguments(file, direct).map((item) => item.argument)).toEqual(["created.project_envelope_hash ?? null"]);
  });
});

/** The helper's first two arguments at every call: each a name whose every assignment in its function is a hash this
 * window computed over what was sent or returned (`computeProjectEnvelopeHash(…)`, or a name declared from one), or null;
 * a site whose argument is anything else is returned. */
const COMPUTED = /^(computedEnvelopeHash|recomputedReturnedEnvelopeHash|returnedEnvelopeHash|computedBlankEnvelopeHash)$/;
export function helperArguments(file: string, text: string): Array<{ site: string; argument: string; from: string }> {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const wrong: Array<{ site: string; argument: string; from: string }> = [];
  for (const { call } of functionsOf(source).filter(({ name }) => name === "replyIsOfThisWrite")) {
    const fn = namedEnclosing(call);
    if (!fn?.body) continue;
    const site = `${fn.name!.text}:${source.getLineAndCharacterOfPosition(call.getStart()).line + 1}`;
    for (const arg of call.arguments.slice(0, 2)) {
      const name = arg.getText();
      const assigned: string[] = [];
      const visit = (node: ts.Node) => {
        if (ts.isVariableDeclaration(node) && node.name.getText() === name && node.initializer) assigned.push(node.initializer.getText());
        if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.EqualsToken && node.left.getText() === name) assigned.push(node.right.getText());
        ts.forEachChild(node, visit);
      };
      visit(fn.body);
      const computedNames = (value: string) => value.replace(/\s+/g, " ").split(/\s*(?:\?|:|\|\||&&)\s*/).map((part) => part.trim()).filter((part) => part && !/^(null|kept|saved\.native|created\.native|plainKept|copy)$/.test(part));
      const ok = assigned.length > 0 && assigned.every((value) => /^null$/.test(value.trim()) || computedNames(value).every((part) => COMPUTED.test(part)));
      // The computed names are themselves computed: each is declared from computeProjectEnvelopeHash (the reply's, on the
      // native store, from the store's evidence, which the call sites pass as null there).
      if (!COMPUTED.test(name) && !ok) wrong.push({ site, argument: name, from: assigned.join(" | ") });
    }
  }
  for (const name of ["computedEnvelopeHash", "recomputedReturnedEnvelopeHash", "returnedEnvelopeHash", "computedBlankEnvelopeHash"]) {
    if (!new RegExp(`const ${name} = [^;]*computeProjectEnvelopeHash\\(`, "s").test(text)) wrong.push({ site: "(declaration)", argument: name, from: "not computed" });
  }
  return wrong;
}

describe("the stored base, part 1: where it is written and what a write names", () => {
  const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
  it("the base is set in recordStoredBase (a verified reply), retireStoredBase (a dispatched write), putBackRetiredBase (a write known to have written nothing), the project's change and a state's binding only", () => {
    const writes = [...session.matchAll(/storedBaseRef\.current = ([^;]+);/g)].map((match) => match[1]);
    expect(writes).toEqual([
      "null", // retireStoredBase
      "{ projectId: envelope.summary.project_id, value: envelope.project_envelope_hash?.value ?? null }", // recordStoredBase
      "{ projectId, value: base }", // putBackRetiredBase: a write the store refused by a stored-run code, or never sent, wrote nothing (DEL-02-05 REQ-028)
      "null", // adoptSavedAsNewModel: the session's project is now the copy
      "null", // a replacing open adopts another project
      "bound ? binding.base : null" // a stored state's binding
    ]);
    // A save names the base it retired, and nothing else; a create names none (it confirms a revision).
    expect(session).toMatch(/const expectedBase = retireStoredBase\(copy \? null : requestModel\.project\.id\);/);
    expect(session).toMatch(/retireStoredBase\(copy \? null : requestModel\.project\.id\);\n\s+const written = await writeWithReplaceConfirmation\("create"/);
    expect(session).not.toMatch(/storedBaseRef\.current\?\.projectId === requestModel\.project\.id \? storedBaseRef\.current\.value/);
  });

  it("Save Handoff takes its operation in the turn its prerequisite save lands: no other operation moves the base before its state", () => {
    // (DEL-07-11 REQ-011: the save-first continues the handoff's command, `status`; the anchor follows the call.)
    const start = session.indexOf("const landed = await saveLocalProjectFirst(true, status);");
    const body = session.slice(start, session.indexOf("const libraries = await resolveLibraryDispositions(saveModel);", start));
    const acquire = body.indexOf('const owner = acquireProjectOperation("export");');
    expect(acquire).toBeGreaterThan(0);
    // After the landing's own await, nothing waits before the operation is taken; the hash is computed under it.
    expect(body.slice(body.indexOf("\n"), acquire)).not.toMatch(/await /);
    expect(body.slice(acquire)).toMatch(/if \(saveHash === null\) saveHash = await computeModelHash\(saveModel\);/);
  });
});

type Ending = { name: string; verified: boolean; answer: (request: { model: PreviewModel; editor_intents: unknown[] }, next: () => Promise<Reply>) => Promise<unknown> };
const ENDINGS: Ending[] = [
  { name: "the reply verifies", verified: true, answer: (_request, next) => next() },
  { name: "the store committed and the reply names another model", verified: false, answer: async (request, next) => {
    await next();
    const other = structuredClone(request.model);
    other.project.name += " (another reply)";
    return verifiedSaveReply(other, request.editor_intents, "Returned another model");
  } },
  { name: "the store committed and the reply names another project", verified: false, answer: async (request, next) => {
    const reply = await next();
    return { ...reply, summary: { ...reply.summary, project_id: "project:another" } };
  } },
  { name: "the store committed and the reply's hashes do not verify", verified: false, answer: async (_request, next) => ({ ...(await next()), project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } }) },
  { name: "the store committed and the reply cannot be read (no model)", verified: false, answer: async (_request, next) => ({ ...(await next()), model: null }) },
  { name: "the write failed", verified: false, answer: async () => { throw new Error("STORE-WRITE-FAILED: invented"); } }
];

describe("the stored base, part 2: every ending of a write in place; the next save names a base only after a verified reply", () => {
  it.each(ENDINGS)("native-shaped host: $name", async ({ verified, answer }) => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    const replies: Array<string | undefined> = [];
    let writes = 0;
    g.overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push(args.request.expected_base);
      writes += 1;
      const reply = writes === 2 ? await answer(args.request, next as () => Promise<Reply>) : await next();
      replies.push((reply as Reply | undefined)?.project_envelope_hash?.value);
      return reply;
    });
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    g.menu("file.save-local");
    await waitFor(() => expect(writes).toBe(2));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("file.save-local");
    await waitFor(() => expect(bases).toHaveLength(3));
    // The first save had no base; the second named the first's verified revision; the third names the second's
    // verified revision, or none.
    expect(bases[0]).toBeNull();
    expect(bases[1]).toBe(replies[0]);
    expect(bases[2]).toBe(verified ? replies[1] : null);
  }, 30_000);

  it.each(ENDINGS)("browser preview store: $name", async ({ verified, answer }) => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      const real = projectService.saveLocalProject;
      let writes = 0;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        writes += 1;
        if (writes !== 2) return real(...args);
        const [model, editorIntents] = args as unknown as [PreviewModel, unknown[]];
        return answer({ model, editor_intents: editorIntents }, () => real(...args) as Promise<Reply>) as Promise<LocalProjectEnvelope>;
      });
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
      g.menu("file.save-local");
      await waitFor(() => expect(writes).toBe(2));
      await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
      g.menu("file.save-local");
      if (verified) {
        await waitFor(() => expect(writes).toBe(3));
        await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
        expect(screen.queryByTestId("replace-project-prompt")).toBeNull();
      } else {
        // The store holds a revision this window has not confirmed: the save asks, and claims no other writer.
        expect(await screen.findByTestId("replace-project-detail")).toHaveTextContent(/which is not a revision this window has confirmed\.$/);
        expect(screen.getByTestId("replace-project-detail")).not.toHaveTextContent(/has been saved since/);
        fireEvent.click(screen.getByTestId("replace-project-cancel"));
      }
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);
});

describe("the stored base: the reviewers' given cases", () => {
  it("C's finding 2 (native-shaped): a reply for the wrong model leaves no base on the next write", async () => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    let writes = 0;
    g.overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push(args.request.expected_base);
      writes += 1;
      if (writes !== 2) return next();
      await next();
      const wrong = structuredClone(args.request.model);
      wrong.project.name += " (different reply)";
      return verifiedSaveReply(wrong, args.request.editor_intents, "Returned a different model");
    });
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/the returned model differs/));
    g.menu("file.save-local");
    await waitFor(() => expect(bases).toHaveLength(3));
    expect(bases[2]).toBeNull();
  }, 30_000);

  it("C's finding 2 (browser store) and D's F1 (P4b): after a mismatched committed reply the next save asks, in words that claim no other writer", async () => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      const real = projectService.saveLocalProject;
      let replies = 0;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        const actual = await real(...args);
        if (++replies !== 2) return actual;
        const wrong = structuredClone(actual.model);
        wrong.project.name += " (invalid reply only)";
        return verifiedSaveReply(wrong, actual.editor_intents, "Not the model that was written");
      });
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/the returned model differs/));
      g.menu("file.save-local");
      const detail = await screen.findByTestId("replace-project-detail");
      expect(detail).toHaveTextContent(/which is not a revision this window has confirmed\.$/);
      expect(screen.getByTestId("replace-project-prompt")).not.toHaveTextContent(/has changed|saved since/);
      expect(replies).toBe(2);
      fireEvent.click(screen.getByTestId("replace-project-cancel"));
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it.each(["file.save-local", "file.new-local"] as const)("C's finding 4: %s refuses a copy whose second model hash is null, with nothing written", async (entry) => {
    await g.render();
    g.native(true);
    g.queueChange(21);
    g.collideOnSave();
    g.menu(entry);
    await screen.findByTestId("replace-project-prompt");
    const realHash = hashService.computeModelHash;
    let hashedCopies = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => {
      if (model.project.id.startsWith(FIXTURE_ID + ":copy-") && ++hashedCopies === 2) return Promise.resolve(null);
      return realHash(model);
    });
    const before = h.host.saves.length;
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(hashedCopies).toBe(2);
    // The conflicting write was refused before it wrote; the copy wrote nothing.
    expect(h.host.saves.length).toBe(before);
    expect(h.session.model.model?.project.id).toBe(FIXTURE_ID);
    expect(g.projectMessage()).toBe(`${entry === "file.save-local" ? "Not saved as a new project" : "Not created as a new project"}: the model's hash could not be computed, so nothing was written and nothing in this session changed. Save again.`);
  }, 30_000);

  it.each([
    { name: "an Apply (D's P12)", act: async () => { const intent = h.session.operations.editorIntents[0]!; await act(async () => { await h.session.operations.handleApplyIntent(intent); }); }, says: /work was entered while it was written/ },
    { name: "an Undo", prepare: async () => { await g.applyEdit(221); }, act: async () => { fireEvent.click(screen.getByTestId("workspace-undo")); }, says: /the working model changed while it was written, and the copy holds the model as it was/ }
  ])("D's F2: $name while a copy is written: the copy stands in the store, the window stays on its source, and says so", async ({ prepare, act: during, says }) => {
    await g.render();
    await prepare?.();
    g.queueChange(220);
    g.native(true);
    g.collideOnSave();
    h.host.pendingSave = g.deferred();
    g.menu("file.save-local");
    await screen.findByTestId("replace-project-prompt");
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(h.host.saves).toHaveLength(1));
    g.native(false);
    await during();
    g.native(true);
    await act(async () => { h.host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(g.projectMessage()).toMatch(/^Saved a copy as a new local project, ".+" \(project:.+:copy-[^)]+\), but this session did not switch to it: /);
    expect(g.projectMessage()).toMatch(says);
    expect(g.projectMessage()).toMatch(/the copy is in File > Open Local Project…\.$/);
  }, 30_000);

  it.each([
    { entry: "file.save-local", command: "save_local_project", says: /^Save failed: .*disk full/ },
    { entry: "file.new-local", command: "create_local_project", says: /^Create failed: .*disk full/ }
  ])("D's F3 (P4a): a selection while $entry fails does not silence the failure", async ({ entry, command, says }) => {
    await g.render();
    g.native(true);
    const hold = g.deferred<never>();
    g.overlayHost((name, _args, next) => name === command ? hold.promise : next());
    g.menu(entry);
    await waitFor(() => expect(invokeMock.mock.calls.some(([name]) => name === command)).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { hold.reject(new Error("STORE-WRITE-FAILED: disk full")); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(g.projectMessage()).toMatch(says);
  }, 30_000);
});
