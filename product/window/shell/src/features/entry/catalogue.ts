import {readFileSync,readdirSync} from "node:fs";
import type {Description} from "../../session.js";

// Why: The isolated window test workspace contains the generated client, not the Rust declarations.
const folder = new URL("../../../../../../app/generated/client/",import.meta.url);
export const catalogue = new Map<string,Description>();
for (const file of readdirSync(folder)) {
  if (!file.endsWith(".d.ts")) continue;
  const declaration = readFileSync(new URL(file,folder),"utf8");
  const record = /^\s*readonly (".+": \{.*\});$/m.exec(declaration);
  if (!record) throw Error("Missing window capability in "+file);
  const [[name,description]] = Object.entries<Description>(JSON.parse("{"+record[1]+"}"));
  if (name+".d.ts" !== file || catalogue.has(name)) throw Error("Unexpected window capability "+name);
  catalogue.set(name,description);
}
