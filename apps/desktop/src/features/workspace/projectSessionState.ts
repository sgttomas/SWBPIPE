import { useCallback, useRef, useState } from "react";
import { useSequencedState } from "./reportSourceSequence";
import type {
  LocalProjectIndexEntry,
  LocalProjectSummary,
  LocalStorageCapability,
  ModelDocumentVersionStatus,
  ModelHashIntegrityEvidence,
  ProjectEnvelopeHashEvidence,
  ProjectEnvelopeHashIntegrityEvidence
} from "../../types";
import { PROJECT_OPERATION_COMMAND, type ProjectOperation, type ProjectOutcome, type ProjectOutcomeKind, type StatusCommand } from "./projectOutcome";

/** The project status line (DEL-07-11 REQ-011): the last publication's words, kind and details;
 * the last operation, as the panels and records read it; and the last command's outcome, which
 * the status beside the project's name says (a notice, and a listing that succeeds, leave it
 * standing). `seq` is the publication (0 before any); `backupOf` the write whose backup line
 * belongs to the standing outcome. */
export type ProjectStatus = {
  message: string;
  details: string | null;
  kind: ProjectOutcomeKind;
  /** A done that raises a notice. */
  notice: boolean;
  operation: ProjectOperation;
  /** The last command's outcome; null before any. */
  command: StatusCommand | null;
  seq: number;
  backupOf: number | null;
};

const INITIAL_PROJECT_STATUS: ProjectStatus = {
  message: "Local project store not opened.", details: null, kind: "progress", notice: false,
  operation: "not_started", command: null, seq: 0, backupOf: null
};

/** A publication of a command's outcome over the status as it stood. */
function published(prev: ProjectStatus, operation: ProjectOperation, outcome: ProjectOutcome, details: string | null, seq: number, backupOf: number | null): ProjectStatus {
  const fields = { message: outcome.message, kind: outcome.kind, notice: outcome.kind === "done" && outcome.notice === true, details, operation, seq };
  // A listing that succeeds shows as the list: the status says what it said (Agent 0).
  if (outcome.kind === "notice" || (outcome.kind === "done" && PROJECT_OPERATION_COMMAND[operation] === "list")) return { ...prev, ...fields };
  return { ...fields, command: { operation, outcome }, backupOf };
}

/**
 * The project cells of the workspace session: the project request counter, the
 * storage capability, the project summary and index, the hash, integrity and
 * version evidence of the open project, and the project message, operation
 * and busy flag. It declares no effect and no handler.
 *
 * Called only by the session, which is `useWorkspaceSession` in
 * `workspaceSession.ts`. Its setters are not for components: the storage
 * capability is set by the session's mount effect, and every other cell here
 * only by its project handlers.
 */
export function useProjectSessionState(advanceReportSource?: () => number) {
  // The project-command generation. Every command that can publish the project
  // status line advances it when it starts (the five project writes and opens,
  // List, Save Model Document, the recovery export, both Save Handoff stages)
  // or when it publishes an unsaved-edits refusal, so a response from an older
  // request can tell that a newer command has started.
  const projectRequest = useRef(0);
  const projectOperationOwner = useRef<symbol | null>(null);
  const [storageCapability, setStorageCapability] = useState<LocalStorageCapability | null>(null);
  // DEL-08-01 REQ-022: the project summary is report-bound (the report source sequence).
  const [projectSummary, setProjectSummary] = useSequencedState<LocalProjectSummary | null>(null, advanceReportSource);
  const [projectIndex, setProjectIndex] = useState<LocalProjectIndexEntry[] | null>(null);
  const [modelHashIntegrity, setModelHashIntegrity] = useState<ModelHashIntegrityEvidence | null>(null);
  const [projectEnvelopeHash, setProjectEnvelopeHash] = useState<ProjectEnvelopeHashEvidence | null>(null);
  const [modelDocumentVersion, setModelDocumentVersion] = useState<ModelDocumentVersionStatus | null>(null);
  const [projectEnvelopeHashIntegrity, setProjectEnvelopeHashIntegrity] =
    useState<ProjectEnvelopeHashIntegrityEvidence | null>(null);
  const [projectStatus, setProjectStatus] = useState<ProjectStatus>(INITIAL_PROJECT_STATUS);
  // Issue 519: every publication of the status line, counted when it is made (identical text
  // included), so that a write settling late can tell whether anything was published since it began.
  const projectMessagePublications = useRef(0);
  /** DEL-07-11 REQ-011: the one publication of a project command's outcome: its words, its kind
   * and its operation together, so that the three cannot disagree. `backupOf` is the write whose
   * backup line belongs to this outcome (a save's done), the one statement of point 3. */
  const publishProject = useCallback(
    (operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, backupOf: number | null = null) => {
      const seq = ++projectMessagePublications.current;
      setProjectStatus((prev) => published(prev, operation, outcome, details, seq, backupOf));
    },
    []
  );
  /** Something that is not the outcome of a command (the reference inspection's retention, the
   * withheld run said again): the band without the alert's first words. The last command's
   * operation and status stand. */
  const publishProjectNotice = useCallback((message: string, details: string | null = null) => {
    const seq = ++projectMessagePublications.current;
    setProjectStatus((prev) => ({ ...prev, message, details, kind: "notice", notice: false, seq }));
  }, []);
  /** Words added to the standing line (library warnings found after an open): the kind, the
   * operation, the details and the band's standing are kept. */
  const addToProjectMessage = useCallback((addition: string) => {
    projectMessagePublications.current += 1;
    setProjectStatus((prev) => ({ ...prev, message: `${prev.message}${addition}` }));
  }, []);
  /** Issue 519: a write's outcome that arrives after the session moved on. Where nothing was
   * published since the write began (`seen`), `outcome` takes the line and its details are
   * cleared; otherwise `addition` is added to the newer message, whose kind and details stay. */
  const settleLateProject = useCallback((seen: number, operation: ProjectOperation, outcome: ProjectOutcome, addition: string, backupOf: number | null = null) => {
    const unchanged = projectMessagePublications.current === seen;
    const seq = ++projectMessagePublications.current;
    setProjectStatus((prev) => unchanged
      ? published(prev, operation, outcome, null, seq, backupOf)
      : { ...prev, message: `${prev.message}${addition}` });
  }, []);
  // The band the person closed (by the publication it showed); the next project command closes it too.
  const [projectBandClosed, setProjectBandClosed] = useState(0);
  const closeProjectBand = useCallback(() => setProjectBandClosed(projectMessagePublications.current), []);
  const [projectBusy, setProjectBusy] = useState(false);
  return {
    projectRequest,
    projectOperationOwner,
    storageCapability, setStorageCapability,
    projectSummary, setProjectSummary,
    projectIndex, setProjectIndex,
    modelHashIntegrity, setModelHashIntegrity,
    projectEnvelopeHash, setProjectEnvelopeHash,
    modelDocumentVersion, setModelDocumentVersion,
    projectEnvelopeHashIntegrity, setProjectEnvelopeHashIntegrity,
    projectMessage: projectStatus.message,
    projectMessageDetails: projectStatus.details,
    projectOperation: projectStatus.operation as string,
    projectStatus,
    publishProject, publishProjectNotice, addToProjectMessage,
    projectMessagePublications, settleLateProject,
    projectBandClosed, closeProjectBand,
    projectBusy, setProjectBusy
  };
}
