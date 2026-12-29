import { act, assert, client, example, fireEvent, identity, page, ready, render, row, screen, waitFor, within } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { locateResult } from "./locateResult.js";
import { outcome, run, service } from "../../test/session.js";
import { useModelSelection, type Location } from "../workspace/modelSelection.js";

async function linkedTable(current=true) {
  const detail={...row(7),cells:row(7).cells.map((v,i)=>i===3?"'-station":v)};
  const {props}=await client((_,args)=>{
    if (args.units!=="si") return page({current,rows:[detail]});
    const si=page({current,rows:[{...detail,cells:detail.cells.map((v,i)=>i===6?"-0.00237505":i===7?"m":v)}]});
    return {...si,columns:si.columns.map(([key,label])=>[key==="unit"?"si_unit":key,label])};
  });
  const session={...props.session,offered:new Map([...props.session.offered,["read_view_array",service("Read")]]),
    send:async (name:string,text:string)=>name==="read_view_array"?
      {identity,current,place:"node",quantity:"Displacement Y",entries:[{
        ordinal:7,row:{id:"row-7",kind:detail.cells[9],entity_ref:"N-7",basis_ref:{ref_type:"load_case",ref_id:"A"}},
      }]}:props.session.send(name,text)};
  return {props,session};
}

example("a linked reading follows display units without changing its ordinal or displaying CSV quoting",async()=>{
  const {props,session}=await linkedTable();
  const links:(Location|undefined)[]=[];
  render(<ResultsPanel {...props} session={session} onLocateResult={value=>links.push(value)}/>);
  fireEvent.click(within(await ready()).getAllByRole("row")[1]);
  await waitFor(()=>assert.equal(links[0]?.reading?.value,"-2.37505 mm"));
  assert.equal(links[0]?.reading?.station,"-station");
  assert.equal(links[0]?.reading?.ordinal,7);
  for (const [value,expected] of [["si","-0.00237505 m"],["stored","-2.37505 mm"]]) {
    fireEvent.change(screen.getByLabelText("Display units"),{target:{value}});
    await waitFor(()=>assert.equal(links.at(-1)?.reading?.value,expected));
    assert.equal(screen.getByLabelText("Shown value").textContent,expected);
    assert.deepEqual(links.at(-1)?.key,{kind:"node",id:"N-7"});
    assert.equal(links.at(-1)?.reading?.ordinal,7);
  }
});

for (const [action, expected] of [
  ["stored","switching back to Stored keeps the next SI update linked"],
  ["sort","sorting still refreshes the linked row"],
  ["filter","filtering out the row retires its label"],
  ["return","returning to the model keeps the reading closed"],
]) {
  example("while an earlier SI reading is pending, "+expected,async()=>{
    const {props,session}=await linkedTable(false);
    const snapshot={...props.snapshot,view:{...props.snapshot.view!,revision:3},
      runs:props.snapshot.runs.map(run=>({...run,outcome:{...run.outcome!,current:false}}))};
    let reads=0;
    let release!:()=>void;
    const held=new Promise<void>(resolve=>{release=resolve;});
    const live={...session,snapshot:()=>snapshot,async send(name:string,text:string){
      if (name==="read_view_array" && ++reads===2) await held;
      const result=await session.send(name,text);
      if (name==="prepare_result_table" && JSON.parse(text).query.filter.text==="absent") {
        return {...result as object,total:0,rows:[]};
      }
      return result;
    }};
    function Window() {
      const nav=useModelSelection(live,snapshot);
      return <>
        <button onClick={nav.returnToModel}>Return to model</button>
        <output aria-label="Linked value">{nav.request?.reading?.value ?? "none"}</output>
        <ResultsPanel {...props} session={live} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
      </>;
    }
    render(<Window/>);
    const change=async(label:string,value:string)=>{
      fireEvent.change(screen.getByLabelText(label),{target:{value}});
      await ready();
    };
    const linked=()=>screen.getByLabelText("Linked value").textContent;
    fireEvent.click(within(await ready()).getAllByRole("row")[1]);
    await waitFor(()=>assert.equal(linked(),"-2.37505 mm"));
    await change("Display units","si");
    await waitFor(()=>assert.equal(reads,2));
    assert.equal(screen.getByLabelText("Shown value").textContent,"-0.00237505 m");
    if (action==="stored") await change("Display units","stored");
    if (action==="sort") fireEvent.click(screen.getByLabelText("Sort by Entity"));
    if (action==="filter") await change("Search results","absent");
    if (action==="return") fireEvent.click(screen.getByText("Return to model"));
    await ready();
    await act(async()=>release());
    if (action==="stored") {
      assert.equal(linked(),"-2.37505 mm");
      await change("Display units","si");
    }
    if (action==="return" || action==="filter") {
      assert.equal(linked(),"none");
      if (action==="filter") await change("Search results","");
      await change("Display units","stored");
      assert.equal(linked(),"none");
    } else {
      await waitFor(()=>assert.equal(linked(),"-0.00237505 m"));
      assert.ok(reads>=3);
    }
  });
}

example("a model-only flexibility reading selects its bend without inventing a case",async()=>{
  const kind="curved_bend_macro_element_review";
  const entity="component:4:pipe";
  const detail={...row(67),sign:"Flexibility factor.",value:5,cells:["Flexibility",entity,"unstated","pipe","local","flexibility",
    "5.00000","unitless","5 unitless",kind,"bend-reading","Flexibility factor."]};
  const {props}=await client(()=>page({rows:[detail]}));
  const session={...props.session,offered:new Map([...props.session.offered,["read_view_array",service("Read")]]),
    send:async(name:string,text:string)=>{
      if(name!=="read_view_array") return props.session.send(name,text);
      assert.deepEqual(JSON.parse(text).basis,{model:true});
      return {identity,current:true,place:"member",quantity:"Flexibility",names:{[entity]:{kind:"bend"}},
        entries:[{ordinal:67,row:{id:"bend-reading",kind,entity_ref:entity,metadata:{location:"pipe"}}}]};
    }};
  const links:(Location|undefined)[]=[];
  render(<ResultsPanel {...props} session={session} onLocateResult={value=>links.push(value)}/>);
  fireEvent.click(within(await ready()).getAllByRole("row")[1]);
  await waitFor(()=>assert.deepEqual(links[0]?.key,{kind:"bend",id:"pipe"}));
  assert.equal(links[0]?.basis,undefined);
  assert.equal(links[0]?.reading?.ordinal,67);
  assert.equal(links[0]?.reading?.value,"5.00000 unitless");
});

example("a solver component cannot lead to another member at the same published station",async()=>{
  const kind="component_equal_factor_intensified_bending_stress_v1";
  const entity="component:5:elbow";
  const detail={...row(17),sign:"Unsigned bending stress.",cells:["Stress",entity,"load_case:A","end_j","local","bending","11.0000",
    "MPa","11 MPa",kind,"end-reading","Unsigned bending stress."]};
  const names=(member:string)=>({[entity]:{kind:"bend",member}});
  const table={...page({rows:[detail]}),names:names("elbow")};
  const {session}=await client();
  const locate=(member:string)=>locateResult({...session,send:async()=>({
    identity,current:true,place:"member",quantity:"Stress",names:names(member),
    entries:[{ordinal:17,row:{id:"end-reading",kind,entity_ref:entity,
      basis_ref:{ref_type:"load_case",ref_id:"A"},metadata:{location:"end_j"}}}],
  })},table,detail,identity.revision);
  const linked=await locate("elbow");
  assert.deepEqual(linked?.key,{kind:"bend",id:"elbow"});
  assert.equal(linked?.reading?.station,"end_j");
  await assert.rejects(locate("other"),/no matching record/);
});

for (const mixed of [false,true]) {
  example("a bend input stays selected through drawing feedback and unit changes on a "+(mixed?"mixed":"filtered")+" page",async()=>{
    const kind="curved_bend_macro_element_review";
    const entity="component:4:pipe";
    const bend={...row(67),sign:"Flexibility factor.",value:5,cells:["Flexibility",entity,"unstated","pipe","local","flexibility",
      "5.00000","unitless","5 unitless",kind,"bend-reading","Flexibility factor."]};
    const stress={...row(66),sign:"Positive normal stress is tension.",value:42,cells:["Stress","pipe","load_case:A","end_i","local","axial",
      "42.0000","MPa","42 MPa","element_local_axial_normal_stress","stress-reading","Positive normal stress is tension."]};
    const rows=mixed ? [stress,bend] : [bend];
    const names={[entity]:{kind:"bend",member:"pipe"}};
    const {props}=await client((_,args)=>{
      const table=page({rows,total:rows.length});
      return {...table,names,columns:table.columns.map(([key,label])=>
        [args.units==="si" && key==="unit" ? "si_unit" : key,label])};
    });
    let reads=0;
    const session={...props.session,offered:new Map([...props.session.offered,["read_view_array",service("Read")]]),
      send:async(name:string,text:string)=>{
        if(name!=="read_view_array") return props.session.send(name,text);
        reads++;
        assert.deepEqual(JSON.parse(text).basis,{model:true});
        return {identity,current:true,place:"member",quantity:"Flexibility",names,
          entries:[{ordinal:67,row:{id:"bend-reading",kind,entity_ref:entity,metadata:{location:"pipe"}}}]};
      }};
    function Window() {
      const nav=useModelSelection(session,props.snapshot);
      return <>
        <output aria-label="Drawing">{nav.selected?.kind}/{nav.selected?.id}/{nav.request?.reading?.ordinal}</output>
        <ResultsPanel {...props} session={session} selected={nav.selected} onLocateResult={nav.locate}/>
      </>;
    }
    render(<Window/>);
    fireEvent.click(within(await ready()).getAllByRole("row").at(-1)!);
    await waitFor(()=>assert.equal(screen.getByLabelText("Drawing").textContent,"bend/pipe/67"));
    for (const [i,value] of ["stored","si","stored"].entries()) {
      if (i) fireEvent.change(screen.getByLabelText("Display units"),{target:{value}});
      const table=await ready();
      await waitFor(()=>assert.equal(reads,i+1));
      assert.equal(screen.getByLabelText("Shown value").textContent,"5.00000 unitless");
      assert.match(within(table).getByRole("row",{selected:true}).textContent!,/bend-reading/);
    }
  });
}

for (const current of [true,false]) {
  example("changing units after returning from a "+(current?"current":"past")+" reading keeps the model open",async()=>{
    const {props,session}=await linkedTable(current);
    const snapshot={...props.snapshot,view:{...props.snapshot.view!,revision:current?2:3},
      runs:props.snapshot.runs.map(run=>({...run,outcome:{...run.outcome!,current}}))};
    const live={...session,snapshot:()=>snapshot};
    function Window() {
      const nav=useModelSelection(live,snapshot);
      return <>
        <button onClick={nav.returnToModel}>Return to model</button>
        <output aria-label="Drawing">{nav.request?.reading?.value ?? "model"}</output>
        <ResultsPanel {...props} session={live} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
      </>;
    }
    render(<Window/>);
    fireEvent.click(within(await ready()).getAllByRole("row")[1]);
    const drawing=()=>screen.getByLabelText("Drawing").textContent;
    await waitFor(()=>assert.equal(drawing(),"-2.37505 mm"));
    fireEvent.click(screen.getByRole("button",{name:"Return to model"}));
    assert.equal(drawing(),"model");
    fireEvent.change(screen.getByLabelText("Display units"),{target:{value:"si"}});
    await waitFor(()=>assert.equal(screen.getByLabelText("Shown value").textContent,"-0.00237505 m"));
    assert.equal(drawing(),"model");
  });
}

example("a record outside the page never marks the first result, even after a new page request",async()=>{
  const {props}=await linkedTable();
  const other={kind:"pipe",id:"off-page"};
  const ui=render(<ResultsPanel {...props} selected={other}/>);
  const marks=async()=>within(await ready()).queryAllByRole("row",{selected:true}).length;
  assert.equal(await marks(),0);
  ui.rerender(<ResultsPanel {...props} selected={{kind:"node",id:"N-7"}}/>);
  assert.equal(await marks(),1);
  ui.rerender(<ResultsPanel {...props} selected={other}/>);
  assert.equal(await marks(),0);
  fireEvent.change(screen.getByLabelText("Display units"),{target:{value:"si"}});
  assert.equal(await marks(),0);
  assert.match((await ready()).textContent!,/-0.00237505/);
  fireEvent.click(screen.getByRole("button",{name:"Sort by Entity"}));
  assert.equal(await marks(),0);
});

example("changing or clearing an external selection leaves no unrelated row marked",async()=>{
  const {props}=await client(()=>page({rows:[row(7)]}));
  const matching={kind:"node",id:"N-7"};
  const ui=render(<ResultsPanel {...props} selected={matching}/>);
  const table=await ready();
  for (const selected of [{kind:"pipe",id:"off-page"},undefined]) {
    ui.rerender(<ResultsPanel {...props} selected={matching}/>);
    assert.equal(within(table).getAllByRole("row",{selected:true}).length,1);
    ui.rerender(<ResultsPanel {...props} selected={selected}/>);
    assert.equal(within(table).queryAllByRole("row",{selected:true}).length,0);
    assert.equal(screen.queryByLabelText("Shown value"),null);
    assert.equal(within(table).getAllByRole("row")[1].tabIndex,0);
  }
});

example("the last chosen number owns the drawing, and totals release its location", async () => {
  const detail = row(7);
  const aggregate = {...row(8), cells: [...row(8).cells]};
  aggregate.cells[1] = "case-total";
  aggregate.cells[9] = "combined";
  const pending: ((array: unknown) => void)[] = [];
  const {props} = await client(() => page({rows: [detail, aggregate], total: 2}));
  const session = {...props.session,
    offered: new Map([...props.session.offered, ["read_view_array",service("Read the selected result")]]),
    send: (name: string, text: string) => name === "read_view_array"
      ? new Promise(resolve => pending.push(resolve)) : props.session.send(name,text),
  };
  const selected: (Location | undefined)[] = [];
  render(<ResultsPanel {...props} session={session} onLocateResult={target => selected.push(target)}/>);
  const [, first, total] = within(await ready()).getAllByRole("row");
  const array = {identity,current:true,place:"node",quantity:"Nodal displacement Y",entries:[{
    ordinal:7, row:{id:"row-7",entity_ref:"N-7",kind:detail.cells[9],basis_ref:{ref_type:"load_case",ref_id:"A"}},
  }]};
  fireEvent.click(first);
  await act(async () => pending.shift()!(array));
  assert.deepEqual(selected[0]?.key,{kind:"node",id:"N-7"});
  assert.equal(selected[0]?.reading?.value,"-2.37505 mm");
  fireEvent.click(first);
  fireEvent.keyDown(total,{key:"Enter"});
  const [late, latest] = pending.splice(0);
  await act(async () => latest({...array,place:"case",entries:[]}));
  assert.ok(screen.getByText("This reading has no location on the drawing."));
  await act(async () => late(array));
  assert.equal(selected.length,2);
  assert.equal(selected[1],undefined);
});

for (const current of [true, false]) {
  for (const origin of ["model", "result"]) {
    example("first unsuccessful lookup keeps details after a " + origin + " pick with current=" + current, async () => {
      const first = row(7);
      const unavailable = { ...row(8), sign: "Case sign.", value: -3.5, cells: [...row(8).cells] };
      unavailable.cells[0] = "Case quantity";
      unavailable.cells[6] = "-3.50000";
      unavailable.cells[8] = "-3.5 mm";
      unavailable.cells[9] = "case_kind";
      unavailable.cells[11] = unavailable.sign;
      const blank = { ...row(9), value: null, cells: row(9).cells.map((cell, i) => i === 6 || i === 8 ? "" : cell) };
      const { props } = await client(() => page({ current, rows: [first, unavailable, blank], total: 3 }));
      const snapshot = { ...props.snapshot,
        runs: props.snapshot.runs.map(run => ({ ...run, outcome: { ...run.outcome!, current } })) };
      let missing = false;
      const session = { ...props.session, snapshot: () => snapshot,
        offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
        send: async (name: string, text: string) => {
          if (name !== "read_view_array") return props.session.send(name, text);
          const kind = JSON.parse(text).kind;
          const common = { identity, current: true, quantity: first.cells[0] };
          if (kind === "case_kind") return { ...common, place: missing ? "node" : "case", entries: [] };
          return { ...common, place: "node", entries: [{ ordinal: 7, row: { kind, id: "row-7",
            entity_ref: "N-7", basis_ref: { ref_type: "load_case", ref_id: "A" } } }] };
        },
      };
      function Window() {
        const nav = useModelSelection(session, snapshot);
        return <>
          <button onClick={() => nav.pick({ kind: "node", id: "N-7" })}>Pick node</button>
          <button onClick={() => nav.locate(undefined)}>Clear selection</button>
          <output aria-label="Live selection">{nav.selected?.id}</output>
          <output aria-label="Linked reading">{nav.request?.reading?.ordinal}</output>
          <ResultsPanel {...props} session={session} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
        </>;
      }
      render(<Window/>);
      const [, drawable, other, absent] = within(await ready()).getAllByRole("row");
      const value = (name: string) => screen.getByLabelText(name).textContent;
      for (missing of [false, true]) {
        fireEvent.click(origin === "model" ? screen.getByText("Pick node") : drawable);
        await waitFor(() => assert.equal(value("Live selection"), "N-7"));
        assert.equal(value("Linked reading"), origin === "result" ? "7" : "");
        fireEvent.click(other);
        await waitFor(() => assert.equal(value("Live selection"), ""));
        assert.equal(value("Linked reading"), "");
        assert.equal(value("Quantity"), "Case quantity");
        assert.equal(value("Shown value"), "-3.50000 mm");
        assert.ok(screen.getByText("row-8", { selector: "dd" }));
        assert.equal(value("Sign convention"), "Case sign.");
        assert.equal(value("Result location"), missing ? "The selected reading is missing or ambiguous in the solved model." :
          "This reading has no location on the drawing.");
        assert.equal(other.getAttribute("aria-selected"), "true");
      }
      fireEvent.click(drawable);
      await waitFor(() => assert.equal(value("Linked reading"), "7"));
      fireEvent.click(absent);
      await waitFor(() => assert.equal(value("Live selection"), ""));
      assert.equal(value("Shown value"), "No numeric value");
      assert.equal(value("Result location"), "This reading has no location on the drawing.");
      fireEvent.click(screen.getByText("Pick node"));
      assert.equal(screen.queryByLabelText("Result location"), null);
      fireEvent.click(screen.getByText("Clear selection"));
      if (current) assert.equal(screen.queryByLabelText("Shown value"), null);
    });
  }
}

example("a current case total releases both the earlier drawing and live pick on the first click", async () => {
  const old = { solve: "earlier", revision: 1, state: "state-1" };
  const detail = row(7);
  const sign = "A count of completed iterations or remaining state changes, as labelled.";
  const total = { ordinal: 8, value: 3, sign, sources: [], cells: [
    "Nonlinear support active set iteration count", "nonlinear_supports", "load_case:A", "load_case",
    "solver_iteration", "active_set_iteration_count", "3.00000", "count", "3 count",
    "nonlinear_support_active_set_iteration_count", "case-total", sign,
  ] };
  const { props } = await client((_, args) => args.solve === old.solve
    ? page({ identity: old, current: false, rows: [detail] }) : page({ rows: [total] }));
  const snapshot = { ...props.snapshot, runs: [...props.snapshot.runs, run(outcome(old.solve, old.revision), false)] };
  const session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string) => {
      if (name !== "read_view_array") return props.session.send(name, text);
      const { solve, kind } = JSON.parse(text);
      if (solve === identity.solve) return { identity, current: true, place: "case", entries: [] };
      return { identity: old, current: false, place: "node", quantity: detail.cells[0],
        entries: [{ ordinal: 7, row: { kind, id: "row-7", entity_ref: "N-7",
          basis_ref: { ref_type: "load_case", ref_id: "A" } } }] };
    },
  };
  function Window() {
    const nav = useModelSelection(session, snapshot);
    return <>
      <button onClick={() => nav.pick({ kind: "node", id: "N" })}>Pick N</button>
      <output aria-label="Live selection">{nav.selected?.id}</output>
      <output aria-label="Linked reading">{nav.request?.reading?.ordinal}</output>
      <ResultsPanel {...props} session={session} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Window/>);
  const value = (name: string) => screen.getByLabelText(name).textContent;
  const switchTo = (solve: string) => fireEvent.change(screen.getByLabelText("Result solve"), { target: { value: solve } });
  await ready();
  fireEvent.click(screen.getByText("Pick N"));
  switchTo(old.solve);
  fireEvent.click(within(await ready()).getAllByRole("row")[1]);
  await waitFor(() => assert.equal(value("Linked reading"), "7"));
  assert.equal(value("Live selection"), "N");
  switchTo(identity.solve);
  const target = within(await ready()).getAllByRole("row")[1];
  assert.equal(value("Linked reading"), "7");
  assert.equal(value("Live selection"), "N");
  fireEvent.click(target);
  assert.equal((await screen.findByLabelText("Result location")).textContent, "This reading has no location on the drawing.");
  assert.equal(value("Linked reading"), "");
  assert.equal(value("Component"), "active_set_iteration_count");
  assert.equal(value("Shown value"), "3.00000 count");
  assert.deepEqual([value("Live selection"), target.getAttribute("aria-selected")], ["", "true"]);
});
