import { act, fireEvent, assert, click, client, example, identity, job, page, ready, render, screen, view } from "./test/window.js";
import { service } from "../../test/session.js";
import type { ResultRow } from "../result-export/csvTable.js";
import { ResultsPanel } from "./ResultsPanel.js";

const kind = "support_reaction_component_v2";
const state = "nonlinear_support_active_set_state_code";
const normal = "nonlinear_support_friction_normal_reaction_derived";
const finalReaction = "nonlinear_support_final_reaction";
const finalSign = "The reaction on the pipe follows the named model degree of freedom, positive along its axis or by right-hand rotation about it.";
const bearingSign = "positive value is the named one-way or lift-off support's reaction in its bearing sense while that support is active, and +0 while it is inactive or would pull";
const linearSign = "positive value is the absolute support reaction at the named normal-source DOF";
const sign = "The support acts on the pipe at the attached node. Positive force follows the named model axis and a positive couple follows the right-hand rule about it.";
const code = "Zero means inactive, one active, two sticking and three sliding.";
const basis = {ref_type:"load_case",ref_id:"case:west"};
const key = "load_case:case:west";
const field = (value:unknown) => ({entered:{value}});
const pad = {kind:"support",id:"pad",fields:{name:field("Original pad"),family:field("friction"),
  node:field("b"),restraints:field(["UX"]),normal_support:field("bearing")}};
const bearing = {kind:"support",id:"bearing",fields:{family:field("rest"),
  node:field("b"),restraints:field(["UZ"]),sense:field("positive")}};
const load = {kind:"case",id:basis.ref_id,fields:{}};
const records = [pad,bearing,load];
const derived = {kind:normal,basis,place:"support",combine:"separate",axes:"support",section:"not_applicable",
  sign:"Nonnegative bearing force from the named normal source used as the friction normal.",
  units:{N:{dimension:"force",family:"reaction"}}};
const quantities = [
  derived,
  {kind:finalReaction,basis,place:"support",combine:"separate",axes:"model",sign:finalSign,units:{N:{dimension:"force"}}},
  {kind,basis,place:"support",combine:"signed_component",axes:"model",sign,units:{N:{dimension:"force"}}},
  {kind:state,basis,place:"support",combine:"state",axes:"support",section:"not_applicable",
    sign:code,units:{state_code:{dimension:"dimensionless"}}},
];
const reaction = {ordinal:7,row:{id:"force",kind,basis_ref:basis,entity_ref:"pad",unit:"N",value:0,
  metadata:{component:"Fx",location:"node",coordinate_system:"global"}}};
function status(entity:string,axis:string,value:number) {
  const token = ["inactive","active","sticking","sliding"][value];
  return {id:entity+"-state",kind:state,entity_ref:entity,basis_ref:basis,unit:"state_code",value,
    metadata:{component:"active_set_state_code",location:axis,coordinate_system:"solver_iteration",
      basis:"active_set_loop; final_state="+token,sign_convention:"0=inactive, 1=active, 2=sticking, 3=sliding"}};
}
function padEvidence(value:0|2|3,normalSign:string) {
  return [
    {ordinal:23,row:status("pad","ux",value)},
    {ordinal:24,row:{id:"normal",kind:normal,entity_ref:"pad",unit:"N",value:value===0 ? 0 : 1000,basis_ref:basis,
      metadata:{component:"friction_normal_reaction_derived",coordinate_system:"solver_iteration",location:"uz",
        sign_convention:normalSign,
        basis:"active_set_loop; derived_support_reaction; source_ref=bearing; source_dof=uz"}}},
  ];
}
function evidence(active:boolean) {
  return [reaction,{ordinal:20,row:status("bearing","uz",active ? 1 : 0)},...padEvidence(active ? 2 : 0,bearingSign)];
}

const normalItem = {ordinal:24,value:1000,sign:derived.sign,sources:[],
    cells:["Nonlinear support friction normal reaction derived","pad",key,"uz","solver_iteration",
      "friction_normal_reaction_derived","1000.00","N","1000 N",normal,"normal",derived.sign]};
async function inspect(rows:readonly unknown[],options:{
  records?:unknown[]; model?:object; answer?:object; kind?:string; item?:ResultRow;
}={}) {
  const item = options.item ?? {ordinal:7,value:0,sign,sources:[],cells:["Support reaction component","pad",key,"node","global","Fx",
      "0.00000","N","0 N",options.kind ?? kind,"force",sign]};
  const {props,session} = await client(()=>page({current:false,names:{pad:{kind:"support"}},rows:[item]}));
  const snapshot = {...props.snapshot,view:view(4)};
  const calls:string[] = [];
  const ui = render(<ResultsPanel {...props} snapshot={snapshot} session={{...session,
    offered:new Map([...session.offered,["read_solved_view",service("Solve")],["read_result_page",service("Rows")]]),
    send:async (name,args,...rest)=>{
      if (name==="prepare_result_table") return session.send(name,args,...rest);
      calls.push(name);
      const request=JSON.parse(args);
      assert.equal(request.solve,job.solve);
      assert.equal(request.revision,job.revision);
      if (name==="read_solved_view") return {...identity,current:false,quantities,document:{records:options.records ?? records},...options.model};
      assert.equal(name,"read_result_page");
      assert.equal(request.query.filter.case,key);
      assert.deepEqual(request.query.filter.entities,["pad","bearing"]);
      return {identity,current:false,offset:0,total:rows.length,rows,...options.answer};
    },
  }}/>);
  await ready();
  assert.deepEqual(calls,[]);
  if (options.kind) {
    assert.equal(screen.queryByText("Show support state"),null);
  } else {
    await act(async()=>click("Show support state"));
    assert.equal(screen.getByLabelText("Shown value").textContent,item.cells[6]+" "+item.cells[7]);
  }
  const answer=screen.queryByLabelText("Support state")?.textContent;
  if (answer) assert.ok(screen.getByLabelText("Solved support").textContent?.includes("Original pad"));
  else if (!options.kind) assert.ok(screen.getByRole("alert"));
  assert.equal(screen.queryByLabelText("Normal source")?.textContent,
    answer ? "bearing · UZ" : undefined);
  ui.unmount();
  session.close();
  return answer;
}

example("a genuine zero reaction can accompany either holding or loss of contact",async()=>{
  assert.equal(await inspect(evidence(true)),"Holding");
  assert.equal(await inspect(evidence(false)),"Out of contact");
});

function stateItem(value:number) {
  return {ordinal:23,value,sign:code,sources:[],cells:["Nonlinear support active set state code","pad",key,"ux",
    "solver_iteration","active_set_state_code",value.toFixed(5),"state_code",value+" state_code",state,"pad-state",code]};
}

for (const [sense,expected,swapped] of [["positive",bearingSign,linearSign],["both",linearSign,bearingSign]]) {
  const model = [pad,{...bearing,fields:{...bearing.fields,sense:field(sense)}},load];
  const rows = (value:0|2|3,normalSign=expected,seated=value!==0) => [
    ...(sense==="both" ? [] : [{ordinal:20,row:status("bearing","uz",seated ? 1 : 0)}]),
    ...padEvidence(value,normalSign),
  ];

  for (const convention of [expected,swapped]) {
    const action = convention===expected ? "accept the native" : "reject a swapped";
    example("all four pad readings "+action+" normal sign for rest sense "+sense,async()=>{
      const final = {ordinal:25,row:{id:"final",kind:finalReaction,entity_ref:"pad",basis_ref:basis,unit:"N",value:0,
        metadata:{component:finalReaction,location:"ux",coordinate_system:"solver_iteration",basis:"active_set_loop; final_state=sticking"}}};
      const finalItem = {ordinal:25,value:0,sign:finalSign,sources:[],cells:["Nonlinear support final reaction","pad",key,
        "ux","solver_iteration",finalReaction,"0.00000","N","0 N",finalReaction,"final",finalSign]};
      const held = rows(2,convention);
      const word = convention===expected ? "Holding" : undefined;
      assert.equal(await inspect([reaction,...held],{records:model}),word);
      assert.equal(await inspect([...held,final],{records:model,item:finalItem}),word);
      assert.equal(await inspect(held,{records:model,item:stateItem(2)}),word);
      assert.equal(await inspect(held,{records:model,item:normalItem}),word);
    });
  }

  example("sliding and released pad states use the normal for rest sense "+sense,async()=>{
    assert.equal(await inspect(rows(3),{records:model,item:stateItem(3)}),"Sliding");
    assert.equal(await inspect(rows(0),{records:model,item:stateItem(0)}),"Out of contact");
    if (sense==="positive") {
      assert.equal(await inspect(rows(0,expected,true),{records:model,item:stateItem(0)}),"Out of contact");
    }
  });
}

example("an omitted case, motion or incomplete support publication cannot supply a state",async()=>{
  const held=evidence(true);
  for (const other of [
    {records:[pad,bearing,{...load,fields:{omit_lifted_in:field("previous")}}]},
    {records:[...records,{kind:"support_choice",id:"override",fields:{support:field("pad"),case:field(basis.ref_id)}}]},
    {records:[pad,{...bearing,fields:{...bearing.fields,direction_x:field({value:1,unit:"1"})}},load]},
    {model:{state:"different"}},{answer:{current:true}},{answer:{total:5}},
    {answer:{identity:{...identity,solve:"new"}}},{model:{quantities:[]}},
    {kind:"nonlinear_support_final_displacement"},{kind:"nonlinear_support_final_relative_displacement"},
  ]) assert.equal(await inspect(held,other),undefined);
  for(const rows of [held.slice(1),held.slice(0,-1),[...held,held[1]],
    [{...reaction,row:{...reaction.row,value:1}},...held.slice(1)],
    [{...reaction,row:{...reaction.row,basis_ref:{...basis,ref_id:"other"}}},...held.slice(1)],
    [reaction,held[1],held[2],evidence(false)[3]]]) assert.equal(await inspect(rows),undefined);
});

example("a delayed support state cannot follow the next selected component",async()=>{
  const items = ["Fx","Fy"].map((axis,i)=>({ordinal:7+i,value:0,sign,sources:[],cells:[
    "Support reaction component","pad",key,"node","global",axis,"0.00000","N","0 N",kind,"force"+i,sign]}));
  const {props,session}=await client(()=>page({names:{pad:{kind:"support"}},rows:items,total:2}));
  let resolve!: (value:unknown)=>void;
  const pending=new Promise(done=>{resolve=done});
  render(<ResultsPanel {...props} session={{...session,
    offered:new Map([...session.offered,["read_solved_view",service("Solve")],["read_result_page",service("Rows")]]),
    send:async (name,args,...rest)=>{
      if(name==="prepare_result_table") return session.send(name,args,...rest);
      if(name==="read_solved_view") return {...identity,current:true,quantities,document:{records}};
      return pending;
    },
  }}/>);
  await ready();
  await act(async()=>click("Show support state"));
  assert.ok(screen.getByRole("button",{name:"Show support state"}).hasAttribute("disabled"));
  fireEvent.click(screen.getByText("Fy",{selector:"td"}));
  const rows=evidence(true);
  await act(async()=>resolve({identity,current:true,total:rows.length,offset:0,rows:[
    {...reaction,row:{...reaction.row,id:"force0"}},...rows.slice(1),
  ]}));
  assert.equal(screen.getByLabelText("Component").textContent,"Fy");
  assert.equal(screen.queryByLabelText("Support state"),null);
  assert.equal(screen.queryByRole("alert"),null);
  assert.ok(!screen.getByRole("button",{name:"Show support state"}).hasAttribute("disabled"));
});

example("a selected bearing force identifies the solved normal source and its pad state",async()=>{
  const rows = evidence(true).slice(1);
  assert.equal(await inspect(rows,{item:normalItem}),"Holding");
  const last = rows[2];
  for (const patch of [{id:"other"},{value:999},{entity_ref:"bearing"},
    {metadata:{...last.row.metadata,sign_convention:"explicit input"}},
    {metadata:{...last.row.metadata,location:"uy"}}, {metadata:{...last.row.metadata,
      basis:"active_set_loop; derived_support_reaction; source_ref=elsewhere; source_dof=uz"}}]) {
    assert.equal(await inspect([...rows.slice(0,2),{...last,row:{...last.row,...patch}}],{item:normalItem}),undefined);
  }
});

example("the case must declare the derived normal used to interpret a zero reaction",async()=>{
  const rest = quantities.slice(1);
  const invalid = [
    {basis:{...basis,ref_id:"other"}},{place:"node"},{section:"nominal"},{axes:"model"},{combine:"signed_component"},
    {units:{N:{dimension:"moment"}}},{sign:"Nonnegative entered contact force used as the friction normal."}
  ].map(patch=>[...rest,{...derived,...patch}]);
  for (const list of [rest,[...quantities,derived],...invalid]) {
    assert.equal(await inspect(evidence(true),{model:{quantities:list}}),undefined);
  }
});

example("a zero gap reaction cannot borrow the opposite case's contact state", async () => {
  const kind = "nonlinear_support_final_reaction";
  const sign = "The reaction on the pipe follows the named model degree of freedom, positive along its axis or by right-hand rotation about it.";
  const heading = "Force along model Z. " + sign;
  const gap = {kind:"support",id:"stop",fields:{family:field("gap"),sense:field("negative"),restraints:field(["UZ"])}};
  const declaration = {kind,basis,place:"support",combine:"separate",axes:"model",sign,units:{N:{dimension:"force"}}};
  const item = {ordinal:9,value:0,sign:heading,sources:[],cells:["Nonlinear support final reaction","stop",key,"uz",
    "solver_iteration",kind,"0.00000","N","0 N",kind,"reaction",heading]};

  const read = async (method:string, statement=heading) => {
    const chosen={...item, sign:statement, cells:[...item.cells.slice(0,-1),statement]};
    const {props,session} = await client(()=>page({names:{stop:{kind:"support"}},rows:[chosen]}));
    const row = {kind,id:"reaction",entity_ref:"stop",basis_ref:basis,unit:"N",value:0,
      metadata:{component:kind,coordinate_system:"solver_iteration",location:"uz",basis:method}};
    const ui = render(<ResultsPanel {...props} session={{...session,
      offered:new Map([...session.offered,["read_solved_view",service("Solve")],["read_result_page",service("Rows")]]),
      send:async (name,args,...rest)=>{
        if(name==="prepare_result_table") return session.send(name,args,...rest);
        if(name==="read_solved_view") return {...identity,current:true,document:{records:[gap,load]},
          quantities:[declaration,...quantities.filter(q=>q.kind===state)]};
        return {identity,current:true,offset:0,total:2,rows:[{ordinal:7,row:status("stop","uz",0)},{ordinal:9,row}]};
      },
    }}/>);
    await ready();
    await act(async()=>click("Show support state"));
    assert.equal(screen.getByLabelText("Shown value").textContent,"0.00000 N");
    const word = screen.queryByLabelText("Support state")?.textContent;
    if (!word) assert.ok(screen.getByRole("alert"));
    ui.unmount();
    session.close();
    return word;
  };
  const open = "active_set_loop; final_state=inactive";
  assert.equal(await read(open),"Open");
  assert.equal(await read(open,sign),"Open");
  assert.equal(await read(open,"Force along model Y. " + sign),undefined);
  assert.equal(await read(open,"Positive on support."),undefined);
  assert.equal(await read(open+"; share_range=0..0"),"Open");
  for (const method of ["active_set_loop; final_state=active","active_set_loop",open+"; final_state=active"]) {
    assert.equal(await read(method),undefined);
  }
});
