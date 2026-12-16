import { example, assert, client, render, screen, page, receipt, act, click } from "../results/test/window.js";
import { CsvExportControl } from "./CsvExportControl.js";

example("a second click during dispatch cannot open another native picker", async () => {
  let first = true;
  const { session, calls } = await client(() => {
    if (first) {
      first = false;
      button.click();
    }
    return receipt;
  });
  render(<CsvExportControl session={session} page={page()} />);
  const button = screen.getByRole("button", { name: "Save CSV" });
  click("Save CSV");
  await screen.findByText("Saved 1 row to Results.csv");
  assert.equal(calls.length, 1);
});

example("the native picker can be cancelled, then reopened, with one save outstanding", async () => {
  let resolve!: (reply: unknown) => void;
  let reject!: (reason: Error) => void;
  const {session,calls}=await client(()=>new Promise((ok,fail)=>{resolve=ok; reject=fail;}));
  render(<CsvExportControl session={session} page={page()}/>);
  const button=screen.getByRole("button",{name:"Save CSV"});
  assert.ok(screen.queryByRole("alert") === null);
  assert.ok(screen.queryByLabelText("CSV save") === null);
  assert.equal(button.textContent, "Save CSV");
  assert.equal(button.hasAttribute("disabled"),false);
  assert.equal(button.closest("[aria-busy]")?.getAttribute("aria-busy"),"false");
  click("Save CSV");
  assert.ok(button.hasAttribute("disabled"));
  assert.ok(screen.getByText("Saving…"));
  assert.equal(button.closest("[aria-busy]")?.getAttribute("aria-busy"),"true");
  click("Save CSV");
  assert.equal(calls.length,1);
  await act(async()=>resolve(null));
  assert.equal(screen.getByLabelText("CSV save").textContent,"Save cancelled");
  click("Save CSV");
  assert.ok(screen.queryByText("Save cancelled") === null);
  assert.ok(screen.queryByLabelText("CSV save") === null);
  await act(async()=>reject(Error("Write refused")));
  assert.equal(screen.getByRole("alert").textContent,"Error: Write refused");
  assert.equal(button.hasAttribute("disabled"),false);
  click("Save CSV");
  assert.ok(screen.queryByRole("alert") === null);
  assert.ok(screen.queryByLabelText("CSV save") === null);
  await act(async()=>resolve(receipt));
  assert.equal(screen.getByLabelText("CSV save").textContent,"Saved 1 row to Results.csv");
  assert.equal(calls.length,3);
});
