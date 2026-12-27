/** Say that recorded solves are safe but not yet on show. The history panel replaces this text. */
export function recordedText(count: number) {
  return count === 1
    ? "1 recorded solve is kept in this project. This version cannot show it yet."
    : count + " recorded solves are kept in this project. This version cannot show them yet.";
}

type History = Readonly<{states: readonly {solves: readonly unknown[]}[]}>;

export function recordedCount(reply: unknown) {
  const states = (reply as History | null)?.states;
  if (!Array.isArray(states) || !states.every(state => Array.isArray(state?.solves))) {
    throw Error("Incomplete project history");
  }
  return states.reduce((sum, state) => sum + state.solves.length, 0);
}
