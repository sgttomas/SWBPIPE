// Hand-overs (DEL-07-11 REQ-006, rule 2): a change on its way into the review queue. A hand-over begins
// when a producer submits (the embedded agent's proposal before the engine validates it, a single change
// pressed Queue and being checked, the run sheet's Queue rows, a batch built from single changes, a stored
// record requeued, an offline intake or any batch being registered) and ends when the queue holds the
// change or the hand-over is refused, fails or is abandoned.
// - While one is in progress the session is busy: a replacing command does not start, Quit and window
//   close get the quit-while-busy question, and a save waits for it to end before it takes the queue.
// - No hand-over begins while a modal question is open or a project operation runs (`blocked`): a
//   producer waits at this one gate until the question is answered and the operation has ended.
// - The gate is at the sink (construction C1): the session's two queue entries (the single-change
//   handler and batch registration) insert only inside a live hand-over, either one they begin at the
//   gate themselves or the producer's own, named by its token. A producer names its hand-over for the
//   synchronous duration of its call into the sink with `within(token, call)` (a form: `attempt.within`);
//   the sinks read it (`ambient`) at their synchronous start, before any await. Nothing infers nesting
//   from whether some other hand-over happens to be active.
// - A form declares its work in hand with one call, `useHandOver()`, from the press until the queue holds
//   the change or the attempt is refused, fails or is abandoned. guardHandOverScan.test.ts finds a form
//   that queues after an await outside it; guardSinks.test.tsx holds the sinks themselves.
import { createContext, useCallback, useContext, useEffect, useRef } from "react";

/** A hand-over in progress, named by the function that ends it (once). */
export type HandOverToken = () => void;

export type HandOvers = Readonly<{
  /** Waits at the gate, then begins a hand-over. */
  begin: () => Promise<HandOverToken>;
  /** Begins a hand-over at once when the gate is open, else returns null: a producer starts in the same
   * turn as its press when nothing blocks (`tryBegin() ?? await begin()`). */
  tryBegin: () => HandOverToken | null;
  /** Whether `token` names a hand-over still in progress. */
  live: (token: unknown) => boolean;
  /** L1: accounts work that changes the model without passing the queue (a direct Apply) from its press until the
   * model holds the change or it is refused: counted by `active` and `idle`, begun at once (the gate does not hold
   * it), and never a token a sink inserts within. */
  account: () => HandOverToken;
  /** Whether the gate is closed now (a modal question open, a project operation running). */
  blocked: () => boolean;
  /** Runs `call` synchronously as part of the hand-over `token`: a queue sink called from inside it
   * inserts within that hand-over rather than at the gate. */
  within: <T>(token: HandOverToken, call: () => T) => T;
  /** The hand-over the current synchronous call runs within (`within`), or null. */
  ambient: () => HandOverToken | null;
  /** Whether a hand-over is in progress. */
  active: () => boolean;
  /** How many submissions wait at the closed gate (pressed while a question was open or an operation ran):
   * work entered and not yet in the queue, which a continuation must count as entered (C1, C5). */
  waiting: () => number;
  /** Resolves once no hand-over is in progress. */
  idle: () => Promise<void>;
  /** D (round four): the tickets of the submissions waiting at the gate now, each given when it began to wait. */
  waitingTickets: () => readonly number[];
  /** The sink says that the hand-over `token` added its change to the review queue (its ticket is credited). */
  credit: (token: HandOverToken) => void;
  /** Resolves once each of `tickets` has been handed over and ended, with whether each was credited (added). */
  settled: (tickets: readonly number[]) => Promise<boolean[]>;
  /** Tells `listener` when a hand-over begins or ends. */
  subscribe: (listener: () => void) => () => void;
  /** The gate's conditions may have changed (a question closed, an operation ended). */
  gateChanged: () => void;
  /** The project session now (it changes when another project replaces the working one). */
  generation: () => number;
  /** The working model now, by identity (it changes with every Apply, Undo, Redo or replacement). */
  model: () => unknown;
  /** Says, beside the review queue, what became of work in hand whose form is not shown, raised in the
   * project session `generation`: said only while that session is the working one. */
  report: (message: string, generation: number) => void;
}>;

const GATE_POLL_MS = 50;

export function createHandOvers(blocked: () => boolean, report: (message: string, generation: number) => void = () => {}, generation: () => number = () => 0, model: () => unknown = () => null): HandOvers {
  const live = new Set<HandOverToken>();
  const accounted = new Set<HandOverToken>();
  const inProgress = () => live.size + accounted.size;
  const listeners = new Set<() => void>();
  const gateWaiters = new Set<() => void>();
  const idleWaiters = new Set<() => void>();
  const ambient: HandOverToken[] = [];
  let waiting = 0;
  // Tickets of submissions that waited at the gate: whether each ended, and whether its change entered the queue.
  let ticketSequence = 0;
  const tickets = new Map<number, { ended: boolean; credited: boolean }>();
  const waitingNow = new Set<number>();
  const ticketOf = new Map<HandOverToken, number>();
  const settleWaiters = new Set<() => void>();
  const notify = () => { for (const listener of [...listeners]) listener(); };
  const releaseGate = () => {
    if (blocked()) return;
    for (const waiter of [...gateWaiters]) waiter();
  };
  const startedIn = (set: Set<HandOverToken>): HandOverToken => {
    const end: HandOverToken = () => {
      if (!set.delete(end)) return;
      const ticket = ticketOf.get(end);
      if (ticket !== undefined) { tickets.get(ticket)!.ended = true; for (const waiter of [...settleWaiters]) waiter(); }
      notify();
      if (inProgress() === 0) for (const waiter of [...idleWaiters]) { idleWaiters.delete(waiter); waiter(); }
    };
    set.add(end);
    notify();
    return end;
  };
  const started = () => startedIn(live);
  const waitAtGate = () => new Promise<void>((resolve) => {
    if (!blocked()) { resolve(); return; }
    const timer = setInterval(releaseGate, GATE_POLL_MS);
    const done = () => { clearInterval(timer); gateWaiters.delete(done); resolve(); };
    gateWaiters.add(done);
  });
  return {
    async begin() {
      // Re-checked after every wake: the gate is open only when nothing blocks at the moment this
      // hand-over begins (synchronously with the check).
      if (!blocked()) return started();
      waiting += 1;
      const ticket = ++ticketSequence;
      tickets.set(ticket, { ended: false, credited: false });
      waitingNow.add(ticket);
      try {
        while (blocked()) await waitAtGate();
      } finally {
        waiting -= 1;
        waitingNow.delete(ticket);
      }
      const end = started();
      ticketOf.set(end, ticket);
      return end;
    },
    tryBegin: () => (blocked() ? null : started()),
    live: (token) => live.has(token as HandOverToken),
    account: () => startedIn(accounted),
    blocked,
    within(token, call) {
      ambient.push(token);
      try {
        return call();
      } finally {
        ambient.pop();
      }
    },
    ambient: () => ambient.at(-1) ?? null,
    active: () => inProgress() > 0,
    waiting: () => waiting,
    idle: () => (inProgress() === 0 ? Promise.resolve() : new Promise<void>((resolve) => { idleWaiters.add(resolve); })),
    waitingTickets: () => [...waitingNow],
    credit(token) {
      const ticket = ticketOf.get(token);
      if (ticket !== undefined) tickets.get(ticket)!.credited = true;
    },
    settled: (wanted) => new Promise<boolean[]>((resolve) => {
      const check = () => {
        if (!wanted.every((ticket) => tickets.get(ticket)?.ended ?? true)) return;
        settleWaiters.delete(check);
        resolve(wanted.map((ticket) => tickets.get(ticket)?.credited ?? false));
      };
      settleWaiters.add(check);
      check();
    }),
    subscribe(listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    gateChanged: releaseGate,
    generation,
    model,
    report
  };
}

/** Outside a session (a component rendered alone): no gate and nothing to account. */
export const NO_HAND_OVERS: HandOvers = Object.freeze({
  begin: async () => () => {},
  tryBegin: () => () => {},
  live: () => false,
  account: () => () => {},
  blocked: () => false,
  within: <T,>(_token: HandOverToken, call: () => T) => call(),
  ambient: () => null,
  active: () => false,
  waiting: () => 0,
  idle: () => Promise.resolve(),
  waitingTickets: () => [],
  credit: () => {},
  settled: (wanted: readonly number[]) => Promise.resolve(wanted.map(() => false)),
  subscribe: () => () => {},
  gateChanged: () => {},
  generation: () => 0,
  model: () => null,
  report: () => {}
});

export const HandOverContext = createContext<HandOvers>(NO_HAND_OVERS);

/** Whether the panel a form is in is shown now, read when asked (a getter, since a panel kept mounted while
 * hidden, a dormant section or a tab page with `hidden`, does not re-render to say so). A form in a hidden
 * panel is not "shown", so what it did not queue is said where the person is. */
export const ShownContext = createContext<() => boolean>(() => true);

/** The session's hand-overs, for a producer in the workspace. */
export function useHandOvers(): HandOvers {
  return useContext(HandOverContext);
}

/** What a form's work in hand may ask of its hand-over. */
export type HandOverAttempt = Readonly<{
  /** Whether the form that began this hand-over is still mounted and in a shown panel: it decides only where a
   * refusal is said (repair d), never whether the change is queued. */
  shown: () => boolean;
  /** Whether the change still stands where the form cannot tell (repair d): the document it was prepared on is still
   * the working one, and, once the form is unmounted (its own model check then reads its last props), the working
   * model is the one of the press. Null when it stands; else the reason it is not queued. A form that is mounted,
   * shown or not, checks its model and basis itself, on its live props. */
  stands: () => string | null;
  /** The change was not queued, and why ("the model changed while it was checked; prepare it again."): said
   * in the form by `inForm` while the form is shown, else beside the review queue of the project session it
   * was raised in, so a draft whose form is not shown is never dropped unsaid. */
  notQueued: (reason: string, inForm?: (reason: string) => void) => void;
  /** Calls the queue's handler as part of this hand-over (the sink inserts within it, not at the gate). */
  within: <R>(call: () => R) => R;
}>;

/** Why a form's change was not queued when another document replaced the one it was prepared on (`stands`). */
export const DOCUMENT_REPLACED = "the document it was prepared on was replaced before the change could be queued; prepare it again.";
/** Why a closed form's change was not queued when the model changed after the press (`stands`). */
export const MODEL_CHANGED_AFTER_CLOSE = "its form was closed and the model changed before the change could be queued; prepare it again.";
/** A sink refused the change; its reason is said beside the review queue (`registerBatch`). */
export const NOT_QUEUED_SEE_REVIEW = "the review queue refused it; Review changes says why.";

/** Runs a form's work in hand as one hand-over (rule 2): begun at the gate, in the press's own turn when
 * nothing blocks; ended however `work` ends (queued, refused, failed or abandoned). */
export type HandOver = <T>(work: (attempt: HandOverAttempt) => Promise<T>) => Promise<T>;

/** The one call a form makes to declare its work in hand: `const handOver = useHandOver();` then, at the
 * press, `handOver(async (attempt) => { build; await check; const why = attempt.stands(); if (why) …; attempt.within(() =>
 * onQueue(change)); })`. */
export function useHandOver(): HandOver {
  const handOvers = useHandOvers();
  const latest = useRef(handOvers);
  latest.current = handOvers;
  const mounted = useRef(false);
  const isShown = useContext(ShownContext);
  const visible = useRef(isShown);
  visible.current = isShown;
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  return useCallback(async <T,>(work: (attempt: HandOverAttempt) => Promise<T>) => {
    const session = latest.current;
    // The document and model of the press, read in its own turn (before any wait at the gate).
    const generation = session.generation();
    const pressed = session.model();
    // Begun in the press's own turn when the gate is open (the body runs synchronously to here).
    const token = session.tryBegin() ?? await session.begin();
    try {
      const shown = () => mounted.current && visible.current();
      const attempt: HandOverAttempt = {
        shown,
        stands: () => session.generation() !== generation ? DOCUMENT_REPLACED
          : !mounted.current && session.model() !== pressed ? MODEL_CHANGED_AFTER_CLOSE : null,
        notQueued: (reason, inForm) => {
          if (shown() && inForm) inForm(reason);
          // A document replaced meanwhile: said beside the queue of the document now open, where the person is.
          else session.report(`Not queued: ${reason}`, reason === DOCUMENT_REPLACED ? session.generation() : generation);
        },
        within: (call) => session.within(token, call)
      };
      return await work(attempt);
    } finally {
      token();
    }
  }, []);
}
