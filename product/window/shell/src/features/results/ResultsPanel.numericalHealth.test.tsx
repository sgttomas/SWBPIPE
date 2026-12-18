import { example, assert, client, render, screen, ready, click, page, view, run, outcome } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { NativeResultsPanel } from "./NativeResultsPanel.js";

function checkState(text: string, style: string) {
  const status = screen.getByLabelText("Table status");
  assert.equal(status.textContent, text);
  assert.equal(status.closest(".result-state > span")?.className, style);
}

example("a page alone cannot establish whether a solve is current", async () => {
  const {session} = await client();
  const pending = {id: "solve-1", revision: 2, progress: ["queued"]};
  render(<NativeResultsPanel session={session} run={pending} revision={2} />);
  await ready();
  checkState("Earlier revision", "");
  assert.ok(screen.queryByText("Current revision") === null);
});

example("a failed read and an older or refused solve cannot be shown as current", async () => {
  let failed = true;
  const {props}=await client(() => {
    if (failed) throw Error("Solve no longer available");
    return page();
  });
  const panel=render(<ResultsPanel {...props}/>);
  const alert=await screen.findByRole("alert");
  assert.equal(alert.textContent,"Error: Solve no longer available");
  assert.ok(screen.queryByRole("table") === null);
  failed=false;
  click("Reset");
  await ready();
  checkState("Current revision", "active-state");
  panel.rerender(<ResultsPanel {...props} snapshot={{...props.snapshot,view:view(4)}}/>);
  checkState("Earlier revision", "");
  assert.ok(screen.queryByText("Current revision") === null);
  panel.rerender(<ResultsPanel {...props} snapshot={{...props.snapshot,runs:[run(outcome("solve-1",2),false)]}}/>);
  checkState("Earlier revision", "");
  assert.ok(screen.queryByText("Current revision") === null);
});
