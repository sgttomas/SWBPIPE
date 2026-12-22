import {assert,cell,row,test} from "./trial.js";
import {copyTestValues,testValueChanges} from "./LoadReferenceStateInputs.js";
import {ELEMENT_STATE_UNEDITED,fillFromTemplate} from "./bulkFill.js";

test("a case copy carries no analysis-basis override or provenance from the source record",()=>{
  const records=[row("test_values","trial",{case:cell("A"),element:cell("pipe"),analysis_basis_override:cell("old"),
    notes:cell("private to this input"),temperature:cell({value:23,unit:"C"})})];
  assert.deepEqual(copyTestValues(records,"A"),[{element:"pipe",temperature:{value:"23",unit:"C"}}]);
  assert.throws(()=>testValueChanges(records,"B",[{id:"b",element:"pipe",analysis_basis_override:"old"}]),/Unknown/);
});

test("a fill leaves existing overrides alone and omits references specific to the template row",()=>{
  const template={element:"P",pressure:{value:"2",unit:"MPa"},analysis_basis_override:{reason:"only P"}};
  const existing={element:"Q",analysis_basis_override:{reason:"only Q"}};
  const {rows}=fillFromTemplate([template,existing],template,"element",["Q","R"],ELEMENT_STATE_UNEDITED);
  assert.equal(rows[1],existing);
  assert.deepEqual(rows[2],{element:"R",pressure:{value:"2",unit:"MPa"}});
});
