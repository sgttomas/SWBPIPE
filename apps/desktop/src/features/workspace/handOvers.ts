// Hand-overs (DEL-07-11 REQ-006, rule 2): a change on its way into the review queue. A hand-over begins
// when a producer submits (the embedded agent's proposal before the engine validates it, a single change
// pressed Queue and being checked, the run sheet's Queue rows, a batch built from single changes, a stored
// record requeued, an offline intake or any batch being registered) and ends when the queue holds the
// change or the hand-over is refused or fails.
// - While one is in progress the session is busy: a replacing command does not start, Quit and window
//   close get the quit-while-busy question, and a save waits for it to end before it takes the queue.
// - No hand-over begins while a modal question is open or a project operation runs (`blocked`): a
//   producer waits at this one gate until the question is answered and the operation has ended, so a
//   dialog never has to learn of work that arrived after it opened.
import { createContext, useContext } from "react";

export type HandOvers = Readonly<{
  /** Waits at the gate (unless `gate: false`, for a hand-over nested in one already begun), then begins a
   * hand-over; the returned function ends it (once). */
  begin: (options?: { gate?: boolean }) => Promise<() => void>;
  /** Begins a hand-over at once when the gate is open (or `gate: false`), else returns null: a producer
   * starts in the same turn as its press when nothing blocks (`tryBegin() ?? await begin()`). */
  tryBegin: (options?: { gate?: boolean }) => (() => void) | null;
  /** Whether a hand-over is in progress. */
  active: () => boolean;
  /** Resolves once no hand-over is in progress. */
  idle: () => Promise<void>;
  /** Tells `listener` when a hand-over begins or ends. */
  subscribe: (listener: () => void) => () => void;
  /** The gate's conditions may have changed (a question closed, an operation ended). */
  gateChanged: () => void;
}>;

const GATE_POLL_MS = 50;

export function createHandOvers(blocked: () => boolean): HandOvers {
  let count = 0;
  const listeners = new Set<() => void>();
  const gateWaiters = new Set<() => void>();
  const idleWaiters = new Set<() => void>();
  const notify = () => { for (const listener of [...listeners]) listener(); };
  const releaseGate = () => {
    if (blocked()) return;
    for (const waiter of [...gateWaiters]) waiter();
  };
  const started = () => {
    count += 1;
    notify();
    let ended = false;
    return () => {
      if (ended) return;
      ended = true;
      count -= 1;
      notify();
      if (count === 0) for (const waiter of [...idleWaiters]) { idleWaiters.delete(waiter); waiter(); }
    };
  };
  const waitAtGate = () => new Promise<void>((resolve) => {
    if (!blocked()) { resolve(); return; }
    const timer = setInterval(releaseGate, GATE_POLL_MS);
    const done = () => { clearInterval(timer); gateWaiters.delete(done); resolve(); };
    gateWaiters.add(done);
  });
  return {
    async begin(options = {}) {
      if (options.gate !== false) {
        // Re-checked after every wake: the gate is open only when nothing blocks at the moment this
        // hand-over begins (synchronously with the check).
        while (blocked()) await waitAtGate();
      }
      return started();
    },
    tryBegin: (options = {}) => options.gate === false || !blocked() ? started() : null,
    active: () => count > 0,
    idle: () => count === 0 ? Promise.resolve() : new Promise<void>((resolve) => { idleWaiters.add(resolve); }),
    subscribe(listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    gateChanged: releaseGate
  };
}

/** Outside a session (a component rendered alone): no gate and nothing to account. */
export const NO_HAND_OVERS: HandOvers = Object.freeze({
  begin: async () => () => {},
  tryBegin: () => () => {},
  active: () => false,
  idle: () => Promise.resolve(),
  subscribe: () => () => {},
  gateChanged: () => {}
});

export const HandOverContext = createContext<HandOvers>(NO_HAND_OVERS);

/** The session's hand-overs, for a producer in the workspace. */
export function useHandOvers(): HandOvers {
  return useContext(HandOverContext);
}

/** Runs `work` as one hand-over: begun at the gate, ended however `work` ends. */
export async function handingOver<T>(handOvers: HandOvers, work: () => Promise<T>, options?: { gate?: boolean }): Promise<T> {
  const end = handOvers.tryBegin(options) ?? await handOvers.begin(options);
  try {
    return await work();
  } finally {
    end();
  }
}
