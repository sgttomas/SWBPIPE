import assert from "node:assert/strict";
import {mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import test from "node:test";
import {startCapture} from "./capture.mjs";

test("the runner survives window loss while sending the canvas, and can abort without a crop", async t => {
  const directory = await mkdtemp(join(tmpdir(), "window-stand-in-"));
  t.after(() => rm(directory, {recursive: true, force: true}));
  await writeFile(join(directory, "capture-window"), `#!/bin/sh
if [ "$1" = 1 ]; then
  exec 0<&-
  echo ready
  sleep 0.2
  echo "Window lost" >&2
  exit 1
fi
echo ready
read -r line
printf '%s' "$line" > "$2/../aborted"
`, {mode: 0o700});
  const lost = await startCapture(1, directory);
  await assert.rejects(lost({startMs: 10, endMs: 20}), /Window lost/);
  const abort = await startCapture(2, directory);
  await abort(null);
  assert.equal(await readFile(join(directory, "aborted"), "utf8"), "null");
});
