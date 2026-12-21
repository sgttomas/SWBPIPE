import {test,enter,open,press} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import { screen } from "@testing-library/react";
import { testHost } from "./fixture.test.js";
import { WITHHELD_REASONS } from "./elementAxes.js";

test("local axes are opt-in and a missing orientation shows a reason instead of an inferred direction",async()=>{
  const {host,calls}=testHost();
  await open(host);
  press("More view controls");
  const selector=screen.getByLabelText("Element axes") as HTMLSelectElement;
  assert.equal(selector.value,"");
  enter("Element axes","local");
  const reason="ab · "+WITHHELD_REASONS.noYReference;
  assert.ok(screen.getByText(reason));
  enter("Element axes","global");
  assert.ok(screen.queryByText(reason)===null);
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});
