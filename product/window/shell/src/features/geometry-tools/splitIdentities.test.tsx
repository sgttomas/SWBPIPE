import {assert,click,convert,enter,fireEvent,it,node,pipe,props,row,screen,trial,within} from "./trial.js";
import {emptySplitPartsRequest,planSplitIntoParts} from "./splitIntoParts.js";

const picker = (name:string) => screen.getByRole("combobox",{name}) as HTMLSelectElement;
function choose(name:string, text:string) {
  const field=picker(name);
  const options=[...field.options].filter(option=>option.label===text);
  assert.equal(options.length,1,name+" · "+text);
  field.selectedIndex=options[0].index;
  fireEvent.change(field);
}

const spaced='"run\\u0020\\u00201"', start='"start\\r1"', invisible='"\\ufeff"';
const parts = () => [
  node("start\r1",0,0,0),node("end",12,0,0),node("start 1",2,0,0),
  ...["run 1","run  1",spaced,"Choose…","\ufeff",invisible].map(id=>pipe(id,"start\r1","end")),
  row("bend","marker",{from_node:"end"}),
];
function fill() {
  enter("Number of equal parts","3");
  enter("New node ID pattern",'"start\\r{k}"');
  enter("New node label pattern","Choose…");
  enter("New pipe ID pattern",'"run\\u0020\\u0020{k}"');
  enter("New pipe label pattern","Span {k}");
  enter("First number","1");
  enter("Number step","2");
  enter("Source note for new labels","Invented split");
}
const cells = (table:HTMLElement) => [...table.querySelectorAll("tbody tr")].map(tr=>
  within(tr as HTMLElement).getAllByRole("cell").map(cell=>cell.textContent));

it("distinguishes eligible pipes and their endpoints, including prompt and literal lookalikes",async () => {
  const {calls}=trial(undefined,props(parts()));
  choose("Geometry tool","equal parts");
  await screen.findByText("Choose the pipe to split.");
  const field=picker("Pipe to split");
  assert.equal(field.selectedIndex,0);
  assert.deepEqual([...field.options].map(o=>o.label),
    ["Choose…","run 1",spaced,JSON.stringify(spaced),'"Choose…"',invisible,JSON.stringify(invisible)]);
  for (const label of [JSON.stringify(spaced),spaced,'"Choose…"',invisible,JSON.stringify(invisible)]) {
    choose("Pipe to split",label);
    assert.equal(screen.getByLabelText(label+" · From node").textContent,start);
  }
  await screen.findByText(/Number of parts must be a whole number/);
  assert.equal(calls.length,0);
});

it("keeps the original pipe and start distinct from literal generated IDs without changing the batch",async () => {
  const {calls}=trial(undefined,{...props(parts().filter(r=>r.id!==spaced)),selected:{kind:"pipe",id:"run  1"}});
  choose("Geometry tool","equal parts");
  await screen.findByText("Choose the pipe to split.");
  await click("Use selected pipe");
  fill();
  const pieces=await screen.findByTestId("split-parts-pieces");
  const next='"start\\r3"', tail='"run\\u0020\\u00203"';
  assert.deepEqual(cells(pieces),[
    [spaced,start,JSON.stringify(start)],
    [JSON.stringify(spaced),JSON.stringify(start),JSON.stringify(next)],
    [JSON.stringify(tail),JSON.stringify(next),"end"],
  ]);
  assert.deepEqual(cells(screen.getByTestId("split-parts-nodes")),[
    ["1",JSON.stringify(start),"Choose…","4","0","0"],["2",JSON.stringify(next),"Choose…","8","0","0"],
  ]);
  assert.equal(calls.length,0);
  await click("Split into equal parts");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments).filter(a=>"split" in a),[
    {target:"run  1",split:{fraction:1/3,new_node:start,new_pipe:spaced}},
    {target:spaced,split:{fraction:0.5,new_node:next,new_pipe:tail}},
  ]);
});

it("names the missing pipe, endpoint, coordinate and conflicting identity precisely",async () => {
  const request={...emptySplitPartsRequest("run  1"),parts:"2",nodeIdPattern:"N{k}",nodeLabelPattern:"N",
    pipeIdPattern:"P{k}",pipeLabelPattern:"P",firstNumber:"1",step:"1",provenance:"Invented"};
  const source=pipe(request.pipeId,"start\r1","end");
  assert.deepEqual(await Promise.all([
    planSplitIntoParts([],request,convert),
    planSplitIntoParts([source],request,convert),
    planSplitIntoParts([source,row("node","start\r1")],request,convert),
    planSplitIntoParts(parts(),{...request,pipeIdPattern:"run  {k}"},convert),
  ]),[
    {ok:false,reason:"Pipe "+spaced+" does not resolve to a pipe."},
    {ok:false,reason:"Unknown endpoint "+start+"."},
    {ok:false,reason:"Enter "+start+" X with its unit."},
    {ok:false,reason:spaced+" is already used in the model or in this split."},
  ]);
});

it("shows only the verified reconnect example and leaves the source unselected",async () => {
  const attempts:unknown[]=[];
  const {calls}=trial(undefined,{...props([node("a",0,0,0),node("b",1,0,0),node("c",2,0,0),
    node("\ufeff",3,0,0),pipe("run  1","a","b"),pipe("run 1","a","c")]),read:async(name,args)=>{
      assert.equal(name,"check_changes");
      const [change]=args.changes as {arguments:unknown}[];
      attempts.push(change.arguments);
      if(attempts.length===1)throw Error("Blocked attachment");
      return {};
    }});
  choose("Geometry tool","reconnect");
  await click("Find a reconnect example");
  assert.equal(attempts.length,2);
  assert.deepEqual(attempts,["c","\ufeff"].map(node=>({target:"run  1",connection:{end:"to",previous:"b",node}})));
  screen.getByText("Example only · Move the to end of "+spaced+" to "+invisible+".");
  assert.equal(picker("Source pipe run").selectedIndex,0);
  assert.equal(screen.queryByRole("button",{name:"Commit Reconnect pipe"}),null);
  assert.equal(calls.length,0);
});

it("stops after 32 rejected candidates without suggesting or selecting any",async () => {
  const nodes=Array.from({length:36},(_,i)=>node("n"+i,i,0,0));
  let attempts=0;
  const {calls}=trial(undefined,{...props([...nodes,pipe("Choose…","n0","n1")]),read:async()=>{
    attempts++;
    throw Error("Blocked attachment");
  }});
  choose("Geometry tool","reconnect");
  await click("Find a reconnect example");
  assert.equal(attempts,32);
  screen.getByText("No verified reconnect example among 32 candidates.");
  assert.equal(picker("Source pipe run").selectedIndex,0);
  assert.equal(calls.length,0);
});

it("keeps all seven pipe choices distinct in Current and both ends of each split preview",async () => {
  const pairs=[
    ["run 1","run 1"],["run  1",spaced],["run\r1",'"run\\r1"'],["Choose…",'"Choose…"'],["\ufeff",invisible],
    ["run\ufff91",'"run\\ufff91"'],["run\u{13430}1",'"run\\ud80d\\udc301"'],
  ];
  const records=pairs.flatMap(([id])=>[node("in"+id,0,0,0),node("out"+id,12,0,0),pipe(id,"in"+id,"out"+id)]);
  const {calls}=trial(undefined,props(records));
  choose("Geometry tool","equal parts");
  await screen.findByText("Choose the pipe to split.");
  assert.deepEqual([...picker("Pipe to split").options].map(o=>o.label),["Choose…",...pairs.map(([,label])=>label)]);
  fill();
  for (const [id,label] of pairs) {
    const end = (prefix:string) => id==="Choose…" ? prefix+id : label.startsWith('"') ? '"'+prefix+label.slice(1) : prefix+label;
    choose("Pipe to split",label);
    assert.equal(screen.getByLabelText(label+" · From node").textContent,end("in"));
    assert.equal(screen.getByLabelText(label+" · To node").textContent,end("out"));
    const pieces=cells(await screen.findByTestId("split-parts-pieces"));
    assert.deepEqual([pieces[0][0],pieces[0][1],pieces[2][2]],[label,end("in"),end("out")]);
  }
  assert.equal(calls.length,0);
});
