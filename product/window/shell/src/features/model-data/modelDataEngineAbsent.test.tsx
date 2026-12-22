import {test, assert, click, row, screen, offers, trial} from "../condition-sets/trial.js";
import lines from "./LinesSection.js";

test("a missing validator reports the failure and never claims a successful check", async () => {
  const {calls} = trial(lines,[row("node","n")],{offered:offers("check_document"),read:async name => {
    if (name === "read_model") return {revision:4,document:{records:[]}};
    throw Error("Document validator unavailable");
  }});
  await click("Check model records");
  assert.match(screen.getByRole("alert").textContent!,/validator unavailable/);
  assert.equal(screen.queryByText("No record findings."),null);
  assert.equal(calls.length,0);
});

test("native findings preserve the code, severity, message and location", async () => {
  trial(lines,[],{offered:offers("check_document"),read:async (name,args) => {
    if (name === "read_model") return {revision:4,document:{records:[]}};
    assert.deepEqual(args,{scope:"model",text:'{"records":[]}'});
    return {scope:"model",report:{diagnostics:[{severity:"warning",message:"Check dimension",path:"pipe",code:"TEST"}]}};
  }});
  await click("Check model records");
  assert.ok(screen.getByText("warning: TEST"));
  assert.ok(screen.getByText(/Check dimension \(at pipe\)/));
});
