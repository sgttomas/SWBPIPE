import assert from "node:assert/strict";
import { test } from "node:test";
import { viewportRoleHex } from "./viewportPalette.js";

test("opening without the host palette cannot silently substitute a colour",()=>{
  for(const theme of ["light","dark"] as const) {
    assert.throws(()=>viewportRoleHex(theme,"pipe"),{message:"The view has no colours for "+theme});
  }
});
