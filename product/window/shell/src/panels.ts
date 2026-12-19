import type { ComponentType } from "react";
import type { Session, Snapshot } from "./session.js";

export type PanelProps = Readonly<{
  session: Session;
  snapshot: Snapshot;
  close: () => void;
}>;

export type Panel = Readonly<{
  id: string;
  title: string;
  example: string;
  content: ComponentType<PanelProps>;
  reveal?: (before: Snapshot, after: Snapshot) => boolean;
}>;

export function panels(additions: readonly Panel[]) {
  const registry = new Map<string, Panel>();
  for (const addition of additions) {
    if (!addition.id.trim() || !addition.title.trim() || !addition.example.trim()) {
      throw Error("A panel needs an identity, a title and an example");
    }
    if (registry.has(addition.id)) throw Error("Duplicate panel " + addition.id);
    registry.set(addition.id, addition);
  }
  return registry;
}
