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
import type { NoticeSource, ProjectOperation, ProjectOutcome, StatusOwner } from "./projectOutcome";
import type { Said } from "./outcomeWords";
import { INITIAL_PROJECT_STATUS, backupTold, begun, cannotWriteTold, noticeClosed, noticeSaid, noticeSourceEnded, publishedBy, settledLate, statementClosed, statementHeld, type ProjectStatus } from "./projectStatus";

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
  // The number of each publication of the status line (identical text included): the `seq` a slot's Close names. Nothing
  // reads it as a count of what was said since a write began: a write's late outcome is published by its command's
  // ownership (`settledLate`, round three's E1).
  const projectMessagePublications = useRef(0);
  /** DEL-07-11 REQ-011 (Agent 0): a command begins, once, at its first act, and takes the status: a newer request, in the
   * project session as it stands. The only source of a `StatusOwner`, which every publication that sets the status
   * requires: a command that did not begin cannot publish. The operation acquired after a prompt continues the command
   * that began at the prompt, and begins nothing. `keepsStatus`: a listing (REQ-011: one that succeeds leaves the status
   * as it was). `inside`: a begin made inside an open prompt (each Export MBF attempt), which keeps a refusal that prompt
   * holds (`begun`). */
  const currentOwner = useRef<StatusOwner | null>(null);
  const beginCommand = useCallback((keepsStatus = false, inside = false): StatusOwner => {
    const request = ++projectRequest.current;
    update((prev) => begun(prev, request, keepsStatus, inside));
    const owner = { request, generation: sessionGeneration() } as StatusOwner;
    currentOwner.current = owner;
    return owner;
  }, [update]);
  /** DEL-07-11 REQ-011: a publication by the command of `request`, which sets the status only while that command owns it
   * (`publishedBy`): its words, its kind and its operation together, so that the three cannot disagree. `backupOf` is the
   * write whose backup line belongs to this outcome (a save's done). `request` -1: a command of an earlier project
   * session, which owns nothing. */
  const publishProject = useCallback(
    (request: number, operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, backupOf: number | null = null, elsewhere: NoticeSource | null = null) => {
      const seq = ++projectMessagePublications.current;
      const generation = sessionGeneration();
      update((prev) => publishedBy(prev, request, operation, outcome, details, seq, backupOf, generation, elsewhere));
    },
    // The generation is read when the publication is made, through the session's getter.
    [update]
  );
  /** Something that is not the outcome of a command (the reference inspection's retention, the withheld run said again):
   * the notice slot, beside any statement, which it never removes. The last command's operation and status stand. The
   * project line beside the store says it too, unless it is the withheld run said again (`strip` false), which the line
   * already said at the open. */
  const publishProjectNotice = useCallback((message: string, said: Said, details: string | null, source: NoticeSource, strip = true) => {
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => noticeSaid(prev, message, said, details, source, seq, generation, strip));
  }, [update]);
  /** Words added to the standing line (library warnings found after an open), by the command that owns it: the kind, the
   * operation, the details and the band's standing are kept. */
  const addToProjectMessage = useCallback((request: number, addition: string) => {
    projectMessagePublications.current += 1;
    update((prev) => (prev.owner === request ? { ...prev, message: `${prev.message}${addition}` } : prev));
  }, [update]);
  /** Issue 519 under DEL-07-11 REQ-011 (Agent 0, round three): a write's outcome that arrives after the session moved
   * on, published while its command still OWNS the status, else added to the newer line (`settledLate`). The count of
   * publications made while it ran is no longer read: a notice or the command's own refusal of a quit does not change
   * the owner. */
  const settleLateProject = useCallback((request: number, operation: ProjectOperation, outcome: ProjectOutcome, addition: string, backupOf: number | null = null) => {
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => settledLate(prev, request, operation, outcome, addition, seq, backupOf, generation));
  }, [update]);
  /** Each slot's own Close, by the publication it showed: a newer one is not closed by it. */
  const closeProjectStatement = useCallback((seq: number) => update((prev) => statementClosed(prev, seq)), [update]);
  const closeProjectNotice = useCallback((seq: number) => update((prev) => noticeClosed(prev, seq)), [update]);
  /** The notices of one source ended (`noticeSourceEnded`). */
  const endProjectNotices = useCallback((source: NoticeSource) => update((prev) => noticeSourceEnded(prev, source)), [update]);
  /** DEL-07-11 REQ-011: the statement just published is a refusal held by an open prompt (`statementHeld`). */
  const holdProjectStatement = useCallback(() => update(statementHeld), [update]);
  /** DEL-02-05 REQ-035 under DEL-07-11 REQ-011: a backup outcome the person must be told (refused, unverified or
   * unknown), of its own write `of`, whatever writes followed, and whether or not its line took the toolbar (`lineStood`,
   * `backupTold`). */
  const publishLateBackup = useCallback((line: string, said: Said, of: number, lineStood = true) => {
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => backupTold(prev, line, said, of, seq, generation, lineStood));
  }, [update]);
  /** DEL-07-07: a refusal of the window's writes told to the band (`cannotWriteTold`): at once the first time, and again
   * after its Close only for the person's own act. */
  const tellWindowCannotWrite = useCallback((said: Said, first: boolean, background: boolean) => {
    const seq = ++projectMessagePublications.current;
    const generation = sessionGeneration();
    update((prev) => cannotWriteTold(prev, said, null, first, background, seq, generation));
  }, [update]);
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
    publishProject, publishProjectNotice, publishLateBackup, addToProjectMessage, tellWindowCannotWrite,
    projectMessagePublications, settleLateProject,
    beginCommand, currentOwner, closeProjectStatement, closeProjectNotice, endProjectNotices, holdProjectStatement,
    projectBusy, setProjectBusy
  };
}
