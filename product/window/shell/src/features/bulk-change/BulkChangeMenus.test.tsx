// The model browser, engineering table and viewport share the IF-22 selection.
import {assert,it,trial,enter,click,screen,props} from "../geometry-tools/trial.js";
import {BulkChangePanel} from "./BulkChangePanel.js";

it("adds the selected pipe on request and preserves other explicitly selected targets",async () => {
  trial(BulkChangePanel,{...props(),selected:{kind:"pipe",id:"pipe:S"}});
  assert.match(screen.getByTestId("bulk-change-scope").textContent!,/^0 selected/);
  enter("Add target","pipe:H");
  await click("Add selected record");
  await click("Add selected record");
  assert.match(screen.getByTestId("bulk-change-scope").textContent!,/^2 selected/);
});
it("a missing selection cannot add a target",() => {
  trial(BulkChangePanel);
  assert.ok((screen.getByRole("button",{name:"Add selected record"}) as HTMLButtonElement).disabled);
});
