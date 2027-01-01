import type { DirectCommand } from "../../panels.js";
import type { Session, Snapshot } from "../../session.js";
import { diagnosticList } from "./diagnosticList.js";
import { declaredSolves } from "./recordedSolves.js";
import { confirmed, confirmedProject, type ProjectIdentity, type ProjectReceipt, type Receipt } from "./storedDocumentExport.js";

export const saveAsHint = "Choose a new name. Existing files cannot be replaced.";

export function documentSave(name: string) {
  return name === "save_model" || name === "save_project";
}

type Confirmation = {
  summary: string; revision: number; file: ProjectIdentity; uncertain?: boolean;
  project?: {solves: number; missing: readonly string[]};
};
type FileNote = Confirmation | {summary: string; file?: never};
type View = NonNullable<Snapshot["view"]>;
const durability = new Set<Receipt["durability"]>(["synced", "uncertain"]);

/** The installed command opens a native chooser and returns the selected file's identity. */
export async function chooseModel(session: Session, view: View, opening: boolean): Promise<FileNote> {
  const command = opening ? "open_model" : "save_model";
  const reply = await session.send(command, "{}", {model:view.revision});
  return validate(view, opening, reply);
}

function validate(view: View, opening: boolean, raw: unknown): FileNote {
  const reply = raw as Receipt | null;
  if (reply === null) return {summary:opening ? "Open cancelled" : "Save cancelled"};
  const file = confirmed(reply);
  if (opening) {
    if (reply.revision !== view.revision + 1) throw Error("The opened revision is out of date");
    return {summary:"Opened revision " + reply.revision, revision:reply.revision, file};
  }
  if (reply.revision !== view.revision || file.state !== view.state || file.sha256 !== file.state ||
      typeof reply.replaced !== "boolean" || !durability.has(reply.durability)) {
    throw Error("The save receipt does not confirm this model revision");
  }
  return {summary:"Saved revision " + reply.revision, revision:reply.revision, file, uncertain:reply.durability === "uncertain"};
}

function validateProject(view: View, opening: boolean, raw: unknown): FileNote {
  const reply = raw as ProjectReceipt | null;
  if (reply === null) return {summary:opening ? "Open cancelled" : "Save cancelled"};
  const file = confirmedProject(reply, opening);
  const {revision, missing = [], solves = 0, durability:sync} = reply;
  if (opening) {
    if (revision !== view.revision + 1) throw Error("The opened revision is out of date");
    if (!Number.isSafeInteger(reply.solves) || solves < 0 || !Array.isArray(reply.missing) ||
        !missing.every(line => typeof line === "string" && line.trim())) {
      throw Error("The open receipt does not describe this project's history");
    }
    return {summary:"Opened project, revision " + revision, revision, file, project:{solves, missing}};
  }
  if (revision !== view.revision || file.state !== view.state ||
      typeof reply.replaced !== "boolean" || !durability.has(sync)) {
    throw Error("The save receipt does not confirm this project");
  }
  return {summary:"Saved project, revision " + revision, revision, file, uncertain:sync === "uncertain",
    project:{solves:0, missing:[]}};
}

const waitingForModel = "Waiting for the opened model.";

export function fileUpdate(last: Confirmation, {view}: Snapshot) {
  const same = view?.state === last.file.state;
  let note: string | undefined;
  if (!view || view.revision < last.revision) note = waitingForModel;
  else if (view.revision > last.revision) {
    note = "Revision " + view.revision + (!same ? " differs from this file."
      : last.project ? " has the same model as this file." : " has the same contents as this file.");
  }
  const warnings = [];
  if (view?.revision === last.revision && !same) warnings.push("The model shown does not match the file for this revision.");
  if (last.uncertain) warnings.push("Saved. The folder sync is unconfirmed.");
  if (last.project) warnings.push(...last.project.missing);
  return {note, warning:warnings.join(" ") || undefined};
}

type Action = {pending?: string; last?: Confirmation; lastProject?: Confirmation; cancelled?: string; problem?: string[]};

function actions() {
  const listeners = new Set<() => void>();
  let current: Action = {};
  let notice: AbortController | undefined;
  function publish(next: Action) {
    current = next;
    for (const notify of listeners) notify();
  }
  return {
    snapshot: () => current,
    subscribe(notify: () => void) {
      listeners.add(notify);
      return () => { listeners.delete(notify); };
    },
    begin(view: View, opening: boolean, kind = "model") {
      if (current.pending) return "A file choice is already in progress.";
      const {last, lastProject} = current;
      if (last && view.revision < last.revision) return waitingForModel;
      notice?.abort();
      notice = new AbortController();
      publish({lastProject, pending:opening ? "Opening " + kind + "…" : "Saving revision " + view.revision + "…"});
      return {
        until: notice.signal,
        finish(note: FileNote) {
          // Why: A standalone model save leaves the open project and its last receipt intact.
          if (!note.file) publish({last, lastProject, cancelled:note.summary});
          else publish({last:note, lastProject:note.project ? note : opening ? undefined : lastProject});
        },
        fail(reason: unknown) {
          publish({last, lastProject, problem:diagnosticList(reason)});
        },
      };
    },
  };
}

// Why: Changing panels unmounts the controls while the native chooser or write may still be active.
type Read = Session["snapshot"];
const sessions = new WeakMap<Read, ReturnType<typeof actions>>();
export function fileActions(read: Read) {
  let result = sessions.get(read);
  if (!result) {
    result = actions();
    sessions.set(read, result);
  }
  return result;
}

export function fileCommand(opening: boolean, project = false): DirectCommand {
  return read => {
    const view = read().view;
    if (!view) throw Error("Waiting for the native model.");
    const action = fileActions(read).begin(view, opening, project ? "project" : "model");
    if (typeof action === "string") throw Error(action);
    return {
      complete(reply) {
        const result = (project ? validateProject : validate)(view, opening, reply);
        action.finish(result);
        const notice = {message:result.summary, until:action.until};
        if (!result.file) return notice;
        const solves = result.project?.solves;
        return {...notice, detail:result.file.name, update:(snapshot: Snapshot) => {
          const update = fileUpdate(result, snapshot);
          return {...update, note:update.note ?? (solves ? declaredSolves(solves) : undefined)};
        }};
      },
      fail: action.fail,
    };
  };
}
