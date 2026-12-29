import {assert, click, enter, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import bulk from "./BulkChangePanel.js";
import {BULK_CHANGE_LABELS} from "./bulkChange.js";

function choose(label:string, text:string) {
  const field = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  const matches = [...field.options].filter(option => option.label === text);
  assert.equal(matches.length,1,label+" · "+text);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

for (const [kind,change,label,prompt] of [
  ["section","section","Shared section","Choose a section"],
  ["material","material","Material","Choose a material"],
  ["condition","condition-set","Condition set","Choose a condition set"],
] as const) {
  test(label+" assigns exact IDs even beside the prompt and literal escape text",async () => {
    const spaces = '"a\\u0020\\u00201"';
    const invisible = '"\\ufeff"';
    const pairs = [
      ["a 1","a 1"],[spaces,"a  1"],[JSON.stringify(spaces),spaces],
      ['"a\\r1"',"a\r1"],[invisible,"\ufeff"],[JSON.stringify(invisible),invisible],
      [JSON.stringify(prompt),prompt],[JSON.stringify(JSON.stringify(prompt)).replaceAll(" ","\\u0020"),JSON.stringify(prompt)],
    ];
    const {calls} = trial(bulk,[
      row("pipe","target"),row("pipe","neighbor"),...pairs.map(([,id]) => row(kind,id)),
    ],{offered:catalogue});
    choose("Add target","target");
    choose("Change",BULK_CHANGE_LABELS[change]);
    choose(label,prompt);
    await click("Apply bulk change");
    assert.equal(calls.length,0);
    for (const [index,[text,id]] of pairs.entries()) {
      choose(label,text);
      if (kind === "condition") {
        enter("Assignment ID for target","assignment");
        enter("Contents name","Water");
      }
      await click("Apply bulk change");
      assert.equal(calls.length,index+1);
      const call = calls[index];
      assert.deepEqual(call.expected,{model:4});
      assert.deepEqual(call.changes.map(c => c.arguments),[
        kind === "section" ? {target:"target",section:id} :
        kind === "material" ? {target:"target",record:"pipe",values:{material:id}} :
        {target:"assignment",position:2+pairs.length,values:{element:"target",condition:id,contents_name:"Water"}},
      ]);
    }
  });
}
