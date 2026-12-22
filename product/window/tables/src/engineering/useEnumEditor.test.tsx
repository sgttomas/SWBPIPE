import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {render,screen} from "@testing-library/react";
import {FieldInput} from "./useEnumEditor.js";
import {row,source} from "./trial.js";

test("choices reflect an explicit answer and never preselect an offered value",()=>{
  const view = render(<FieldInput row={row("case","a",{hydrostatic:{offered:true}})} field="hydrostatic"/>);
  assert.equal((screen.getByLabelText("Hydrostatic") as HTMLSelectElement).value,"");
  view.rerender(<FieldInput key="signed" row={row("case","a",{hydrostatic:{entered:{source,value:false}}})} field="hydrostatic"/>);
  assert.equal((screen.getByLabelText("Hydrostatic") as HTMLSelectElement).value,"false");
});
