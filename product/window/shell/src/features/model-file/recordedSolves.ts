/** Opening checks the file's declaration. Only a history read checks that every solve is present. */
export function declaredSolves(count: number) {
  return "The file lists " + count + (count === 1 ? " recorded solve." : " recorded solves.")
    + " Open History to inspect the results.";
}

export function recordedText(count: number, unsaved = 0) {
  const one = count === 1;
  const subject = count + (one ? " recorded solve is " : " recorded solves are ");
  const place = unsaved === count ? "not saved yet"
    : "kept in this project" + (unsaved ? ", but " + unsaved + (unsaved === 1 ? " is" : " are") + " not saved yet" : "");
  return subject + place + ". Open History to inspect the results.";
}

type History = Readonly<{revision:number; states: readonly {solves: readonly {saved: boolean}[]}[]}>;

export function recordedCount(reply: unknown, revision:number) {
  const history = reply as History | null;
  const states = history?.states;
  if (!Array.isArray(states) || !states.every(state => Array.isArray(state?.solves)
      && state.solves.every((solve: {saved?: unknown} | null) => typeof solve?.saved === "boolean"))) {
    throw Error("Incomplete project history");
  }
  if (history?.revision !== revision) throw Error("The history does not match the open model revision.");
  const solves = (states as History["states"]).flatMap(state => state.solves);
  return {solves:solves.length, unsaved:solves.filter(solve => !solve.saved).length};
}
