import type { DirectCommand } from "../../panels.js";
import type { Session, Snapshot } from "../../session.js";
import { diagnosticList } from "./diagnosticList.js";
import { confirmed, type Identity, type Receipt } from "./storedDocumentExport.js";

type Confirmation = {summary: string; revision: number; file: Identity; uncertain?: boolean};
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

const waitingForModel = "Waiting for the opened model.";

export function fileUpdate(last: Confirmation, {view}: Snapshot) {
  const same = view?.state === last.file.state;
  let note: string | undefined;
  if (!view || view.revision < last.revision) note = waitingForModel;
  else if (view.revision > last.revision) {
    note = "Revision " + view.revision + (same ? " has the same contents as this file." : " differs from this file.");
  }
  const warnings = [];
  if (view?.revision === last.revision && !same) warnings.push("The model shown does not match the file for this revision.");
  if (last.uncertain) warnings.push("Saved. The folder sync is unconfirmed.");
  return {note, warning:warnings.join(" ") || undefined};
}

type Action = {pending?: string; last?: Confirmation; cancelled?: string; problem?: string[]};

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
    begin(view: View, opening: boolean) {
      if (current.pending) return "A file choice is already in progress.";
      const {last} = current;
      if (last && view.revision < last.revision) return waitingForModel;
      notice?.abort();
      notice = new AbortController();
      publish({pending:opening ? "Opening model…" : "Saving revision " + view.revision + "…"});
      return {
        until: notice.signal,
        finish(note: FileNote) {
          publish(note.file ? {last:note} : {last, cancelled:note.summary});
        },
        fail(reason: unknown) {
          publish({last, problem:diagnosticList(reason)});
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

export function fileCommand(opening: boolean): DirectCommand {
  return read => {
    const view = read().view;
    if (!view) throw Error("Waiting for the native model.");
    const action = fileActions(read).begin(view, opening);
    if (typeof action === "string") throw Error(action);
    return {
      complete(reply) {
        const result = validate(view, opening, reply);
        action.finish(result);
        const notice = {message:result.summary, until:action.until};
        if (!result.file) return notice;
        return {...notice, detail:result.file.name, update:(snapshot: Snapshot) => fileUpdate(result, snapshot)};
      },
      fail: action.fail,
    };
  };
}
