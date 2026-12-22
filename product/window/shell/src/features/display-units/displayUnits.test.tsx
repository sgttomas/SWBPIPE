import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach,describe,it,mock} from "node:test";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { DisplayUnitsProvider, DisplayUnitSelector, QuantityReadout, type DisplayQuantityRequest, type DisplayQuantityResult } from "./index.js";

afterEach(cleanup);
const length = { value: 1, unit: "m", dimension_id: "length" };
describe("display units presentation", () => {
  it("dispatches the accepted US area alias for volume per length and displays the Rust result", async () => {
    const quantity = Object.freeze({ value: 0.001, unit: "m^3/m", dimension_id: "volume_per_length" });
    const converter = mock.fn(async (items: DisplayQuantityRequest[]): Promise<DisplayQuantityResult[]> => items.map(item => ({ id: item.id, status: "converted", value: 1.5500031000062, unit: item.to_unit })));
    render(<DisplayUnitsProvider initialPreference="US" converter={converter}><QuantityReadout quantity={quantity} /></DisplayUnitsProvider>);
    await screen.findByText("1.5500031000062 in^2");
    assert.equal(converter.mock.callCount(),1);
    assert.deepEqual(converter.mock.calls[0].arguments[0],[{id:"display-1", value: 0.001, from_unit: "m^3/m", to_unit: "in^2", dimension_id: "volume_per_length"}]);
    assert.equal(screen.queryByText(/Entered value shown/),null);
    assert.deepEqual(quantity,{ value: 0.001, unit: "m^3/m", dimension_id: "volume_per_length" });
  });
  it("batches explicit temperature kinds and preserves all source state", async () => {
    const state = Object.freeze({ model: Object.freeze({ quantity: Object.freeze(length) }), hash: "original-hash", draft: "1.000 m" });
    const before = JSON.stringify(state);
    const converter = mock.fn(async (items: DisplayQuantityRequest[]): Promise<DisplayQuantityResult[]> => items.map(item => ({ id: item.id, status: "converted", value: item.dimension_id === "temperature" ? 32 : 18, unit: item.to_unit })));
    render(<DisplayUnitsProvider initialPreference="US" converter={converter}><DisplayUnitSelector />
      <QuantityReadout quantity={{value: 0, unit: "degC", dimension_id: "temperature"}} />
      <QuantityReadout quantity={{value: 10, unit: "degC", dimension_id: "temperature_interval"}} />
      <QuantityReadout quantity={state.model.quantity} />
    </DisplayUnitsProvider>);
    await screen.findByText("32 degF");
    assert.equal(converter.mock.callCount(),1);
    const kinds = (index:number) => converter.mock.calls[index].arguments[0].map(item => [item.dimension_id,item.to_unit]);
    assert.deepEqual(kinds(0),[["temperature","degF"],["temperature_interval","degF"],["length","in"]]);
    fireEvent.change(screen.getByLabelText("Display units"), {target: {value: "SI"}});
    await screen.findByText("32 K");
    assert.deepEqual(kinds(1),[["temperature","K"],["temperature_interval","K"],["length","m"]]);
    assert.equal(JSON.stringify(state),before);
  });
  it("rejects late preference and late source responses", async () => {
    const pending: {items: DisplayQuantityRequest[]; resolve: (items: DisplayQuantityResult[]) => void}[] = [];
    const converter = mock.fn((items: DisplayQuantityRequest[]) => new Promise<DisplayQuantityResult[]>(resolve => pending.push({items, resolve})));
    const view = (value: number) => <DisplayUnitsProvider initialPreference="US" converter={converter}><DisplayUnitSelector /><QuantityReadout quantity={{...length, value}} /></DisplayUnitsProvider>;
    const result = render(view(1));
    await waitFor(() => assert.equal(pending.length,1));
    fireEvent.change(screen.getByLabelText("Display units"), {target: {value: "SI"}});
    await waitFor(() => assert.equal(pending.length,2));
    result.rerender(view(2));
    await waitFor(() => assert.equal(pending.length,3));
    await act(async () => {
      for (const [index, request] of pending.entries()) request.resolve([{id: request.items[0].id, status:"converted", value:index === 2 ? 2 : 999, unit:request.items[0].to_unit}]);
    });
    assert.ok(screen.getByText("2 m"));
    assert.equal(screen.queryByText(/999/),null);
  });
  it("shows entered quantities and accessible failure notices without inventing dimensions", async () => {
    const converter = mock.fn(async (): Promise<DisplayQuantityResult[]> => {throw new Error("offline");});
    render(<DisplayUnitsProvider initialPreference="US" converter={converter}>
      <QuantityReadout quantity={length} />
      <QuantityReadout quantity={{value:12, unit:"mystery", dimension_id:"TBD"}} />
      <QuantityReadout quantity={{value:"TBD", unit:"m", dimension_id:"length"}} />
    </DisplayUnitsProvider>);
    await screen.findByText(/service unavailable/);
    assert.equal(screen.getByText(/no US catalog target for TBD/).getAttribute("role"),"status");
    assert.equal(screen.getByText(/not a finite numeric value/).getAttribute("role"),"status");
    assert.equal(converter.mock.callCount(),1);
  });
  it("does not dispatch conversions in entered mode and uses a safe default without a provider", () => {
    const converter = mock.fn(async ():Promise<DisplayQuantityResult[]>=>[]);
    render(<><DisplayUnitsProvider converter={converter}><QuantityReadout quantity={length} /></DisplayUnitsProvider><QuantityReadout quantity={{...length, value:2}} /></>);
    assert.ok(screen.getByText("1 m"));
    assert.ok(screen.getByText("2 m"));
    assert.equal(converter.mock.callCount(),0);
  });
  it("deduplicates identical readouts and rejects mismatched converter units", async () => {
    const converter = mock.fn(async (items: DisplayQuantityRequest[]): Promise<DisplayQuantityResult[]> => items.map(item => ({ id:item.id, status:"converted", value:123, unit:"psi" })));
    render(<DisplayUnitsProvider initialPreference="US" converter={converter}><QuantityReadout quantity={length} /><QuantityReadout quantity={length} /></DisplayUnitsProvider>);
    await waitFor(() => assert.equal(screen.getAllByText(/invalid conversion response/).length,2));
    assert.equal(converter.mock.calls[0].arguments[0].length,1);
    assert.equal(screen.queryByText(/123/),null);
  });

  it("treats duplicate IDs and incomplete responses as unavailable",async()=>{
    const converter = async ([item]:DisplayQuantityRequest[]):Promise<DisplayQuantityResult[]> =>
      [0,1].map(()=>({id:item.id,status:"converted",value:123,unit:"in"}));
    render(<DisplayUnitsProvider initialPreference="US" converter={converter}>
      <QuantityReadout quantity={length}/><QuantityReadout quantity={{...length,value:2}}/>
    </DisplayUnitsProvider>);
    await waitFor(()=>assert.equal(screen.getAllByText(/incomplete response/).length,2));
    assert.equal(screen.queryByText(/123/),null);
  });
});
