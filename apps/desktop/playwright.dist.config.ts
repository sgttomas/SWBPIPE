import { defineConfig, devices } from "@playwright/test";

// TP-APP-R2-WASMPKG-001 production-dist e2e lane: runs against the BUILT
// `dist/` via `vite preview` (not the dev server), so it exercises the same
// static-asset layout the packaged app serves — the lane that would have
// caught the wasm-engine assets never reaching `dist`. The tauri:// asset
// protocol itself is not reachable from a browser; that last hop stays on
// the packaged manual pass (TP-MAC-141).
// The full run of main runs four of these specs as a job of its own
// (docs/CI_STRATEGY.md, "Nightly full run"); ui-foundation-dist is not run
// there while its tests are repaired.
// Two rules for running this lane on a shared development host:
// - Run it with CI=1. Without CI, Playwright reuses a server that already
//   answers its availability check at http://127.0.0.1:5175
//   (reuseExistingServer), so a run can silently test another worktree's
//   preview. With CI=1 such a server fails the run, and the preview's
//   --strictPort fails it when anything else holds the port.
// - Build the engines first through the host's maintained cargo wrapper.
//   `npm run build:wasm` (and so `test:e2e:dist`) runs cargo itself when an
//   engine's sources differ from its stamp, outside that wrapper.
// Browser: Playwright's pinned Chromium, the build matching the installed
// @playwright/test (`npx playwright install chromium`). An explicit
// PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH overrides it, and a missing override
// fails the launch rather than switching browsers. There is no fallback to an
// installed Google Chrome: its version drifts with the machine, and wheel and
// scroll behaviour the specs measure differs between builds.
const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined;

// Worker cap: identical rationale to playwright.config.ts — run e2e workers
// serially under the DEC-025 sweep's machine load so slow Chromium teardown
// does not trip Playwright's 300s worker-stop grace ("worker process did not
// exit within 300000ms after stop, force-killed it"). The sweep sets
// PLAYWRIGHT_WORKERS=1; standalone local runs keep Playwright's smart default.
// CI runs serial too. An explicit PLAYWRIGHT_WORKERS value wins.
const parsedWorkers = Number(process.env.PLAYWRIGHT_WORKERS);
const workers =
  Number.isInteger(parsedWorkers) && parsedWorkers > 0
    ? parsedWorkers
    : process.env.CI
      ? 1
      : undefined;

export default defineConfig({
  testDir: "./e2e",
  workers,
  // Only the production-dist specs; the dev-server lane (playwright.config.ts)
  // ignores this same pattern, so each spec runs in exactly one lane.
  testMatch: ["**/*-dist.spec.ts"],
  timeout: 60_000,
  expect: {
    timeout: 10_000
  },
  reporter: [["list"]],
  use: {
    baseURL: "http://127.0.0.1:5175",
    trace: "retain-on-failure",
    launchOptions: executablePath ? { executablePath } : undefined
  },
  webServer: {
    // `vite preview` serves the prebuilt dist verbatim; the `test:e2e:dist`
    // script builds wasm + dist first, so the preview never falls back to a
    // stale bundle silently — the vite.config.ts guard fails the build.
    command: "npm run preview -- --host 127.0.0.1 --port 5175 --strictPort",
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
    url: "http://127.0.0.1:5175"
  },
  projects: [
    {
      name: "chromium-desktop-dist",
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 1280, height: 900 }
      }
    }
  ]
});
