import { connect, observeSession, type Invoke, type Send, type SelectionKey } from "@swbpipe/app";
import { commandFailure } from "./solveRefusal.js";

export type Description = Readonly<{
  description: string;
  layers: readonly string[];
  arguments?: Readonly<Record<string, string>>;
  operation?: object;
}>;

export type Geometry = Readonly<{
  revision: number;
  points: readonly { id: string; metres: readonly (number | null)[] }[];
  connections: readonly { id: string; kind: string; nodes: Readonly<Record<string, string>> }[];
}>;

type View = Readonly<{ revision: number; state: string; geometry: Geometry }>;
export type ResourceRefusal = Readonly<{ kind: string; cause?: ResourceRefusal }>;
export type Report = Readonly<{
  job_id: string;
  revision: number;
  state: string;
  result_available: boolean;
  result_bytes: number | null;
  error_message: string | null;
  resource_refusal?: ResourceRefusal | null;
  resource: {
    pool_bytes: number;
    worker_peak_footprint_bytes: number | null;
    worker_peak_grant_bytes: number | null;
  };
}>;
export type Run = Readonly<{
  id: string;
  revision: number;
  progress: readonly string[];
  previewName?: string;
  outcome?: Readonly<{ current: boolean; report: Report }>;
}>;

type Notice =
  | { event: "view"; view: View & {document?: {project?: SelectionKey; records: readonly SelectionKey[]}}; opened_at?: number }
  | { event: "pack"; revision: number }
  | { event: "progress"; revision: number; solve: string; state: string }
  | { event: "outcome"; revision: number; current: boolean; report: Report }
  | { event: "preview_discarded"; solve: string };

export type Snapshot = Readonly<{
  view?: View;
  openedAt?: number;
  pack?: number;
  runs: readonly Run[];
}>;

// Why: Records are native projections. Drafts must never alias writable cells.
function freezeView(view: unknown) {
  if (!view || typeof view !== "object") return;
  Object.freeze(view);
  for (const child of Object.values(view)) freezeView(child);
}

function checkRevision(revision: number) {
  if (!Number.isSafeInteger(revision) || revision < 1) throw Error("Invalid native revision");
}

function project(before: Snapshot, notice: Notice, nextPreview: () => string): Snapshot {
  switch (notice.event) {
    case "view": {
      const { revision, state, geometry } = notice.view;
      checkRevision(revision);
      if (geometry.revision !== revision) throw Error("Geometry and model revisions differ");
      if (before.view && before.view.revision >= revision) return before;
      const view = { revision, state, geometry };
      const openedAt = notice.opened_at;
      if (openedAt === undefined || openedAt === before.openedAt) return { ...before, view };
      checkRevision(openedAt);
      if (openedAt > revision || openedAt < (before.openedAt ?? 0)) throw Error("Invalid document revision");
      // Why: A replaced document can still have a failed or unfinished job in the panel.
      const runs = before.runs.some(run => run.revision < openedAt)
        ? before.runs.filter(run => run.revision >= openedAt) : before.runs;
      return { ...before, openedAt, view, runs };
    }
    case "pack":
      checkRevision(notice.revision);
      if (before.pack !== undefined && before.pack >= notice.revision) return before;
      return { ...before, pack: notice.revision };
    case "preview_discarded": {
      const runs = before.runs.filter(run => run.id !== notice.solve);
      return runs.length === before.runs.length ? before : { ...before, runs };
    }
    case "progress":
    case "outcome": {
      checkRevision(notice.revision);
      if (before.openedAt !== undefined && notice.revision < before.openedAt) return before;
      const id = notice.event === "progress" ? notice.solve : notice.report.job_id;
      const prior = before.runs.find(run => run.id === id);
      const run: Run = prior || { id, revision: notice.revision, progress: [] };
      if (run.revision !== notice.revision) throw Error("The solve revision changed");
      if (run.outcome) return before;
      const others = before.runs.filter(item => item.id !== id);
      if (notice.event === "progress") {
        return { ...before, runs: [{ ...run, progress: [...run.progress, notice.state] }, ...others] };
      }
      const { report, current } = notice;
      if (report.revision !== run.revision) throw Error("The result belongs to another revision");
      const previewName = report.result_available ? nextPreview() : undefined;
      return { ...before, runs: [{ ...run, previewName, outcome: { report, current } }, ...others] };
    }
    default:
      return before;
  }
}

export type Revisions = Readonly<{ model?: number; pack?: number }>;
export function revisions(snapshot: Snapshot): Revisions {
  return { model: snapshot.view?.revision, pack: snapshot.pack };
}

export type Session = Awaited<ReturnType<typeof openSession>>;

let nextWindowKey = 0;

export async function openSession(invoke: Invoke, listen: Parameters<typeof observeSession>[0]) {
  const client = await connect(invoke);
  const commands: Record<string, Send> = client.commands;
  const descriptions: Record<string, Description> = client.descriptions;
  const offered = new Map(Object.entries(descriptions).filter(([, info]) => info.layers.includes("window")));
  let snapshot: Snapshot = { runs: [] };
  // Why: An edit can remove the selected record or change its kind. Retain only keys, never the document.
  const kinds = new Map<string, string>();
  let sequence = 0;
  // Why: Removing one preview must never give its name to another solve.
  let previews = 0;
  const nextPreview = () => `Solve ${++previews}`;
  const watchers = new Set<() => void>();
  const update = (event: Notice) => {
    const next = project(snapshot, event, nextPreview);
    if (next === snapshot) return;
    if (event.event === "view") {
      freezeView(event.view);
      const document = event.view.document;
      kinds.clear();
      if (document?.project) kinds.set(document.project.id, document.project.kind);
      for (const row of document?.records ?? []) kinds.set(row.id, row.kind);
    }
    snapshot = next;
    for (const watch of watchers) watch();
  };
  const send = async (name: string, args: string, expected = revisions(snapshot)) => {
    if (!offered.has(name)) throw Error("Unavailable command " + name);
    const parsed = JSON.parse(args);
    if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed)) throw Error("Supply a JSON object");
    const envelope = JSON.stringify({ id: "window-" + ++sequence, request: "window", expected });
    // Why: Reprinting arguments would round large integers before native validation.
    return commands[name](envelope.slice(0, -1) + ',"arguments":' + args + "}").then(reply => {
      if (name === "read_model" || name === "read_solved_view") freezeView(reply);
      return reply;
    }).catch(reason => {
      throw commandFailure(name, reason);
    });
  };
  const close = await observeSession(listen, event => {
    if (event != null) update(event as Notice);
  });
  try {
    if (offered.has("read_model")) update({ event: "view", view: await send("read_model", "{}") as View });
    if (offered.has("read_pack")) {
      const { revision } = await send("read_pack", "{}") as { revision: number };
      update({ event: "pack", revision });
    }
  } catch (error) {
    close();
    throw error;
  }
  return {
    // Why: Two different native sessions can open at the same model revision.
    windowKey: ++nextWindowKey,
    offered: offered as ReadonlyMap<string, Description>,
    send, close,
    snapshot: (): Snapshot => snapshot,
    contains: (key: SelectionKey) => kinds.get(key.id) === key.kind,
    subscribe(watch: () => void) {
      watchers.add(watch);
      return () => { watchers.delete(watch); };
    },
  };
}
