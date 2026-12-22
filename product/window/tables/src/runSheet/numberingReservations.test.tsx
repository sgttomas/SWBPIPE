import {example,model,node,row,trial,assert,fill,press,ready,render,cell,read,button,screen} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";
import {assignRowNumber, numberText, idsForNumber, DEFAULT_NUMBERING, numberingProblem} from "./runSheetModel.js";

example("offers move forward over reserved node numbers and identities even after the increment changes",async()=>{
  const t=trial(model([node("old","120"),row("material","reserved")]));
  render(<RunSheet {...t.props}/>);
  await ready();
  const settings=()=>{
    press("Numbering");
    assert.equal(cell("Numbering start").value,"10");
    assert.equal(cell("Numbering step").value,"10");
    fill("Numbering step","10");fill("Numbering start","100");
    press("Set numbering");
  };
  settings();
  for (const expected of ["100","110","130"]) {
    press("Add row");
    assert.equal(cell("End number").value,expected);
    assert.equal(read("End number source"),"Offered");
    assert.equal(cell("End node ID").value,"node:N"+expected);
    assert.equal(cell("Element ID").value,"pipe:P"+expected);
    press("Cancel");
  }
  press("Numbering");
  assert.equal(cell("Numbering start").disabled,true);
  fill("Numbering step","5");
  fill("Digits","4");
  press("Set numbering");
  press("Add row");
  assert.equal(cell("End number").value,"0135");
  press("Cancel");
  press("Add row");
  assert.equal(cell("End number").value,"0140");
  fill("End number","800");
  assert.equal(read("End number source"),"Entered");
  press("Cancel");
  press("Numbering");
  fill("Numbering step","0");
  press("Set numbering");
  assert.match(screen.getByRole("alert").textContent!,/whole step/);
  assert.ok(button("Cancel"));
  press("Cancel");
  assert.equal(t.calls.length,1);
});

example("reservation covers the full original set of derived identities",async()=>{
  const rule={...DEFAULT_NUMBERING,pad:4,start:10,step:10};
  assert.equal(numberText(rule,-2),"-0002");
  assert.equal(numberText(rule,0),"0000");
  assert.equal(assignRowNumber([],{...rule,start:0,step:1,pad:1}),0);
  assert.equal(assignRowNumber([],{...rule,start:0,step:1,pad:16},0),1);
  assert.equal(numberText({...rule,pad:undefined},123),"123");
  const ids=idsForNumber(rule,10);
  assert.deepEqual(ids,{node:"node:N0010",pipe:"pipe:P0010",support:"support:N0010",bend:{
    start:"node:N0010-T1",end:"node:N0010-T2",arc:"pipe:N0010-bend",component:"component:N0010-bend"}});
  for(const id of [ids.node,ids.pipe,ids.support,...Object.values(ids.bend)]) {
    assert.equal(assignRowNumber([row("line",id)],rule),20);
  }
  assert.equal(assignRowNumber([row("line","10",{number:"10"})],rule),10);
  assert.equal(assignRowNumber([node("existing","0010"),row("support","support:N0020")],rule),30);
  for(const change of [{start:0.5},{step:0},{step:1.5},{pad:0},{pad:1.5},{pad:17}]) {
    assert.throws(()=>assignRowNumber([],{...rule,...change}),/Numbering|Pad/);
  }
  assert.throws(()=>assignRowNumber([],rule,Number.MAX_SAFE_INTEGER),/exact-integer/);
  assert.equal(numberingProblem({...rule,pipeNumber:"start"}),null);
  assert.equal(numberingProblem({...rule,pipeNumber:"end"}),null);
  assert.ok(numberingProblem({...rule,pipeNumber:"bad" as "end"}));
});

example("rounding cannot admit a fractional numbering choice, even near either bound",async()=>{
  const t = trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Numbering");
  for (const [field,raw] of [["Numbering start","9007199254740991.1"],
    ["Numbering step","1.00000000000000001"],["Digits","16.0000000000000001"]]) {
    const initial = cell(field).value;
    fill(field,raw);
    press("Set numbering");
    assert.match(screen.getByRole("alert").textContent!,/whole number/);
    assert.equal(cell(field).value,raw);
    fill(field,initial);
  }
  press("Cancel");
  assert.equal(t.calls.length,1);
});
