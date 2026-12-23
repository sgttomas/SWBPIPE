import {assert,it,trial,enter,click,input,screen,props} from "./trial.js";

function fill(parts:string) {
  enter("Geometry tool","equal parts");
  enter("Pipe to split","pipe:S");
  enter("Number of equal parts",parts);
  enter("New node ID pattern","node:S{k}");
  enter("New node label pattern","S{k}");
  enter("New pipe ID pattern","pipe:S{k}");
  enter("New pipe label pattern","S-{k}");
  enter("First number","10");
  enter("Number step","10");
  enter("Source note for new labels","invented split");
}

it("previews the exact coordinates and applies the whole plan on one act",async () => {
  const {calls} = trial();
  fill("3");
  const table = await screen.findByTestId("split-parts-nodes");
  assert.match(table.textContent!,/4\.8999999999999995/);
  assert.equal(calls.length,0);
  await click("Split into equal parts");
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.equal(calls[0].changes.filter(change => change.operation === "split_pipe_run").length,2);
  assert.match(calls[0].args,/4\.8999999999999995/);
});
it("states a refusal and applies nothing",async () => {
  const {calls} = trial();
  fill("2.0000000000000000001");
  await screen.findByText(/Number of parts must be a whole number/);
  await click("Split into equal parts");
  assert.equal(calls.length,0);
});
it("takes the selected pipe only on request",async () => {
  trial(undefined,{...props(),selected:{kind:"pipe",id:"pipe:H"}});
  enter("Geometry tool","equal parts");
  assert.equal(input("Pipe to split").value,"");
  assert.equal(input("First number").value,"");
  await click("Use selected pipe");
  assert.equal(input("Pipe to split").value,"pipe:H");
});
it("cannot apply a plan when the native revision changed",async () => {
  const {calls,state} = trial();
  fill("4");
  await screen.findByTestId("split-parts-nodes");
  state.revision++;
  await click("Split into equal parts");
  assert.equal(calls.length,0);
});
