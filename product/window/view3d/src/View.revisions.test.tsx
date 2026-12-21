import "./dom.test.js";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {Viewport} from "./View.js";
import type {ViewHost} from "./arraySource.js";
import {cantilever,record,testHost} from "./fixture.test.js";
import {test,open,press} from "./drawingUI.test.js";


function hold() {
  let answer!:(value:unknown)=>void;
  let reject!:(reason:Error)=>void;
  const request=new Promise<unknown>((resolve,fail)=>{answer=resolve;reject=fail;});
  return {answer,reject,request};
}

function display(host:ViewHost,revision:number) {
  return <Viewport host={host} revision={revision} previews={[]} onSelect={()=>{}}/>;
}

test("a model refusal, stale geometry, missing document or inconsistent revision cannot start a drawing",async()=>{
  const sample=cantilever();
  const {host}=testHost();
  for (const patch of [{revision:5},{document:undefined},{document:{}},{geometry:{...sample.geometry,revision:2}}]) {
    const view=render(display({...host,send:async()=>({...sample,...patch})},4));
    assert.match((await screen.findByRole("alert")).textContent!,/revisions disagree/);
    assert.ok(!screen.queryByRole("button",{name:"Draw"}));
    assert.equal(document.querySelector(".drawing")?.getAttribute("aria-busy"),"false");
    view.unmount();
  }
  render(display({...host,send:async()=>{throw Error("Closed document");}},4));
  assert.match((await screen.findByRole("alert")).textContent!,/Closed document/);
});

test("an older read or rejection cannot replace the latest revision's form",async()=>{
  for(const refused of [false,true]) {
    const pending=hold();
    const {host}=testHost();
    const visible={...host,send:async(name:string,raw:string,expected:{model:number})=>
      expected.model===3 ? pending.request : host.send(name,raw,expected)};
    const ui=render(display(visible,3));
    assert.ok(screen.getByText("Reading geometry…"));
    ui.rerender(display(visible,4));
    await screen.findByRole("button",{name:"Draw"});
    press("Draw");
    const input=screen.getByLabelText("Draw Element ID");
    fireEvent.change(input,{target:{value:"later"}});
    await act(async()=>{
      const earlier=cantilever();
      if (refused) pending.reject(Error("late"));
      else pending.answer({...earlier,revision:3,geometry:{...earlier.geometry,revision:3}});
    });
    assert.equal((screen.getByLabelText("Draw Element ID") as HTMLInputElement).value,"later");
    assert.ok(!screen.queryByRole("alert"));
    ui.unmount();
  }
});

test("diameter updates require a currently requested native conversion for the same geometry",async()=>{
  const data=cantilever([record("section","pipe-size",{outside_diameter:{value:100,unit:"mm"}}),
    record("pipe","ab",{section:"pipe-size"})]);
  const on=()=>fireEvent.click(screen.getByRole("button",{name:"Outside diameter"}));
  for(const action of ["deliver","late","refused"]) {
    const {host}=testHost();
    const pending=hold();
    await open({...host,async send(name,_,expected) {
      assert.equal(expected.model,4);
      if (name==="read_model") return data;
      assert.equal(name,"convert_quantities");
      return pending.request;
    }});
    press("More view controls");
    on();
    assert.ok(screen.getByText("Reading section diameters…"));
    if(action!=="deliver") on();
    await act(async()=>{
      if (action==="refused") pending.reject(Error("No conversion"));
      else pending.answer({items:[{id:"ab",unit:"m",value:.1,status:"converted"}]});
    });
    await waitFor(()=>assert.ok(!screen.queryByText("Reading section diameters…")));
    assert.ok(!screen.queryByText(/Schematic drawing/));
    assert.equal(screen.getByRole("button",{name:"Outside diameter"}).getAttribute("aria-pressed"),String(action==="deliver"));
    cleanup();
  }
});

test("an empty refusal ends a pending drawing or section read with a visible explanation",async()=>{
  const {host}=testHost();
  const view=render(display({...host,send:async()=>{throw "";}},4));
  await waitFor(()=>assert.equal(document.querySelector(".drawing")?.getAttribute("aria-busy"),"false"));
  assert.equal(screen.queryByRole("alert")?.textContent,"Could not read the model geometry.");
  view.unmount();

  const data=cantilever([record("section","size",{outside_diameter:{value:50,unit:"mm"}}),
    record("pipe","ab",{section:"size"})]);
  await open({...host,async send(name) {
    if(name==="read_model") return data;
    throw "   ";
  }});
  press("More view controls");
  press("Outside diameter");
  const refused=await screen.findByText("Could not read section diameters. · Schematic drawing");
  assert.equal(refused.getAttribute("aria-busy"),"false");
  assert.ok(screen.queryByText("Reading section diameters…")===null);
});

test("the folded menu counts active controls and drawing reports whether a draft is open",async()=>{
  const {vi}=await import("./renderer.test.js");
  const measure=vi.spyOn(HTMLElement.prototype,"getBoundingClientRect").mockImplementation(function(this:HTMLElement){
    if(this.dataset.testid==="viewport-bar") return new DOMRect(0,0,100,24);
    if(this.classList.contains("viewport-more")) return new DOMRect(0,0,64,24);
    return new DOMRect(0,0,this.dataset.barGroup?180:0,24);
  });
  try {
    const {host}=testHost();
    render(<Viewport host={host} revision={4} previews={[]} selected={{kind:"node",id:"b"}} onSelect={()=>{}}/>);
    const draw=await screen.findByRole("button",{name:"Draw"});
    assert.ok(screen.queryByRole("button",{name:"Show results on model"})===null);
    assert.equal(draw.getAttribute("aria-pressed"),"false");
    fireEvent.click(draw);
    assert.equal(draw.getAttribute("aria-pressed"),"true");
    fireEvent.click(draw);
    assert.equal(draw.getAttribute("aria-pressed"),"false");
    const more=()=>screen.getByRole("button",{name:/^More view controls/});
    const count=(n:number)=>{
      assert.equal(more().getAttribute("aria-label"),"More view controls"+(n?", "+n+" on":""));
      assert.equal(more().querySelector(".viewport-more-count")?.textContent,n?String(n):undefined);
    };
    const menu=()=>{if(more().getAttribute("aria-expanded")==="false")fireEvent.click(more());};
    count(2);
    menu();
    press("Grid");
    count(1);
    press("Labels");
    count(0);
    menu();
    const axes=()=>screen.getByLabelText("Element axes") as HTMLSelectElement;
    assert.equal(axes().value,"");
    fireEvent.change(axes(),{target:{value:"global"}});
    count(1);
    assert.ok(document.querySelector(".view-reasons")===null);
    menu();
    assert.equal(axes().value,"global");
    press("Isolate");
    count(2);
    menu();
    press("Hide");
    count(3);
    menu();
    press("Show all");
    count(1);
    menu();
    fireEvent.change(axes(),{target:{value:""}});
    count(0);
    menu();
    assert.equal(axes().value,"");
  } finally {measure.mockRestore();}
});

test("the earlier solve supplies its own section diameter, even when the member identity has not changed",async()=>{
  const pipe=(diameter:number)=>cantilever([
    record("section","pipe-size",{outside_diameter:{value:diameter,unit:"mm"}}),
    record("pipe","ab",{section:"pipe-size"})]);
  const older=pipe(150);
  const previous={...older,revision:3,current:false,geometry:{...older.geometry,revision:3}};
  const converted:number[]=[];
  const {host}=testHost();
  const read:ViewHost={...host,async send(name,raw,expected){
    if (name==="read_model") return pipe(200);
    if (name==="read_solved_view") return previous;
    if (name==="convert_quantities") {
      const [item]=JSON.parse(raw).items;
      converted.push(item.value);
      return {items:[{id:"ab",status:"converted",unit:"m",value:item.value/1000}]};
    }
    const array=await host.send(name,raw,expected) as object;
    return {...array,identity:previous,current:false};
  }};
  render(<Viewport host={read} revision={4} previews={[{solve:previous.solve,revision:3}]} onSelect={()=>{}}/>);
  await screen.findByRole("button",{name:"Draw"});
  const preview=screen.getByRole("button",{name:"Show results on model"});
  assert.ok(!preview.matches(":disabled"));
  press("Draw");
  assert.ok(preview.matches(":disabled"));
  fireEvent.click(preview);
  assert.ok(screen.queryByLabelText("Drawing results")===null);
  press("Cancel drawing");
  assert.ok(!preview.matches(":disabled"));
  press("More view controls");
  press("Outside diameter");
  await waitFor(()=>assert.deepEqual(converted,[200]));
  press("Show results on model");
  await screen.findByText("Earlier solve · revision 3 · read only");
  await waitFor(()=>assert.deepEqual(converted,[200,150]));
  press("Return to model");
  await waitFor(()=>assert.deepEqual(converted,[200,150,200]));
});
