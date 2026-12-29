import { assert, example, act, press, read, screen } from "../model-file/test/window.js";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { trial } from "../../test/session.js";
import { RecordedResults } from "./RecordedResults.js";
import { firstView } from "../result-export/csvTable.js";
import { pendingReply, mount, result, offered, original, second } from "./fixture.js";

example("late success and refusal cannot replace another solve, page or search",async()=>{
  for(const failed of [true,false]){
    const delayed=pendingReply();
    const {sent}=await mount(undefined,args=>args.solve==="job-1" || args.query.offset ? delayed.promise : result(args));
    await read("Project history");
    press("Inspect solve 1.1");
    press("Back to history");
    press("Inspect solve 1.2");
    assert.equal(await read("Recorded rows"),"1–8 of 10");
    press("Next");
    assert.equal(screen.queryByLabelText("Recorded value"),null);
    fireEvent.change(screen.getByLabelText("Find a result"),{target:{value:"b"}});
    assert.equal(await read("Recorded rows"),"1–1 of 1");
    await act(async()=>failed ? delayed.reject(Error("Old error")) : delayed.resolve(result(sent.find(call=>call.name==="read_project_page")!.args)));
    assert.equal(await read("Recorded rows"),"1–1 of 1");
    assert.equal(await read("Recorded solve"),"Second solve");
    assert.equal(screen.queryByRole("alert"),null);
    cleanup();
  }
});

example("a new solve, open revision or session retires both the reading and any error with the same view",async()=>{
  for (const change of ["run","revision","session"]) {
    const a=await trial(offered);
    const b=await trial(offered);
    const view=firstView();
    const next=pendingReply();
    const after=pendingReply();
    const final=pendingReply();
    const requests=[next,after,final];
    let first=true;
    a.session.send=b.session.send=async(_,args)=>{
      if (first) {first=false; return result(JSON.parse(args));}
      return requests.shift()!.promise;
    };
    const session=change==="session" ? b.session : a.session;
    const revision=change==="revision" ? 2 : 1;
    const run=change==="run" ? {...second,state:"model-B",revision:2} : original;
    const props={session:a.session,revision:1,run:original,view,change:()=>{},mark:()=>{}};
    const updated={...props,session,revision,run};
    const panel=render(<RecordedResults {...props}/>);
    assert.equal(await read("Result ID"),"reading-0");
    function waiting(){
      assert.equal(panel.container.firstElementChild?.getAttribute("aria-busy"),"true",change);
      assert.equal(screen.queryByLabelText("Recorded value"),null);
      assert.equal(screen.queryByRole("alert"),null);
    }
    panel.rerender(<RecordedResults {...updated}/>);
    waiting();
    await act(async()=>next.reject(Error("No recorded page")));
    assert.match((await screen.findByRole("alert")).textContent!,/No recorded page/);
    panel.rerender(<RecordedResults {...props}/>);
    waiting();
    panel.rerender(<RecordedResults {...updated}/>);
    waiting();
    await act(async()=>after.resolve(result({...original,query:view})));
    waiting();
    const page=result({...run,query:view},revision);
    page.rows[0].cells[10]="new-source";
    await act(async()=>final.resolve(page));
    assert.equal(await read("Result ID"),"new-source");
    cleanup();
  }
});

example("a page outside the matching rows cannot display an inverted range",async()=>{
  const {session}=await trial(offered);
  session.send=async(_,args)=>result(JSON.parse(args));
  const view={...firstView(),offset:8,filter:{text:"fixed"}};
  render(<RecordedResults session={session} run={original} revision={1} view={view} change={()=>{}} mark={()=>{}}/>);
  await screen.findByRole("alert");
  assert.equal(screen.queryByLabelText("Recorded rows"),null);
});
