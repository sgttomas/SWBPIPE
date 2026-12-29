import { act, assert, columns, example, fireEvent, page, ready, render, screen, waitFor, within } from "../results/test/window.js";
import { renderHook } from "@testing-library/react";
import { useModelSelection } from "./modelSelection.js";
import results from "../results/ResultsPanel.js";
import { Window } from "../../Window.js";
import { outcome, service, trial } from "../../test/session.js";

const kind="support_reaction_component_v2";
const basis={ref_type:"load_case",ref_id:"load"};
const key={kind:"support",id:"fixed"};
const stored="44.2537 ft*lbf", si="60 N*m";

function solve(id:string) {
  const current=id==="B", revision=current ? 2 : 1;
  const node=current ? "b" : "a";
  const identity={solve:id,revision,state:"model-"+revision};
  const geometry={revision,points:[{id:"a",metres:[0,0,0]},{id:"b",metres:[2,0,0]}],connections:[{...key,nodes:{node}}]};
  const document={project:{kind:"project",id:"project",fields:{}},records:[
    ...geometry.points.map(({id})=>({kind:"node",id,fields:{}})),
    {...key,fields:{node:{entered:{value:node}},family:{entered:{value:"anchor"}}}},
    {kind:"case",id:"load",fields:{}},
  ]};
  const value=current ? 44.25372895663593 : -240, unit=current ? "ft*lbf" : "N*m";
  const shown=current ? stored : "-240 N*m", si_value=current ? 60 : -240, si_shown=current ? si : shown;
  const sign="Positive about model Z";
  const row={id:"moment",kind,entity_ref:key.id,basis_ref:basis,value,unit,
    metadata:{component:"Mz",location:"node",coordinate_system:"global",
      basis:"recovered_from_assembled_support_law",sign_convention:sign}};
  const entry={ordinal:5,shown,si_shown,si_value,si_unit:"N*m",row};
  const array={identity,current,place:"support",quantity:"Support reaction",combine:"signed_component",sign,entries:[entry]};
  const table=(units:string)=>{
    const [number,label]=(units==="si" ? si_shown : shown).split(" ");
    const rows=[
      {ordinal:5,value,sign,sources:[],cells:["Support reaction",key.id,"load_case:load","node","global","Mz",
        number,label,value+" "+unit,kind,"moment",sign]},
      {ordinal:6,value:1,sign:"Count",sources:[],cells:["Total","case","load_case:load","","global","count",
        "1","count","1 count","case_kind","total","Count"]},
    ];
    return page({identity,current,rows,total:2,columns:columns.map(([key,title])=>
      [key==="unit" && units==="si" ? "si_unit" : key,title])});
  };
  return {view:{...identity,current,geometry,document},array,table};
}

const text=(label:string)=>screen.queryByLabelText(label)?.textContent;
const change=(name:string,value:string)=>fireEvent.change(screen.getByLabelText(name),{target:{value}});
async function hit(index:number) {
  fireEvent.click(within(await ready()).getAllByRole("row")[index]);
}
async function check(id:string,reading:string) {
  await waitFor(()=>assert.equal(text("Table reading"),reading));
  assert.equal((screen.getByLabelText("Drawing solve") as HTMLSelectElement).value,id);
  assert.equal(text("Drawing results"),id==="B" ? "Current revision" : "Earlier revision");
  assert.equal(text("Reaction node"),id==="B" ? "b" : "a");
  assert.equal(text("3D Mz"),id==="B" ? stored : "-240 N*m");
}

async function open(delay:boolean) {
  const {session,emit}=await trial({apply_changes:service("Edit"),convert_quantities:service("Units"),
    read_view_array:service("Array"),read_solved_view:service("Geometry"),prepare_result_table:service("Results")});
  const live=solve("B").view;
  for(const id of ["A0","A"]) emit({event:"outcome",revision:1,current:true,report:outcome(id,1)});
  emit({event:"view",view:live});
  emit({event:"outcome",revision:2,current:true,report:outcome("B",2)});
  let release!:()=>void;
  const pending=new Promise<void>(resolve=>{release=resolve;});
  let reads=0;
  const host={...session,async send(name:string,raw:string){
    if (name==="read_model") {
      if (delay) await pending;
      return live;
    }
    const args=JSON.parse(raw);
    const {view,array,table}=solve(args.solve);
    if (name==="read_solved_view") return view;
    if (name==="prepare_result_table") return table(args.units);
    assert.equal(name,"read_view_array");
    if (args.kind===kind) {reads++;return array;}
    return {...array,place:args.kind==="case_kind" ? "case" : "node",entries:[]};
  }};
  render(<Window session={host} additions={[results]}/>);
  fireEvent.click(screen.getByRole("button",{name:"Panels"}));
  fireEvent.click(screen.getByRole("button",{name:"Results"}));
  await hit(1);
  await waitFor(()=>assert.ok(reads>0));
  return {release,emit,reads:()=>reads};
}

for (const units of ["stored","si"]) {
  const expected=units==="si" ? si : stored;
  example("a delayed drawing opens the accepted "+units+" reading on its first frame",async()=>{
    const {release,reads}=await open(true);
    if (units==="si") {
      change("Display units","si");
      await waitFor(()=>assert.equal(reads(),2));
    }
    assert.ok(!screen.queryByLabelText("Drawing results"));
    await act(async()=>release());
    await check("B",expected);
  });

  for (const exit of ["case","discard"]) for (const picks of [[],["A0"],["B"],["B","A"]]) {
    example("restore the "+units+" reading after "+(picks.join(" then ") || "no legend change")+" and "+exit,async()=>{
      const {emit}=await open(false);
      await check("B",stored);
      if (units==="si") {
        change("Display units","si");
        await check("B",si);
      }
      change("Result solve","A");
      await hit(1);
      await check("A","-240 N*m");
      for (const id of picks) {
        change("Drawing solve",id);
        await waitFor(()=>assert.equal(text("Drawing results"),id==="B" ? "Current revision" : "Earlier revision"));
        assert.ok(!screen.queryByLabelText("Table reading"));
      }
      if (exit==="case") await hit(2);
      else act(()=>emit({event:"preview_discarded",solve:"A"}));
      await check("B",expected);
    });
  }
}

example("successive unit changes keep the accepted row but never reopen a dismissed link",async()=>{
  await open(false);
  await check("B",stored);
  for (const units of ["si","stored","si"]) {
    change("Display units",units);
    await check("B",units==="si" ? si : stored);
  }
  fireEvent.click(screen.getByRole("button",{name:"Return to model"}));
  change("Display units","stored");
  await waitFor(()=>assert.equal(text("Shown value"),stored));
  assert.ok(!screen.queryByLabelText("Drawing results"));
});

example("a live preview discarded before the drawing mounts cannot be restored",async()=>{
  const {emit,release,reads}=await open(true);
  change("Display units","si");
  await waitFor(()=>assert.equal(reads(),2));
  act(()=>emit({event:"preview_discarded",solve:"B"}));
  await act(async()=>release());
  assert.ok(!screen.queryByLabelText("Drawing results"));
  assert.ok(!screen.queryByLabelText("Table reading"));
});

example("a refreshed selection retains only replies to its exact token and published row",async()=>{
  const {session,emit}=await trial();
  const source=solve("B").array.identity;
  emit({event:"view",view:solve("B").view});
  emit({event:"outcome",revision:2,current:true,report:outcome("B",2)});
  const {result}=renderHook(()=>useModelSelection(session,session.snapshot()));
  const reading={ordinal:5,kind,quantity:"Support reaction",component:"Mz",station:"node",frame:"global",value:stored};
  const first={key,source,basis,reading};
  const update={...first,refresh:true,reading:{...reading,value:si}};
  act(()=>result.current.locate(first));
  for (const other of [
    {...update,source:{...source,state:"stale"}}, {...update,source:{...source,solve:"A"}},
    {...update,key:{kind:"node",id:"b"}}, {...update,reading:{...reading,ordinal:4}},
  ]) {
    act(()=>result.current.locate(other,first));
    assert.equal(result.current.request,first);
  }
  act(()=>result.current.locate(update,first));
  const displayed=result.current.request;
  assert.equal(displayed?.reading?.value,si);
  const back={...first,refresh:true};
  act(()=>result.current.locate(back,first));
  assert.equal(result.current.request,displayed);
  act(()=>result.current.locate(back,update));
  assert.equal(result.current.request?.reading?.value,stored);
  const retired={...back,reading:undefined};
  act(()=>result.current.locate(retired,back));
  act(()=>result.current.locate(update,retired));
  assert.ok(!result.current.request?.reading);
});
