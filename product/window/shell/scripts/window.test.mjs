import assert from "node:assert/strict";
import { test } from "node:test";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { additions, assemble, entrySource } from "./window.mjs";

function stage(t) {
  const dist = resolve(import.meta.dirname, "../dist");
  mkdirSync(dist, {recursive: true});
  const root = mkdtempSync(join(dist, "discover-window-"));
  t.after(() => rmSync(root, {recursive: true, force: true}));
  const features = join(root, "src/features");
  writeFileSync(join(root, "package.json"), JSON.stringify({type: "module"}));
  mkdirSync(features, {recursive: true});
  writeFileSync(join(root, "src/start.tsx"), `
    export function start(host, panels, invoke, listen) {
      host.panels = panels;
      host.invoke = invoke;
      host.listen = listen;
    }
  `);
  writeFileSync(join(root, "src/styles.css"), "body { color: green }");
  return { root, features };
}

test("each entry has its own import line for a source diagnostic", () => {
  const source = entrySource(["./table.tsx", "./menu.tsx"]);
  assert.deepEqual(source.split("\n").slice(4), [
    'import Panel0 from "./table.tsx";',
    'import Panel1 from "./menu.tsx";',
    'start(document.getElementById("root"), [Panel0,Panel1], invoke, listen);',
  ]);
});

test("each build discovers additions and examples from the current files and drops removed entries", async t => {
  const {root, features} = stage(t);
  const a = {id: "a", title: randomUUID(), example: randomUUID()};
  const b = {id: "b", title: randomUUID(), example: randomUUID()};
  const other = join(features, "unregistered");
  mkdirSync(other);
  writeFileSync(join(other, "Outside.tsx"), "throw Error('unregistered panel ran')");
  writeFileSync(join(features, "other.json"), "{}");
  const host = {};
  globalThis.document = {getElementById: id => {
    assert.equal(id, "root");
    return host;
  }};
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke(name) { calls.push(name); return Promise.resolve(28); },
      transformCallback() { return 10; },
    },
  };
  t.after(() => { delete globalThis.window; });
  t.after(() => { delete globalThis.document; });
  const earlier = new Set();
  for (const wanted of [[], [a], [a, b], [b], [a,b], [a], [], [b], []]) {
    for (const panel of earlier) {
      if (wanted.includes(panel)) continue;
      rmSync(join(features, panel.id), {recursive: true});
      earlier.delete(panel);
    }
    for (const panel of wanted) {
      if (earlier.has(panel)) continue;
      const directory = join(features, panel.id);
      mkdirSync(directory);
      writeFileSync(join(directory, "panel.json"), JSON.stringify({...panel, entry: "Panel.tsx"}));
      writeFileSync(join(directory, "Panel.tsx"), "export default " + JSON.stringify(panel));
      earlier.add(panel);
    }
    for (const output of [join(root, "incremental"), join(root, randomUUID())]) {
      delete host.panels;
      await assemble(output, root);
      const html = readFileSync(join(output, "index.html"), "utf8");
      assert.match(html, /type="module" src="\.\/window\.js"/);
      assert.match(html, /href="\.\/window\.css"/);
      assert.equal(readFileSync(join(output, "window.css"), "utf8").trim(), "body{color:green}");
      await import(pathToFileURL(join(output, "window.js")).href + "?" + randomUUID());
      assert.deepEqual(host.panels, wanted);
      calls.length = 0;
      await host.invoke("test_command");
      await host.listen("session-change", () => {});
      assert.deepEqual(calls, ["test_command", "plugin:event|listen"]);
    }
  }
});

test("each panel can supply local styles without leaving them behind after removal", async t => {
  const {root, features} = stage(t);
  const output = join(root, "bundle");
  for (const name of ["a", "b", "other"]) {
    const folder = join(features, name);
    mkdirSync(folder);
    writeFileSync(join(folder, "panel.css"), "." + name + " { padding: 1px }");
    if (name !== "other") {
      writeFileSync(join(folder, "panel.json"), JSON.stringify({id: name, entry: "Panel.tsx"}));
      writeFileSync(join(folder, "Panel.tsx"), "export default {}");
    }
  }
  const styles = async () => {
    await assemble(output, root);
    return readFileSync(join(output, "window.css"), "utf8").trim();
  };
  const base = "body{color:green}";
  assert.equal(await styles(), base + ".a{padding:1px}.b{padding:1px}");
  rmSync(join(features, "a/panel.json"));
  assert.equal(await styles(), base + ".b{padding:1px}");
  rmSync(join(features, "b/panel.css"));
  assert.equal(await styles(), base);
  const source = entrySource(["./a/Base.tsx"], ["./a/panel.css"]);
  assert.ok(source.includes('import "./src/styles.css";\nimport "./a/panel.css";\nimport Panel0 from "./a/Base.tsx";'));
});

test("a registration can name only a component within its own folder", t => {
  const {features} = stage(t);
  for (const [folder, entry] of [["a", "../Other.tsx"], ["b", {}], ["wrong name", "Valid.tsx"]]) {
    const directory = join(features, folder);
    mkdirSync(directory);
    writeFileSync(join(directory, "panel.json"), JSON.stringify({entry}));
    assert.throws(() => additions(features), {message: "Invalid panel entry in " + join(directory, "panel.json")});
    rmSync(directory, {recursive: true});
  }
});

test("two different feature directories cannot claim the same panel identity", async t => {
  const {root, features} = stage(t);
  for (const tag of ["first", "second"]) {
    const directory = join(features, tag);
    mkdirSync(directory);
    const info = {id: "inspector", title: tag, example: tag, entry: "Panel.tsx"};
    writeFileSync(join(directory, "panel.json"), JSON.stringify(info));
    writeFileSync(join(directory, "Panel.tsx"), "export default " + JSON.stringify(info));
  }
  await assert.rejects(assemble(join(root, "bundle"), root), {message: "Duplicate panel inspector"});
});

test("a panel needs a nonblank identity before it can be bundled", t => {
  const {features} = stage(t);
  const folder = join(features, "entry");
  mkdirSync(folder);
  const description = join(folder, "panel.json");
  for (const id of [undefined, 1, "", "  "]) {
    writeFileSync(description, JSON.stringify({id, entry: "Panel.tsx"}));
    assert.throws(() => additions(features), {message: "Invalid panel identity in " + description});
  }
});

test("a malformed byte in a registration is never reinterpreted", t => {
  const { features } = stage(t);
  const directory = join(features, "panel");
  mkdirSync(directory);
  const malformed = Buffer.concat([Buffer.from('{"entry":"Valid.tsx","name":"'), Buffer.of(255), Buffer.from('"}')]);
  writeFileSync(join(directory, "panel.json"), malformed);
  assert.throws(() => additions(features), TypeError);
});

test("the packaging command assembles a window beside the current feature directory", t => {
  const {root} = stage(t);
  const output = join(root, "app", "built");
  mkdirSync(join(root, "scripts"));
  const script = join(root, "scripts/window.mjs");
  copyFileSync(join(import.meta.dirname, "window.mjs"), script);
  execFileSync(process.execPath, [script, output], {cwd: root});
  assert.ok(readFileSync(join(output, "window.js"), "utf8").includes("panels"));
  assert.match(readFileSync(join(output, "index.html"), "utf8"), /<title>SWBPIPE<\/title>/);
});
