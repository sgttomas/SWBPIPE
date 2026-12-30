import { render, assert } from "../model-file/test/window.js";
import { trial, service } from "../../test/session.js";
import { columns } from "../results/test/page.js";
import { HistoryPanel } from "./HistoryPanel.js";
import type { ModelState, Run } from "./useModelStateHistory.js";
import type { View } from "../result-export/csvTable.js";

export const entry = {saved:true, recorded:"2026-12-21T01:02:03.000Z", label:{name:"Rack",tags:["stress"],notes:"First model"}};
export const original:Run = {...entry,solve:"job-1",state:"model-A",revision:1,rows:10,mode:"sparse_interactive",
  label:{name:"First solve", tags:["issued input"],notes:"Original load"},solver:"person",build:"0.0.0",
  cases:[{basis:"load_case",id:"weight",result:{end:"solved_with_warning",warnings:["Check inputs"]}}]};
export const second:Run = {...original,solve:"job-2",solver:"assistant",saved:false,
  label:{name:"Second solve",tags:[],notes:""},cases:[{basis:"combination",id:"difference",
    result:{end:"not_solved",reason:"Operand unavailable",places:["base"]}}]};
export const states:ModelState[] = [
  {...entry,state:"model-A",saves:[entry.recorded,entry.recorded],solves:[original,second]},
  {...entry,state:"model-1",saves:[],solves:[],label:{name:"Rack",tags:["changed"],notes:"Moved support"}},
];
export const offered = {read_project_history:service("History"),read_project_warnings:service("Warnings"),read_project_page:service("Page")};

export function result({query,solve,state,revision}: Pick<Run,"solve"|"state"|"revision"> & {query:View}, open=1) {
  const si = query.units === "si";
  const total = query.filter?.text ? 1 : 10;
  const sign = "Signed in Y";
  const rows = Array.from({length:Math.min(query.limit,total-query.offset)},(_,i) => ({
    ordinal:query.offset+i, value:-0.4936472, sign, sources:["input"],
    cells:["Movement","fixed","load_case:weight","node","global","Y",si ? "-0.000493647" : "-0.493647",
      si ? "m" : "mm","-0.4936472 mm","movement","reading-"+(query.offset+i),sign],
  }));
  return {identity:{solve,state,revision},project_revision:open,current:false,offset:query.offset,total,rows,
    columns:columns.map(pair=>si && pair[0]==="unit" ? ["si_unit","Unit"] : pair),
    names:{fixed:{kind:"support",number:"A2",name:"Rack A"}},places:{fixed:{id:"a",metres:[0.9144000000000001,2.1336,0.2794],
      shown_metres:["0.914400","2.13360","0.279400"]}}};
}

export function pendingReply() {
  let resolve!:(value:unknown)=>void;
  let reject!:(reason:unknown)=>void;
  const promise=new Promise<unknown>((done,fail)=>{resolve=done;reject=fail;});
  return {promise,resolve,reject};
}

export function warnings({solve,state,revision}:Pick<Run,"solve"|"state"|"revision">, codes:string[]=[], open=1) {
  return {identity:{solve,state,revision},current:false,project_revision:open,warnings_of_no_case:codes};
}

export async function mount(history:()=>unknown=()=>({revision:1,states}), page:(args:any)=>unknown=result,
    notices:(args:any,revision:number)=>unknown=(args,revision)=>warnings(args,[],revision)) {
  const started = await trial(offered);
  const {session} = started;
  const sent:{name:string; args:any; revision?:number}[]=[];
  session.send=async(name,args,expected)=>{
    sent.push({name,args:JSON.parse(args),revision:expected?.model});
    if (name==="read_project_history") return history();
    if (name==="read_project_warnings") return notices(JSON.parse(args),expected!.model!);
    assert.equal(name,"read_project_page");
    return page(JSON.parse(args));
  };
  const changed = () => assert.fail("Historical navigation changed the open selection");
  const panel = () => <HistoryPanel session={session} snapshot={session.snapshot()} close={changed}
    onSelect={changed} onLocateResult={changed} selected={{kind:"node",id:"b"}}/>;
  const rendered = render(panel());
  return {...started,sent,again:()=>rendered.rerender(panel()),unmount:rendered.unmount};
}
