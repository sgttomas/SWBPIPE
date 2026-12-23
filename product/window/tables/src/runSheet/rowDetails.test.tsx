import {example,model,node,row,pipe,trial,assert,press,ready,render,screen,button,read,fireEvent,fields,q} from "./test/actions.js";
import {RunSheet} from "./RunSheet.js";
import {details,rowsOf} from "./runSheetView.js";

example("inspect stored rows and follow only their actual sources even after branching",async()=>{
  const first=pipe("leg","a","b");
  first.fields.material={entered:fields("M",undefined,undefined,true)};
  first.fields.name={entered:fields("Riser")};
  first.fields.coating_density={};
  const one=pipe("main","b","c"), two=pipe("side","b","d");
  for (const child of [one,two]) child.fields.material={entered:fields("M","leg","material")};
  const conditions=[row("condition","C"),row("condition","D"),
    row("operating_values","leg.C",{element:"leg",condition:"C",pressure:q(4,"bar")})];
  const state=model([node("a"),node("b","500"),node("c"),node("d"),first,one,two,...conditions,
    row("support","base",{node:"a",family:"anchor"}),row("support","slide",{node:"a",family:"guide"}),
    row("support","pin",{node:"b",family:"other"})]);
  const plain=(record:typeof first)=>details(state,record).map(({label,text,origin})=>[label,text,origin]);
  assert.deepEqual(plain(first),[["Material","M","Entered by assistant · pending"],["Section","S","Entered by person"],
    ["Gauge pressure · C","4 bar","Entered by person"],["from node","a","person"],["to node","b","person"],["name","Riser","person"]]);
  assert.deepEqual(plain(one)[0],["Material","M","Carried from leg"]);
  const t=trial(state);
  render(<RunSheet {...t.props} selected={{id:"leg",kind:"tee"}}/>);
  await ready();
  assert.ok(!screen.queryByText("Add the first element to start a run."));
  assert.deepEqual(screen.getAllByRole("columnheader").map(cell=>cell.textContent),
    ["Element","Kind","From","To","No.","ΔX (m)","ΔY (m)","ΔZ (m)","Material","Section","Supports","Label",""]);
  const rows=screen.getAllByRole("row").slice(1);
  assert.equal(rows[0].getAttribute("aria-selected"),"false");
  assert.deepEqual([...rows[0].children].map(cell=>cell.textContent),["leg","Straight pipe","a","b","500","1","0","0",
    "M","S","base · Anchor, slide · Guide, pin · other","Riser","Details"]);
  assert.equal(rows[0].tabIndex,0);
  assert.ok(!screen.queryByRole("button",{name:"Fit leg"}));
  const inspect=button("Inspect leg");
  inspect.focus();
  fireEvent.keyDown(inspect,{key:"Enter"});
  fireEvent.keyDown(rows[0],{key:"Enter",isComposing:true});
  assert.deepEqual(t.selected,[]);
  press("Inspect leg");
  assert.equal(read("Inspected element"),"leg");
  assert.equal(read("Row kind"),"Straight pipe");
  assert.equal(read("Start node"),"a");
  assert.equal(read("End node"),"b");
  assert.equal(read("Supports at start"),"base · Anchor, slide · Guide");
  assert.equal(read("Supports at end"),"pin · other");
  assert.equal(read("Row label"),"Riser");
  assert.equal(read("Row section"),"S");
  assert.deepEqual(screen.getAllByRole("button",{name:/^Trace /}).map(b=>b.getAttribute("aria-label")),
    ["Trace Material","Trace Section","Trace Gauge pressure · C"]);
  assert.equal(screen.getAllByText("Show use").length,3);
  press("Trace Material");
  assert.equal(read("Carried into"),"main, side");
  assert.deepEqual(rows.map(r=>r.dataset.carried),["false","true","true"]);
  press("Trace Gauge pressure · C");
  assert.equal(read("Carried into"),"No other rows");
  press("Inspect leg");
  assert.ok(screen.queryByLabelText("Inspected element")===null);
  assert.ok(screen.queryByLabelText("Carried into")===null);
  press("Inspect main");
  assert.equal(read("Start node"),"b");
  assert.equal(read("End node"),"c");
  assert.equal(read("Supports at start"),"pin · other");
  assert.equal(read("Supports at end"),"—");
  press("Inspect side");
  assert.equal(read("Start node"),"b");
  assert.equal(read("End node"),"d");
  assert.equal(read("Supports at start"),"pin · other");
  assert.equal(read("Supports at end"),"—");
  press("Inspect main");
  press("Trace Section");
  assert.deepEqual(t.selected,[]);
  fireEvent.click(rows[2]);
  assert.deepEqual(t.selected,[{id:"side",kind:"pipe"}]);
  assert.ok(screen.queryByLabelText("Inspected element")===null);
  assert.ok(screen.queryByLabelText("Carried into")===null);
  assert.equal(t.calls.length,1);
});

example("two supports at the end remain distinct and the start stays free",async()=>{
  const t=trial(model([node("tip"),node("root"),pipe("span","tip","root"),
    row("support","slide",{node:"root",family:"guide"}),row("support","stop",{node:"root",family:"line_stop"})]));
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Inspect span");
  assert.equal(read("Start node"),"tip");
  assert.equal(read("Supports at start"),"—");
  assert.equal(read("End node"),"root");
  assert.equal(read("Supports at end"),"slide · Guide, stop · Line stop");
});

example("replaced pipe spans stay out of the visible rows and absent locations stay unknown",async()=>{
  const joint=row("expansion_joint","flex",{from_node:"start",to_node:"end",replaces_span:"replaced"});
  const flange=row("flange","ring",{from_node:"end",to_node:"next",use_pipe_section:false});
  const sheet=model([node("start"),node("end"),node("next"),pipe("replaced","start","end"),joint,flange,
    pipe("unfinished","unknown","other")]);
  const incomplete={...sheet,geometry:{...sheet.geometry,points:[
    {id:"start",metres:[1,2,3]},{id:"end",metres:[5,0,null]},{id:"next",metres:[0,2,4]},
  ]}};
  const view=rowsOf(incomplete);
  assert.deepEqual(view.map(line=>[line.row.id,line.delta,line.section,line.label]),[
    ["flex",["4","-2","—"],"","end"],["ring",["-5","2","—"],"Without section","next"],
    ["unfinished",["—","—","—"],"S",""],
  ]);
  const t=trial(incomplete);
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Inspect ring");
  assert.equal(read("Row section"),"Without section");
  assert.equal(read("Row label"),"—");
  press("Inspect flex");
  assert.equal(read("Row section"),"—");
});

example("the trace names each chosen column even when its neighbours reach exactly the same rows",async()=>{
  const parent=pipe("top","a","b");
  const next=pipe("next","b","c");
  const columns=[
    ["Installation temperature","installation_temperature",q(19,"degC")],
    ["Insulation thickness","insulation_thickness",q(4,"mm")],
    ["Insulation density","insulation_density",q(32,"kg/m^3")],
    ["Lining thickness","lining_thickness",q(3,"mm")],
    ["Lining density","lining_density",q(900,"kg/m^3")],
    ["Coating thickness","coating_thickness",q(1,"mm")],
    ["Coating density","coating_density",q(810,"kg/m^3")],
  ] as const;
  const pairs=new Map<string,string>();
  for(const [label,key,amount] of columns) {
    parent.fields[key]={entered:fields(amount)};
    next.fields[key]={entered:fields(amount,"top",key)};
    pairs.set(label,amount.value+" "+amount.unit);
  }
  const items=[node("a"),node("b","804"),node("c"),parent,next];
  for(const condition of ["Hot","Cold"]){
    const source=row("operating_values","top."+condition,{element:"top",condition});
    const use=row("operating_values","next."+condition,{element:"next",condition});
    items.push(row("condition",condition),source,use);
    const data=[
      ["Temperature","temperature",q(56,"degC"),"56 degC"],
      ["Gauge pressure","pressure",q(3,"bar"),"3 bar"],
      ["Contents","contents_name","Steam","Steam"],
      ["Contents density","contents_density",q(7,"kg/m^3"),"7 kg/m^3"],
    ] as const;
    for(const [label,field,amount,display] of data){
      source.fields[field]={entered:fields(amount)};
      use.fields[field]={entered:fields(amount,source.id,field)};
      pairs.set(label+" · "+condition,display);
    }
  }
  const t=trial(model(items));
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Inspect top");
  assert.equal(read("Stored end number"),"804");
  assert.deepEqual(["ΔX (m)","ΔY (m)","ΔZ (m)"].map(read),["1","0","0"]);
  assert.ok(!screen.queryByLabelText("Traced field"));
  for(const [label,expected] of pairs){
    assert.equal(read(label),expected);
    press("Trace "+label);
    assert.equal(read("Traced field"),label);
    assert.equal(read("Carried into"),"next");
  }
  press("Inspect next");
  assert.ok(!screen.queryByLabelText("Traced field"));
});

example("the tee shows the stored branch third node and the three unequal signed row offsets",async()=>{
  const tee=row("tee","junction",{from_node:"a",to_node:"b",branch_node:"side"});
  const data=model([node("a"),node("b","912"),node("side"),tee]);
  const sheet={...data,geometry:{...data.geometry,points:[
    {id:"a",metres:[4,2,-1]},{id:"b",metres:[1,7,11]},{id:"side",metres:[7,5,2]},
  ]}};
  const t=trial(sheet);
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Inspect junction");
  assert.equal(read("Stored branch node"),"side");
  assert.equal(read("Stored end number"),"912");
  assert.deepEqual(["ΔX (m)","ΔY (m)","ΔZ (m)"].map(read),["-3","5","12"]);
});

example("pending marks follow native identities, units and origins through confirmation and undo",async()=>{
  const a=node("a"), b=node("b"), span=pipe("leg","a","b");
  const fromLibrary={origin:{kind:"library",file:"Study",version:"2",record:"P1"},
    pending:true,author:"assistant",note:"Sample quantity"};
  b.fields.y={entered:{value:q(1,"ft"),source:fromLibrary}};
  span.fields.name={entered:{value:"Sample",source:{author:"assistant",pending:true,origin:{kind:"proposed",proposal:"A"}}}};
  const t=trial(model([a,b,span]));
  const root=render(<RunSheet {...t.props}/>);
  await ready();
  screen.getByRole("img",{name:/Pending · b · Y 1 ft · Library · assistant · Study · 2 · P1 · Sample quantity/});
  press("Inspect leg");
  screen.getByText("Proposed · assistant · A · pending");
  const confirmed=node("b");
  confirmed.fields.y={entered:{value:q(1,"ft"),source:{...fromLibrary,pending:false,
    confirmation:{by:"person",change:"one"}}}};
  for (const [revision,item] of [[2,confirmed],[3,b]] as const) {
    t.services.set("read_model",()=>model([a,item,span],revision));
    root.rerender(<RunSheet {...t.props} revision={revision}/>);
    await ready();
    assert.equal(!!screen.queryByRole("img",{name:/Pending · b · Y/}),revision===3);
    assert.ok(screen.getAllByRole("img",{name:/Pending · leg · Name Sample · Proposed · assistant · A/}).length);
  }
  assert.deepEqual(t.calls.map(c=>c.name),["read_model","read_model","read_model"]);
});
