import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import * as generator from "../../scripts/generate-tokens.mjs";

const RECORDED_SHA256 = "00c1afe97365973e6c05a2a5d938a25c46022a55c3cbc8d04ff3a9d2d68cf1e9";

const desktopRoot = path.resolve(import.meta.dirname, "../..");
const tokensJsonPath = path.join(desktopRoot, "src", "design", "tokens.json");
const tokensCssPath = path.join(desktopRoot, "src", "generated", "tokens.css");

describe("design tokens", () => {
  it("recreates missing output and reads a changed colour from the same package", t => {
    const root = mkdtempSync(path.join(tmpdir(), "shell-colour-"));
    t.after(() => rmSync(root, {recursive: true, force: true}));
    const script = path.join(root, "scripts/generate-tokens.mjs");
    const input = path.join(root, "src/design/tokens.json");
    mkdirSync(path.dirname(script));
    mkdirSync(path.dirname(input), {recursive: true});
    copyFileSync(path.join(desktopRoot, "scripts/generate-tokens.mjs"), script);
    copyFileSync(tokensJsonPath, input);
    const message = execFileSync(process.execPath, [script], {cwd: root, encoding: "utf8"});
    const expected = readFileSync(tokensCssPath);
    const lines = expected.toString().match(/\n/g).length;
    assert.equal(message, `generated src/generated/tokens.css from src/design/tokens.json | ${lines} lines\n`);
    assert.deepEqual(readFileSync(path.join(root, "src/generated/tokens.css")), expected);
    const source = JSON.parse(readFileSync(input, "utf8"));
    source.color["surface.base"].light = "#ff0012";
    writeFileSync(input, JSON.stringify(source));
    const output = path.join(root, "second", "generated");
    execFileSync(process.execPath, [script, output], {cwd: root});
    const changed = readFileSync(path.join(output, "tokens.css"));
    assert.notDeepEqual(changed, expected);
    assert.ok(changed.includes("--surface-base: #ff0012;"));
  });

  it("tokens.json is the recorded design-system file, byte for byte", () => {
    const digest = createHash("sha256").update(readFileSync(tokensJsonPath)).digest("hex");
    assert.equal(digest, RECORDED_SHA256);
  });

  it("TOKENS_SOURCE.md records the same hash", () => {
    const note = readFileSync(path.join(desktopRoot, "src", "design", "TOKENS_SOURCE.md"), "utf8");
    assert.ok(note.includes(RECORDED_SHA256));
  });

  it("tokens.css is exactly the generator's output", () => {
    const tokens = JSON.parse(readFileSync(tokensJsonPath, "utf8"));
    const checkedIn = readFileSync(tokensCssPath, "utf8");
    assert.equal(checkedIn, generator.cssFrom(tokens) + "\n");
    assert.equal(checkedIn, generator.generatedCss());
  });

  it("styles.css loads tokens.css before any rule, so its workspace variables always resolve", () => {
    const styles = readFileSync(path.join(desktopRoot, "src", "styles.css"), "utf8");
    const withoutComments = styles.replace(/\/\*[\s\S]*?\*\//g, "").trimStart();
    assert.equal(withoutComments.startsWith('@import "./generated/tokens.css";'), true);
  });

  it("the generator emits light, system-dark and explicit-dark blocks on :root", () => {
    const css = generator.generatedCss();
    assert.ok(css.includes(':root, :root[data-theme="light"] {'));
    assert.ok(css.includes('@media (prefers-color-scheme: dark) {\n  :root:not([data-theme="light"]) {'));
    assert.ok(css.includes('\n:root[data-theme="dark"] {'));
    assert.ok(css.includes("  --surface-base: #eef0f3;"));
    assert.ok(css.includes("  --surface-base: #1b1e22;"));
  });
});
