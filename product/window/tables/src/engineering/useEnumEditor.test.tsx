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

test("a whole bend SIF needs an explicit location and includes both ends",()=>{
  const entry=(place:object)=>row("intensification","pair",{place});
  const view=render(<FieldInput row={entry({offered:"whole_bend"})} field="place"/>);
  const field=()=>screen.getByLabelText("Place") as HTMLSelectElement;
  assert.equal(field().value,"");
  assert.equal(Array.from(field().options).find(o=>o.value==="whole_bend")?.text,"Whole bend including both ends");
  view.rerender(<FieldInput key="saved" row={entry({entered:{source,value:"whole_bend"}})} field="place"/>);
  assert.equal(field().value,"whole_bend");
});
