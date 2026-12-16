import { ContextMenu, type ContextMenuEntry, type ContextMenuRequest } from "./ContextMenu.js";

export type RecordKey = Readonly<{ kind: string; id: string }>;

export type EntityCommandEnvironment = Readonly<{
  entries: (target: RecordKey) => readonly ContextMenuEntry[];
}>;

export function entityMenuLabel(target: RecordKey): string {
  return `Commands for ${target.kind} ${target.id}`;
}

/** Surface commands precede any other commands supplied for this selection. */
export function EntityContextMenu({ env, target, leading = [], request, onClose, testId = "entity-context-menu" }: {
  env: EntityCommandEnvironment;
  target: RecordKey;
  leading?: readonly ContextMenuEntry[];
  request: ContextMenuRequest;
  onClose: () => void;
  testId?: string;
}) {
  const commands = env.entries(target);
  const entries = [
    ...leading,
    ...(leading.length && commands.length ? [{ kind: "separator", id: "separator-entity" } as const] : []),
    ...commands
  ];
  return <ContextMenu label={entityMenuLabel(target)} entries={entries} request={request} onClose={onClose} testId={testId} />;
}
