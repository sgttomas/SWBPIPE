import { test } from "node:test";
import assert from "node:assert/strict";
import { diagnosticList } from "./diagnosticList.js";

test("show the native reasons separately, including their paths",()=>{
  assert.deepEqual(diagnosticList(new Error("First reason\n \n records[2].x missing ")),["First reason","records[2].x missing"]);
  assert.deepEqual(diagnosticList("  Unreadable"),["Unreadable"]);
  assert.deepEqual(diagnosticList(" \n "),["The file operation could not be completed."]);
});
