import type { ComponentType } from "react";
import type { SelectionKey } from "@swbpipe/app";
import type { LocateResult } from "./features/workspace/modelSelection.js";
import type { Session, Snapshot } from "./session.js";

export type PanelProps = Readonly<{
  session: Session;
  snapshot: Snapshot;
  close: () => void;
  initialSolve?: string;
  selected?: SelectionKey;
  onSelect?: (key: SelectionKey) => void;
  onLocateResult?: LocateResult;
  // Why: A user navigation supersedes an outstanding drawing request. Preview expiry and unit changes do not.
  drawingNavigation?: number;
  solveActions?: readonly { id: string; label: string; open: (solve: string) => void }[];
}>;

export type CommandNotice = Readonly<{
  message: string;
  detail?: string;
  until?: AbortSignal;
  update?: (snapshot: Snapshot) => { note?: string; warning?: string };
}>;

// Why: The shell owns the send so a panel cannot redirect a menu item to another command.
export type DirectCommand = (read: Session["snapshot"]) => {
  complete(reply: unknown): CommandNotice;
  fail(reason: unknown): void;
};

export type Panel = Readonly<{
  id: string;
  title: string;
  example: string;
  content: ComponentType<PanelProps>;
  directCommands?: ReadonlyMap<string, DirectCommand>;
  reveal?: (before: Snapshot, after: Snapshot) => boolean;
  solveAction?: (session: Session) => string | undefined;
  selectionAction?: string;
}>;

export function panels(additions: readonly Panel[]) {
  return registerPanels(additions).registry;
}

export function registerPanels(additions: readonly Panel[]) {
  const registry = new Map<string, Panel>();
  const directCommands = new Map<string, DirectCommand>();
  for (const addition of additions) {
    if (!addition.id.trim() || !addition.title.trim() || !addition.example.trim()) {
      throw Error("A panel needs an identity, a title and an example");
    }
    if (registry.has(addition.id)) throw Error("Duplicate panel " + addition.id);
    registry.set(addition.id, addition);
    for (const [name, run] of addition.directCommands ?? []) {
      if (!name.trim()) throw Error("A panel command needs a capability name");
      if (directCommands.has(name)) throw Error("Duplicate panel command " + name);
      directCommands.set(name, run);
    }
  }
  return { registry, directCommands };
}
