import { strict as assert } from "node:assert";
import { createReadStream, mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { createGunzip } from "node:zlib";
import { bits, digest, engine, Records, source, walk } from "./earlier.mjs";

const tree = source(process.argv[2]);
const api = await engine(tree);
const folder = process.argv[4];
mkdirSync(folder);
const solves = new Records(folder, "solves");
const templates = new Records(folder, "rows");
const definitions = new Records(folder, "readings");
const shapes = new Map();
const outcomes = new Map();
const count = { inputs: 0, sources: 0, rows: 0, recorded: 0, rejected: 0, noSource: 0 };
const members = ["component", "coordinate_system", "location", "basis", "sign_convention"];

function written(value) {
  return JSON.stringify(value, (_, v) => Object.is(v, -0) ? JSON.rawJSON("-0.0") : v);
}

function readerInput(row) {
  const picked = row.metadata && typeof row.metadata === "object" && !Array.isArray(row.metadata)
    ? Object.fromEntries(members.filter(k => Object.hasOwn(row.metadata, k)).map(k => [k, row.metadata[k]]))
    : null;
  return written({ kind: row.kind, unit: row.unit, metadata: picked });
}

async function index(map, output, value) {
  const key = digest(written(value));
  if (!map.has(key)) {
    const id = map.size;
    map.set(key, id);
    await output.add([id, value]);
  }
  return map.get(key);
}

async function observe({ source, ...call }) {
  count.inputs++;
  if (!source) {
    assert(call.refusal);
    count.noSource++;
    return solves.add(call);
  }
  assert.equal(source.document_kind, "openpipestress.product_preview.mechanics_result");
  const text = written(source);
  const { binding } = JSON.parse(api.reader_dispatch_json(text));
  const rows = source.results.map(readerInput);
  const unique = [...new Set(rows)];
  const batch = "[" + unique.join(",") + "]";
  const live = JSON.parse(api.reader_row_semantics_each_json(batch, text));
  assert.equal(live.length, unique.length);
  let recorded;
  if (binding) {
    recorded = JSON.parse(api.reader_recorded_row_semantics_each_json(written(binding), batch, text));
    if (Array.isArray(recorded)) assert.equal(recorded.length, live.length);
    else assert.equal(recorded.ok, false);
  }
  const readings = new Map();
  for (const [i, key] of unique.entries()) {
    const answer = { live: live[i], recorded: Array.isArray(recorded) ? recorded[i] : recorded };
    readings.set(key, [await index(outcomes, definitions, answer), answer.live.ok]);
  }
  const values = [];
  for (const [i, row] of source.results.entries()) {
    const { value, ...location } = row;
    const [answer, accepted] = readings.get(rows[i]);
    if (!accepted) count.rejected++;
    values.push([await index(shapes, templates, location), bits(value), answer]);
  }
  count.sources++;
  count.rows += values.length;
  if (binding) count.recorded += values.length;
  await solves.add({ ...call, source: digest(text), model: source.model_ref, run: source.run_id,
    status: source.status.mechanics, binding, values });
}

for (const path of tree.paths) {
  for (const [pointer, value] of walk(JSON.parse(tree.read(path)))) {
    if (value?.document_kind === "openpipestress.product_preview.mechanics_result") {
      await observe({ origin: [path, pointer], source: value });
    }
  }
}
const inputs = createReadStream(process.argv[3]);
const decoded = inputs.pipe(createGunzip());
inputs.on("error", error => decoded.destroy(error));
const lines = createInterface({ input: decoded, crlfDelay: Infinity });
for await (const line of lines) {
  const call = JSON.parse(line);
  await observe(call);
  if (count.inputs % 600 === 0) console.log(count.inputs, count.rows);
}
await Promise.all([templates, definitions, solves].map(file => file.close()));
console.log({ ...count, shapes: shapes.size, readings: outcomes.size });
