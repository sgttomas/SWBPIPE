// The desktop side of autosave (D5 slice 2; DEL-02-05 Design
// `autosave-and-backup.md` §1–§3): the settings, the timer, its status line,
// the discard after a landed save and the recovery offer. Called only by the
// session (`useWorkspaceSession`), which owns the model, the guard and the
// modal hold.
//
// - Settings: read from the native file at start; on by default, every 5
//   minutes. Turning autosave off shows a one-line notice that a crash can
//   lose unsaved work (Agent 0, 2026-10-28, item (a)).
// - Timer: one fixed interval, never moved by a late or failed write. Each
//   tick makes a save due while the model has unsaved edits (`modelEdited`).
//   A due save is written once its hash is owned and no project operation or
//   prompt owns the session, with the model and hash current then; until
//   then it polls every 250 ms, and missed ticks make one write, not a queue.
//   At most one autosave is in flight; its completion tries a save that came
//   due meanwhile. A refusal or an unknown outcome keeps the previous record
//   (native) and is retried after 5, 10, 20, 40, then every 60 seconds.
//   The due save belongs to one session generation: an attempt outstanding
//   when the session is replaced writes nothing more, shows nothing and
//   clears, retries or schedules nothing in the new session.
// - After a save lands: that project's records written up to then, and any
//   holding the saved model, are discarded; the store now holds the model.
// - Recovery: at start, and after a stored project opens, records are paired
//   with stored projects by slot and offered one at a time in a modal dialog.
//   Nothing is applied automatically; Open goes through the session's
//   unsaved-changes guard and adopts the record as Open Model Document does.
import { useEffect, useRef, useState } from "react";
import { configureProjectBackup, writeProjectBackup } from "./backupService";
import type { MutableRefObject } from "react";
import { canonicalJsonString } from "../../services/hashService";
import { nativeFailureText } from "../../services/nativeIngress";
import { listLocalProjects } from "../../services/projectService";
import { modelDocumentShapeDiagnostics, modelDocumentSlotValidation } from "../model-file/modelDocumentShape";
import type { ModelHashEvidence, PreviewModel } from "../../types";
import {
  AUTOSAVE_NOT_INCLUDED,
  classifyRecords,
  keptOlderText,
  formatAutosaveTime,
  shortHash,
  whichIsNewerText,
  type RecoveryCandidate,
  type StoredProjectInfo
} from "./autosaveRecovery";
import {
  autosaveSlot,
  DEFAULT_AUTOSAVE_MINUTES,
  DEFAULT_AUTOSAVE_SETTINGS,
  diagnosticsText,
  discardProjectAutosave,
  getAutosaveSettings,
  listProjectAutosaves,
  readProjectAutosave,
  setAutosaveSettings,
  writeProjectAutosave,
  type AutosaveDiagnostic,
  type AutosaveSettings
} from "./autosaveService";
import { AUTOSAVE_CANNOT_WRITE, BACKUP_LINE, backupNotice, failureCode, isRawBodyRefusal, type Said } from "../workspace/outcomeWords";
import { plainFailureText } from "../../services/nativeReopen";

/** Item (a): the notice shown while autosave is off. */
export const AUTOSAVE_OFF_NOTICE = "Autosave is off: a crash can lose unsaved work.";
/** Why the autosave controls are disabled in the browser preview. */
export const AUTOSAVE_DESKTOP_ONLY = "Autosave needs the desktop app.";

export type AutosaveRecoveryChoice = "open" | "keep" | "discard" | "discard-confirmed" | "discard-cancelled";

/** The recovery dialog's content (`AutosaveRecoveryPrompt.tsx`). */
export type AutosaveRecoveryPromptState = {
  fileName: string;
  /** What the record is, when it verified; null when it is unreadable. */
  record: { projectName: string; projectId: string; writtenAt: string; byteCount: number; shortHash: string } | null;
  /** `code: message` of an unreadable record. */
  unreadable: string | null;
  /** Item (b): which is newer. */
  newer: string;
  /** What Open would replace: the working model now open. */
  replaces: string;
  /** The stored project, which stays unchanged. */
  stored: string;
  notIncluded: string;
  /** Discard asks once more. */
  confirmingDiscard: boolean;
  /** Where focus was when the dialog opened; it returns there on close. */
  opener: HTMLElement | null;
  choose: (choice: AutosaveRecoveryChoice) => void;
};

export type AutosaveDeps = {
  /** The desktop app (native commands); off in the browser preview. */
  native: boolean;
  /** The session's `modelEdited`, read at each tick. */
  modelEditedRef: MutableRefObject<boolean>;
  /** The session's model and its hash, only while that hash is owned. */
  saveBasisRef: MutableRefObject<{ model: PreviewModel | null; modelHash: ModelHashEvidence | null }>;
  /** The session generation `saveBasisRef` and `modelEditedRef` were rendered in. */
  sessionGeneration: number;
  /** The session generation now: it advances when a model replaces the
   * session's, before that model renders. */
  currentSessionGeneration: () => number;
  /** True while a project operation or prompt owns the session. */
  projectSessionBusy: () => boolean;
  /** Takes the shared modal hold (`modalHolds.ts`). */
  holdModal: () => () => void;
  /** The working model now open, for "what it would replace". */
  /** `unapplied`: work entered and not yet in the model ("1 drafted run sheet row"), or empty. */
  workingModel: () => { name: string; edited: boolean; unapplied?: string } | null;
  /** Runs the guard, then reads the record verified and adopts it. */
  openAutosave: (fileName: string, writtenAt: string) => Promise<void>;
  /** DEL-02-05 REQ-035 under DEL-07-11 REQ-011: a backup outcome the person must be told (not verified, refused, or
   * unknown) of the save `of`. The session tells it as a notice wherever its line did not take the toolbar (`lineStood`
   * false: a later backup, or a backup settings change, displaced it) or that save no longer stands as the status (the
   * toolbar's backup line says it while both hold). */
  lateBackup?: (line: string, said: Said, of: number, lineStood: boolean) => void;
};

type Scope = { projectId: string; storedHash: string | null } | null;
/** `automatic` (start, an open): modal offers for records the clock calls
 * newer, a status line for the rest. `all` (Recover Autosave…): every record
 * not proven to be its stored project's model is offered. */
type CheckMode = "automatic" | "all";

/** One session generation's due save: `ticks` counts the timer's ticks, and
 * `covered` the last one answered by a recorded write or by a state with
 * nothing to record. */
type DueSave = { generation: number; ticks: number; covered: number; failures: number; retryPending: boolean };

const IDLE_POLL_MS = 250;
/** A failed autosave is tried again after 5 s, then 10, 20, 40 and every 60 s. */
const RETRY_BASE_MS = 5_000;
const RETRY_MAX_MS = 60_000;

export type BackupNoticeKind = "not-written" | "not-verified" | "already-there" | "unknown";

/** DEL-02-05 REQ-035 under DEL-07-11 REQ-011, in Agent 0's words: a backup outcome told as a notice names its project,
 * so that it is not read as another project's once one has been opened. A backup is made only after a verified save of
 * its own write (`replyIsOfThisWrite` in the session), so "The project itself was saved." is true of every one. One
 * sentence for both unknown forms (a reply that cannot tell whether the copy was created names its file in `details`;
 * a call that failed names none). The toolbar's own backup line is unchanged. */
export function backupNoticeSentence(kind: BackupNoticeKind, projectName: string, details: string): string {
  const said = details.replace(/[\s.]+$/, "");
  switch (kind) {
    case "not-written": return `The backup of "${projectName}" was not written: ${said}. The project itself was saved.`;
    case "not-verified": return `The backup of "${projectName}" was written but could not be verified: ${said}. The project itself was saved.`;
    // A reply with creation "existing" reports a copy already there, not a write of this attempt (the wording piece's
    // second defect, Agent 0's words): it is never said to have been written.
    case "already-there": return `A backup of "${projectName}" already existed and could not be verified: ${said}. The project itself was saved.`;
    case "unknown": return `Whether the backup of "${projectName}" was written is not known: ${said}. The project itself was saved.`;
  }
}

export function useAutosave(deps: AutosaveDeps) {
  const depsRef = useRef(deps);
  depsRef.current = deps;
  const [settings, setSettings] = useState<AutosaveSettings | null>(null);
  // The backup line, and (DEL-07-11 REQ-011) the save whose line it is: a line of a save is one statement with that
  // save's outcome, shown only while that outcome stands (`AutosaveStatus`, `standingSave`). Null for a settings line.
  // `title`: what the line's title and accessible description say (a save's backup line: its file and diagnostics, K1 to
  // K7 under Agent 0's words); a settings line is its own title.
  const [backupStatus, setBackupStatus] = useState<{ line: string | null; title: string | null; of: number | null }>({ line: null, title: null, of: null });
  const backupStatusLine = backupStatus.line;
  const setBackupStatusLine = (line: string | null) => setBackupStatus({ line, title: line, of: null });
  /** A backup configuration whose native outcome is unknown (its response was
   * lost): it may have committed, so Turn backups off stays available until a
   * later definite outcome. */
  const [backupSettingsUncertain, setBackupSettingsUncertain] = useState(false);
  const settingsInFlight = useRef(false);
  const backupSequence = useRef(0);
  // The status line, and its title where the line is a short form of a longer sentence (a window that can no longer write:
  // the native sentence); otherwise the line is its own title.
  const [status, setStatus] = useState<{ line: string | null; title: string | null }>({ line: null, title: null });
  const statusLine = status.line;
  const setStatusLine = (line: string | null) => setStatus({ line, title: line });
  // Moves each time an autosave record may have been written or removed, so a view of the
  // records (the Project page's Recover line) reads them again; it carries no other meaning.
  const [recordsRevision, setRecordsRevision] = useState(0);
  const recordsChanged = () => { if (mounted.current) setRecordsRevision((revision) => revision + 1); };
  const [recoveryPrompt, setRecoveryPrompt] = useState<AutosaveRecoveryPromptState | null>(null);
  const [settingBusy, setSettingBusy] = useState(false);
  const inFlight = useRef<Promise<void> | null>(null);
  /** The due save the write in flight was started for. */
  const inFlightDue = useRef<DueSave | null>(null);
  /** The current session generation's due save; replaced when the generation
   * advances or autosave is turned off, so an attempt started for an earlier
   * one changes nothing in it. */
  const due = useRef<DueSave>({ generation: deps.currentSessionGeneration(), ticks: 0, covered: 0, failures: 0, retryPending: false });
  const wake = useRef<number | null>(null);
  const enabled = useRef(false);
  /** The model the last landed save stored, from `afterProjectSaved`. */
  const landedSave = useRef<{ generation: number; projectId: string; modelHash: string } | null>(null);
  const checks = useRef<Promise<void>>(Promise.resolve());
  const mounted = useRef(true);

  // Settings, then the recovery check at start (the desktop runtime is fixed
  // for a session; the tests switch it on after an edit in the browser engine).
  useEffect(() => {
    mounted.current = true;
    if (!deps.native) return () => { mounted.current = false; cancelWake(); };
    void (async () => {
      try {
        const read = await getAutosaveSettings();
        if (!mounted.current) return;
        if (typeof read?.settings?.autosave_minutes !== "number") throw new Error("AUTOSAVE-SETTINGS-RESPONSE: the settings response has no interval");
        setSettings(read.settings);
        if (read.status) setStatusLine(`Autosave settings: ${read.status.code}: ${read.status.message}`);
      } catch (error) {
        if (!mounted.current) return;
        setSettings(DEFAULT_AUTOSAVE_SETTINGS);
        setStatusLine(`Autosave settings could not be read (${nativeFailureText(error)}); autosave uses the default, every ${DEFAULT_AUTOSAVE_MINUTES} minutes.`);
      }
    })();
    scheduleRecoveryCheck(null);
    return () => { mounted.current = false; cancelWake(); };
  }, [deps.native]);

  const minutes = settings?.autosave_minutes ?? 0;
  useEffect(() => {
    if (!deps.native || minutes <= 0) {
      // Off: a due save is dropped with its wake-up, and an
      // attempt still outstanding changes nothing in the next one.
      due.current = { generation: due.current.generation, ticks: 0, covered: 0, failures: 0, retryPending: false };
      cancelWake();
      return;
    }
    enabled.current = true;
    const timer = window.setInterval(() => { currentDue().ticks += 1; void attempt(); }, minutes * 60_000);
    // A save still due from before an interval change is attempted now.
    void attempt();
    return () => {
      enabled.current = false;
      window.clearInterval(timer);
      // A new positive interval preserves the pending wake and its remaining
      // backoff. Off/native changes and unmount cancel it separately.
    };
  }, [deps.native, minutes]);

  /** The due save of the session generation now. A replaced session's due
   * save, with its retry and its failures, ends with it. */
  function currentDue(): DueSave {
    const generation = depsRef.current.currentSessionGeneration();
    if (due.current.generation !== generation) {
      cancelWake();
      due.current = { generation, ticks: 0, covered: 0, failures: 0, retryPending: false };
    }
    return due.current;
  }

  /** Still the session an attempt or a cleanup was started in. */
  function sameSession(generation: number): boolean {
    return mounted.current && depsRef.current.currentSessionGeneration() === generation;
  }

  function cancelWake() {
    if (wake.current !== null) window.clearTimeout(wake.current);
    wake.current = null;
  }

  function wakeIn(ms: number, retryState?: DueSave) {
    cancelWake();
    wake.current = window.setTimeout(() => {
      wake.current = null;
      if (retryState) {
        if (due.current !== retryState || !sameSession(retryState.generation)) return;
        retryState.retryPending = false;
      }
      void attempt();
    }, ms);
  }

  /** Writes the due save if nothing blocks it now; otherwise arranges the
   * wake-up that tries again. The interval itself never moves.
   *
   * The blockers and the hash are refs and callbacks the session changes
   * without telling the hook (no state, no subscription), so no effect can run
   * when one clears: while a save is due and blocked, a 250 ms timer looks
   * again, and it stops when the save is written, nothing is due, autosave is
   * turned off or the window closes. */
  async function attempt(): Promise<void> {
    if (!mounted.current || !enabled.current) return;
    const state = currentDue();
    // Ticks still accrue during backoff, but cannot shorten its delay.
    if (state.covered >= state.ticks || state.retryPending) return;
    const current = depsRef.current;
    if (inFlight.current) {
      // One in flight. This session's own write tries again when it settles;
      // a replaced session's write does not, so this one looks again.
      if (inFlightDue.current !== state && wake.current === null) wakeIn(IDLE_POLL_MS);
      return;
    }
    // Model, hash and edited flag are read together, from the render of this
    // generation only: until a replacing model renders they are the replaced
    // session's.
    const { model, modelHash } = current.saveBasisRef.current;
    if (current.sessionGeneration !== state.generation) {
      if (wake.current === null) wakeIn(IDLE_POLL_MS);
      return;
    }
    if (!current.modelEditedRef.current) {
      // No unsaved edits: nothing is due.
      state.covered = state.ticks;
      state.failures = 0;
      cancelWake();
      return;
    }
    if (current.projectSessionBusy() || !model || !modelHash) {
      if (wake.current === null) wakeIn(IDLE_POLL_MS);
      return;
    }
    // A save that landed holds exactly this model: the store covers it.
    if (landedSave.current?.generation === state.generation && landedSave.current.projectId === model.project.id && landedSave.current.modelHash === modelHash.value) {
      state.covered = state.ticks;
      state.failures = 0;
      cancelWake();
      return;
    }
    cancelWake();
    const covering = state.ticks;
    let recorded = false;
    const run = (async () => {
      try {
        const text = await canonicalJsonString(model);
        // Replaced while the text was made: nothing is written for the
        // replaced session.
        if (!sameSession(state.generation)) return;
        const outcome = await writeProjectAutosave(text, modelHash.value);
        recorded = outcome.outcome === "written" || outcome.outcome === "unchanged";
        if (outcome.outcome === "written") recordsChanged();
        // A record written keeps its own name (slot, time, hash); a session
        // replaced meanwhile is told nothing about it.
        if (!sameSession(state.generation)) return;
        if (outcome.outcome === "written") {
          const warning = outcome.warnings.length > 0 ? ` ${diagnosticsText(outcome.warnings)}` : "";
          setStatusLine(`Autosaved at ${formatAutosaveTime(outcome.written_unix_millis)}.${warning}`);
        } else if (outcome.outcome === "refused") {
          setStatusLine(`Autosave not written: ${diagnosticsText(outcome.diagnostics)}`);
        }
      } catch (error) {
        // DEL-07-07 (Agent 0's words): after the window's IPC fell back, the short form; the band's notice carries the rest,
        // and the native sentence stays in the line's title, word for word (PR 687's R1: nothing rewrites the service's
        // text), as Details carry it.
        const failure = nativeFailureText(error);
        if (sameSession(state.generation)) setStatus(isRawBodyRefusal(failure) ? { line: AUTOSAVE_CANNOT_WRITE, title: plainFailureText(error) ?? failure } : { line: `Autosave not written: ${failure}`, title: null });
      }
    })();
    inFlight.current = run;
    inFlightDue.current = state;
    try {
      await run;
    } finally {
      inFlight.current = null;
      inFlightDue.current = null;
    }
    // Started for a replaced session, or before autosave was turned off: it
    // clears, retries and schedules nothing now.
    if (!mounted.current || !enabled.current || due.current !== state || !sameSession(state.generation)) return;
    if (recorded) {
      // It covers the ticks up to its capture, never one that came while it ran.
      state.covered = Math.max(state.covered, covering);
      state.failures = 0;
      void attempt();
    } else if (state.covered < state.ticks) {
      // Refused, or an unknown outcome: nothing is removed here, and the next
      // try waits a little longer each time, up to a minute.
      state.failures += 1;
      state.retryPending = true;
      wakeIn(Math.min(RETRY_BASE_MS * 2 ** (state.failures - 1), RETRY_MAX_MS), state);
    }
  }

  /** The interval control: 0 is off. */
  async function chooseInterval(next: number): Promise<void> {
    if (!depsRef.current.native || settingsInFlight.current || depsRef.current.projectSessionBusy()) return;
    settingsInFlight.current = true;
    setSettingBusy(true);
    try {
      const outcome = await setAutosaveSettings(next);
      if (!mounted.current) return;
      if (outcome.outcome === "saved") {
        setSettings(outcome.settings);
        // Off: the notice of item (a) is the persistent `offNotice`, not a status line.
        setStatusLine(outcome.settings.autosave_minutes === 0 ? null : `Autosave every ${outcome.settings.autosave_minutes} minutes while there are unsaved edits.`);
      } else {
        setStatusLine(`Autosave setting not changed: ${diagnosticsText(outcome.diagnostics)}`);
      }
    } catch (error) {
      if (mounted.current) setStatusLine(`Autosave setting not changed: ${nativeFailureText(error)}`);
    } finally {
      settingsInFlight.current = false;
      if (mounted.current) setSettingBusy(false);
    }
  }

  /** The explicit local-private choice is made before the native folder chooser.
   * The shared modal hold prevents project replacement or quit during it. */
  async function configureBackup(enabled: boolean, keep: number | null, intent: boolean): Promise<void> {
    const current = depsRef.current;
    if (!current.native || settingsInFlight.current || current.projectSessionBusy()) return;
    settingsInFlight.current = true;
    ++backupSequence.current;
    setSettingBusy(true);
    const release = current.holdModal();
    try {
      const outcome = await configureProjectBackup(enabled, keep, intent);
      if (!mounted.current) return;
      if (outcome.outcome === "saved") {
        setSettings(outcome.settings);
        setBackupSettingsUncertain(false);
        setBackupStatusLine(outcome.settings.backup_folder
          ? "Backups are on after Save Local Project. Existing copies are unchanged."
          : "Backups are off. Existing copies are kept.");
      } else if (outcome.outcome === "refused") {
        setBackupStatusLine(`Backup settings not changed: ${diagnosticsText(outcome.diagnostics)}`);
      }
    } catch (error) {
      // The request may have committed natively before its response was lost.
      // Refresh the authoritative settings, but keep the state uncertain: a
      // read cannot prove a still-running change will not land after it.
      if (!mounted.current) return;
      setBackupSettingsUncertain(true);
      let shown = "The current backup setting could not be read back";
      try {
        const read = await getAutosaveSettings();
        if (mounted.current && typeof read?.settings?.autosave_minutes === "number" && !read.status) {
          setSettings(read.settings);
          shown = read.settings.backup_folder
            ? `The saved settings now show backups on, to ${read.settings.backup_folder}`
            : "The saved settings now show backups off";
        }
      } catch {
        // The unknown outcome below is reported either way.
      }
      if (mounted.current) {
        setBackupStatusLine(`Backup settings outcome unknown (${nativeFailureText(error)}). ${shown}. Turn backups off remains available.`);
      }
    } finally {
      release();
      settingsInFlight.current = false;
      if (mounted.current) setSettingBusy(false);
    }
  }

  /** Independent of autosave cleanup and never awaited by the successful save.
   * Native settings are authoritative even if this window's settings are stale.
   * A later session/save cannot inherit the completion's status. */
  /** `isCurrent`: whether this backup's line may stand in the toolbar (its save is the latest write in its own project
   * session). An outcome the person must be told is told by its own write's number `of`, whatever writes, settings
   * changes or project sessions followed (DEL-02-05 REQ-035 under DEL-07-11 REQ-011, rule 5). `projectName`: the saved
   * project's name, which the notice names (it may be read after another project is opened). */
  async function backupProjectSaved(projectId: string, savedHash: string, isCurrent: () => boolean, of: number | null = null, projectName: string = projectId): Promise<void> {
    if (!depsRef.current.native) return;
    const sequence = ++backupSequence.current;
    if (mounted.current && isCurrent()) setBackupStatusLine(null);
    /** `line`: the toolbar's short line (Agent 0's K words); `full`: the outcome's own sentence, its file and diagnostics,
     * which the line's title and accessible description carry. `told`: an outcome the person must be told, as the notice
     * says it (`backupNoticeSentence`, the project line's words; `backupNotice`, the band's); null for one that says
     * nothing beyond the toolbar's line. */
    const publish = (line: string, full: string, told: { kind: BackupNoticeKind; code: string | null; details: string } | null = null) => {
      if (!mounted.current) return;
      // The settings sequence still keeps a stale line from standing (a later backup, or a backup settings change).
      const lineStood = sequence === backupSequence.current && isCurrent();
      // The title and accessible description carry the outcome's sentence word for word, the native one included (the lane's
      // decision for commit 16, under R1: nothing rewrites a service's text; the error's own message, `plainFailureText`).
      if (lineStood) setBackupStatus({ line, title: full, of });
      // Not gated by a later write, a later backup, a settings change or a later project session: the session says it as
      // a notice, naming its project, wherever its line did not stand, or its own save no longer stands (Agent 0, repair 4;
      // DEL-02-05 REQ-035). A backup that succeeded is said only on its line, under the line's own gate.
      if (told && of !== null) {
        const sentence = backupNoticeSentence(told.kind, projectName, told.details);
        depsRef.current.lateBackup?.(sentence, backupNotice(told.kind, projectName, told.code, [sentence]), of, lineStood);
      }
    };
    const firstCode = (diagnostics: AutosaveDiagnostic[]) => diagnostics[0]?.code ?? null;
    try {
      const outcome = await writeProjectBackup(projectId, savedHash);
      if (outcome.outcome === "written") {
        publish(BACKUP_LINE.written, `Saved. Backup written: ${outcome.file_name}.${outcome.warnings.length ? ` ${diagnosticsText(outcome.warnings)}` : ""}`);
      } else if (outcome.outcome === "unchanged") {
        publish(BACKUP_LINE.unchanged, `Saved. Backup already holds this model: ${outcome.file_name}.${outcome.warnings.length ? ` ${diagnosticsText(outcome.warnings)}` : ""}`);
      } else if (outcome.outcome === "unverified") {
        const details = `${outcome.file_name}. ${diagnosticsText(outcome.diagnostics)}`;
        const unknown = outcome.creation === "unknown";
        publish(unknown ? BACKUP_LINE.unknown : BACKUP_LINE["not-verified"], `Saved. Backup copy ${unknown ? "outcome unknown" : "not verified"}: ${details}`,
          { kind: unknown ? "unknown" : outcome.creation === "existing" ? "already-there" : "not-verified", code: firstCode(outcome.diagnostics), details });
      } else if (outcome.outcome === "refused") {
        publish(BACKUP_LINE["not-written"], `Saved. Backup not written: ${diagnosticsText(outcome.diagnostics)}`,
          { kind: "not-written", code: firstCode(outcome.diagnostics), details: diagnosticsText(outcome.diagnostics) });
      } else {
        publish(BACKUP_LINE.off, BACKUP_LINE.off);
      }
    } catch (error) {
      // Word for word (R1): the service's sentence is not cleaned, in the notice or in the toolbar line's title (`publish`).
      const failure = plainFailureText(error) ?? nativeFailureText(error);
      publish(BACKUP_LINE.unknown, `Saved. Backup outcome unknown: ${failure}`, { kind: "unknown", code: failureCode(failure), details: failure });
    }
  }

  /** Save Local Project landed for `projectId` with `savedHash`: the store now
   * holds that model, so the project's records holding exactly that model are
   * discarded. A record with any other hash is never removed by a save: only
   * its hash proves its work is in the store, and no time can (another window
   * may write newer edits after the save; the user may have kept it for
   * later). A running autosave finishes first, so its record is checked too. */
  async function afterProjectSaved(projectId: string, savedHash: string | null): Promise<void> {
    if (!depsRef.current.native || savedHash === null) return;
    // A session replaced before the cleanup finishes is told nothing about it.
    const generation = depsRef.current.currentSessionGeneration();
    landedSave.current = { generation, projectId, modelHash: savedHash };
    const show = (line: string) => { if (sameSession(generation)) setStatusLine(line); };
    try {
      // Every autosave started before this point finishes first.
      while (inFlight.current) await inFlight.current;
      const slot = await autosaveSlot(projectId);
      const listed = await listProjectAutosaves();
      if (listed?.outcome !== "listed") {
        show(`Autosave not removed after the save: ${listed?.outcome === "refused" ? diagnosticsText(listed.diagnostics) : "AUTOSAVE-LIST-RESPONSE: the listing response is not a listing"}`);
        return;
      }
      for (const entry of listed.entries) {
        if (entry.slot !== slot || entry.model_hash !== savedHash) continue;
        const discarded = await discardProjectAutosave(entry.file_name);
        if (discarded.outcome === "refused") show(`Autosave not removed after the save: ${diagnosticsText(discarded.diagnostics)}`);
      }
    } catch (error) {
      show(`Autosave not removed after the save: ${nativeFailureText(error)}`);
    } finally {
      recordsChanged();
    }
  }

  /** A stored project opened: offer its records. */
  function afterStoredProjectOpened(projectId: string, storedHash: string | null): Promise<void> {
    return scheduleRecoveryCheck({ projectId, storedHash });
  }

  /** Recover Autosave…: offers every record not proven saved, one at a time. */
  function recoverAutosave(): Promise<void> {
    return scheduleRecoveryCheck(null, "all");
  }

  function scheduleRecoveryCheck(scope: Scope, mode: CheckMode = "automatic"): Promise<void> {
    if (!depsRef.current.native) return Promise.resolve();
    checks.current = checks.current.then(() => recoveryCheck(scope, mode)).catch((error) => {
      if (mounted.current) setStatusLine(`Autosave recovery unavailable: ${nativeFailureText(error)}`);
    });
    return checks.current;
  }

  async function recoveryCheck(scope: Scope, mode: CheckMode): Promise<void> {
    // Only Recover autosave…'s listing is the person's act; the check at a session's start and the one after an open are
    // the product's own (DEL-07-07, PR 689 round two's S2: only what a refusal of the window's writes says again depends
    // on it).
    const listed = await listProjectAutosaves(mode === "all" ? { act: true } : {});
    if (!mounted.current) return;
    if (listed?.outcome !== "listed") {
      setStatusLine(`Autosave recovery unavailable: ${listed?.outcome === "refused" ? diagnosticsText(listed.diagnostics) : "AUTOSAVE-LIST-RESPONSE: the listing response is not a listing"}`);
      return;
    }
    let entries = listed.entries;
    if (scope) {
      const slot = await autosaveSlot(scope.projectId);
      entries = entries.filter((entry) => entry.slot === slot);
    }
    if (entries.length === 0) {
      if (mode === "all") setStatusLine("No autosave to recover.");
      return;
    }
    const storedBySlot = new Map<string, StoredProjectInfo>();
    for (const project of await listLocalProjects()) {
      storedBySlot.set(await autosaveSlot(project.project_id), {
        project_id: project.project_id,
        project_name: project.project_name,
        updated_at_unix: project.updated_at_unix,
        model_hash: scope && project.project_id === scope.projectId ? scope.storedHash : null
      });
    }
    const { offers, olderThanStored } = classifyRecords(entries, storedBySlot);
    // Recover Autosave… offers every record not proven saved, newest first.
    const offered = mode === "all"
      ? [...offers, ...olderThanStored].sort((a, b) => b.entry.written_unix_millis - a.entry.written_unix_millis)
      : offers;
    if (mode === "all" && offered.length === 0) {
      setStatusLine("No autosave to recover: each autosave found holds its stored project's model.");
      return;
    }
    if (mode === "automatic" && olderThanStored.length > 0 && mounted.current) setStatusLine(keptOlderText(olderThanStored));
    for (const candidate of offered) {
      if (!mounted.current) return;
      // After Open, the working model is the record: nothing else is offered now.
      if ((await offerRecord(candidate, mode === "all")) === "open") return;
    }
  }

  /** Waits until no project operation or prompt owns the session. */
  async function untilIdle(): Promise<void> {
    while (mounted.current && depsRef.current.projectSessionBusy()) {
      await new Promise((resolve) => setTimeout(resolve, IDLE_POLL_MS));
    }
  }

  /** `byPerson`: offered by the person's Recover autosave…, whose read is the person's act; the check at a session's start
   * or after an open reads on the product's own account (round one's S1). */
  async function offerRecord(candidate: RecoveryCandidate, byPerson: boolean): Promise<"open" | "keep" | "discard"> {
    const { entry, stored } = candidate;
    const writtenAt = formatAutosaveTime(entry.written_unix_millis);
    let record: AutosaveRecoveryPromptState["record"] = null;
    let unreadable: string | null = null;
    try {
      const read = await readProjectAutosave(entry.file_name, byPerson ? { act: true } : {});
      if (read?.outcome === "read") {
        // The open path's webview checks: the shape check and the validator.
        const shape = modelDocumentShapeDiagnostics(read.document);
        const blocking = shape.length > 0 ? shape : modelDocumentSlotValidation(read.document).blocking;
        if (blocking.length > 0) {
          unreadable = diagnosticsText(blocking);
        } else {
          const project = (read.document as PreviewModel).project;
          record = { projectName: project.name, projectId: project.id, writtenAt, byteCount: read.byte_count, shortHash: shortHash(read.model_hash) };
        }
      } else {
        unreadable = read?.outcome === "refused" ? diagnosticsText(read.diagnostics) : "AUTOSAVE-READ-RESPONSE: the read response is not a record";
      }
    } catch (error) {
      unreadable = nativeFailureText(error);
    }
    await untilIdle();
    if (!mounted.current) return "keep";
    const working = depsRef.current.workingModel();
    const replaces = working
      ? `Open autosave replaces the working model now open, \`${working.name}\`${working.edited
        ? `, which has unsaved edits${working.unapplied ? `, and ${working.unapplied} not yet in the model,` : ""} (you are asked about them first)`
        : working.unapplied ? `, with ${working.unapplied} not yet in the model (you are asked about them first)` : ", which has no unsaved edits"}.`
      : "Open autosave opens it as the working model.";
    const storedText = stored
      ? `The stored project \`${stored.project_name}\`, last saved ${formatAutosaveTime(stored.updated_at_unix * 1000)}, stays unchanged until you save and confirm the replace prompt.`
      : "No stored project is changed: Save Local Project saves the recovered model as a local project.";
    const choice = await new Promise<"open" | "keep" | "discard">((resolve) => {
      const release = depsRef.current.holdModal();
      // Captured before the workspace turns inert, which drops its focus.
      const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      const show = (confirmingDiscard: boolean) => setRecoveryPrompt({
        fileName: entry.file_name,
        record,
        unreadable,
        newer: whichIsNewerText(candidate),
        replaces,
        stored: storedText,
        notIncluded: AUTOSAVE_NOT_INCLUDED,
        confirmingDiscard,
        opener,
        choose: (picked) => {
          if (picked === "discard") return show(true);
          if (picked === "discard-cancelled") return show(false);
          // Open is offered only for a record that verified.
          if (picked === "open" && !record) return;
          release();
          setRecoveryPrompt(null);
          resolve(picked === "discard-confirmed" ? "discard" : picked);
        }
      });
      show(false);
    });
    if (choice === "keep") {
      setStatusLine(`Autosave kept for later (written ${writtenAt}); it is offered again at the next start or open of its project.`);
    } else if (choice === "discard") {
      try {
        const discarded = await discardProjectAutosave(entry.file_name, { act: true });
        if (!mounted.current) return choice;
        recordsChanged();
        setStatusLine(discarded.outcome === "refused"
          ? `Autosave not discarded: ${diagnosticsText(discarded.diagnostics)}`
          : `Autosave written ${writtenAt} discarded.`);
      } catch (error) {
        if (mounted.current) setStatusLine(`Autosave not discarded: ${nativeFailureText(error)}`);
      }
    } else {
      await depsRef.current.openAutosave(entry.file_name, writtenAt);
    }
    return choice;
  }

  return {
    /** Null until the native settings are read (and always in the browser preview). */
    settings,
    /** Item (a): shown for as long as autosave is off, apart from the status line. */
    offNotice: settings?.autosave_minutes === 0 ? AUTOSAVE_OFF_NOTICE : null,
    /** Moves when an autosave record may have been written or removed (a write, a discard, the cleanup after a save). */
    recordsRevision,
    settingBusy,
    statusLine,
    /** The status line's title and accessible description: the line itself, or the longer sentence of a short form. */
    statusTitle: status.title,
    backupStatusLine,
    /** The backup line's title and accessible description (its file and diagnostics). */
    backupStatusTitle: backupStatus.title,
    /** The save whose backup line `backupStatusLine` is; null for a settings line. */
    backupStatusOf: backupStatus.of,
    backupSettingsUncertain,
    recoveryPrompt,
    chooseInterval,
    configureBackup,
    backupProjectSaved,
    afterProjectSaved,
    afterStoredProjectOpened,
    recoverAutosave
  };
}

export type AutosaveSession = ReturnType<typeof useAutosave>;
