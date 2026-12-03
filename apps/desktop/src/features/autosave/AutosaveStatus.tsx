import type { AutosaveSession } from "./useAutosave";

/** The autosave lines in the toolbar: the notice of item (a), shown for as
 * long as autosave is off (from the settings, so no later status replaces
 * it; Codex r1 P2 on #1718), and the latest status line. A save's backup line
 * (`backupStatusOf`) is one statement with that save's outcome (DEL-07-11
 * REQ-011): shown only while that save's done is the standing outcome
 * (`standingSave`), so a later command that wrote nothing never leaves it. */
export function AutosaveStatus({ autosave, standingSave }: { autosave: Pick<AutosaveSession, "offNotice" | "statusLine" | "backupStatusLine"> & { statusTitle?: string | null; backupStatusOf?: number | null; backupStatusTitle?: string | null }; standingSave?: number | null }) {
  const backupLine = autosave.backupStatusLine && (autosave.backupStatusOf == null || autosave.backupStatusOf === standingSave) ? autosave.backupStatusLine : null;
  // K1 to K7 (Agent 0): the line is short; its file and diagnostics are its title and accessible description.
  const backupTitle = autosave.backupStatusTitle ?? backupLine;
  return (
    <>
      {autosave.offNotice ? (
        <p className="shell-autosave-status shell-autosave-off-status" data-testid="autosave-off-status" role="status" title={autosave.offNotice}>{autosave.offNotice}</p>
      ) : null}
      {autosave.statusLine ? (
        <p className="shell-autosave-status" data-testid="autosave-status" role="status"
          // The line gives way in the toolbar: its title holds the line whole, then the longer sentence of a short form.
          title={autosave.statusTitle && autosave.statusTitle !== autosave.statusLine ? `${autosave.statusLine} ${autosave.statusTitle}` : autosave.statusLine}
          aria-description={autosave.statusTitle && autosave.statusTitle !== autosave.statusLine ? autosave.statusTitle : undefined}>{autosave.statusLine}</p>
      ) : null}
      {backupLine ? (
        <p className="shell-autosave-status" data-testid="backup-status" role="status" title={backupTitle ?? undefined}
          aria-description={backupTitle && backupTitle !== backupLine ? backupTitle : undefined}>{backupLine}</p>
      ) : null}
    </>
  );
}
