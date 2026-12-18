import { strict as assert } from "node:assert";
import { mkdirSync } from "node:fs";
import { bits, digest, engine, Records, source, walk } from "./earlier.mjs";

const tree = source(process.argv[2]);
const api = await engine(tree);
const folder = process.argv[3];
mkdirSync(folder);
const documents = new Records(folder, "documents");
const texts = new Records(folder, "texts");
const displays = new Records(folder, "display");
const shear = new Records(folder, "shear");
const additional = new Records(folder, "material-shear");
const count = { files: 0, numbers: 0, materials: 0, additionalPairs: 0, models: 0, results: 0, hash: 0, checkedRefusals: 0 };

// Why: Both historical profiles often publish the same multi-megabyte string.
const emitted = new Set();
async function store(text) {
  const id = digest(text);
  if (!emitted.has(id)) {
    await texts.add({ id, text });
    emitted.add(id);
  }
  return id;
}

function call(method, text) {
  try {
    return { value: method(text) };
  } catch (error) {
    if (!(error instanceof Error) || !/^(CHECKED-JSON-|WASM-ENGINE-INPUT-JSON-INVALID)/.test(error.message)) throw error;
    return { refusal: error.message };
  }
}

async function hash(text, canonical, sha256) {
  const form = call(canonical, text);
  const hash = call(sha256, text);
  if (form.refusal) {
    assert.equal(hash.refusal, form.refusal);
    return form;
  }
  const bytes = await store(form.value);
  assert.equal(hash.value, bytes);
  return { bytes, sha256: hash.value };
}

async function answer(kind, path, pointer, input, census) {
  const text = await store(input);
  const old = await hash(input, api.canonical_json_string, api.canonical_sha256_hex);
  const checked = await hash(input, api.canonical_json_checked_v1, api.canonical_sha256_hex_checked_v1);
  const record = { kind, path, pointer, text, old, checked, census };
  if (kind !== "hash") {
    record.check = JSON.parse(api.validate_model_document_json(input));
    record.preview = JSON.parse(api.preview_operating_conditions_json(input));
  }
  if (checked.refusal) count.checkedRefusals++;
  count.hash++;
  await documents.add(record);
}

const seen = new Map();
function display(value) {
  const input = bits(value);
  const text = api.display_number_text(value);
  const previous = seen.get(input);
  if (previous) {
    assert.equal(previous.text, text);
    previous.uses++;
  } else {
    seen.set(input, { input, text, uses: 1 });
  }
}

async function derive(path, pointer, modulus, unit, ratio, ratioPointer) {
  const answer = JSON.parse(api.derived_shear_modulus_json(modulus, unit, ratio));
  if (!answer.error) {
    assert.equal(answer.unit, "Pa");
    answer.bits = bits(answer.value);
  }
  const output = ratioPointer ? additional : shear;
  await output.add({ path, pointer, modulus: bits(modulus), unit, ratio: bits(ratio), answer, ratioPointer });
  if (ratioPointer) count.additionalPairs++;
}

function scalar(field, unit) {
  if (typeof field === "object") {
    if (field.unit !== undefined) assert.equal(field.unit, unit);
    field = field.value ?? field.binary64 ?? field.exact;
  }
  if (typeof field === "number") return field;
  assert.equal(typeof field, "string");
  if (field.endsWith(" Pa")) {
    assert.equal(unit, "Pa");
    field = field.slice(0, -3);
  }
  const fraction = field.match(/^(-?\d+)\/(\d+)$/);
  if (fraction) return Number(fraction[1]) / Number(fraction[2]);
  const scaled = field.match(/^(\d+)\*2\^(-?\d+)$/);
  if (scaled) return Number(scaled[1]) * 2 ** Number(scaled[2]);
  assert.match(field, /^-?\d+(\.\d+)?([eE][+-]?\d+)?$/);
  return Number(field);
}

// These reference records use Pa either in the field name or by the source's SI convention.
async function material(path, pointer, item) {
  const ratio = ["poisson_ratio", "poisson_ratio_exact_route", "nu", "nu_derived", "selected_nu"]
    .find(key => item[key] != null);
  if (!ratio) return;
  const add = (key, field) => derive(path, pointer + "/" + key, scalar(field, "Pa"), "Pa",
    scalar(item[ratio], "1"), pointer + "/" + ratio);
  for (const key of ["elastic_modulus_Pa", "elastic_modulus_pa", "E_Pa", "E_pa", "E", "selected_E",
    "E_installation", "E_operating", "point0_E_Pa", "point1_E_Pa"]) {
    if (Object.hasOwn(item, key)) await add(key, item[key]);
  }
  for (const [temperature, point] of Object.entries(item.points ?? {})) {
    await add("points/" + temperature + "/E", point.E);
  }
}

for (const path of tree.paths) {
  const raw = tree.read(path);
  const value = JSON.parse(raw);
  const census = { numbers: 0, materials: 0, models: 0, results: 0 };
  for (const [pointer, item] of walk(value)) {
    if (typeof item === "number") {
      display(item);
      census.numbers++;
    }
    if (!item || typeof item !== "object") continue;
    if (item.document_kind === "openpipestress.product_preview.model") {
      census.models++;
      if (pointer) await answer("model", path, pointer, JSON.stringify(item));
    }
    if (item.document_kind === "openpipestress.product_preview.mechanics_result") census.results++;
    const e = item.elastic_modulus, nu = item.poisson_ratio;
    if (typeof e?.value === "number" && typeof nu?.value === "number") {
      assert.equal(nu.unit, "1");
      await derive(path, pointer, e.value, e.unit, nu.value);
      census.materials++;
    } else if (typeof e === "number" && typeof nu === "number") {
      const unit = value.units.elastic_modulus;
      assert.equal(typeof unit, "string");
      await derive(path, pointer, e, unit, nu);
      census.materials++;
    } else {
      await material(path, pointer, item);
    }
  }
  await answer("file", path, "", raw, census);
  const wire = JSON.stringify(value);
  if (wire !== raw) await answer("window", path, "", wire);
  count.files++;
  for (const key of Object.keys(census)) count[key] += census[key];
}

const cases = "fixtures/canonical_hash/cases.json";
for (const [index, row] of JSON.parse(tree.read(cases)).cases.entries()) {
  await answer("hash", cases, "/cases/" + index + "/input_json", row.input_json);
}
for (const text of ["-0", "-0.0", "9007199254740991", "9007199254740992", "9007199254740993",
  "9007199254740993.0", "9007199254740992.5", "1e80", "-1e80", "1.00000000000000001"]) {
  await answer("hash", "controls", text, text);
}
for (const [path, list, member] of [
  ["fixtures/operating_conditions/preview_parity.json", "rows", "model"],
  ["fixtures/model_operations/condition_set_contract_corpus.json", "cases", "base_model"],
]) {
  for (const [i, row] of JSON.parse(tree.read(path))[list].entries()) {
    await answer("condition", path, "/" + list + "/" + i + "/" + member, JSON.stringify(row[member]));
  }
}

for (const n of [1000000000000000.25, -0, 0, 1e-7, 1e21, 1e80, 2 ** 53 - 1, 2 ** 53, Number.MIN_VALUE]) display(n);
for (const row of seen.values()) await displays.add(row);

const units = [...tree.read("core/units/src/lib.rs").matchAll(/def\(\s*self,\s*"([^"]+)",\s*Dimension::Pressure,/g)];
assert.equal(units.length, 7);
for (const [, unit] of units) {
  for (const ratio of [-1, -0.9999999999999999, 0, 0.3, 0.49999999999999994, 0.5]) {
    await derive("controls", unit + "/" + bits(ratio), 200, unit, ratio);
  }
}
await derive("controls", "invalid-unit", 200, "m", 0.3);
await derive("controls", "zero", 0, "Pa", 0.3);
await derive("controls", "subnormal", Number.MIN_VALUE, "Pa", 0.3);
await Promise.all([texts, documents, displays, shear, additional].map(stream => stream.close()));
console.log(JSON.stringify({ ...count, distinctNumbers: seen.size, distinctTexts: emitted.size }));
