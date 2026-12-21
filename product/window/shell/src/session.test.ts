import assert from "node:assert/strict";
import { test } from "node:test";
import { openSession } from "../index.js";
import { revisions } from "./session.js";
import { outcome, service, trial, view } from "./test/session.js";

test("the session projects the current revision and does not retain the input model or an earlier view", async () => {
  const { session, emit } = await trial();
  const { document, ...first } = view(1);
  assert.deepEqual(session.snapshot(), { view: first, pack: 6, runs: [] });
  assert.ok(document.records.length);
  const second = view(2);
  let calls = 0;
  const detach = session.subscribe(() => { ++calls; });
  emit({event: "view", view: second});
  detach();
  const projected = session.snapshot();
  assert.equal(projected.view?.geometry, second.geometry);
  assert.equal(projected.view?.state, "model-2");
  for (const revision of [1, 2]) emit({event: "view", view: view(revision)});
  emit({event: "started"});
  assert.equal(calls, 1);
  assert.equal(session.snapshot(), projected);
  assert.throws(() => emit({event: "view", view: {...second, revision: 3}}), /Geometry/);
  assert.equal(session.snapshot(), projected);
  for (const revision of [5, 6]) {
    emit({event: "pack", revision});
    assert.equal(session.snapshot(), projected);
  }
  assert.deepEqual(revisions(session.snapshot()), {model: 2, pack: 6});
});

test("a notification can arrive between subscription and the opening read", async () => {
  let publish!: (event: {payload: unknown}) => void;
  const session = await openSession(async name => {
    if (name === "read_capabilities") return { read_model: service("Read"), read_pack: service("Pack") };
    publish({payload: {event: "view", view: view(8)}});
    publish({payload: {event: "pack", revision: 4}});
    return view(3);
  }, async (_, receive) => { publish = receive; return () => {}; });
  assert.deepEqual(revisions(session.snapshot()), {model: 8, pack: 4});
});

test("only positive exact revision numbers can change a session snapshot", async () => {
  const { session, emit } = await trial();
  const before = session.snapshot();
  for (const revision of [undefined, null, true, "2", 0, -1, 2.5, NaN, Infinity, 2 ** 53]) {
    const opening = view(2);
    for (const event of [
      {event: "view", view: {...opening, revision, geometry: {...opening.geometry, revision}}},
      {event: "pack", revision},
      {event: "progress", revision, state: "running", solve: "a"},
      {event: "outcome", revision, current: true, report: {...outcome("a"), revision}},
    ]) {
      assert.throws(() => emit(event), {message: "Invalid native revision"});
      assert.equal(session.snapshot(), before);
    }
  }
});

test("an open retires old activity while edits keep the jobs of the same document", async () => {
  const {session,emit} = await trial();
  const queued = {event:"progress",revision:1,solve:"first",state:"queued"};
  emit(queued);
  emit({event:"view",view:view(2)});
  assert.equal(session.snapshot().runs[0].id,"first");
  emit({event:"view",view:view(3),opened_at:3});
  const opened = session.snapshot();
  assert.equal(opened.openedAt,3);
  assert.equal(opened.pack,6);
  assert.deepEqual(opened.runs,[]);
  emit(queued);
  emit({event:"outcome",revision:1,current:false,report:outcome("first")});
  assert.equal(session.snapshot(),opened);
  emit({event:"outcome",revision:3,current:true,report:outcome("next",3)});
  const jobs = session.snapshot().runs;
  assert.equal(jobs[0].id,"next");
  emit({event:"view",view:view(4),opened_at:3});
  assert.equal(session.snapshot().runs,jobs);
  for (const opened_at of [0,2,6]) {
    assert.throws(() => emit({event:"view",view:view(5),opened_at}), /revision/);
  }
  assert.equal(session.snapshot().runs,jobs);
});

test("a completed job cannot gain later progress or a replacement outcome", async () => {
  const { session, emit } = await trial();
  const completed = {event: "outcome", revision: 1, current: true, report: outcome("first")};
  emit(completed);
  emit({event: "progress", revision: 1, solve: "second", state: "running"});
  const before = session.snapshot();
  let updates = 0;
  const unsubscribe = session.subscribe(() => { updates++; });
  emit({event: "progress", revision: 1, solve: "first", state: "queued"});
  assert.equal(session.snapshot(), before);
  emit({...completed, current: false});
  assert.equal(session.snapshot(), before);
  emit({event: "preview_discarded", solve: "absent"});
  emit({event: "view", view: view(1)});
  emit({event: "started"});
  assert.equal(updates, 0);
  emit(null);
  assert.equal(updates, 0);
  emit({event: "preview_discarded", solve: "second"});
  assert.equal(updates, 1);
  unsubscribe();
  assert.throws(() => emit({...completed, revision: 2}), /solve revision/);
});

test("unknown commands and malformed arguments stop before invocation and original numeric text survives", async () => {
  const { calls, session } = await trial({
    hidden: {layers: ["assistant"], description: "Assistant only"}, a: service("Entry"),
  });
  assert.deepEqual([...session.offered.keys()], ["read_model", "read_pack", "a"]);
  for (const key of ["toString", "hidden", "absent"]) {
    await assert.rejects(session.send(key, "{}"), { message: "Unavailable command " + key });
  }
  for (const raw of ["null", "true", "1", "[]"]) {
    await assert.rejects(session.send("a", raw), {message: "Supply a JSON object"});
  }
  for (const raw of ["{}{}", ""]) await assert.rejects(session.send("a", raw), SyntaxError);
  assert.equal(calls.length, 3);
  const raw = '{ "fraction": 9007199254740992.7, "sign": -0.0 }';
  await session.send("a", raw);
  await session.send("a", "{}", {model: 2});
  assert.equal(calls[3].name, "a");
  assert.equal(calls[3].source, '{"id":"window-3","request":"window","expected":{"model":1,"pack":6},"arguments":' + raw + '}');
  assert.deepEqual(JSON.parse(calls[4].source), {id: "window-4", request: "window", arguments: {}, expected: {model: 2}});
});

test("only offered startup reads run, and a failed opening read detaches the listener", async () => {
  let closed = 0;
  const listen = async () => () => { ++closed; };
  const session = await openSession(async name => {
    assert.equal(name, "read_capabilities");
    return {};
  }, listen);
  assert.deepEqual(session.snapshot(), {runs: []});
  assert.equal(closed, 0);
  await assert.rejects(openSession(async name => {
    if (name === "read_capabilities") return {read_model: service("Inspect")};
    throw Error("opening");
  }, listen), /opening/);
  assert.equal(closed, 1);
});

test("events retain per-job order and identity including interleaving, failure and disposal", async () => {
  const { session, emit } = await trial();
  const progress = {event: "progress", revision: 1, solve: "A", state: "queued"};
  emit(progress);
  emit({ ...progress, solve: "B" });
  emit({ ...progress, state: "running" });
  emit({ event: "outcome", revision: 1, current: false, report: outcome("B") });
  const saved = session.snapshot();
  assert.deepEqual(saved.runs.map(run => [run.id, run.progress, run.outcome?.current]),
    [["B", ["queued"], false], ["A", ["queued", "running"], undefined]]);
  assert.throws(() => emit({...progress, revision: 2}), /solve revision/);
  assert.throws(() => emit({event: "outcome", revision: 1, report: outcome("A", 2)}), /another revision/);
  assert.equal(session.snapshot(), saved);
  emit({event: "preview_discarded", solve: "B"});
  assert.deepEqual(session.snapshot().runs.map(run => run.id), ["A"]);
  emit({event: "outcome", revision: 5, current: true, report: outcome("C", 5)});
  assert.deepEqual(session.snapshot().runs[0].progress, []);
});

test("only a first available outcome gets a name and an empty preview list does not reset the count", async () => {
  const {session, emit} = await trial();
  const complete = (id: string, available = true) => ({
    event: "outcome", revision: 1, current: true, report: {...outcome(id), result_available: available},
  });
  const names = () => session.snapshot().runs.map(run => [run.id, run.previewName]);
  emit({event: "progress", revision: 1, solve: "waiting", state: "queued"});
  emit(complete("failed", false));
  assert.deepEqual(names(), [["failed", undefined], ["waiting", undefined]]);
  emit(complete("first"));
  emit(complete("first"));
  assert.equal(session.snapshot().runs[0].previewName, "Solve 1");
  emit({event: "preview_discarded", solve: "first"});
  emit(complete("waiting"));
  assert.deepEqual(names(), [["waiting", "Solve 2"], ["failed", undefined]]);
  const fresh = await trial();
  fresh.emit(complete("another"));
  assert.equal(fresh.session.snapshot().runs[0].previewName, "Solve 1");
});
