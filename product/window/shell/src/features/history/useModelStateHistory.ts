import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import type { PanelProps } from "../../panels.js";
import { fileActions } from "../model-file/modelDocumentSave.js";
import type { Source } from "../result-export/csvTable.js";

type Labels = Readonly<{name: string; tags: string[]; notes: string}>;
type Entry = Readonly<{recorded: string; saved: boolean; label: Labels}>;
type Outcome = {end:"solved"} | {end:"solved_with_warning"; warnings:string[]}
  | {end:"not_solved"; reason:string; places:string[]};
type Case = {basis:string; id:string; result:Outcome};
export type Run = Entry & Source & Readonly<{
  solver:"person" | "assistant"; mode:string; build:string; cases:Case[]; rows:number;
}>;
export type ModelState = Entry & Readonly<{state:string; saves:string[]; solves:Run[]}>;

function text(value: unknown): value is string {
  return typeof value === "string" && !!value.trim();
}

function strings(values: unknown) {
  return Array.isArray(values) && values.every(item => typeof item === "string");
}

function entry(item: Entry) {
  return text(item?.recorded) && typeof item.saved === "boolean"
    && typeof item.label?.name === "string" && strings(item.label.tags) && typeof item.label.notes === "string";
}

function outcome(item: Case) {
  if (!["load_case", "combination"].includes(item?.basis) || !text(item.id)) return false;
  const result = item.result;
  return result?.end === "solved" || (result?.end === "solved_with_warning"
    && Array.isArray(result.warnings) && result.warnings.length > 0 && result.warnings.every(text))
    || (result?.end === "not_solved" && text(result.reason) && strings(result.places));
}

export function historyRows(reply: unknown, revision: number): ModelState[] {
  const history = reply as {revision:number; states:ModelState[]} | null;
  if (history?.revision !== revision || !Array.isArray(history.states)) throw Error("Missing or outdated history.");
  const states = new Set<string>();
  const solves = new Set<string>();
  for (const item of history.states) {
    if (!entry(item) || !text(item.state) || states.has(item.state) || !Array.isArray(item.saves) || !item.saves.every(text)
        || !Array.isArray(item.solves)) throw Error("Incomplete or repeated model state.");
    states.add(item.state);
    for (const run of item.solves) {
      if (!entry(run) || run.state !== item.state || !text(run.solve) || solves.has(run.solve)
          || !Number.isSafeInteger(run.revision) || run.revision < 1 || !Number.isSafeInteger(run.rows) || run.rows < 0
          || !["person", "assistant"].includes(run.solver) || !text(run.build) || !text(run.mode)
          || !Array.isArray(run.cases) || !run.cases.every(outcome)) {
        throw Error("Incomplete, repeated or misplaced recorded solve.");
      }
      solves.add(run.solve);
    }
  }
  return history.states;
}

export function useModelStateHistory({session, snapshot}: Pick<PanelProps, "session" | "snapshot">) {
  const actions = fileActions(session.snapshot);
  const {lastProject} = useSyncExternalStore(actions.subscribe, actions.snapshot);
  const [attempt, retry] = useState(0);
  const revision = snapshot.view?.revision;
  // Why: A save or completed recording changes history without changing the model revision.
  const completed = JSON.stringify(snapshot.runs.filter(run => run.outcome).map(run => run.id));
  const request = useMemo(() => ({session, revision, completed, lastProject, attempt}),
    [session, revision, completed, lastProject, attempt]);
  const [reply, setReply] = useState<{request:typeof request; states?:ModelState[]; error?:string}>();
  const offered = session.offered.has("read_project_history");
  useEffect(() => {
    if (!offered || revision === undefined) return;
    let obsolete = false;
    session.send("read_project_history", "{}", {model:revision})
      .then(data => historyRows(data, revision))
      .then(states => { if (!obsolete) setReply({request, states}); },
        reason => { if (!obsolete) setReply({request, error:String(reason)}); });
    return () => { obsolete = true; };
  }, [request, session, revision, offered]);
  const active = reply?.request === request ? reply : undefined;
  return {states:active?.states, lastProject, refresh:() => retry(n => n + 1),
    error:offered ? active?.error : "Project history is unavailable."};
}
