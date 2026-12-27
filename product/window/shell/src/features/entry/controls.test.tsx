import "../../test/dom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {act,fireEvent,render} from "@testing-library/react";
import {Commands} from "../../Commands.js";
import {trial} from "../../test/session.js";
import {catalogue} from "./catalogue.js";

test("mixed geometry previews distinguish answers, held defaults and personal confirmation",async()=>{
  const source = {author:"person",pending:false,origin:{kind:"entered"}};
  const entered = (value:string) => ({entered:{value,source}});
  const offered = "as_designed";
  const fields = {name:entered("Hot spring"),case:entered("hot"),support:entered("spring"),behaviour:{offered}};
  const record = {kind:"support_choice",id:"choice",source,fields};
  const assistant = {origin:{kind:"entered_by_assistant"},author:"assistant",pending:true};
  const applied = (from:typeof source) => ({...record,fields:{...fields,behaviour:{offered,
    entered:{value:offered,source:{...from,origin:{kind:"proposed",proposal:"P"}}}}}});
  const locked = (from:typeof source) => ({...record,fields:{...fields,
    behaviour:{offered,entered:{value:"locked",source:from}}}});
  const confirmed = {...assistant,pending:false,confirmation:{by:"person",change:"choice"}};
  const pair = {case:"hot",support:"spring",name:"Hot spring",behaviour:offered};
  const direct = {...record,fields:{...fields,behaviour:entered(offered)}};
  const field = {target:"choice",field:"behaviour"};
  const confirm = {id:"choice",operation:"confirm_value",arguments:field};
  const held = "Default offered · As designed";
  const cases = [
    {change:{id:"choice",operation:"delete_support_choice",arguments:{target:"choice"}},
      before:record,after:null,
      answer:"Not entered → —",offer:held+" → —"},
    {change:{id:"choice",operation:"use_offered_value",arguments:field},
      before:record,after:applied(source),
      answer:"Not entered → As designed (from proposal)",offer:held},
    {change:{id:"choice",operation:"set_field",
      arguments:{target:"choice",record:"support_choice",values:{behaviour:"locked"}}},
      before:record,after:locked(source),
      answer:"Not entered → Locked (Entered)",offer:held},
    {change:{id:"choice",operation:"create_support_choice",arguments:{target:"choice",position:0,values:pair}},
      before:null,after:direct,
      answer:"— → As designed (Entered)",offer:null},
    {change:confirm,before:locked(assistant),after:locked(confirmed),
      answer:"Pending · Locked (Entered by assistant) → Locked (Entered by assistant, confirmed by person)",offer:held},
    {change:confirm,before:applied(assistant),after:applied(confirmed),
      answer:"Pending · As designed (assistant applied proposal) → As designed (assistant applied proposal, confirmed by person)",offer:held},
  ];
  const reconnect = {id:"join",operation:"reconnect_pipe_run",arguments:{target:"leg-in",
    connection:{end:"to",previous:"turn",node:"bend-end"}}};
  const pipe = (node:string) => ({record:{kind:"pipe",id:"leg-in",source,fields:{to_node:entered(node)}}});
  for (const {change,before,after,answer,offer} of cases) {
    const {operation} = change;
    const {session,calls} = await trial(Object.fromEntries(["apply_changes","check_changes",reconnect.operation,operation]
      .map(name=>[name,catalogue.get(name)!])),()=>({model:1,changes:[
        {operation:reconnect.operation,target:"leg-in",records:[{before:pipe("turn"),after:pipe("bend-end")}]},
        {operation,target:"choice",records:[{before:before && {record:before},after:after && {record:after}}]},
      ]}));
    const start = calls.length;
    const view = render(<Commands session={session} directCommands={new Map()}/>);
    fireEvent.click(view.getByRole("button",{name:"Commands"}));
    fireEvent.click(view.getByRole("menuitem",{name:"Apply changes"}));
    const batch = {changes:[reconnect,change]};
    fireEvent.change(view.getByLabelText("Arguments (JSON)"),{target:{value:JSON.stringify(batch)}});
    await act(async()=>{fireEvent.click(view.getByText("Run"));});
    assert.deepEqual(calls.slice(start).map(call=>call.name),["check_changes"]);
    assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments,batch);
    const preview = view.getByRole("region",{name:"Geometry preview"});
    assert.match(preview.textContent!,/To node · turn → bend-end/);
    assert.doesNotMatch(preview.textContent!,/as_designed|Behaviour · — → —/);
    view.getByText("Behaviour · "+answer);
    assert.equal(view.queryByText(/^Default offered/)?.textContent ?? null,offer);
    view.getByRole("button",{name:"Commit change"});
    view.unmount();
    session.close();
  }
});
