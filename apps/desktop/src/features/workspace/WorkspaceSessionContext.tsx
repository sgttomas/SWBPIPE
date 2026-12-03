import { createContext, useContext } from "react";
import type { ReactNode } from "react";
import type { WorkspaceSession } from "./workspaceSession";

// The session, handed to the shell's components. `AppSession` calls
// `useWorkspaceSession()` once and wraps its JSX in the provider; a component
// reads the slice it needs through one of the hooks below and never calls a
// state hook itself (the import guard test holds that).
//
// A slice object is new on every render of `AppSession`, and so is the session.
// A consumer therefore re-renders whenever `AppSession` does, as every
// unmemoized child of it already did, and no effect or memo lists the session
// or a slice as a dependency: it lists the cells it reads.

const WorkspaceSessionContext = createContext<WorkspaceSession | null>(null);

export function WorkspaceSessionProvider({ session, children }: { session: WorkspaceSession; children: ReactNode }) {
  return <WorkspaceSessionContext.Provider value={session}>{children}</WorkspaceSessionContext.Provider>;
}

/** The whole session. Prefer a slice hook; a component should name what it reads. */
export function useWorkspaceSessionContext(): WorkspaceSession {
  const session = useContext(WorkspaceSessionContext);
  if (!session) throw new Error("WORKSPACE-SESSION-CONTEXT-ABSENT: no WorkspaceSessionProvider above this component");
  return session;
}

export function useSessionModel(): WorkspaceSession["model"] {
  return useWorkspaceSessionContext().model;
}

export function useSessionSelection(): WorkspaceSession["selection"] {
  return useWorkspaceSessionContext().selection;
}

export function useSessionResults(): WorkspaceSession["results"] {
  return useWorkspaceSessionContext().results;
}

/** The results slice, or null outside a session (a panel rendered on its own). */
export function useOptionalSessionResults(): WorkspaceSession["results"] | null {
  return useContext(WorkspaceSessionContext)?.results ?? null;
}

/** The native sentence behind an edit line's short form (DEL-07-07, round one's B5), for the line's title and accessible
 * description: the Apply Operations panel's and the batch review's; null outside a session (a panel rendered on its own). */
export function useOptionalEditLineTitles(): Readonly<{ operation: string | null; batch: string | null }> | null {
  const operations = useContext(WorkspaceSessionContext)?.operations;
  return operations ? { operation: operations.operationMessageTitle, batch: operations.batchMessageTitle } : null;
}

export function useSessionOperations(): WorkspaceSession["operations"] {
  return useWorkspaceSessionContext().operations;
}

export function useSessionProject(): WorkspaceSession["project"] {
  return useWorkspaceSessionContext().project;
}

export function useSessionChrome(): WorkspaceSession["chrome"] {
  return useWorkspaceSessionContext().chrome;
}

export function useSessionHistory(): WorkspaceSession["project"]["history"] {
  return useWorkspaceSessionContext().project.history;
}

/** The session's latest model-check run and its Run control, or null outside a session (a
 * panel rendered on its own). A reader shows the run's own findings; it runs nothing itself. */
export function useOptionalModelChecks(): Pick<WorkspaceSession["chrome"], "modelCheckRun" | "modelCheckBusy" | "handleRunModelChecks"> | null {
  const chrome = useContext(WorkspaceSessionContext)?.chrome;
  return chrome ? { modelCheckRun: chrome.modelCheckRun, modelCheckBusy: chrome.modelCheckBusy, handleRunModelChecks: chrome.handleRunModelChecks } : null;
}

/** Which project or model document the session holds: its project session generation, advanced each
 * time a project or model document is created or opened; null outside a session. A form keys its
 * unqueued drafts by it, so that no draft outlives the document it was taken in. */
export function useOptionalProjectSessionGeneration(): number | null {
  return useContext(WorkspaceSessionContext)?.model.projectSessionGeneration ?? null;
}
