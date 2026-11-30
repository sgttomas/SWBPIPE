// One question at a time (DEL-07-11 REQ-006, the repair's rule a): the session's questions (the unsaved-work
// prompt, the quit-while-busy question, the storage-conflict dialog) form one stack. Only the foreground one
// takes keys: Escape and Tab never reach an older one still in the document. The rule that keeps two from
// being open at once is the session's (the conflict dialog of a running save closes the quit-while-busy
// question waiting on that save); this stack is what makes a second one, should it open, inert to keys.
const layers: object[] = [];

/** Enters the stack as its foreground layer; `isTop` says whether it still is, `leave` removes it. */
export function enterModalLayer(): { isTop: () => boolean; leave: () => void } {
  const layer = {};
  layers.push(layer);
  return {
    isTop: () => layers.at(-1) === layer,
    leave: () => {
      const at = layers.indexOf(layer);
      if (at >= 0) layers.splice(at, 1);
    }
  };
}

/** A pointer press on a dialog's backdrop (not on the dialog) does not move focus out of the dialog. */
export function holdFocusOnBackdrop(event: { target: unknown; currentTarget: unknown; preventDefault: () => void }) {
  if (event.target === event.currentTarget) event.preventDefault();
}
