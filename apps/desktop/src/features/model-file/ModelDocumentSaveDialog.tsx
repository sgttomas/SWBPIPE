import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { MODEL_DOCUMENT_SAVE_INTENT_LABEL } from "./modelDocumentSave";
import { STORED_DOCUMENT_EXPORT_INTENT_LABEL } from "./storedDocumentExport";

/** The open Save Model Document… dialog: its opener (focus returns there) and
 * the two answers. `save` carries the dialog's own explicit intent. */
export type ModelDocumentSaveDialogRequest = {
  projectName: string;
  opener: HTMLElement | null;
  cancel: () => void;
  save: (explicitLocalPrivateIntent: boolean) => void;
  /** W-17 recovery export (`storedDocumentExport.ts`): a stored document the
   * open refused, saved to a file as stored instead of the session's model. */
  recovery?: { description: string; refusal: string };
};

/** File > Save Model Document… (DEL-15-01 W-6a). The save is the local-private
 * context: the file chooser alone is not the intent, so the dialog asks for it
 * with its own control, as the report package save does. It is modal like the
 * replace prompt: the workspace is inert while it is open (App.tsx), Tab stays
 * on its controls, window shortcuts are held back, Cancel has focus and Escape
 * cancels. Choosing the file and writing it happen only after the explicit
 * choice. */
export function ModelDocumentSaveDialog({ request }: { request: ModelDocumentSaveDialogRequest | null }) {
  const dialog = useRef<HTMLElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [intent, setIntent] = useState(false);
  useLayoutEffect(() => {
    setIntent(false);
    if (!request) return;
    const opener = request.opener;
    cancel.current?.focus();
    const hold = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        request.cancel();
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
      window.removeEventListener("keydown", hold, true);
      if (opener?.isConnected) requestAnimationFrame(() => opener.focus());
    };
  }, [request]);
  if (!request) return null;
  return createPortal(
    <div className="replace-project-backdrop" data-testid="model-document-save-backdrop">
      <section
        ref={dialog}
        role="dialog"
        aria-modal="true"
        aria-labelledby="model-document-save-title"
        aria-describedby="model-document-save-detail"
        className="replace-project-prompt panel"
        data-testid="model-document-save-dialog"
      >
        {request.recovery ? (
          <>
            <h2 id="model-document-save-title">Save the stored document to a file</h2>
            <p id="model-document-save-detail" data-testid="model-document-save-detail">
              Not opened: {request.recovery.refusal} You can save {request.recovery.description} to a file you choose,
              exactly as the local store holds it, starting in your Documents folder. Add project.units to the file, then
              use File &gt; Open Model Document… to open it. It holds your private project data. Nothing is sent anywhere, the store
              is opened read-only and is not changed, and the session's model and results are unchanged.
            </p>
          </>
        ) : (
          <>
            <h2 id="model-document-save-title">Save Model Document</h2>
            <p id="model-document-save-detail" data-testid="model-document-save-detail">
              Saves the model document of "{request.projectName}" as its canonical JSON (RFC 8785) to a file you
              choose, starting in your Documents folder. The file's SHA-256 is the session's model hash, and File &gt;
              Open Model Document… opens the file again. It holds your private project data. Nothing is sent anywhere, and
              the session's model and results are unchanged.
            </p>
          </>
        )}
        <label className="model-document-save-intent">
          <input
            type="checkbox"
            checked={intent}
            data-testid="model-document-save-intent"
            onChange={(event) => setIntent(event.currentTarget.checked)}
          />
          {request.recovery ? STORED_DOCUMENT_EXPORT_INTENT_LABEL : MODEL_DOCUMENT_SAVE_INTENT_LABEL}
        </label>
        <div className="report-actions">
          <button type="button" ref={cancel} data-testid="model-document-save-cancel" onClick={() => request.cancel()}>
            Cancel
          </button>
          <button
            type="button"
            data-testid="model-document-save-confirm"
            disabled={!intent}
            onClick={() => { if (intent) request.save(true); }}
          >
            {request.recovery ? "Save the stored document to a file…" : "Choose file and save…"}
          </button>
        </div>
      </section>
    </div>,
    document.body
  );
}
