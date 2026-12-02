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
import type { NoticeSource, ProjectOperation, ProjectOutcome } from "./projectOutcome";
import { INITIAL_PROJECT_STATUS, backupStands, commandBegun, noticeClosed, noticeSaid, published, statementClosed, type ProjectStatus } from "./projectStatus";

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
export function useProjectSessionState(advanceReportSource?: () => number, sessionGeneration: () => number = () => 0) {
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
  // The status as last set, read at once by a decision that cannot wait for a render (a late backup
  // outcome: does its save still stand?). Every change goes through `update`, which keeps the two equal.
  const statusRef = useRef<ProjectStatus>(INITIAL_PROJECT_STATUS);
  const update = useCallback((next: (prev: ProjectStatus) => ProjectStatus) => {
    statusRef.current = next(statusRef.current);
    setProjectStatus(statusRef.current);
  }, []);
  // Issue 519: every publication of the status line, counted when it is made (identical text
  // included), so that a write settling late can tell whether anything was published since it began.
  const projectMessagePublications = useRef(0);
  /** DEL-07-11 REQ-011: the one publication of a project command's outcome: its words, its kind
   * and its operation together, so that the three cannot disagree. `backupOf` is the write whose
   * backup line belongs to this outcome (a save's done), the one statement of point 3. */
  const publishProject = useCallback(
    (operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, backupOf: number | null = null) => {
      const seq = ++projectMessagePublications.current;
      const generation = sessionGeneration();
      update((prev) => published(prev, operation, outcome, details, seq, backupOf, generation));
    },
    // The generation is read when the publication is made, through the session's getter.
    []
  );
  /** Something that is not the outcome of a command (the reference inspection's retention, a late
   * backup outcome, a superseded export, the withheld run said again): the notice slot, beside any
   * statement, which it never removes. The last command's operation and status stand. The project
   * line beside the store says it too, unless it is the withheld run said again (`strip` false),
   * which the line already said at the open. */
  const publishProjectNotice = useCallback((message: string, details: string | null, source: NoticeSource, strip = true) => {
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => noticeSaid(prev, message, details, source, seq, generation, strip));
  }, []);
  /** Words added to the standing line (library warnings found after an open): the kind, the
   * operation, the details and the band's standing are kept. */
  const addToProjectMessage = useCallback((addition: string) => {
    projectMessagePublications.current += 1;
    update((prev) => ({ ...prev, message: `${prev.message}${addition}` }));
  }, []);
  /** Issue 519: a write's outcome that arrives after the session moved on. Where nothing was
   * published since the write began (`seen`), `outcome` takes the line and its details are
   * cleared; otherwise `addition` is added to the newer message, whose kind and details stay. */
  const settleLateProject = useCallback((seen: number, operation: ProjectOperation, outcome: ProjectOutcome, addition: string, backupOf: number | null = null) => {
    const unchanged = projectMessagePublications.current === seen;
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => unchanged
      ? published(prev, operation, outcome, null, seq, backupOf, generation)
      : { ...prev, message: `${prev.message}${addition}` });
  }, []);
  /** DEL-07-11 REQ-011: the next project command starts: the statement is cleared, and a notice that
   * was the last command's own outcome with it; a notice of a standing fact stays while it is true. */
  const beginProjectCommand = useCallback(() => update(commandBegun), [update]);
  /** Each slot's own Close, by the publication it showed: a newer one is not closed by it. */
  const closeProjectStatement = useCallback((seq: number) => update((prev) => statementClosed(prev, seq)), [update]);
  const closeProjectNotice = useCallback((seq: number) => update((prev) => noticeClosed(prev, seq)), [update]);
  /** DEL-02-05 REQ-035 under DEL-07-11 REQ-011: a backup outcome the person must be told (refused,
   * unverified or unknown), for the write `of`. While that write's save stands as the status, the
   * toolbar's backup line says it; otherwise it is said as a notice, in the backup's own sentence. */
  const publishLateBackup = useCallback((line: string, of: number) => {
    if (backupStands(statusRef.current, of)) return;
    publishProjectNotice(line, null, "late-backup");
  }, [publishProjectNotice]);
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
    publishProject, publishProjectNotice, publishLateBackup, addToProjectMessage,
    projectMessagePublications, settleLateProject,
    beginProjectCommand, closeProjectStatement, closeProjectNotice,
    projectBusy, setProjectBusy
  };
}
