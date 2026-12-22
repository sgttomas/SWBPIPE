import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {fireEvent,render,screen} from "@testing-library/react";
import {EngineeringTable} from "./EngineeringTable.js";
import {row,source} from "./trial.js";

test("an external selection reveals its exact key through both filters without sending another edit",()=>{
  const rows = [row("node","a"),row("valve","b",{name:{entered:{value:"East outlet",source}}})];
  const revealed: string[] = [];
  window.Element.prototype.scrollIntoView = function() {
    revealed.push(this.getAttribute("data-record-id")!);
  };
  const props = {rows,onSelect:()=>assert.fail("unexpected selection")};
  const view = render(<EngineeringTable {...props} selected={rows[0]}/>);
  fireEvent.change(screen.getByLabelText("Kind"),{target:{value:"node"}});
  fireEvent.change(screen.getByLabelText("Find records"),{target:{value:"a"}});
  assert.equal(document.querySelectorAll("[data-record-id]").length,1);
  view.rerender(<EngineeringTable {...props} selected={rows[1]}/>);
  assert.deepEqual(revealed,["a","b"]);
  assert.equal(screen.getByText("East outlet").closest("button")!.getAttribute("aria-pressed"),"true");
  fireEvent.change(screen.getByLabelText("Find records"),{target:{value:"EAST"}});
  assert.equal(document.querySelectorAll("[data-record-id]").length,1);
});
