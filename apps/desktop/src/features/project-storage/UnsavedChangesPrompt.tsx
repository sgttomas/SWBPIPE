import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { enterModalLayer, holdFocusOnBackdrop } from "./modalLayers";
import { canSurfaceRevealNow } from "../workspace/surfaceReveal";
import { subscribeWindowCannotWriteStore, windowCannotWrite } from "../../services/nativeIngress";
import { draftedRowsSentence, editedRowsSentence, hasUnappliedWork, queuedStakeSentences, saveKeepsSomething, withoutSavingSentence, type QuitWhileBusyPromptState, type UnsavedChangesPromptState } from "./unsavedChangesGuard";

/** Round one's B1 (Agent 0's words): in place of " Its edits since the last save are not saved." where the window can no
 * longer save. */
const CANNOT_SAVE_EDITS = " This window can no longer save, so any of its edits not already saved or autosaved cannot be saved from it.";

/** A modal dialog is open: a closed prompt's deferred focus return must not take focus from it. */
function anotherModalOpen(): boolean {
  return document.querySelector('[aria-modal="true"]') !== null;
}

/** Shown and able to take focus, by the workspace's one visibility rule (`surfaceReveal.ts`). */
const focusable = (element: Element | null): element is HTMLElement => element instanceof HTMLElement && canSurfaceRevealNow(element);

/** Where focus goes when a prompt closes, read when it opens: the opener; else what replaced it
 * (a run sheet cell editor's own cell, which the editor leaves when it commits on losing focus, or the
 * nearest named part around it); else the workspace's main region. Never the document's body. */
export function focusReturn(given: HTMLElement | null): () => void {
  // The document's body is no opener: focus that was nowhere returns to the main region.
  const opener = given && given !== document.body && given !== document.documentElement ? given : null;
  const anchors: string[] = [];
  const cell = opener?.closest("[data-cell]")?.getAttribute("data-cell");
  if (cell) anchors.push(`[data-cell="${CSS.escape(cell)}"]`);
  for (let node = opener?.parentElement ?? null; node && anchors.length < 8; node = node.parentElement) {
    const id = node.getAttribute("data-testid");
    if (id) anchors.push(`[data-testid="${CSS.escape(id)}"]`);
  }
  return () => {
    if (anotherModalOpen()) return;
    if (focusable(opener)) { opener.focus(); return; }
    for (const selector of anchors) {
      const found = document.querySelector(selector);
      if (focusable(found)) {
        if (found.tabIndex < 0 && !found.hasAttribute("tabindex")) found.setAttribute("tabindex", "-1");
        found.focus();
        if (document.activeElement === found) return;
      }
    }
    const main = document.querySelector<HTMLElement>("main, [role='main']");
    if (main) {
      if (!main.hasAttribute("tabindex")) main.setAttribute("tabindex", "-1");
      main.focus();
    }
  };
}

/** Returns focus once the workspace is no longer inert. A task, not an animation frame: a hidden or
 * covered window (the native web view not in front) runs no frames, and focus would stay on the body. */
export function afterClose(returnFocus: () => void) {
  setTimeout(returnFocus, 0);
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
  // The prompt's text follows the work at stake on every render; focus and the key hold are set once
  // per prompt (its `choose` is the same for as long as it is open).
  const choose = prompt?.choose ?? null;
  const opener = prompt?.opener ?? null;
  // DEL-07-07, round one's B1 (Agent 0): read at each render, so a fault that arrives while the prompt is open changes it.
  // A window that can no longer write offers no save, and says nothing of what a save would keep.
  const cannotSave = useSyncExternalStore(subscribeWindowCannotWriteStore, windowCannotWrite, windowCannotWrite) !== null;
  useLayoutEffect(() => {
    if (!choose) return;
    const returnFocus = focusReturn(opener);
    cancel.current?.focus();
    // One question at a time (a): only the foreground question takes keys.
    const layer = enterModalLayer();
    const hold = (event: KeyboardEvent) => {
      if (!layer.isTop()) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        choose("cancel");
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
      layer.leave();
      // Focus returns once the workspace is no longer inert, unless another modal has opened since
      // and holds focus (a quit's Keep waiting, a replace prompt).
      afterClose(returnFocus);
    };
  }, [choose, opener]);
  if (!prompt) return null;
  const work = prompt.unapplied;
  const unapplied = hasUnappliedWork(work);
  // Nothing at stake any longer (work that was at stake went away while the prompt was open): it says so
  // and offers only Cancel and the command itself.
  const nothing = !unapplied && !prompt.edited;
  // The queued sentence, then one paragraph per reason the reopen will refuse (none in a window that can no longer save,
  // where the queued sentence counts them: DEL-07-07, round two's S3).
  const { queued, refused } = queuedStakeSentences(work, true, cannotSave);
  const rows = draftedRowsSentence(work.runSheetRows, true, cannotSave);
  const editedRows = editedRowsSentence(work.runSheetEditedRows, cannotSave);
  // A save writes the model's edits and the queued changes' records; nothing but queueing keeps a
  // drafted row. Where a save would keep something, the third button keeps its "… without saving" label even when the
  // window can no longer save (Agent 0), though no save is offered then.
  const saveWouldKeep = saveKeepsSomething(prompt.edited, work);
  const offerSave = saveWouldKeep && !cannotSave;
  // What the third button gives up, said in its own paragraph where a save is offered.
  const without = offerSave ? withoutSavingSentence(prompt.edited, work) : "";
  // What a save does not keep is said in its paragraphs, which describe the Save button.
  const notKeptIds = [...refused.map((_, index) => `unsaved-changes-refused-${index}`), rows ? "unsaved-changes-rows" : null, editedRows ? "unsaved-changes-edited-rows" : null].filter(Boolean).join(" ");
  const one = work.runSheetRows + work.runSheetEditedRows + work.queuedChanges + work.enterAgainChanges === 1;
  const effect = prompt.consequence ?? `${prompt.action} replaces the working model.`;
  const command = prompt.verb.split(" ")[0];
  const Command = `${command.charAt(0).toUpperCase()}${command.slice(1)}`;
  const third = nothing ? `${prompt.verb.charAt(0).toUpperCase()}${prompt.verb.slice(1)}`
    : saveWouldKeep ? `${Command} without saving`
    : `Discard ${one ? "it" : "them"} and ${prompt.verb}`;
  const title = nothing ? "Nothing is at stake now"
    // Agent 0: wherever the model is edited, in a window that can no longer save.
    : cannotSave && prompt.edited ? "This window can no longer save"
    : !unapplied ? "The working model has unsaved edits"
    : prompt.edited ? "Unsaved edits, and entered work not yet in the model"
    : "Entered work is not yet in the model";
  return createPortal(
    <div className="replace-project-backdrop" data-testid="unsaved-changes-backdrop" onMouseDown={holdFocusOnBackdrop}>
      <section
        ref={dialog}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="unsaved-changes-title"
        aria-describedby="unsaved-changes-detail"
        className="replace-project-prompt unsaved-changes-prompt panel"
        data-testid="unsaved-changes-prompt"
      >
        <h2 id="unsaved-changes-title">{title}</h2>
        <div id="unsaved-changes-detail" data-testid="unsaved-changes-detail">
          <p>{effect}{prompt.edited ? (cannotSave ? CANNOT_SAVE_EDITS : " Its edits since the last save are not saved.") : nothing ? " Nothing entered would be lost." : ""}</p>
          {queued ? <p data-testid="unsaved-changes-queued">{queued}</p> : null}
          {refused.map((sentence, index) => <p key={`refused-${index}`} id={`unsaved-changes-refused-${index}`} data-testid="unsaved-changes-enter-again">{sentence}</p>)}
          {rows ? <p id="unsaved-changes-rows" data-testid="unsaved-changes-rows">{rows}</p> : null}
          {editedRows ? <p id="unsaved-changes-edited-rows" data-testid="unsaved-changes-edited-rows">{editedRows}</p> : null}
          {without ? <p data-testid="unsaved-changes-without">{without}</p> : null}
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
            {third}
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
    const returnFocus = focusReturn(prompt.opener);
    wait.current?.focus();
    // One question at a time (a): only the foreground question takes keys.
    const layer = enterModalLayer();
    const hold = (event: KeyboardEvent) => {
      if (!layer.isTop()) return;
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
      layer.leave();
      afterClose(returnFocus);
    };
  }, [prompt]);
  if (!prompt) return null;
  return createPortal(
    <div className="replace-project-backdrop" data-testid="quit-while-busy-backdrop" onMouseDown={holdFocusOnBackdrop}>
      <section
        ref={dialog}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="quit-while-busy-title"
        aria-describedby="quit-while-busy-detail"
        className="replace-project-prompt panel"
        data-testid="quit-while-busy-prompt"
      >
        <h2 id="quit-while-busy-title">{prompt.title ?? "A project operation is still running"}</h2>
        <p id="quit-while-busy-detail" data-testid="quit-while-busy-detail">
          {prompt.detail ?? `${prompt.running} has not finished. If you ${prompt.verb} now, work it has not saved is lost.`}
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
