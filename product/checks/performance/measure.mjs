export function hostUsage(start, end) {
  function totals(samples) {
    return samples.reduce(([idle,total],{times})=>[
      idle+times.idle, total+Object.values(times).reduce((sum,n)=>sum+n,0)
    ],[0,0]);
  }
  if (start.length!==end.length) return null;
  const [first,prior]=totals(start);
  const [last,now]=totals(end);
  const elapsed=now-prior;
  if (elapsed<=0 || last<first || last-first>elapsed) return null;
  return Math.round(100*(1-(last-first)/elapsed));
}

export async function revealResults(click, tableActive) {
  await click("Show results on model");
  // Why: A new job can reveal Solve activity in place of the previously open table.
  if (!tableActive()) {
    await click("Panels");
    await click("Results");
  }
}

export async function finishDisplay(plan, paint) {
  // Why: Hidden WebKit submits the drawing but can suspend animation callbacks indefinitely.
  if (plan.background_session) {
    if (plan.turn || plan.audit) throw Error("A hidden rehearsal cannot measure a turn");
    return "submission";
  }
  await paint();
  await paint();
  return "paint";
}

export async function measureSolve(clock, request, outcome, shown) {
  const requested = clock();
  request();
  const result = await outcome();
  const solved = clock();
  await shown(result);
  const ready = clock();
  if (!(requested <= solved && solved <= ready && ready > requested)) throw Error("Missing solve interval");
  return { requested, solved, ready, elapsedMs: ready - requested };
}

export function turnSeries() {
  const frames = [];
  let input;
  return {
    move(x, y, at) { input = { x, y, at }; },
    submitted(at, sequence, revision, view) {
      if (input) frames.push({ at, sequence, revision, view: Array.from(view), input });
    },
    frames,
  };
}

export function judgeFrames(frames) {
  if (!Array.isArray(frames) || frames.length < 101) throw Error("Fewer than 100 drawn intervals");
  const intervals = [];
  for (const [index, frame] of frames.entries()) {
    const { at, sequence, input, revision, view } = frame;
    if (!Number.isFinite(at) || !Number.isSafeInteger(sequence) || revision !== 2 ||
        ![input?.x, input?.y, input?.at].every(Number.isFinite) || input.at > at ||
        view.length !== 16 || !view.every(Number.isFinite)) throw Error("Invalid submission");
    if (!index) continue;
    const previous = frames[index - 1];
    if (sequence !== previous.sequence + 1 || at <= previous.at || input.at < previous.input.at ||
        input.x < previous.input.x || input.y !== previous.input.y) throw Error("Discontinuous turn");
    intervals.push(at - previous.at);
  }
  if (frames.at(-1).input.x <= frames[0].input.x) throw Error("No turning input");
  const within = intervals.filter(ms => ms <= 33.3).length;
  const elapsed = frames.at(-1).at - frames[0].at;
  return { intervals, elapsed, within, count: intervals.length, fraction: within / intervals.length,
    limitMs: 33.3, required: 0.95, verdict: within * 100 >= intervals.length * 95 ? "met" : "not met" };
}
