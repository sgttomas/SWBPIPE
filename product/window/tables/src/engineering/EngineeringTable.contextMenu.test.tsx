import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {fireEvent,render,screen} from "@testing-library/react";
import {EngineeringTable} from "./EngineeringTable.js";
import {row} from "./trial.js";

test("pointer selection sends the row key alone, even for identical labels",()=>{
  const calls: unknown[] = [];
  const rows = [row("bend","a:b"),row("valve","a:b")];
  render(<EngineeringTable rows={rows} selected={rows[1]} onSelect={key=>calls.push(key)}/>);
  assert.equal(screen.getByRole("button",{pressed:true,name:/a:b/}).dataset.recordKind,"valve");
  fireEvent.click(screen.getAllByText("a:b")[0]);
  assert.deepEqual(calls,[{kind:"bend",id:"a:b"}]);
});
