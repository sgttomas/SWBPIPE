import { example, assert, client, render, screen, page, click } from "../results/test/window.js";
import { ResultExportPanel } from "./ResultExportPanel.js";

example("only the writer's layer shows the save action and the selection count includes every page", async () => {
  const reader=await client(undefined,false);
  const writer=await client();
  const panel=render(<ResultExportPanel session={reader.session} page={page({total:78})}/>);
  assert.ok(screen.getByText("All 78 matching rows in the displayed order"));
  assert.ok(screen.queryByRole("button") === null);
  panel.rerender(<ResultExportPanel session={writer.session} page={page()}/>);
  assert.ok(screen.getByText("1 matching row"));
  click("Save CSV");
  await screen.findByText("Saved 1 row to Results.csv");
  panel.rerender(<ResultExportPanel session={writer.session} page={page({selection:4})}/>);
  assert.ok(screen.queryByText("Saved 1 row to Results.csv") === null);
});
