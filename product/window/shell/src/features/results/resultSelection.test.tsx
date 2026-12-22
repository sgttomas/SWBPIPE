import { act, assert, client, example, fireEvent, identity, page, ready, render, row, screen, within } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { service } from "../../test/session.js";
import type { Location } from "../workspace/modelSelection.js";

example("the last chosen number owns the drawing, and totals release its location", async () => {
  const detail = row(7);
  const aggregate = {...row(8), cells: [...row(8).cells]};
  aggregate.cells[1] = "case-total";
  aggregate.cells[9] = "combined";
  const pending: ((array: unknown) => void)[] = [];
  const {props} = await client(() => page({rows: [detail, aggregate], total: 2}));
  const session = {...props.session,
    offered: new Map([...props.session.offered, ["read_view_array",service("Read the selected result")]]),
    send: (name: string, text: string) => name === "read_view_array"
      ? new Promise(resolve => pending.push(resolve)) : props.session.send(name,text),
  };
  const selected: (Location | undefined)[] = [];
  render(<ResultsPanel {...props} session={session} onLocateResult={target => selected.push(target)}/>);
  const [, first, total] = within(await ready()).getAllByRole("row");
  const array = {identity,current:true,place:"node",quantity:"Nodal displacement Y",entries:[{
    ordinal:7, row:{id:"row-7",entity_ref:"N-7",kind:detail.cells[9],basis_ref:{ref_type:"load_case",ref_id:"A"}},
  }]};
  fireEvent.click(first);
  await act(async () => pending.shift()!(array));
  assert.deepEqual(selected[0]?.key,{kind:"node",id:"N-7"});
  assert.equal(selected[0]?.reading?.value,"-2.37505 mm");
  fireEvent.click(first);
  fireEvent.keyDown(total,{key:"Enter"});
  const [late, latest] = pending.splice(0);
  await act(async () => latest({...array,place:"case",entries:[]}));
  assert.ok(screen.getByText("This reading has no location on the drawing."));
  await act(async () => late(array));
  assert.equal(selected.length,2);
  assert.equal(selected[1],undefined);
});
