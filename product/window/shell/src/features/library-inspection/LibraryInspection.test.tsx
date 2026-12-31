import "../../test/dom.js";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { afterEach, test } from "node:test";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Window } from "../../Window.js";
import { trial, service, view } from "../../test/session.js";
import { Commands } from "../../Commands.js";
import { registerPanels } from "../../panels.js";
import panel, { LibraryInspection } from "./LibraryInspection.js";

afterEach(cleanup);

// Why: Sharing the capture with the native chooser test keeps the diagnostic text tied to actual replies.
const diagnostics = JSON.parse(readFileSync(
  new URL("../tests/fixtures/library-diagnostics.json",import.meta.resolve("@swbpipe/app")),"utf8"));

function sample(value = 7.25) {
  return {
    file:"Trial.json", version:"A", content_sha256:(value === 7.25 ? "a" : "b").repeat(64),
    records:[
      {name:"Finch",kind:"section",family:null,values:[
        {field:"wall_thickness",value,unit:"mm",source:"Invented drawing",dof:null},
        {field:"outside_diameter",value:4,unit:"in",source:"Invented gauge",dof:null},
      ]},
      {name:"Plover",kind:"hanger",family:"variable_spring_hanger",values:[
        {field:"spring_stiffness",value:100,unit:"N/m",source:"Invented rate",dof:"UZ"},
      ]},
    ],
    unreadable:[{name:"Sora",reason:"Invalid travel unit"}],
  };
}
const capabilities = {open_library:service("Inspect library")};
const choose = () => fireEvent.click(screen.getByRole("button",{name:"Open library"}));

test("inspect a fresh personal choice and report failed or cancelled choices distinctly", async () => {
  const answers = [sample(), null, sample(8), Error("Cannot read new file"), {...sample(),records:[]}];
  const {session,calls} = await trial(capabilities, () => {
    const answer = answers.shift();
    if (answer instanceof Error) throw answer;
    return answer;
  });
  render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.equal(calls.some(c=>c.name==="open_library"),false);
  choose();
  assert.equal((await screen.findByLabelText("Library file")).textContent,"Trial.json");
  assert.equal(screen.getByLabelText("Library version").textContent,"A");
  assert.equal(screen.getByLabelText("wall thickness").textContent,"7.25 mm");
  assert.equal(screen.getByLabelText("spring stiffness").textContent,"100 N/m · UZ");
  assert.ok(screen.getByText("Invented drawing"));
  assert.ok(screen.getByText("Invented gauge"));
  assert.match(screen.getByRole("alert").textContent!,/Sora.*Invalid travel unit/);
  fireEvent.change(screen.getByRole("searchbox"),{target:{value:"spring"}});
  assert.equal(screen.queryByText("Finch"),null);
  choose();
  await screen.findByText(/Open cancelled/);
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,"a".repeat(64));
  choose();
  await screen.findByText("8 mm");
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,"b".repeat(64));
  choose();
  await screen.findByText("Cannot read new file");
  assert.equal(screen.queryByLabelText("Library file"),null);
  choose();
  await screen.findByText("0 readable · 1 unreadable");
  assert.equal(screen.getByLabelText("Library file").textContent,"Trial.json");
  assert.equal(screen.queryByText("8 mm"),null);
  const choices = calls.filter(call=>call.name==="open_library");
  assert.equal(choices.length,5);
  for (const {source} of choices) {
    assert.deepEqual(JSON.parse(source).arguments,{});
    assert.deepEqual(JSON.parse(source).expected,{model:1});
  }
});

test("the command and panel share only their own window's latest completed inspection",async()=>{
  const {session} = await trial(capabilities, () => sample());
  const {directCommands} = registerPanels([panel]);
  const commands = render(<Commands session={session} directCommands={directCommands}/>);
  fireEvent.click(screen.getByRole("button",{name:"Commands"}));
  fireEvent.click(screen.getByRole("menuitem",{name:"Open library"}));
  await screen.findByText("Trial.json · A");
  commands.unmount();
  const show = render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  assert.equal(screen.getByLabelText("Library file").textContent,"Trial.json");
  const other = await trial(capabilities,()=>null);
  show.rerender(<LibraryInspection session={other.session} snapshot={other.session.snapshot()} close={()=>{}}/>);
  assert.equal(screen.queryByLabelText("Library file"),null);
});

test("an outstanding choice excludes a second, and malformed answers cannot stand in for a snapshot",async()=>{
  let finish: (reply: unknown)=>void;
  const {session,calls} = await trial(capabilities,()=>new Promise(resolve=>{finish=resolve;}));
  render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  choose();
  choose();
  assert.equal(calls.filter(c=>c.name==="open_library").length,1);
  await act(async()=>finish({...sample(),file:"folder/file.json"}));
  assert.match(screen.getByRole("alert").textContent!,/Incomplete library response/);
  assert.equal(screen.queryByLabelText("Library file"),null);
});

async function inspect(...answers: unknown[]) {
  const {session} = await trial(capabilities, () => answers.shift());
  render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  await act(async()=>choose());
}

const search = (value:string) => fireEvent.change(screen.getByRole("searchbox"),{target:{value}});

for (const {name,caption,queries} of [
  {name:"Plover",caption:"Hanger hardware · variable spring hanger",queries:["variable_spring","variable spring","VARIABLE SPRING HANGER"]},
  {name:"Robin",caption:"Component · expansion joint",queries:["expansion_joint","expansion joint"]},
]) {
  test("search by token or displayed family finds "+caption,async()=>{
    const file=sample();
    const joint={name:"Robin",kind:"component",family:"expansion_joint",values:[
      {field:"end_i_offset_x",value:5,unit:"mm",source:"Invented offset",dof:null},
    ]};
    await inspect({...file,records:[...file.records,joint]});
    for (const value of queries) {
      search(value);
      assert.deepEqual(screen.queryAllByRole("heading").map(h=>h.textContent),[name],value);
      screen.getByText(caption);
    }
    search("wrong family");
    screen.getByText("No matching records.");
  });
}

const escaped = String.raw`(escaped) "\uFEFF"`;
for (const location of ["version","source","readable","unreadable"]) {
  test("a native U+FEFF "+location+" stays visible alongside the other records",async()=>{
    const file=sample();
    if (location==="version") file.version="\uFEFF";
    if (location==="source") file.records[0].values[0].source="\uFEFF";
    if (location==="readable") file.records[0].name="\uFEFF";
    if (location==="unreadable") file.unreadable[0].name="\uFEFF";
    await inspect(file,null);
    screen.getByText("2 readable · 1 unreadable");
    assert.equal(screen.getByLabelText("Library SHA-256").textContent,file.content_sha256);
    if (location==="version") assert.equal(screen.getByLabelText("Library version").textContent,escaped);
    if (location==="source") screen.getByText(escaped);
    if (location==="unreadable") assert.ok(screen.getByRole("alert").textContent!.includes(escaped));
    if (location==="readable") {
      for (const query of ["\uFEFF","\\uFEFF"]) {
        search(query);
        assert.equal(screen.getByRole("heading").textContent,escaped);
      }
    }
    await act(async()=>choose());
    screen.getByText(/Open cancelled/);
    screen.getByText(escaped);
    assert.equal(screen.getByLabelText("Library SHA-256").textContent,file.content_sha256);
  });
}

test("U+0085 is native whitespace, including at the edge of a readable record name",async()=>{
  const source=sample(), readable=sample(), padded=sample(), unreadable=sample();
  source.records[0].values[0].source="\u0085";
  readable.records[0].name="\u0085";
  padded.records[0].name="\u0085Finch";
  unreadable.unreadable[0].name="\u0085";
  await inspect(sample(), {...sample(),version:"\u0085"},source,readable,padded,unreadable);
  for (const label of ["version","source","readable","padded","unreadable"]) {
    await act(async()=>choose());
    assert.match(screen.getByRole("alert").textContent!,/Incomplete library response/,label);
    assert.equal(screen.queryByLabelText("Library file"),null);
  }
});

test("the model filename rule rejects both blanks and padded dot names without trimming valid labels",async()=>{
  const names=["\u0085","\uFEFF","\u0085.\uFEFF","\uFEFF..\u0085","..","dir\\file"];
  await inspect({...sample(),file:"  Bird.json  "},...names.map(file=>({...sample(),file})));
  assert.equal(screen.getByLabelText("Library file").textContent,"  Bird.json  ");
  for (const name of names) {
    await act(async()=>choose());
    assert.match(screen.getByRole("alert").textContent!,/Incomplete library response/,JSON.stringify(name));
    assert.equal(screen.queryByLabelText("Library file"),null);
  }
});

test("native labels with U+0085 retain their content and a late reply cannot replace another session",async()=>{
  let finish: (reply:unknown)=>void;
  const first=await trial(capabilities,()=>new Promise(resolve=>{finish=resolve;}));
  const view=render(<LibraryInspection session={first.session} snapshot={first.session.snapshot()} close={()=>{}}/>);
  choose();
  const current=sample();
  current.version="\u0085A ";
  current.records[0].values[0].source="Gauge\u0085E";
  current.unreadable[0].name="\u0085Pine";
  const other=await trial(capabilities,()=>current);
  view.rerender(<LibraryInspection session={other.session} snapshot={other.session.snapshot()} close={()=>{}}/>);
  await act(async()=>choose());
  await act(async()=>finish(sample(9)));
  assert.equal(screen.getByLabelText("Library version").textContent,String.raw`(escaped) "\u0085A "`);
  screen.getByText(String.raw`(escaped) "Gauge\u0085E"`);
  assert.ok(screen.getByRole("alert").textContent!.includes(String.raw`(escaped) "\u0085Pine"`));
  assert.equal(screen.getByLabelText("wall thickness").textContent,"7.25 mm");
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,current.content_sha256);
});

test("an embedded NUL in a diagnostic name or source note is visible without altering the snapshot",async()=>{
  const file=sample();
  file.unreadable=[{name:"Fi\0nch",reason:"Invalid record name"}];
  file.records[0].values[0].source="Gauge\0E";
  const literal=sample(8);
  literal.records[0].name="Fi\\u0000nch";
  literal.records[0].values[0].source="Gauge\\u0000E";
  await inspect(file,null,literal);
  screen.getByRole("heading",{name:"Finch"});
  await act(async()=>choose());
  screen.getByText(/Open cancelled/);
  screen.getByText(String.raw`(escaped) "Fi\u0000nch"`);
  screen.getByText(String.raw`(escaped) "Gauge\u0000E"`);
  assert.equal(file.unreadable[0].name,"Fi\0nch");
  assert.equal(file.records[0].values[0].source,"Gauge\0E");
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,file.content_sha256);
  await act(async()=>choose());
  screen.getByRole("heading",{name:"Fi\\u0000nch"});
  screen.getByText("Gauge\\u0000E");
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,literal.content_sha256);
});

test("native diagnostic reasons remain distinct after cancelling the next choice",async()=>{
  await inspect(diagnostics.reply,null);
  const reasons = () => screen.getAllByRole("listitem").map(item=>item.textContent);
  const shown = [
    'Finch — (escaped) "Invalid unit m\\u0000m for wall_thickness"',
    'Alder — (escaped) "Unknown component family be\\u0000nd"',
    'Osprey — (escaped) "Unknown section quantity wall_\\u0000thickness"',
    'Pine — (escaped) "Unknown component family be\\uFEFFnd"',
    'Cedar — (escaped) "Unknown component family be\\u0085nd"',
    "Elm — Unknown component family be\\u0000nd",
    "Ash — Unknown component family invented",
  ];
  assert.deepEqual(reasons(),shown);
  await act(async()=>choose());
  screen.getByText(/Open cancelled/);
  assert.deepEqual(reasons(),shown);
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,diagnostics.reply.content_sha256);
});

test("native repeated-name errors expose the decoded character and keep literal text intact",async()=>{
  const errors = [diagnostics.error,diagnostics.literal,"Cannot read Plain.json"];
  const {session} = await trial(capabilities,()=>{ throw errors.shift(); });
  render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  for (const expected of ["(escaped) "+JSON.stringify(diagnostics.error),diagnostics.literal,"Cannot read Plain.json"]) {
    await act(async()=>choose());
    assert.equal(screen.getByRole("alert").textContent,expected);
    assert.equal(screen.queryByLabelText("Library file"),null);
  }
});

test("a response with NUL in a readable identity cannot replace a checked library",async()=>{
  const record=sample();
  record.records[0].name="Fi\0nch";
  await inspect(sample(),{...sample(),file:"Trial\0.json"},{...sample(),version:"A\0B"},record);
  for (const label of ["file","version","record"]) {
    await act(async()=>choose());
    assert.match(screen.getByRole("alert").textContent!,/Incomplete library response/,label);
    assert.equal(screen.queryByLabelText("Library file"),null);
  }
});

test("literal escape markers and mixed invisible characters retain distinguishable labels",async()=>{
  const file=sample();
  file.records[0].name='(escaped) "Fi\\u0000nch"';
  file.unreadable=[{name:"Fi\0nch",reason:"Bad\u200Bfield\u007F"}];
  await inspect(file);
  assert.equal(screen.getAllByRole("heading")[0].textContent,"(escaped) "+JSON.stringify(file.records[0].name));
  assert.equal(screen.getByRole("listitem").textContent,'(escaped) "Fi\\u0000nch" — (escaped) "Bad\\u200Bfield\\u007F"');
});

test("Commands and the panel show the same decoded NUL error and preserve ordinary failures",async()=>{
  const errors = [diagnostics.error,diagnostics.literal,"Cannot read Plain.json"];
  const {session} = await trial(capabilities,()=>{ throw errors.shift(); });
  const {directCommands} = registerPanels([panel]);
  const commands = render(<Commands session={session} directCommands={directCommands}/>);
  const library = render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Commands"}));
  for (const expected of ["(escaped) "+JSON.stringify(diagnostics.error),diagnostics.literal,"Cannot read Plain.json"]) {
    await act(async()=>fireEvent.click(screen.getByRole("menuitem",{name:"Open library"})));
    assert.equal(commands.container.querySelector('[role="alert"]')?.firstChild?.textContent,expected);
    assert.equal(library.container.querySelector('[role="alert"]')?.textContent,expected);
  }
});

function openPanel() {
  for (const name of ["Panels", "Library"]) fireEvent.click(screen.getByRole("button", {name}));
}

function openCommand() {
  fireEvent.click(screen.getByRole("button", {name:"Commands"}));
  fireEvent.click(screen.getByRole("menuitem", {name:"Open library"}));
}

test("a menu conflict with the panel picker disappears on replacement outside Commands",async()=>{
  let cancel!: () => void;
  const {session,emit,calls}=await trial(capabilities,()=>new Promise(resolve=>{cancel=()=>resolve(null);}));
  render(<Window session={session} additions={[panel]}/>);
  openPanel();
  choose();
  openCommand();
  assert.match(screen.getByRole("alert").textContent!,/A library choice is in progress/);
  assert.equal(calls.filter(c=>c.name==="open_library").length,1);
  await act(async()=>cancel());
  screen.getByText("Open cancelled.");
  assert.match(screen.getByRole("alert").textContent!,/A library choice is in progress/);
  await act(async()=>emit({event:"view",view:view(2),opened_at:2}));
  assert.equal(screen.queryAllByText(/A library choice is in progress/).length,0);
});

test("a repeated record name with controls or a literal escape marker stays distinct in Commands and Library",async()=>{
  let reason="";
  const {session}=await trial(capabilities,()=>{throw reason;});
  const commands=render(<Commands session={session} directCommands={registerPanels([panel]).directCommands}/>);
  const library=render(<LibraryInspection session={session} snapshot={session.snapshot()} close={()=>{}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Commands"}));
  const repeated=(name:string)=>diagnostics.error.replace("\0",name);
  const literal='(escaped) "Fi\\u0007nch"';
  for (const [message,expected] of [
    ...["0007","001b","007F","009F"].map(code=>[
      repeated(String.fromCharCode(parseInt(code,16))), '(escaped) "'+repeated("\\u"+code)+'"',
    ]),
    [literal,"(escaped) "+JSON.stringify(literal)],
  ]) {
    reason=message;
    await act(async()=>fireEvent.click(screen.getByRole("menuitem",{name:"Open library"})));
    assert.equal(commands.container.querySelector('[role="alert"]')?.firstChild?.textContent,expected);
    assert.equal(library.container.querySelector('[role="alert"]')?.textContent,expected);
  }
});

test("a replacement clears the inspection and its command notice even when the panel is closed", async () => {
  const {session,emit} = await trial(capabilities, () => sample());
  render(<Window session={session} additions={[panel]}/>);
  openCommand();
  await screen.findByTitle(/Trial.json/);
  assert.ok(screen.getByTitle(/Trial.json/));
  act(() => emit({event:"view", view:view(2)}));
  assert.ok(screen.getByTitle(/Trial.json/));
  await act(async () => emit({event:"view", view:view(3), opened_at:3}));
  assert.equal(screen.queryAllByTitle(/Trial.json/).length,0);
  openPanel();
  assert.equal(screen.queryByLabelText("Library file"),null);
});

for (const outcome of ["reply","cancel","failure"]) {
  test("a late command "+outcome+" stays with the original project", async () => {
    let finish!: () => void;
    const {session,emit} = await trial(capabilities, () => new Promise((resolve,reject) => {
      finish = () => outcome === "failure" ? reject("Cannot read Earlier.json") :
        resolve(outcome === "cancel" ? null : {...sample(9),file:"Earlier.json"});
    }));
    render(<Window session={session} additions={[panel]}/>);
    openPanel();
    openCommand();
    act(() => emit({event:"view", view:view(2), opened_at:2}));
    await act(async () => finish());
    assert.equal(screen.queryAllByText(/Earlier.json|Open (library )?cancelled/).length,0);
    assert.equal(screen.queryByLabelText("Library file"),null);
    assert.equal(screen.getByRole("button",{name:"Open library"}).hasAttribute("disabled"),false);
  });
}

test("a late panel choice cannot replace a newer project's selection", async () => {
  let finish!: (answer:unknown) => void;
  let calls = 0;
  const {session,emit} = await trial(capabilities, () => ++calls === 1
    ? new Promise(resolve => { finish=resolve; }) : {...sample(8),version:"B"});
  render(<Window session={session} additions={[panel]}/>);
  openPanel();
  choose();
  act(() => emit({event:"view", view:view(2), opened_at:2}));
  await act(async () => choose());
  await act(async () => finish(sample()));
  assert.equal(screen.getByLabelText("Library version").textContent,"B");
  assert.equal(screen.getByLabelText("Library SHA-256").textContent,"b".repeat(64));
});

test("a failed menu inspection cannot leave a previous project's file name visible", async () => {
  const {session,emit} = await trial(capabilities, () => { throw "Cannot read Earlier.json"; });
  render(<Window session={session} additions={[panel]}/>);
  openCommand();
  await screen.findByText("Cannot read Earlier.json");
  act(() => emit({event:"view", view:view(2), opened_at:2}));
  assert.equal(screen.queryAllByText(/Earlier.json/).length,0);
  openPanel();
  assert.equal(screen.queryAllByText(/Earlier.json/).length,0);
});
