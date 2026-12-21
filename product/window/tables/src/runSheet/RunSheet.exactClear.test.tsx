import {example,model,node,pipe,trial,assert,fill,press,ready,render,read,cell,fireEvent,properties,fields} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";

example("a cleared value stays distinct from the offer, including a pending source from an assistant",async()=>{
  const first=pipe("leg","a","b");
  first.fields.material={entered:fields("M",undefined,undefined,true)};
  const t=trial(model([...properties,node("a"),node("b"),first]));
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Add row");
  assert.equal(cell("From node").value,"b");
  assert.equal(cell("Material").value,"M");
  assert.equal(read("Material source"),"Carried from leg · assistant, pending");
  assert.equal(read("Section source"),"Carried from leg");
  fireEvent.focus(cell("Section"));
  fireEvent.blur(cell("Section"));
  assert.equal(read("Section source"),"Carried from leg");
  fill("Section","S2");
  assert.equal(read("Section source"),"Entered");
  fill("Section","");
  assert.equal(read("Section source"),"Cleared");
  fill("Section","S");
  assert.equal(read("Section source"),"Entered");
  assert.equal(t.calls.length,1);
});
