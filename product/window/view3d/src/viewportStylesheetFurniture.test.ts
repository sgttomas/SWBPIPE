import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import {expect} from "./renderer.test.js";

const STYLES = readFileSync(path.join(process.cwd(), "view.css"), "utf8");

const COLOUR_LITERAL = /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/;

/**
 * Every declaration block whose selector list is exactly `selector`, at any nesting depth.
 * Comments are dropped first; a block is the text between a `{` and the next `}`, and its
 * selector is what stands between the previous brace or semicolon-free boundary and that `{`.
 */
function blocksFor(selector: string): string[] {
  const text = STYLES.replace(/\/\*[\s\S]*?\*\//g, "");
  const blocks: string[] = [];
  for (const match of text.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
    if (match[1].trim() === selector) blocks.push(match[2]);
  }
  return blocks;
}

function declarations(block: string): Map<string, string> {
  const map = new Map<string, string>();
  for (const part of block.split(";")) {
    const at = part.indexOf(":");
    if (at > 0) map.set(part.slice(0, at).trim(), part.slice(at + 1).trim());
  }
  return map;
}

describe("canvas furniture drawn by the stylesheet", () => {
  // The furniture's colours are tokens; a shadow is not a furniture colour and is left alone.
  for (const selector of [".drawing", ".figure-note"]) it(
    `${selector} states no colour literal for its ink, ground or border`,
    () => {
      const blocks = blocksFor(selector);
      expect(blocks.length).toBeGreaterThan(0);
      for (const block of blocks) {
        for (const [property, value] of declarations(block)) {
          if (!/^(color|background|background-color|border|border-[a-z-]*)$/.test(property)) continue;
          expect(`${selector} { ${property}: ${value} }`).not.toMatch(COLOUR_LITERAL);
        }
      }
    }
  );

  it("draws the furniture in the requested tokens", () => {
    const all = (selector: string) => declarations(blocksFor(selector).join(";"));
    expect(all(".drawing").get("background")).toBe("var(--ui-canvas)");
    expect(all(".drawing").get("border-color")).toBe("var(--border-hairline)");
    expect(all(".figure-note").get("color")).toBe("var(--text-secondary)");
    expect(all(".figure-note").get("background")).toBe("var(--ui-canvas)");
  });

  it("keeps each mirror of the viewport's colours equal to its token, stated once", () => {
    const canvas = [...STYLES.matchAll(/--ui-canvas\s*:\s*([^;]+);/g)].map((match) => match[1].trim());
    const selection = [...STYLES.matchAll(/--ui-viewport-selection-geometry\s*:\s*([^;]+);/g)].map((match) => match[1].trim());
    expect(canvas).toEqual(["var(--canvas-bg)"]);
    expect(selection).toEqual(["var(--canvas-selection)"]);
  });
});
