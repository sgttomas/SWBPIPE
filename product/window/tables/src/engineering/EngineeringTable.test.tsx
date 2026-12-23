import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {fireEvent,render,screen} from "@testing-library/react";
import {EngineeringTable} from "./EngineeringTable.js";
import {row} from "./trial.js";

test("a record appears only in its own group, loads can be seen together or by kind",()=>{
  const kinds = ["bend","valve","support","material","section","line","imposed_motion","point_load",
    "pressure_load","seismic_load","temperature_load","weight_load","wind_load","occasional_load","distributed_load"];
  const records = kinds.flatMap(kind => [row(kind,kind+"10"),row(kind,kind+"2")]);
  render(<EngineeringTable rows={records} onSelect={()=>{}}/>);
  const seen = () => [...document.querySelectorAll<HTMLElement>("[data-record-id]")].map(node=>node.dataset.recordId);
  assert.deepEqual(seen().sort(),records.map(record=>record.id).sort());
  for (const kind of kinds) {
    fireEvent.change(screen.getByLabelText("Kind"),{target:{value:kind}});
    assert.deepEqual(seen(),[kind+"2",kind+"10"]);
  }
  fireEvent.change(screen.getByLabelText("Kind"),{target:{value:"loads"}});
  assert.deepEqual(seen().sort(),records.slice(12).map(record=>record.id).sort());
});

test("each unconfirmed value shows its own origin on the record before selection",()=>{
  const proposed = {author:"assistant",pending:true,origin:{kind:"proposed",proposal:"P"}};
  const library = {...proposed,origin:{kind:"library",file:"catalogue"}};
  const records = [row("bend","pending",{
    radius:{entered:{value:{value:120,unit:"mm"},source:library}},
    angle:{entered:{value:{value:45,unit:"deg"},source:proposed}},
  })];
  const mounted = render(<EngineeringTable rows={records} onSelect={()=>{}}/>);
  const button = mounted.container.querySelector("[data-record-id]")!;
  assert.match(button.textContent!,/Pending · Radius 120 mmLibrary/);
  assert.match(button.textContent!,/Pending · Angle 45 degProposed/);
  mounted.unmount();
});
