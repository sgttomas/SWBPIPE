import { build } from "esbuild";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const shell = resolve(import.meta.dirname, "..");

export function additions(directory) {
  const folders = readdirSync(directory, { withFileTypes: true });
  const entries = [];
  const identities = new Set();
  for (const folder of folders.filter(item => item.isDirectory()).map(item => item.name).sort()) {
    const description = join(directory, folder, "panel.json");
    if (!existsSync(description)) continue;
    const bytes = readFileSync(description);
    const { entry, id } = JSON.parse(new TextDecoder(undefined, {fatal: true}).decode(bytes));
    if (!/^[a-zA-Z0-9_-]+$/.test(folder) || typeof entry !== "string" || !/^[a-zA-Z0-9_-]+\.tsx$/.test(entry)) {
      throw Error("Invalid panel entry in " + description);
    }
    if (typeof id !== "string" || !id.trim()) throw Error("Invalid panel identity in " + description);
    if (identities.has(id)) throw Error("Duplicate panel " + id);
    identities.add(id);
    entries.push("./src/features/" + folder + "/" + entry);
  }
  return entries;
}

export function entrySource(list, styles = []) {
  return [
    'import { invoke } from "@tauri-apps/api/core";',
    'import { listen } from "@tauri-apps/api/event";',
    'import { start } from "./src/start.tsx";',
    'import "./src/styles.css";',
    ...styles.map(file => "import " + JSON.stringify(file) + ";"),
    ...list.map((entry, i) => "import Panel" + i + " from " + JSON.stringify(entry) + ";"),
    'start(document.getElementById("root"), [' + list.map((_, i) => "Panel" + i).join(",") + "], invoke, listen);",
  ].join("\n");
}

export async function assemble(output, root = shell) {
  const list = additions(join(root, "src/features"));
  const styles = list.map(entry => dirname(entry) + "/panel.css").filter(file => existsSync(join(root, file)));
  mkdirSync(output, {recursive: true});
  await build({
    stdin: { contents: entrySource(list, styles), resolveDir: root },
    bundle: true, minify: true, target: "safari18", format: "esm",
    outfile: join(output, "window.js"), legalComments: "eof",
  });
  writeFileSync(join(output, "index.html"), `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>SWBPIPE</title>
  <link rel="stylesheet" href="./window.css">
  <script type="module" src="./window.js"></script>
</head>
<body><div id="root"></div></body>
</html>
`);
}

if (import.meta.main) await assemble(resolve(process.argv[2]));
