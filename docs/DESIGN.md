# Design System

This document records the design-token architecture, theme resolution rules, layout invariants and visual verification expectations for the SWBPIPE desktop window (`product/window/shell/`, `product/window/tables/` and `product/window/view3d/`). It complements `product/window/shell/src/design/TOKENS_SOURCE.md`, `product/window/shell/README.md` and `product/window/shell/src/styles.css`.

## Token Source of Truth (`TOKENS_SOURCE.md`)

SWBPIPE's visual tokens are generated deterministically from a pinned, byte-identical copy of the design system token file (`Design System V1.3`, token file version `1.2`, 99 colour tokens, dated 2026-09-18):

- **Source file:** `product/window/shell/src/design/tokens.json` (pinned SHA-256 `00c1afe97365973e6c05a2a5d938a25c46022a55c3cbc8d04ff3a9d2d68cf1e9`). Never edit by hand; update only by copying a later design-system version byte for byte and updating `TOKENS_SOURCE.md` and `tokens.test.mjs` (`RECORDED_SHA256`) in the same change.
- **Generator:** `product/window/shell/scripts/generate-tokens.mjs` (`npm run tokens` from `product/window/shell`).
- **Generated CSS:** `product/window/shell/src/generated/tokens.css`, providing `:root` scale/typography tokens and three theme blocks (`:root, :root[data-theme="light"]`, `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) }`, and `:root[data-theme="dark"]`). Never edit by hand.
- **Mechanical guards:** `product/window/shell/src/design/tokens.test.mjs` fails if `tokens.json` diverges from `RECORDED_SHA256` or if `src/generated/tokens.css` diverges from generator output; `product/window/shell/swbpipe-checks.json` declares `window-design-tokens` to check generated outputs in CI.

## Typography, Spacing & Layout Scales (`generated/tokens.css`, `styles.css`)

- **Typefaces:**
  - `--font-ui` / `--font-numeric`: Apple/system UI sans (`-apple-system, BlinkMacSystemFont, system-ui, "SF Pro Text", "Helvetica Neue", Helvetica, Arial, sans-serif`), with `font-variant-numeric: tabular-nums` enabled on `:root`.
  - `--font-mono`: `ui-monospace, "SF Mono", Menlo, Monaco, Consolas, monospace`.
- **Type scale:** caption `11px/14px`, chip `12px/16px`, body `13px/18px` (`--type-minimumRepeatedlyRead: 13px`), title `15px/20px`, heading `18px/24px`, figure `22px/28px` (`-0.2px` tracking).
- **Spacing & radii:** `0, 2, 4, 6, 8, 12, 16, 20, 24, 32, 40px` (`--space-0`..`--space-10`); radii `3px` control, `6px` card, `10px` sheet, `999px` pill.
- **Shell layout (`product/window/shell/src/styles.css`):**
  - `.app-shell` fills `100dvh` (`overflow: hidden`) with three grid rows: `var(--layout-toolbar)` (`48px`), `minmax(0, 1fr)`, and `var(--layout-statusBar)` (`24px`).
  - `.work` pairs `.surfaces` (3D viewport over layout table: `minmax(var(--layout-canvas-min), 1fr) minmax(180px, 34%)`, expanding the lower track when `.layout-editor` or `.layout-inspector` is active) beside `aside` (`width: var(--layout-inspector-both)`).
  - Keyboard focus rings use `:focus-visible { outline: var(--border-width-focusRing) solid var(--border-focus); outline-offset: var(--space-1); }`.

## Theme, Panel & Surface Invariants

1. **CSS custom-property boundary:** `product/window/tables/` (`@swbpipe/tables/layout.css`), `product/window/view3d/` (`@swbpipe/view3d/view.css`), and panel extensions under `product/window/shell/src/features/<name>/` (optional `panel.css` scoped to the panel) consume the shared CSS custom properties by name rather than importing the shell or hardcoding palette colours. Surface trials verify rendered colours respond when named CSS properties change.
2. **Bounded scroll containers:** `.app-shell` sets `height: 100dvh; overflow: hidden`, `.work, .surfaces, aside` set `min-height: 0; min-width: 0`, and `section, aside` set `min-height: 0; overflow: hidden`, delegating scrolling to `.panel-body`, `.panel-picker`, `.command-picker [role=menu]`, and bounded table regions so controls do not clip off-screen.
3. **Window size.** The configured macOS frame includes the title bar. Product steps require a 1280×800 page and allow 32 points for the bar. A [separate launch at the minimum frame](../product/checks/real-window/README.md#product-steps) measures the available page. It scrolls the Model entry panel as needed and checks that Set shear model, Pressure case and Set angle unit are fully visible, reachable and able to take focus.

## Visual Verification Before Merge

For changes affecting `product/window/shell/`, `product/window/tables/`, or `product/window/view3d/`:

1. Run `node node_modules/typescript/bin/tsc --build window/shell` and `npm test --workspace @swbpipe/shell` (covering `tokens.test.mjs`) from an installed `product/` workspace.
2. Run the real-window and shell checks from the project root:
   - `python3 -B -m product.checks.real-window.product_window` (exercises the real desktop window on macOS at `1280×800`)
   - `python3 -B -m unittest product.checks.shell_extensions product.window.shell.test.entry_actions`
3. Visually inspect rendered views in light and dark appearance to confirm contrast, zero clipped controls, tabular numeric alignment, and intact window chrome.
