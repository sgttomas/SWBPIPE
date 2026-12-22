import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {fireEvent,render,screen} from "@testing-library/react";
import {EngineeringTable} from "./EngineeringTable.js";
import {row} from "./trial.js";

test("keyboard navigation follows visible records across group headings and leaves Tab alone",()=>{
  const rows = [row("node","n2"),row("bend","b"),row("node","n1")];
  const keys: unknown[] = [];
  render(<EngineeringTable rows={rows} onSelect={key=>keys.push(key)}/>);
  const buttons = screen.getAllByRole("button");
  buttons[0].focus();
  for (const key of ["ArrowDown","End","ArrowUp","Home","Tab"]) fireEvent.keyDown(document.activeElement!,{key});
  assert.deepEqual(keys,["n1","n2","n1","b"].map(id=>({id,kind:id==="b"?"bend":"node"})));
  assert.equal(document.activeElement,buttons[0]);
  assert.deepEqual(buttons.map(button=>button.tabIndex),[0,-1,-1]);
});
