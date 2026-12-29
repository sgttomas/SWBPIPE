import "../../test/dom.js";
import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { trial, service } from "../../test/session.js";
import { Commands } from "../../Commands.js";
import { registerPanels } from "../../panels.js";
import panel, { LibraryInspection } from "./LibraryInspection.js";

afterEach(cleanup);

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
  await screen.findByText("Trial.json");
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
