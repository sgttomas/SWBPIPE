import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach, test} from "node:test";
import {act, cleanup, fireEvent, render, screen} from "@testing-library/react";
import {Window} from "../../Window.js";
import {Commands} from "../../Commands.js";
import {registerPanels} from "../../panels.js";
import {service, trial, view} from "../../test/session.js";
import panel, {LibraryInspection} from "./LibraryInspection.js";

afterEach(cleanup);

const first = "a".repeat(32), second = "b".repeat(32);
const row = {name:"Finch",kind:"section",family:null,values:[
  {field:"wall_thickness",value:0.25,unit:"in",source:"Invented gauge",dof:null},
]};
const hanger = {name:"Plover",kind:"hanger",family:"variable_spring_hanger",values:[
  {field:"spring_stiffness",value:7100,unit:"N/m",source:"Invented rate",dof:"UY"},
]};
const file = {file:"Stock.json",version:"Trial",content_sha256:"c".repeat(64),records:[row,hanger],unreadable:[]};
const broken = {...file,instance:null,records:[],unreadable:[{name:"Broken",reason:"No kind"}]};
const offered = {
  open_library:service("Inspect"),open_library_for_use:service("Open"),
  read_open_library:service("Read",{query:"object"}),release_library:service("Close",{instance:"text"}),
};
const button = (name:string)=>screen.getByRole("button",{name});
const click = async (name:string)=>act(async()=>{fireEvent.click(button(name));});
const select = async (label:string,value:string)=>act(async()=>{
  fireEvent.change(screen.getByLabelText(label),{target:{value}});
});
const reading = (label:string)=>screen.getByLabelText(label).textContent;
const open = ()=>click("Open for use…");
const read = ()=>click("Read record");
const copy = ()=>screen.getByLabelText("Open copy") as HTMLSelectElement;

async function setup(...choices:unknown[]) {
  const held = new Set<string>();
  const stock={...file,unreadable:[] as {name:string;reason:string}[]};
  const releases:string[]=[];
  const reads:object[]=[];
  const hooks:{page?:(page:object)=>unknown}={};
  const host = await trial(offered, name=>{
    const {arguments:args,expected}=JSON.parse(host.calls.at(-1)!.source);
    assert.equal(expected.model,host.session.snapshot().view!.revision);
    if(name==="open_library") return file;
    if(name==="open_library_for_use") {
      const choice=choices.shift();
      if(typeof choice!=="string")return choice;
      held.add(choice);
      return {...stock,instance:choice};
    }
    if(name==="release_library"){
      releases.push(args.instance);
      if(!held.delete(args.instance))throw Error("Closed");
      return {released:true};
    }
    assert.equal(name,"read_open_library");
    const q=args.query;
    reads.push(q);
    if(!q.instance) {
      const ids=[...held].sort();
      const index=q.after ? ids.indexOf(q.after)+1 : 0;
      const instance=ids[index];
      return instance?{instance,records:2,unreadable:stock.unreadable.length,content_sha256:stock.content_sha256,
        next:ids[index+1]?instance:null}:null;
    }
    if(!held.has(q.instance))throw Error("That library is not open in this project");
    const value=q.record===undefined?{...stock,instance:q.instance}:file.records.find(r=>r.name===q.record);
    const page={instance:q.instance,offset:q.offset,text:JSON.stringify(value),next:null};
    return q.record!==undefined && hooks.page ? hooks.page(page) : page;
  });
  const element=()=><LibraryInspection session={host.session} snapshot={host.session.snapshot()} close={()=>{}}/>;
  return {...host,held,hooks,reads,releases,element,stock};
}

test("two identical opens remain independently readable and closing does not pick a survivor",async()=>{
  const h=await setup(first,second,null,broken);
  render(h.element());
  await click("Open library");
  assert.equal(h.held.size,0);
  await open();
  await open();
  assert.equal(copy().value,second);
  assert.deepEqual([...copy().options].slice(1).map(o=>o.label),["#1 · Stock.json","#2 · Stock.json"]);
  await open();
  screen.getByText(/Open for use cancelled/);
  await open();
  screen.getByText(/Broken/);
  assert.equal(copy().value,second);
  assert.equal(h.held.size,2);
  await select("Open copy",first);
  assert.equal(reading("Copy version"),file.version);
  assert.equal(reading("Copy SHA-256"),file.content_sha256);
  await select("Record to read","Plover");
  await read();
  screen.getByText(/Last read at .*revision 1/);
  assert.ok(screen.getAllByText("7100 N/m · UY").length===2);
  assert.ok(h.reads.some(q=>JSON.stringify(q)===JSON.stringify({instance:first,record:"Plover",offset:0})));
  await click("Close this copy");
  assert.deepEqual(h.releases,[first]);
  assert.deepEqual([...h.held],[second]);
  assert.equal(copy().value,"");
  assert.ok(!screen.queryByText(/Last read at/));
  assert.equal(reading("Library file"),file.file);
  await select("Open copy",second);
  await select("Record to read","Finch");
  await read();
  assert.equal(screen.getAllByText("0.25 in").length,2);
});

test("menu opens use the same numbering and remount discovers only held copies",async()=>{
  const h=await setup(first,second);
  const commands=render(<Commands session={h.session} directCommands={registerPanels([panel]).directCommands}/>);
  await click("Commands");
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name:"Open library for use"}));});
  assert.match(commands.container.textContent!,/Copy #1/);
  const mounted=render(h.element());
  await screen.findByText("#1 · Stock.json");
  await open();
  mounted.unmount();
  assert.equal(h.held.size,2);
  h.held.delete(first);
  render(h.element());
  await screen.findByText("#2 · Stock.json");
  assert.ok(!screen.queryByText("#1 · Stock.json"));
  assert.equal(copy().value,"");
});

for(const reason of ["copy","record","release","project","session","unmount"]) {
  test("a delayed record answer cannot survive a change of "+reason,async()=>{
    const h=await setup(first,second);
    const ui=render(h.element());
    await act(async()=>{});
    await open();
    await open();
    assert.equal(copy().value,second);
    await select("Record to read","Plover");
    let finish!:()=>void;
    h.hooks.page=page=>new Promise(resolve=>{finish=()=>resolve(page);});
    await read();
    assert.equal(typeof finish,"function");
    if(reason==="copy")await select("Open copy",first);
    if(reason==="record")await select("Record to read","Finch");
    if(reason==="release")h.held.delete(second);
    if(reason==="session")ui.rerender((await setup()).element());
    if(reason==="project"){
      h.held.clear();
      h.emit({event:"view",view:view(2),opened_at:2});
      ui.rerender(h.element());
    }
    if(reason==="unmount")ui.unmount();
    await act(async()=>finish());
    assert.ok(!screen.queryByText("7100 N/m · UY"));
    assert.ok(!screen.queryByText(/Last read at/));
    if(reason==="release"){
      assert.equal(copy().value,"");
      assert.ok(!screen.queryByText("#2 · Stock.json"));
      screen.getByText("#1 · Stock.json");
    }
  });
}

test("refresh forgets a released copy and never selects a different one",async()=>{
  const h=await setup(first,second);
  await act(async()=>{render(h.element());});
  await open();
  await open();
  await select("Record to read","Plover");
  await read();
  screen.getByText("7100 N/m · UY");
  h.held.delete(second);
  await click("Refresh");
  assert.equal(copy().value,"");
  assert.equal(reading("Copies at last check"),"1");
  assert.ok(!screen.queryByText("7100 N/m · UY"));
  assert.deepEqual(h.releases,[]);
  await select("Open copy",first);
  h.held.delete(first);
  await click("Close this copy");
  assert.equal(reading("Copies at last check"),"0");
  assert.equal(screen.getByRole("alert").textContent,"Closed");
});

test("a menu reply started in an earlier project cannot select a new project's copy",async()=>{
  const h=await setup();
  const action=panel.directCommands.get("open_library_for_use")!(h.session.snapshot);
  h.emit({event:"view",view:view(2),opened_at:2});
  h.held.add(second);
  await act(async()=>{render(h.element());});
  await act(async()=>{action.complete({...file,instance:first});});
  assert.equal(copy().value,"");
  assert.equal(copy().options.length,2);
  assert.equal(copy().options[1].value,second);
  assert.ok(!screen.queryByText("#1 · Stock.json"));
});

test("a split UTF-8 reading uses the returned byte cursor and the same exact record",async()=>{
  const h=await setup(first);
  await act(async()=>{render(h.element());});
  await open();
  await select("Record to read","Finch");
  const note="測量 • gauge\0E";
  const text=JSON.stringify({...row,values:[{...row.values[0],source:note}]});
  const cut=text.indexOf("gauge");
  const next=new TextEncoder().encode(text.slice(0,cut)).length;
  assert.ok(next>cut);
  h.hooks.page=page=>Object.hasOwn(page,"offset") && (page as {offset:number}).offset===0
    ? {...page,text:text.slice(0,cut),next} : {...page,text:text.slice(cut)};
  await read();
  screen.getByText(String.raw`(escaped) "測量 • gauge\u0000E"`);
  assert.deepEqual(h.reads.slice(-3),[
    {instance:first,record:"Finch",offset:0},{instance:first,record:"Finch",offset:next},{instance:first,offset:0},
  ]);
});

for(const fault of [{offset:7},{instance:second},{next:0},{text:JSON.stringify(hanger)}]){
  test("never show a mismatched page or record "+JSON.stringify(fault),async()=>{
    const h=await setup(first);
    await act(async()=>{render(h.element());});
    await open();
    h.hooks.page=page=>({...page,...fault});
    await select("Record to read","Finch");
    await read();
    assert.match(screen.getByRole("alert").textContent!,/Incomplete library response/);
    assert.ok(!screen.queryByText(/Last read at/));
    assert.equal(copy().value,"");
  });
}

test("unreadable-only diagnostics name the failed choice separately from the still-selected copy",async()=>{
  const h=await setup(first,{...broken,file:"Bad.json"});
  await act(async()=>{render(h.element());});
  await open();
  await open();
  assert.equal(reading("Copy file"),"Stock.json");
  const alert=screen.getByRole("alert");
  assert.match(alert.textContent!,/Bad.json.*Broken.*No kind/);
  assert.equal(copy().value,first);
});

test("a close that finishes after replacement never publishes its message in the new project",async()=>{
  const h=await setup(first);
  const send=h.session.send;
  let done!:()=>void;
  h.session.send=async(name,args,expected)=>{
    const reply=await send(name,args,expected);
    if(name==="release_library")await new Promise<void>(resolve=>{done=resolve;});
    return reply;
  };
  const ui=render(h.element());
  await act(async()=>{});
  await open();
  await click("Close this copy");
  assert.deepEqual(h.releases,[first]);
  h.emit({event:"view",view:view(2),opened_at:2});
  h.held.add(second);
  ui.rerender(h.element());
  await act(async()=>done());
  assert.equal(copy().options[1].value,second);
  assert.ok(!screen.queryByText(/Closed copy/));
  assert.equal(copy().value,"");
});

function pendingChoice() {
  let resolve!:(value:unknown)=>void;
  let reject!:(reason:Error)=>void;
  const promise=new Promise<unknown>((yes,no)=>{resolve=yes;reject=no;});
  return {promise,resolve,reject};
}

const menuOpen=async()=>{
  await click("Commands");
  await act(async()=>{fireEvent.click(screen.getByRole("menuitem",{name:"Open library for use"}));});
};
const showLibrary=async()=>{
  await click("Panels");
  await click("Library");
};

test("the toolbar drops the previous project's notice without mounting Library",async()=>{
  const h=await setup(first);
  const ui=render(<Window session={h.session} additions={[panel]}/>);
  const toolbar=()=>ui.container.querySelector(".commands .notice")!.textContent!;
  await menuOpen();
  assert.match(toolbar(),/Copy #1 opened.*Stock.json/);
  await act(async()=>h.emit({event:"view",view:view(2)}));
  assert.match(toolbar(),/Copy #1 opened/);
  h.held.clear();
  await act(async()=>h.emit({event:"view",view:view(3),opened_at:3}));
  assert.equal(toolbar(),"");
  assert.equal(h.reads.length,0);
});

for (const result of ["refusal","late success"]) {
  test("a same-project edit reports a chooser "+result+" and rediscovers earlier copies",async()=>{
    const pending=pendingChoice();
    const h=await setup(pending.promise);
    h.held.add(first);
    render(<Window session={h.session} additions={[panel]}/>);
    await showLibrary();
    await open();
    await act(async()=>h.emit({event:"view",view:view(2)}));
    await act(async()=>{
      if(result==="refusal")pending.reject(Error("Expected model revision 1, found 2"));
      else pending.resolve({...file,instance:second});
    });
    if(result==="refusal")assert.equal(screen.getByRole("alert").textContent,"Expected model revision 1, found 2");
    else screen.getByText(/The model changed/);
    assert.equal(reading("Copies at last check"),"1");
    assert.equal(copy().value,"");
    assert.equal(copy().options[1].value,first);
  });
}

for (const outcome of ["cancel","unreadable","failure"]) {
  test("mount during a menu choice discovers existing copies after "+outcome+" and consumes its feedback once",async()=>{
    const pending=pendingChoice();
    const h=await setup(pending.promise);
    h.held.add(first);
    const ui=render(<Window session={h.session} additions={[panel]}/>);
    await menuOpen();
    await showLibrary();
    await act(async()=>{
      if(outcome==="failure")pending.reject(Error("No file"));
      else pending.resolve(outcome==="cancel"?null:broken);
    });
    const content=()=>ui.container.querySelector(".library-access")!.textContent!;
    const message=outcome==="failure"?"No file":outcome==="cancel"?"Open for use cancelled":"No kind";
    assert.ok(content().includes(message));
    assert.equal(reading("Copies at last check"),"1");
    assert.equal(copy().disabled,false);
    await select("Open copy",first);
    assert.equal(reading("Copy file"),"Stock.json");
    await click("Close panel");
    await showLibrary();
    assert.ok(!content().includes(message));
  });
}

test("an already delivered failure is not replayed after remount or edit",async()=>{
  const h=await setup(broken,null);
  const ui=render(<Window session={h.session} additions={[panel]}/>);
  const content=()=>ui.container.querySelector(".library-access")!.textContent!;
  await showLibrary();
  await open();
  assert.ok(content().includes("No kind"));
  await click("Close panel");
  await showLibrary();
  assert.ok(!content().includes("No kind"));
  await open();
  assert.ok(content().includes("cancelled"));
  await act(async()=>h.emit({event:"view",view:view(2)}));
  assert.ok(!content().includes("cancelled"));
});

test("opening mixed records in Commands reports counts and shows the named issues on first mount",async()=>{
  const h=await setup(first);
  h.stock.file="Mixed.json";
  h.stock.unreadable=[{name:"Elm",reason:"No unit"},{name:"Ash",reason:"No kind"}];
  const ui=render(<Window session={h.session} additions={[panel]}/>);
  await menuOpen();
  assert.match(ui.container.querySelector(".commands .notice")!.textContent!,/2 readable · 2 unreadable/);
  await showLibrary();
  assert.equal(copy().value,first);
  assert.match(screen.getByRole("alert").textContent!,/Mixed.json.*Elm.*No unit.*Ash.*No kind/);
  await click("Close panel");
  await showLibrary();
  assert.equal(copy().value,"");
});

test("discovery can end after a concurrent release of the final copy",async()=>{
  const h=await setup();
  h.held.add(first);
  h.held.add(second);
  const send=h.session.send;
  h.session.send=async(name,args,expected)=>{
    const reply=await send(name,args,expected);
    if(name==="read_open_library" && JSON.parse(args).query.after===undefined)h.held.delete(second);
    return reply;
  };
  await act(async()=>{render(h.element());});
  assert.deepEqual(h.reads,[{},{after:first}]);
  assert.equal(reading("Copies at last check"),"1");
  assert.equal(copy().options[1].value,first);
  assert.ok(!screen.queryByRole("alert"));
});

test("a refusal from the old chooser does not obscure a different project",async()=>{
  const pending=pendingChoice();
  const h=await setup(pending.promise);
  render(<Window session={h.session} additions={[panel]}/>);
  await showLibrary();
  await open();
  h.held.add(second);
  await act(async()=>h.emit({event:"view",view:view(2),opened_at:2}));
  await act(async()=>pending.reject(Error("Old chooser failed")));
  assert.ok(!screen.queryByRole("alert"));
  assert.equal(copy().options[1].value,second);
  assert.equal(copy().value,"");
});

test("a mixed copy released before the panel mounts cannot select a survivor or publish its issues",async()=>{
  const h=await setup(first);
  h.stock.unreadable=[{name:"Elm",reason:"No unit"}];
  render(<Window session={h.session} additions={[panel]}/>);
  await menuOpen();
  h.held.delete(first);
  h.held.add(second);
  await showLibrary();
  assert.match(screen.getByRole("alert").textContent!,/no longer open/);
  assert.ok(!screen.queryByText("Elm"));
  assert.equal(copy().value,"");
  assert.equal(copy().options[1].value,second);
});
