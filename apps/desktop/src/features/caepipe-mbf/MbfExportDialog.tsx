import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { canonicalJsonString } from "../../services/hashService";
import type { ModelHashEvidence, PreviewModel } from "../../types";
import {
  prepareModelDocumentSave,
  type LibraryResolution,
  type ModelFileDiagnostic
} from "../model-file/modelDocumentSave";
import {
  INGRESS_RAW_BODY_REQUIRED,
  MBF_ASSUMPTIONS_SENTENCE,
  MBF_BOUNDARY_SENTENCE,
  MBF_EXPORT_INTENT_LABEL,
  MBF_EXPORT_OUTPUT_TOO_LARGE,
  MBF_EXPORT_REVIEW_STALE,
  MBF_EXPORT_ROUTE,
  MBF_EXPORT_UNAVAILABLE,
  MBF_OUTPUT_TOO_LARGE_SENTENCE,
  MBF_REVIEW_NATIVE_ONLY,
  MBF_REVIEW_NATIVE_ONLY_SENTENCE,
  MBF_REVIEW_TRUNCATED,
  MBF_REVIEW_TRUNCATED_SENTENCE,
  MBF_IDENTITY_FILE_SUFFIX,
  MBF_IDENTITY_SENTENCE,
  MBF_PROFILE_LABEL,
  MBF_PROFILE_OPEN_ITEMS,
  MBF_REPLACE_SENTENCE,
  MBF_UNDECLARED_MATERIAL_SENTENCE,
  defaultReferenceTemperature,
  familyLabel,
  mbfExportSettings,
  mbfFailureDiagnostic,
  mbfRefusalText,
  mbfReview,
  mbfSaveOutcomeUnknown,
  mbfSaveRefusalText,
  mbfSettingsJson,
  reviewAdmitsSave,
  reviewBlockingCodes,
  savedStatusLine,
  suggestedMbfName,
  type MbfExportSettings,
  type MbfReview,
  type MbfReviewEntry,
  type MbfReviewListCounts,
  type ReviewMbfExport,
  type SaveMbfExport
} from "./mbfExport";
import { markMbfExportUnavailable, mbfExportUnavailable, subscribeMbfExportUnavailable } from "./mbfExportCancel";

/** The open Export MBF… dialog (DEL-17-04 Design `desktop-mbf-export-import.md` §3.1–§3.3, §3.9.5). The workspace
 * session (slice 4b.2b) opens it from File > Export MBF… and the Exports section's Model batch file panel, and supplies
 * the barrier's `reviewMbfExport` and `saveMbfExport` (`mbfExportCancel.ts`: the native `review_mbf_export` and
 * `save_mbf_export`) and its `retire`. */
export type MbfExportDialogRequest = {
  model: PreviewModel;
  modelHash: ModelHashEvidence | null;
  projectName: string;
  /** Focus returns here when the dialog closes. */
  opener: HTMLElement | null;
  close: () => void;
  /** The request's one logical retirement through the barrier (`retireMbfExportSession`), owned by the workspace session
   * (`mbfExportSession.ts`): the dialog calls it when it closes or unmounts, and the session's end calls the same one, so
   * only the first call sends anything. Whatever review or save the dialog started is cancelled natively before it
   * writes; a save past its commit is not interrupted, and the session reports its outcome. */
  retire: () => void;
  saveMbfExport: SaveMbfExport;
  /** DEL-07-11 REQ-011: how a save attempt ended while the dialog is open, in the dialog's own sentences, word for word:
   * saved (whether the folder's update is durable decides whether it raises a notice), refused (what the dialog lists,
   * a refusal before the chooser included), or the chooser cancelled (the dialog says nothing of it). The session
   * publishes it as the command's outcome, and on close says a dialog whose last attempt wrote nothing as cancelled. */
  ended?: (attempt: MbfSaveAttempt) => void;
  /** DEL-07-11 REQ-011 (Agent 0): each save attempt is its command's begin, told when Save is pressed. */
  begin?: () => void;
  /** The native review (§3.9.5), or null in the browser-only route, which has no native review and no save: the
   * dialog then declines the review with `MBF-REVIEW-NATIVE-ONLY` and runs no writer. */
  reviewMbfExport: ReviewMbfExport | null;
  /** The model's library references resolved against the local store (`resolveLibraryDispositions`). */
  libraries?: LibraryResolution;
};

/** A save attempt's ending inside the dialog (`ended`). */
export type MbfSaveAttempt =
  | { outcome: "saved"; sentence: string; durable: boolean; fileName: string }
  | { outcome: "refused"; sentence: string; items: readonly ModelFileDiagnostic[] }
  /** Refused after the window's fallback: the file may have been written (`mbfSaveOutcomeUnknown`). */
  | { outcome: "unknown"; sentence: string; items: readonly ModelFileDiagnostic[]; service: readonly string[] }
  | { outcome: "cancelled" };

/** A refusal's item as the dialog lists it: its code, its path where it has one, and the product-side description. */
function refusalItemText(item: ModelFileDiagnostic): string {
  return `${item.code}${item.path ? ` (${item.path})` : ""}: ${mbfSaveRefusalText(item)}`;
}
/** The refusal the dialog lists, as one statement for the session: its items in order, word for word; one whose
 * outcome is unknown says so by its kind. */
function refusalAttempt(items: readonly ModelFileDiagnostic[]): MbfSaveAttempt {
  const sentence = items.map(refusalItemText).join(" ");
  // Each item with its product text (`mbfSaveRefusalText`), for the band's words (rule 3; B42 for an unknown outcome).
  const shown = items.map((item) => ({ ...item, message: mbfSaveRefusalText(item) }));
  // An unknown outcome also hands over the service's own sentences, which `sentence` gives in the product's words
  // (B42; Agent 0, decisions 15, item 1): shown behind Details beside the message.
  return mbfSaveOutcomeUnknown(items) ? { outcome: "unknown", sentence, items: shown, service: items.map((item) => item.message) } : { outcome: "refused", sentence, items: shown };
}

type ReviewState =
  | { key: string; phase: "running" }
  | { key: string; phase: "ready"; review: MbfReview }
  | { key: string; phase: "declined"; diagnostics: ModelFileDiagnostic[] }
  | { key: string; phase: "failed"; message: string };

const CLAIMED_HASH = /^sha256:[0-9a-f]{64}$/;

/** The refusal of a start this page no longer sends (`mbfExportCancel.ts`, "Export unavailable in this page"). */
const UNAVAILABLE: ModelFileDiagnostic = { code: MBF_EXPORT_UNAVAILABLE, path: "", message: "" };

/** File > Export MBF…: the review of what the writer writes and leaves out, then the save of the model batch file
 * and its identity file through the native chooser. Modal like Save Model Document: Tab stays on its controls, window
 * shortcuts are held back, Escape closes, and focus returns to the opener. The review runs again whenever the model
 * or a setting changes; Save is available only for a current review of a written file, with the explicit choice, in a
 * page that can still send an export (none after a save whose outcome was unknown, until a reload or a restart). */
export function MbfExportDialog({ request }: { request: MbfExportDialogRequest | null }) {
  const dialog = useRef<HTMLElement>(null);
  const titleInput = useRef<HTMLInputElement>(null);
  const [title, setTitle] = useState("");
  const [temperature, setTemperature] = useState("");
  const [label, setLabel] = useState("");
  const [intent, setIntent] = useState(false);
  const [state, setState] = useState<ReviewState | null>(null);
  const [nonce, setNonce] = useState(0);
  const [saving, setSaving] = useState(false);
  const [refusal, setRefusal] = useState<ModelFileDiagnostic[]>([]);
  const [status, setStatus] = useState("");
  // This page can no longer send an export: an earlier save's outcome was unknown. Only a reload or a restart clears
  // it, so neither a new request nor a new review does.
  const unavailable = useSyncExternalStore(subscribeMbfExportUnavailable, mbfExportUnavailable, mbfExportUnavailable);
  // The request this dialog is showing, or null once it has closed: a save's outcome is shown only while it is.
  const liveRequest = useRef<MbfExportDialogRequest | null>(null);

  const temperatureUnit = defaultReferenceTemperature(request?.model.project?.units?.temperature).unit;
  // A new request (another model or project) starts from its defaults.
  useLayoutEffect(() => {
    if (!request) return;
    setTitle(request.projectName);
    setTemperature(String(defaultReferenceTemperature(request.model.project?.units?.temperature).value));
    setLabel("");
    setIntent(false);
    setRefusal([]);
    setStatus("");
    // A save of an earlier request that has not settled belongs to that request (the session reports it): this one
    // starts with Save available.
    setSaving(false);
    liveRequest.current = request;
    const opener = request.opener;
    titleInput.current?.focus();
    const hold = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        request.close();
        return;
      }
      if (event.key === "Tab") {
        const controls = [...(dialog.current?.querySelectorAll<HTMLElement>("input, button:not(:disabled)") ?? [])];
        if (controls.length === 0) return;
        const at = controls.indexOf(document.activeElement as HTMLElement);
        const next = event.shiftKey ? (at <= 0 ? controls.length - 1 : at - 1) : (at + 1) % controls.length;
        event.preventDefault();
        event.stopImmediatePropagation();
        controls[next].focus();
        return;
      }
      if (event.metaKey || event.ctrlKey || event.altKey) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    };
    window.addEventListener("keydown", hold, true);
    return () => {
      // Closing the dialog (or unmounting it) retires the export: a start not yet sent is never sent, and a review or
      // save in progress is cancelled natively before it writes. A save past its commit is not interrupted: the
      // session reports how it ends.
      liveRequest.current = null;
      request.retire();
      window.removeEventListener("keydown", hold, true);
      if (opener?.isConnected) requestAnimationFrame(() => opener.focus());
    };
  }, [request]);

  const settings: MbfExportSettings | null = useMemo(() => {
    const value = temperature.trim() === "" ? Number.NaN : Number(temperature);
    return Number.isFinite(value) ? mbfExportSettings(title, { value, unit: temperatureUnit }) : null;
  }, [title, temperature, temperatureUnit]);
  // The settings text the review runs with is the text the save sends.
  const settingsJson = settings ? mbfSettingsJson(settings) : null;
  // The review is current only for this model hash and these settings.
  const reviewKey = request && settingsJson ? `${request.modelHash?.value ?? "pending"}|${settingsJson}|${nonce}` : null;

  useEffect(() => {
    if (!request || !settingsJson || !reviewKey) {
      setState(null);
      return;
    }
    const review = request.reviewMbfExport;
    if (!review) {
      setState({ key: reviewKey, phase: "declined", diagnostics: [{ code: MBF_REVIEW_NATIVE_ONLY, path: "", message: MBF_REVIEW_NATIVE_ONLY_SENTENCE }] });
      return;
    }
    // A page that can no longer send an export starts no review: it says why and what to do.
    if (mbfExportUnavailable()) {
      setState({ key: reviewKey, phase: "declined", diagnostics: [UNAVAILABLE] });
      return;
    }
    const claimedModelHash = request.modelHash?.value ?? "";
    if (!CLAIMED_HASH.test(claimedModelHash)) {
      setState({ key: reviewKey, phase: "running" });
      return;
    }
    let current = true;
    setState({ key: reviewKey, phase: "running" });
    void (async () => {
      try {
        const canonicalText = await canonicalJsonString(request.model);
        const started = await review({ canonicalText, claimedModelHash, settingsJson }, () => current);
        // A result of a review that a newer review, the dialog's close or a session change retired is discarded.
        if (!current || !started.current()) return;
        const outcome = started.outcome;
        if (outcome.outcome === "reviewed") setState({ key: reviewKey, phase: "ready", review: mbfReview(outcome.review) });
        else setState({ key: reviewKey, phase: "declined", diagnostics: outcome.diagnostics });
      } catch (error) {
        if (!current) return;
        const failure = mbfFailureDiagnostic(error);
        // A start the window can no longer send is declined with what to do about it; anything else failed.
        if (failure.code === INGRESS_RAW_BODY_REQUIRED) setState({ key: reviewKey, phase: "declined", diagnostics: [failure] });
        else setState({ key: reviewKey, phase: "failed", message: failure.message });
      }
    })();
    return () => {
      current = false;
    };
  }, [request, settingsJson, reviewKey]);

  if (!request) return null;
  const review = state?.phase === "ready" && state.key === reviewKey ? state.review : null;
  const stale = state !== null && state.key !== reviewKey;
  const native = request.reviewMbfExport !== null;
  // Every current condition but the save in progress: a complete, eligible review of this model and these settings,
  // the explicit choice, the native route, and a page that can still send an export.
  const permitted = reviewAdmitsSave(review) && intent && settingsJson !== null && native && !unavailable;
  const canSave = permitted && !saving;
  const suggestedName = suggestedMbfName(label);
  const identityName = suggestedName.replace(/\.mbf$/, MBF_IDENTITY_FILE_SUFFIX);

  const save = async () => {
    if (!canSave || !review || !settingsJson || !review.mbfSha256 || !review.sidecarSha256) return;
    request.begin?.();
    setSaving(true);
    setRefusal([]);
    setStatus("");
    // The save belongs to this open dialog: once it has closed, the barrier does not send it, and the dialog shows
    // nothing more of it (the session reports the outcome of a save that was already writing).
    const live = () => liveRequest.current === request;
    try {
      const prepared = await prepareModelDocumentSave({
        model: request.model,
        modelHash: request.modelHash,
        explicitLocalPrivateIntent: intent,
        libraries: request.libraries,
        route: MBF_EXPORT_ROUTE
      });
      if (prepared.status === "refused") {
        setRefusal(prepared.diagnostics);
        // DEL-07-11 REQ-011: refused before the chooser opened is a refused save, said as not done.
        if (live()) request.ended?.(refusalAttempt(prepared.diagnostics));
        return;
      }
      if (!live()) return;
      const started = await request.saveMbfExport({
        ...prepared.args,
        settingsJson,
        suggestedName,
        reviewed: { mbfSha256: review.mbfSha256, sidecarSha256: review.sidecarSha256 }
      }, live);
      // A save whose outcome is unknown leaves this page unable to send an export, whether or not it is still wanted
      // (the barrier marks it too): Save and every further start stay unavailable until a reload or a restart.
      if (started.outcome.outcome === "refused" && mbfSaveOutcomeUnknown(started.outcome.diagnostics)) markMbfExportUnavailable();
      if (!live() || !started.current()) return;
      const outcome = started.outcome;
      if (outcome.outcome === "saved") {
        const sentence = savedStatusLine(outcome, review.lists.omitted.total);
        setStatus(sentence);
        request.ended?.({ outcome: "saved", sentence, durable: outcome.durability === "durable", fileName: outcome.mbf.file_name });
      } else if (outcome.outcome === "cancelled") {
        request.ended?.({ outcome: "cancelled" });
      } else if (outcome.outcome === "refused") {
        setRefusal(outcome.diagnostics);
        request.ended?.(refusalAttempt(outcome.diagnostics));
        // The save's own run formed its review: it replaces the one shown, and blocks Save while it blocks.
        if (outcome.review && reviewKey) setState({ key: reviewKey, phase: "ready", review: mbfReview(outcome.review) });
        // The model or settings moved since the review: review again.
        if (outcome.diagnostics.some((item) => item.code === MBF_EXPORT_REVIEW_STALE)) setNonce((value) => value + 1);
      }
    } catch (error) {
      // A save refused after the window's fallback may still have written (`mbfSaveOutcomeUnknown`): its text says so,
      // and the page sends no further export.
      const failure = mbfFailureDiagnostic(error);
      if (mbfSaveOutcomeUnknown([failure])) markMbfExportUnavailable();
      if (live()) {
        setRefusal([failure]);
        request.ended?.(refusalAttempt([failure]));
      }
    } finally {
      if (live()) setSaving(false);
    }
  };

  return createPortal(
    <div className="replace-project-backdrop" data-testid="mbf-export-backdrop">
      <section
        ref={dialog}
        role="dialog"
        aria-modal="true"
        aria-labelledby="mbf-export-title"
        aria-describedby="mbf-export-detail"
        className="replace-project-prompt panel mbf-export-dialog"
        data-testid="mbf-export-dialog"
      >
        <h2 id="mbf-export-title">Export Model Batch File</h2>
        <p id="mbf-export-detail">
          Writes the model of "{request.projectName}" as a model batch file (.mbf) and its identity file in a folder you
          choose, starting in your Documents folder. Both files hold your private project data. Nothing is sent anywhere,
          and the session's model and results are unchanged.
        </p>
        <fieldset className="mbf-export-settings">
          <legend>Settings</legend>
          <label>
            Title
            <input ref={titleInput} type="text" value={title} data-testid="mbf-export-title" onChange={(event) => setTitle(event.currentTarget.value)} />
          </label>
          <label>
            Reference temperature ({temperatureUnit === "degF" ? "°F" : "°C"})
            <input
              type="number"
              inputMode="decimal"
              value={temperature}
              data-testid="mbf-export-reference-temperature"
              onChange={(event) => setTemperature(event.currentTarget.value)}
            />
          </label>
          <label>
            File name label (optional)
            <input type="text" value={label} data-testid="mbf-export-label" onChange={(event) => setLabel(event.currentTarget.value)} />
          </label>
          <p data-testid="mbf-export-suggested-name">
            Suggested name: {suggestedName}. The identity file is saved beside it with the same name, as {identityName}.
          </p>
          {settings === null ? <p role="alert" data-testid="mbf-export-settings-invalid">Enter a reference temperature as a number.</p> : null}
        </fieldset>
        <div className="mbf-export-review" aria-live="polite" data-testid="mbf-export-review">
          {state === null ? null : stale || state.phase === "running" ? (
            <p data-testid="mbf-export-review-running">{stale ? "The model or a setting changed; the review runs again…" : "Reviewing what the file holds…"}</p>
          ) : state.phase === "failed" ? (
            <p role="alert" data-testid="mbf-export-review-failed">The review could not run: {state.message}</p>
          ) : state.phase === "declined" ? (
            <ul role="alert" data-testid="mbf-export-review-declined">
              {state.diagnostics.map((item, index) => (
                <li key={`${item.code}-${index}`}>{item.code}: {mbfRefusalText(item)}</li>
              ))}
            </ul>
          ) : review ? (
            <ReviewSections review={review} permitted={permitted} />
          ) : null}
        </div>
        <p data-testid="mbf-export-identity">{MBF_IDENTITY_SENTENCE}</p>
        <p data-testid="mbf-export-boundary">{MBF_BOUNDARY_SENTENCE}</p>
        <p data-testid="mbf-export-replace">{MBF_REPLACE_SENTENCE}</p>
        <label className="model-document-save-intent">
          <input type="checkbox" checked={intent} data-testid="mbf-export-intent" onChange={(event) => setIntent(event.currentTarget.checked)} />
          {MBF_EXPORT_INTENT_LABEL}
        </label>
        {refusal.length > 0 ? (
          <ul role="alert" data-testid="mbf-export-refusal">
            {refusal.map((item, index) => (
              <li key={`${item.code}-${index}`}>
                {/* A writer refusal is named by its code and the product-side description, not the engine's text; every
                    diagnostic of the native writer's refusal is an error. A save's own text where its meaning differs
                    from a review's: a save refused after the window's fallback has an unknown outcome. */}
                {refusalItemText(item)}
              </li>
            ))}
          </ul>
        ) : null}
        <p role="status" data-testid="mbf-export-status">{status}</p>
        <div className="report-actions">
          <button type="button" data-testid="mbf-export-cancel" onClick={() => request.close()}>
            {status ? "Close" : "Cancel"}
          </button>
          <button type="button" data-testid="mbf-export-save" disabled={!canSave} onClick={() => void save()}>
            {saving ? "Saving…" : "Choose file and save…"}
          </button>
        </div>
      </section>
    </div>,
    document.body
  );
}

/** The entries of a list the review does not show, and how many of them block. */
function NotShown({ counts, testId }: { counts: MbfReviewListCounts; testId: string }) {
  if (counts.not_shown === 0) return null;
  return (
    <p data-testid={testId}>
      {counts.not_shown} more {counts.not_shown === 1 ? "entry is" : "entries are"} not shown
      {counts.not_shown_blocking > 0 ? `, ${counts.not_shown_blocking} of which block the save.` : "; none of them blocks the save on its own."}
    </p>
  );
}

const SENTENCES: Record<string, string> = {
  [MBF_REVIEW_TRUNCATED]: MBF_REVIEW_TRUNCATED_SENTENCE,
  [MBF_EXPORT_OUTPUT_TOO_LARGE]: MBF_OUTPUT_TOO_LARGE_SENTENCE
};

function EntryItem({ entry }: { entry: MbfReviewEntry }) {
  return (
    <li>
      {entry.code}{entry.entity ? ` (${entry.entity})` : ""}: {entry.description}
    </li>
  );
}

/** The review of §3.3: the profile by its product label, whether the review is complete and within the output
 * ceiling, each listed entry by its code, entity and product-side description with the count of those not shown, and
 * each unit conversion by its exact factor. The writer's own messages and assumptions are not shown. */
function ReviewSections({ review, permitted }: { review: MbfReview; permitted: boolean }) {
  const blocked = reviewBlockingCodes(review);
  return (
    <>
      <section data-testid="mbf-export-profile">
        <h3>Profile</h3>
        <p>
          {MBF_PROFILE_LABEL}. Open items: {MBF_PROFILE_OPEN_ITEMS.join(", ")} (open).
        </p>
      </section>
      <section data-testid="mbf-export-completeness">
        <h3>Review</h3>
        <p data-testid="mbf-export-completeness-state">
          {review.complete
            ? "Complete: every entry of the loss report is listed."
            : `Truncated: ${review.notShown} ${review.notShown === 1 ? "entry is" : "entries are"} not shown, ${review.notShownBlocking} of which block the save.`}
        </p>
        <p data-testid="mbf-export-ceiling">
          {review.outputWithinCeiling
            ? "The files are within the 64 MiB an export may write."
            : "The files would be larger than the 64 MiB an export may write."}
        </p>
      </section>
      {blocked.length > 0 ? (
        <section role="alert" data-testid="mbf-export-blocked">
          <h3>Not offered (blocks the save)</h3>
          <ul>
            {blocked.map((code) => <li key={code}>{code}: {SENTENCES[code]}</li>)}
          </ul>
        </section>
      ) : null}
      {review.notWritten.length > 0 ? (
        <section data-testid="mbf-export-not-written">
          <h3>Not written (blocks the save)</h3>
          <p>Save is unavailable while any part of the model is not written.</p>
          {review.notWritten.map((group) => (
            <div key={group.family} data-testid={`mbf-export-not-written-${group.family}`}>
              <h4>{familyLabel(group.family)}</h4>
              <ul>
                {group.entries.map((entry, index) => <EntryItem key={`${entry.entity}-${entry.code}-${index}`} entry={entry} />)}
              </ul>
            </div>
          ))}
          <NotShown counts={review.lists.not_written} testId="mbf-export-not-written-not-shown" />
        </section>
      ) : review.lists.not_written.not_shown > 0 ? (
        <section data-testid="mbf-export-not-written">
          <h3>Not written (blocks the save)</h3>
          <NotShown counts={review.lists.not_written} testId="mbf-export-not-written-not-shown" />
        </section>
      ) : null}
      {review.refusedUnexplained ? (
        <section data-testid="mbf-export-refused">
          <h3>Not written (blocks the save)</h3>
          <p>SWBPIPE refused to write the file without naming an entry. Save is unavailable.</p>
        </section>
      ) : null}
      {review.lists.omitted.total > 0 ? (
        <section data-testid="mbf-export-omitted">
          <h3>Omitted ({review.lists.omitted.total})</h3>
          <p>
            {review.status !== "written" || review.blocking
              ? "These would not be in the file either."
              : permitted
                ? "These are not in the file. You can still save."
                : "These are not in the file."}
          </p>
          <ul>
            {review.omitted.map((entry, index) => <EntryItem key={`${entry.entity}-${entry.code}-${index}`} entry={entry} />)}
          </ul>
          <NotShown counts={review.lists.omitted} testId="mbf-export-omitted-not-shown" />
        </section>
      ) : null}
      <section data-testid="mbf-export-conversions">
        <h3>Unit conversions</h3>
        {review.unitConversions.length > 0 ? (
          <ul>
            {review.unitConversions.map((item) => (
              <li key={item.unit}>
                {item.unit}: {item.definition}{item.factor ? ` (exact factor ${item.factor})` : ""}
              </li>
            ))}
          </ul>
        ) : (
          <p>None: the model's units are written as they are, or by powers of ten.</p>
        )}
        <p data-testid="mbf-export-assumptions">{MBF_ASSUMPTIONS_SENTENCE}</p>
      </section>
      {review.lists.warnings.total > 0 ? (
        <section data-testid="mbf-export-warnings">
          <h3>Warnings</h3>
          <ul>
            {review.warnings.map((entry, index) => <EntryItem key={`${entry.code}-${index}`} entry={entry} />)}
          </ul>
          <NotShown counts={review.lists.warnings} testId="mbf-export-warnings-not-shown" />
        </section>
      ) : null}
      {review.lists.undeclared_materials.total > 0 ? (
        <section data-testid="mbf-export-materials">
          <h3>Materials</h3>
          {review.undeclaredMaterials.length > 0 ? <p>{review.undeclaredMaterials.join(", ")}: {MBF_UNDECLARED_MATERIAL_SENTENCE}.</p> : null}
          <NotShown counts={review.lists.undeclared_materials} testId="mbf-export-materials-not-shown" />
        </section>
      ) : null}
    </>
  );
}
