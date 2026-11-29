import { useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { draftedRowsSentence, editedRowsSentence, enterAgainSentence, hasUnappliedWork, queuedChangesSentence, saveKeepsSomething, type QuitWhileBusyPromptState, type UnsavedChangesPromptState } from "./unsavedChangesGuard";

/** A modal dialog is open: a closed prompt's deferred focus return must not take focus from it. */
function anotherModalOpen(): boolean {
  return document.querySelector('[aria-modal="true"]') !== null;
}

/** Asks before a command replaces a working model that has unsaved edits
 * (`unsavedChangesGuard.ts`). It is modal as the replace prompt is: the
 * workspace is inert while it is open (App.tsx), Tab stays on its buttons,
 * window shortcuts are held back, Cancel has focus and Escape cancels. Nothing
 * is replaced unless Save first (and the save lands) or Discard is chosen.
 *
 * Focus and the key hold are set in a layout effect, inside the commit that
 * shows the prompt (as #1587 did for the replace prompt): a passive effect can
 * run a task later, so a key pressed once the prompt is visible could reach the
 * workspace, or Cancel could lack focus. */
export function UnsavedChangesPrompt({ prompt }: { prompt: UnsavedChangesPromptState | null }) {
  const dialog = useRef<HTMLElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    if (!prompt) return;
    const opener = prompt.opener;
    cancel.current?.focus();
    const hold = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        prompt.choose("cancel");
        return;
      }
      if (event.key === "Tab") {
        const buttons = [...(dialog.current?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
        if (buttons.length === 0) return;
        const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.shiftKey ? (at <= 0 ? buttons.length - 1 : at - 1) : (at + 1) % buttons.length;
        event.preventDefault();
        event.stopImmediatePropagation();
        buttons[next].focus();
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
      // Focus returns to where it was when the prompt opened, once the
      // workspace is no longer inert, unless another modal has opened since
      // and holds focus (a quit's Keep waiting, a replace prompt).
      if (opener?.isConnected) requestAnimationFrame(() => { if (!anotherModalOpen()) opener.focus(); });
    };
  }, [prompt]);
  if (!prompt) return null;
  const unapplied = hasUnappliedWork(prompt.unapplied);
  const work = prompt.unapplied;
  const queued = queuedChangesSentence(work.queuedChanges);
  const enterAgain = enterAgainSentence(work.enterAgainChanges);
  const rows = draftedRowsSentence(work.runSheetRows);
  const editedRows = editedRowsSentence(work.runSheetEditedRows);
  // A save writes the model's edits and the queued changes' records; nothing but queueing keeps a
  // drafted row, and a record that cannot be queued again keeps no value to queue.
  const offerSave = saveKeepsSomething(prompt.edited, work) || !unapplied;
  // What a save does not keep is said in its paragraphs, which describe the Save button.
  const notKeptIds = [enterAgain ? "unsaved-changes-enter-again" : null, rows ? "unsaved-changes-rows" : null, editedRows ? "unsaved-changes-edited-rows" : null].filter(Boolean).join(" ");
  const one = work.runSheetRows + work.runSheetEditedRows + work.queuedChanges + work.enterAgainChanges === 1;
  const effect = prompt.consequence ?? `${prompt.action} replaces the working model.`;
  return createPortal(
    <div className="replace-project-backdrop" data-testid="unsaved-changes-backdrop">
      <section
        ref={dialog}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="unsaved-changes-title"
        aria-describedby="unsaved-changes-detail"
        className="replace-project-prompt unsaved-changes-prompt panel"
        data-testid="unsaved-changes-prompt"
      >
        <h2 id="unsaved-changes-title">
          {!unapplied ? "The working model has unsaved edits" : prompt.edited ? "Unsaved edits, and entered work not yet in the model" : "Entered work is not yet in the model"}
        </h2>
        <div id="unsaved-changes-detail" data-testid="unsaved-changes-detail">
          <p>{effect}{prompt.edited || !unapplied ? " Its edits since the last save are not saved and would be lost." : ""}</p>
          {queued ? <p data-testid="unsaved-changes-queued">{queued}</p> : null}
          {enterAgain ? <p id="unsaved-changes-enter-again" data-testid="unsaved-changes-enter-again">{enterAgain}</p> : null}
          {rows ? <p id="unsaved-changes-rows" data-testid="unsaved-changes-rows">{rows}</p> : null}
          {editedRows ? <p id="unsaved-changes-edited-rows" data-testid="unsaved-changes-edited-rows">{editedRows}</p> : null}
        </div>
        <div className="report-actions unsaved-changes-actions" data-testid="unsaved-changes-actions">
          <button type="button" ref={cancel} data-testid="unsaved-changes-cancel" onClick={() => prompt.choose("cancel")}>
            Cancel
          </button>
          {offerSave ? (
            <button type="button" data-testid="unsaved-changes-save" aria-describedby={notKeptIds || undefined} onClick={() => prompt.choose("save")}>
              Save Local Project, then {prompt.verb}
            </button>
          ) : null}
          <button type="button" data-testid="unsaved-changes-discard" onClick={() => prompt.choose("discard")}>
            {!unapplied ? `Discard edits and ${prompt.verb}` : prompt.edited ? `Discard everything and ${prompt.verb}` : `Discard ${one ? "it" : "them"} and ${prompt.verb}`}
          </button>
        </div>
      </section>
    </div>,
    document.body
  );
}

/** A quit or window close while a project operation is still running (the
 * save chosen before quitting, or another): Keep waiting (the default, and
 * Escape) or quit now. Modal as the unsaved-changes prompt is. */
export function QuitWhileBusyPrompt({ prompt }: { prompt: QuitWhileBusyPromptState | null }) {
  const wait = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!prompt) return;
    const opener = prompt.opener;
    wait.current?.focus();
    const hold = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        prompt.choose("wait");
        return;
      }
      if (event.key === "Tab") {
        const buttons = [...(dialog.current?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
        if (buttons.length === 0) return;
        const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.shiftKey ? (at <= 0 ? buttons.length - 1 : at - 1) : (at + 1) % buttons.length;
        event.preventDefault();
        event.stopImmediatePropagation();
        buttons[next].focus();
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
      if (opener?.isConnected) requestAnimationFrame(() => { if (!anotherModalOpen()) opener.focus(); });
    };
  }, [prompt]);
  if (!prompt) return null;
  return createPortal(
    <div className="replace-project-backdrop" data-testid="quit-while-busy-backdrop">
      <section
        ref={dialog}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="quit-while-busy-title"
        aria-describedby="quit-while-busy-detail"
        className="replace-project-prompt panel"
        data-testid="quit-while-busy-prompt"
      >
        <h2 id="quit-while-busy-title">A project operation is still running</h2>
        <p id="quit-while-busy-detail" data-testid="quit-while-busy-detail">
          {prompt.running} has not finished. If you {prompt.verb} now, edits it has not saved are lost.
        </p>
        <div className="report-actions">
          <button type="button" ref={wait} data-testid="quit-while-busy-wait" onClick={() => prompt.choose("wait")}>
            Keep waiting
          </button>
          <button type="button" data-testid="quit-while-busy-quit" onClick={() => prompt.choose("quit")}>
            {prompt.verb === "quit" ? "Quit without saving" : "Close without saving"}
          </button>
        </div>
      </section>
    </div>,
    document.body
  );
}
