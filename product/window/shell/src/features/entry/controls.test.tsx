import "../../test/dom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {act,fireEvent,render} from "@testing-library/react";
import {Commands} from "../../Commands.js";
import {trial} from "../../test/session.js";
import {catalogue} from "./catalogue.js";

test("mixed geometry previews distinguish removing a held default from entering it",async()=>{
  const source = {author:"person",pending:false,origin:{kind:"entered"}};
  const entered = (value:string) => ({entered:{value,source}});
  const offered = "as_designed";
  const fields = {name:entered("Hot spring"),case:entered("hot"),support:entered("spring"),behaviour:{offered}};
  const record = {kind:"support_choice",id:"choice",source,fields};
  const behaviour = {offered,entered:{value:offered,source:{...source,origin:{kind:"proposed",proposal:"P"}}}};
  const applied = {...record,fields:{...fields,behaviour}};
  const reconnect = {id:"join",operation:"reconnect_pipe_run",arguments:{target:"leg-in",
    connection:{end:"to",previous:"turn",node:"bend-end"}}};
  const pipe = (node:string) => ({record:{kind:"pipe",id:"leg-in",source,fields:{to_node:entered(node)}}});
  for (const remove of [true,false]) {
    const operation = remove ? "delete_support_choice" : "use_offered_value";
    const change = {id:"choice",operation,arguments:remove ? {target:"choice"} : {target:"choice",field:"behaviour"}};
    const {session,calls} = await trial(Object.fromEntries(["apply_changes","check_changes",reconnect.operation,operation]
      .map(name=>[name,catalogue.get(name)!])),()=>({model:1,changes:[
        {operation:reconnect.operation,target:"leg-in",records:[{before:pipe("turn"),after:pipe("bend-end")}]},
        {operation,target:"choice",records:[{before:{record},after:remove ? null : {record:applied}}]},
      ]}));
    const view = render(<Commands session={session} directCommands={new Map()}/>);
    fireEvent.click(view.getByRole("button",{name:"Commands"}));
    fireEvent.click(view.getByRole("menuitem",{name:"Apply changes"}));
    const batch = {changes:[reconnect,change]};
    fireEvent.change(view.getByLabelText("Arguments (JSON)"),{target:{value:JSON.stringify(batch)}});
    await act(async()=>{fireEvent.click(view.getByText("Run"));});
    assert.equal(calls.at(-1)?.name,"check_changes");
    assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments,batch);
    const preview = view.getByRole("region",{name:"Geometry preview"});
    assert.match(preview.textContent!,/To node · turn → bend-end/);
    assert.doesNotMatch(preview.textContent!,/as_designed|Behaviour · — → —/);
    if (remove) {
      view.getByText("Behaviour · Not entered → —");
      view.getByText("Default offered · As designed → —");
    } else {
      view.getByText("Behaviour · Not entered → As designed (from proposal)");
      view.getByText("Default offered · As designed");
    }
    view.unmount();
    session.close();
  }
});
