import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { chai, JestAsymmetricMatchers, JestChaiExpect, type ExpectStatic } from "@vitest/expect";
import { fn, restoreAllMocks, spyOn } from "@vitest/spy";
import { appliedPalette, applyColours } from "./viewportPalette.js";

chai.use(JestChaiExpect);
chai.use(JestAsymmetricMatchers);
export const expect = chai.expect as ExpectStatic;
export const vi = { fn, spyOn, restoreAllMocks };

// Why: The host's CSS and the design source are independent inputs to the palette check.
const sheet = readFileSync("../shell/src/generated/tokens.css","utf8");
const styles = (["light", "dark"] as const).map(theme => {
  const rules = sheet.split(':root[data-theme="' + theme + '"] {')[1].split("}")[0];
  const vars = new Map([...rules.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(m => [m[1], m[2]]));
  return { theme, getPropertyValue: (key: string) => vars.get(key) ?? "" };
});

// Why: A failure while installing colours belongs to the drawing test that needs them.
export function testWithPalette(name: string, exercise: () => void | Promise<void>) {
  return test(name, async () => {
    for (const style of styles) applyColours(style, style.theme);
    await exercise();
  });
}

if (import.meta.main) testWithPalette("a missing host colour cannot partially replace a working theme", () => {
  const before = appliedPalette();
  assert.throws(() => applyColours({ getPropertyValue: key => key === "--canvas-label" ? "" : "#fff" }, "light"),
    { message: "Missing viewport colour --canvas-label" });
  assert.deepEqual(appliedPalette(), before);
});
