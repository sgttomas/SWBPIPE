// Why: A tool response alone cannot show that the window received the same revision.
import { isDeepStrictEqual } from "node:util";
import { readFileSync } from "node:fs";

const declaration = new URL("../../crates/operations/declarations/confirm_value.json", import.meta.url);

function isConfirmation(name) {
  if (name + ".json" !== declaration.pathname.split("/").at(-1)) return false;
  const entry = JSON.parse(readFileSync(declaration, "utf8"));
  if (entry.name !== name || !isDeepStrictEqual(entry.effect, {action:"confirm"})) {
    throw Error("Invalid confirmation declaration");
  }
  return true;
}

const object = value => value !== null && typeof value === "object" && !Array.isArray(value);
const positive = value => Number.isSafeInteger(value) && value > 0;
const model = value => positive(value?.revision) && typeof value.state === "string" && /^[0-9a-f]{64}$/.test(value.state);
const fieldName = /^[a-zA-Z0-9_-]+(?:\.[a-zA-Z0-9_-]+)*$/;

const replacement = new URL("../../crates/operations/declarations/find_and_change.json", import.meta.url);
const identified = value => typeof value === "string" && !!value.trim() && value.trim() === value;

function keptRequest(call) {
  const {tool, arguments:packet} = call;
  if (tool + ".json" !== replacement.pathname.split("/").at(-1)) return false;
  const entry = JSON.parse(readFileSync(replacement, "utf8"));
  if (entry.name !== tool || !isDeepStrictEqual(entry.effect, {action:"expand",fields:["range","field","find","replace"]})) {
    throw Error("Invalid replacement declaration");
  }
  const {id,request,expected,arguments:args} = packet;
  const {target,run} = args;
  return identified(id) && identified(request) && Object.keys(packet).length === 4
    && isDeepStrictEqual(expected, {model:expected.model}) && Object.keys(args).length === 2
    && object(run) && isDeepStrictEqual(Object.keys(run).sort(), [...entry.effect.fields].sort())
    && Array.isArray(run.range) && run.range.length > 0 && run.range[0] === target
    && run.range.every(identified) && new Set(run.range).size === run.range.length
    && typeof run.find === "string" && typeof run.replace === "string" && typeof run.field === "string"
    && /^kept(?:\.[a-zA-Z0-9_-]+|\[(?:0|[1-9][0-9]*)\](?:\.bytes)?)?$/.test(run.field);
}

export function hasEngineCheck(step) {
  const check = step.toolCheck;
  const input = step.call?.arguments;
  if (step.call?.via !== "engine" || typeof input?.id !== "string" || !input.id.trim()
      || !object(input.arguments) || !positive(input.expected?.model) || !object(check)
      || !["change", "history", "read", "refused", "solve"].includes(check.effect)
      || !object(check.fields) || !Object.keys(check.fields).length) return false;
  if (check.effect === "refused" && check.fields.reason === "kept_attribute") {
    return step.solve === undefined && isDeepStrictEqual(check.fields, {reason:"kept_attribute"}) && keptRequest(step.call);
  }
  if (check.effect === "solve" || step.solve !== undefined) {
    if (check.effect !== "solve" || step.call.tool !== "solve" || !object(step.solve)) return false;
  } else if (step.call.tool === "solve" && check.effect !== "refused") return false;
  return Object.entries(check.fields).every(([key, expected]) => fieldName.test(key)
    && (expected === null || ["number", "string", "boolean"].includes(typeof expected)));
}

function matches(fields, message) {
  for (const [path, expected] of Object.entries(fields)) {
    let value = message;
    for (const name of path.split(".")) {
      if (!value || typeof value !== "object" || !Object.hasOwn(value, name)) return false;
      value = value[name];
    }
    if (value !== expected) return false;
  }
  return true;
}

function retainedPending(args, change, event) {
  const {target, field} = args;
  if (!isDeepStrictEqual(args, {target,field}) || !target || !field || change?.target !== target
      || !isDeepStrictEqual(change,event.change) || !Array.isArray(change.records) || change.records.length !== 1) return false;
  const pair = change.records[0];
  const record = pair?.before?.record;
  const entry = record?.fields?.[field]?.entered;
  return record?.id === target && isDeepStrictEqual(pair.before, pair.after)
    && entry?.source?.author === "assistant" && entry.source.pending === true
    && !Object.hasOwn(entry.source,"confirmation") && Object.hasOwn(entry,"value")
    && isDeepStrictEqual(change.entries, {[field]:entry});
}

export function engineAnswer(step, tool, latest, solve) {
  if (!hasEngineCheck(step) || tool?.route !== "engine" || tool.name !== step.call.tool) return false;
  const {key, started, ended, input, before, after, visible, events, result, refusal} = tool;
  const sent = structuredClone(step.call.arguments);
  if (sent.arguments.solve === "@last") {
    if (!latest || (step.read === "Shown value" && tool.tableJob !== latest)) return false;
    sent.arguments.solve = latest;
  }
  if (!isDeepStrictEqual(input, sent) || key?.session !== "window" || !positive(key.sequence)
      || key.request !== sent.request || !isDeepStrictEqual(started, key) || !isDeepStrictEqual(ended, key)
      || !model(before) || !model(after) || !isDeepStrictEqual(after, visible) || !Array.isArray(events)) return false;
  const {effect, fields} = step.toolCheck;
  const same = !events.length && isDeepStrictEqual(before, after);
  if (effect === "refused") {
    if (!same || result !== null || !matches(fields, refusal)) return false;
    if (refusal?.reason === "kept_attribute") {
      return solve === undefined && sent.expected.model === before.revision
        && fields.reason === "kept_attribute" && isDeepStrictEqual(refusal, fields);
    }
    return refusal?.reason === "unknown_tool" && sent.expected.model === before.revision
      || refusal?.reason === "stale" && sent.expected.model < before.revision;
  }
  if (sent.expected.model !== before.revision || refusal !== null || !object(result) || !matches(fields, result)) return false;
  if (effect === "solve") {
    return same && result.state === "queued" && result.resource?.received === false
      && typeof result.job_id === "string" && result.job_id !== latest && result.job_id === solve?.job
      && result.revision === after.revision && result.revision === solve.native?.revision
      && result.state === solve.native?.progress?.[0]?.state;
  }
  if (["read_model", "read_record"].includes(tool.name) &&
      (result.state !== after.state || result.revision !== after.revision)) return false;
  if (sent.arguments.solve === latest && latest) {
    const source = result.identity ?? result;
    if (result.current !== true || source.solve !== latest || source.state !== after.state
        || source.revision !== after.revision || sent.arguments.revision !== source.revision) return false;
  }
  if (effect === "read") return same;
  const confirm = effect === "change" && isConfirmation(tool.name);
  if (after.revision !== before.revision + 1 || (after.state === before.state) !== confirm || result.model !== after.revision
      || events.length !== 1 || events[0]?.model !== after.revision || events[0].request !== key.request
      || events[0].author !== "assistant") return false;
  if (effect === "history") return ["undo", "redo"].includes(tool.name) && events[0].event === "history"
    && events[0].redo === (tool.name === "redo") && result.event === "history"
    && result.movement?.redo === events[0].redo && result.movement.author === "assistant"
    && result.movement.request === key.request;
  const [change] = Array.isArray(result.changes) ? result.changes : [];
  return (!confirm || retainedPending(sent.arguments, change, events[0]))
    && events[0].event === "change" && events[0].operation === tool.name && result.changes?.length === 1
    && change?.operation === tool.name && change.author === "assistant" && change.request === key.request;
}
