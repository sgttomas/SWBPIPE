import { example, assert, client, render, screen, ready, fireEvent, waitFor, page, row, click, act } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { renderToStaticMarkup } from "react-dom/server";

example("the opening markup explicitly selects all families before a page arrives", async () => {
  const {props} = await client();
  const html = renderToStaticMarkup(<ResultsPanel {...props}/>);
  const doc = new window.DOMParser().parseFromString(html, "text/html");
  const chosen = doc.querySelector('select[aria-label="Result family"] option[selected]');
  assert.equal(chosen?.getAttribute("value"), "all");
  assert.equal(chosen?.textContent, "All results");
});

example("a late reply has no effect on the current search, page or export", async () => {
  const pending: {resolve: (page: unknown) => void; reject: (error: unknown) => void}[] = [];
  const {props,calls} = await client(() => new Promise((resolve,reject) => pending.push({resolve,reject})));
  const window = render(<ResultsPanel {...props}/>);
  const search = screen.getByLabelText("Search results") as HTMLInputElement;
  assert.equal(search.value,"");
  assert.ok(search.closest('[aria-busy="true"]'));
  for (const text of ["W", "W Δ"]) fireEvent.change(search, {target: {value:text}});
  await waitFor(() => assert.equal(pending.length,3));
  assert.equal(calls[2].args.query.filter.text,"W Δ");
  assert.equal(search.value,"W Δ");
  await act(async () => pending[2].resolve(page({rows:[row(21)]})));
  await ready();
  assert.equal(search.value,"W Δ");
  assert.ok(search.closest('[aria-busy="false"]'));
  await act(async () => {
    pending[0].resolve(page({rows:[row(0)]}));
    pending[1].reject(Error("Obsolete failure"));
  });
  assert.ok(screen.queryByText("N-0") === null);
  assert.ok(screen.getAllByText("N-21").length >= 1);
  assert.ok(screen.queryByRole("alert") === null);
  click("Next");
  assert.equal(pending.length, 3);
  fireEvent.change(search, {target:{value:"no match"}});
  assert.ok(screen.queryByRole("table") === null);
  assert.ok(screen.queryByRole("button",{name:"Save CSV"}) === null);
  await act(async () => pending[3].resolve(page({rows:[],total:0})));
  assert.ok(screen.getByText("No matching rows"));
  assert.ok(screen.queryByText("This quantity") === null);
  fireEvent.change(search, {target:{value:"another"}});
  window.unmount();
  await act(async () => pending[4].resolve(page()));
});
