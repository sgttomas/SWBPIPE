import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";

const program = process.argv[2];
const required = JSON.parse(process.argv[3]);
const { connect } = await import(pathToFileURL(resolve("app/dist/index.js")));
const types = readFileSync("app/dist/index.d.ts", "utf8");

// Why: The installed reader must agree with the record definitions and the exact display symbols.
const model = JSON.parse(readFileSync("crates/model-records/schemas/records.json", "utf8"));
const pressure = ["GPa", "MPa", "Pa", "bar", "kPa", "ksi", "psi"];
const symbols = {
  length: ["ft", "in", "m", "mm"], acceleration: ["m/s^2"], force: ["N", "kN", "lbf"],
  moment: ["N*m", "kN*m", "lbf*ft", "lbf*in"], pressure, stress: pressure,
  temperature: ["K", "degC", "degF", "degR"], angle: ["deg", "rad"],
};
function expectedField(kind, key) {
  const { form, of } = model.types[model.records[kind].fields[key]];
  if (form === "choice") return { enum: of };
  if (form === "flag") return { type: "boolean" };
  if (form === "reference") return { type: "string", pattern: String.raw`^\S(?:[\s\S]*\S)?(?![\s\S])`, "x-record-kinds": of };
  assert.equal(of.length, 1);
  const unit = { enum: symbols[of[0]] };
  assert.ok(unit.enum, key);
  if (form === "unit") return unit;
  assert.equal(form, "quantity");
  return {
    type: "object", additionalProperties: false, required: ["value", "unit"], "x-dimensions": of,
    properties: { value: { type: "number" }, unit },
  };
}
const fields = (kind, keys) => Object.fromEntries(keys.map(key => [key, expectedField(kind, key)]));
const choices = {
  setting: {
    project: fields("project", ["up", "gravity", "near_node_distance", "short_element_length",
      "shear_model", "pressure_treatment", "moment_reference"]),
    case: fields("case", ["pressure_elongation"]),
  },
  display_unit: { project: fields("project", Object.keys(model.records.project.fields).filter(key => key.startsWith("display_"))) },
};
const descriptions = {};
for (const folder of ["app/services", "crates/operations/declarations"]) {
  for (const file of readdirSync(folder)) {
    const entry = JSON.parse(readFileSync(join(folder, file), "utf8"));
    assert.ok(!Object.hasOwn(descriptions, entry.name));
    const { name, description, effect, example } = entry;
    descriptions[name] = effect
      ? { name, description, operation: effect, example, layers: ["window", "assistant"] }
      : entry;
    if (effect && Object.hasOwn(choices, effect.action)) descriptions[name].choice_fields = choices[effect.action];
  }
}
const folder = mkdtempSync(join(tmpdir(), "native-save-"));
const chosen = join(folder, "selected.txt");
const child = spawn(program, ["--exact", "native_dispatch_tests::installed_client", "--nocapture", "--test-threads=1"], {
  env: { ...process.env, SWBPIPE_TEST_CLIENT: "1", SWBPIPE_TEST_CHOICE: chosen },
  stdio: ["pipe", "pipe", "inherit"], timeout: 60000,
});
const done = once(child, "exit");
const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
const token = "SWBPIPE_IPC ";
async function invoke(layer, name, source) {
  child.stdin.write(JSON.stringify([layer, name, source]) + "\n");
  for (;;) {
    const line = await lines.next();
    assert.ok(!line.done, "Native session ended without a response");
    const marker = line.value.indexOf(token);
    if (marker < 0) continue;
    const answer = JSON.parse(line.value.slice(marker + token.length));
    if (Object.hasOwn(answer, "Err")) throw Error(answer.Err);
    assert.ok(Object.hasOwn(answer, "Ok"));
    return answer.Ok;
  }
}
const request = (args, revision = 1) => JSON.stringify({ id: "trial", request: "R", expected: { model: revision }, arguments: args });
const tool = (key, packet) => invoke("assistant", key, packet);

try {
  const client = await connect((key, bytes) => invoke("window", key, new TextDecoder().decode(bytes)));
  const commands = client.commands;
  const tools = await tool("read_capabilities", request({}));
  for (const name of required) {
    assert.ok(client.descriptions[name]?.operation && Object.hasOwn(commands, name), "missing window edit " + name);
    assert.ok(tools[name]?.operation, "missing assistant edit " + name);
  }
  const offered = Object.fromEntries(Object.entries(descriptions).filter(([, row]) => row.layers.includes("assistant")));
  assert.deepEqual(client.descriptions, descriptions);
  assert.deepEqual(tools, offered);
  assert.deepEqual(Object.keys(commands).sort(), Object.keys(descriptions).sort());
  assert.deepEqual(await commands.read_model(request({})), await tool("read_model", request({})));
  for (const [name, row] of Object.entries(descriptions)) {
    for (const [layer, present] of [["window", true], ["assistant", row.layers.includes("assistant")]]) {
      const response = await invoke(layer, name, "").catch(error => error.message);
      assert.equal(!response.startsWith("Unknown or unavailable"), present, name);
    }
  }
  for (const name of ["sample_alpha", "sample_beta", "sample_save", "sample_node", "save_report_package"]) {
    const exists = Object.hasOwn(descriptions, name);
    assert.equal(types.includes(" " + name + ": Send;"), exists, "client type for " + name);
    if (!exists) {
      for (const layer of ["window", "assistant"]) {
        await assert.rejects(invoke(layer, name, request({})), /Unknown or unavailable/);
      }
    } else if (name === "sample_save") {
      const input = request({ selection: { ordinal: 7 } });
      await assert.rejects(tool(name, input), /Unknown or unavailable/);
      await assert.rejects(commands[name](request({ selection: { ordinal: 2 } })), /Unknown selection/);
      await assert.rejects(commands[name](input.replace('"ordinal":7', '"ordinal":7.0000000000000001')));
      await assert.rejects(commands[name](request({ selection: { ordinal: 7 }, path: chosen })));
      assert.ok(!existsSync(chosen));
      assert.deepEqual(await commands[name](input), { saved: 7 });
      assert.equal(readFileSync(chosen, "utf8"), "row 7 at 1");
    } else if (name === "sample_node") {
      const args = descriptions[name].example;
      const exact = request(args).replace('"model":1', '"model":1.0000000000000001');
      await assert.rejects(commands[name](exact));
      await assert.rejects(tool(name, exact));
      assert.equal((await commands[name](request(args))).model, 2);
      const added = { ...args, target: "second-test-node" };
      const large = request(added, 2).replace('"value":2,', '"value":9007199254740993,');
      assert.ok(large.includes("9007199254740993"));
      assert.equal((await tool(name, large)).model, 3);
      const view = await commands.read_model(request({}));
      assert.equal(view.document.records[0].fields.x.entered.value.value, 2 ** 53);
      assert.deepEqual(view, await tool("read_model", request({})));
    } else {
      const args = { origin: name, amount: 1e80, active: false };
      const expected = { answer: name === "sample_alpha" ? 11 : 29, arguments: args, revision: 1 };
      assert.deepEqual(await commands[name](request(args)), { ...expected, layer: "window", count: 1 });
      assert.deepEqual(await tool(name, request(args)), { ...expected, layer: "assistant", count: 2 });
      for (const bad of [{ ...args, extra: [] }, { ...args, amount: "one" }, { ...args, active: 0 }, { origin: "" }]) {
        await assert.rejects(commands[name](request(bad)));
        await assert.rejects(tool(name, request(bad)));
      }
    }
  }
} finally {
  child.stdin.end();
  const result = await done;
  rmSync(folder, { recursive: true, force: true });
  assert.deepEqual(result, [0, null]);
}
