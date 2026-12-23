import {assert,it,trial,enter,click,screen} from "../geometry-tools/trial.js";
import {BulkChangePanel} from "./BulkChangePanel.js";

it("a native refusal reports the reason without replacing the prior readings",async () => {
  const {state,calls} = trial(BulkChangePanel);
  enter("Add target","pipe:H");
  enter("Add target","pipe:S");
  enter("Change","section");
  enter("Shared section","other");
  state.refusal = "Section unavailable";
  await click("Apply bulk change");
  assert.equal(calls.length,1);
  assert.equal(calls[0].changes.length,2);
  assert.match(screen.getByRole("alert").textContent!,/Section unavailable/);
  assert.equal(screen.getByLabelText("pipe:H · Section").textContent,"S");
  state.revision++;
  await click("Apply bulk change");
  assert.equal(calls.length,1);
});
