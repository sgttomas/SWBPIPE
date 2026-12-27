import "./testDom.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {fireEvent,render,screen,within} from "@testing-library/react";
import {EngineeringTable} from "./EngineeringTable.js";
import type {TableRow} from "./tableState.js";
import {row,source} from "./trial.js";

test("a record appears only in its own group, loads can be seen together or by kind",()=>{
  const kinds = ["bend","valve","support","material","section","line","imposed_motion","point_load",
    "pressure_load","seismic_load","temperature_load","weight_load","wind_load","occasional_load","distributed_load"];
  const records = kinds.flatMap(kind => [row(kind,kind+"10"),row(kind,kind+"2")]);
  render(<EngineeringTable rows={records} onSelect={()=>{}}/>);
  const seen = () => [...document.querySelectorAll<HTMLElement>("[data-record-id]")].map(node=>node.dataset.recordId);
  assert.deepEqual(seen().sort(),records.map(record=>record.id).sort());
  for (const kind of kinds) {
    fireEvent.change(screen.getByLabelText("Kind"),{target:{value:kind}});
    assert.deepEqual(seen(),[kind+"2",kind+"10"]);
  }
  fireEvent.change(screen.getByLabelText("Kind"),{target:{value:"loads"}});
  assert.deepEqual(seen().sort(),records.slice(12).map(record=>record.id).sort());
});

test("each unconfirmed value shows its own origin on the record before selection",()=>{
  const proposed = {author:"assistant",pending:true,origin:{kind:"proposed",proposal:"P"}};
  const library = {...proposed,origin:{kind:"library",file:"catalogue"}};
  const records = [row("bend","pending",{
    radius:{entered:{value:{value:120,unit:"mm"},source:library}},
    angle:{entered:{value:{value:45,unit:"deg"},source:proposed}},
  })];
  const mounted = render(<EngineeringTable rows={records} onSelect={()=>{}}/>);
  const button = mounted.container.querySelector("[data-record-id]")!;
  assert.match(button.textContent!,/Pending · Radius 120 mmLibrary/);
  assert.match(button.textContent!,/Pending · Angle 45 degProposed/);
  mounted.unmount();
});

test("a named support choice shows its answer and held default apart from the record origin",()=>{
  const entered = (value:string,from=source) => ({entered:{value,source:from}});
  const fields = {name:entered("Hot spring"),case:entered("hot"),support:entered("spring")};
  const offered = "as_designed";
  const proposed = {...source,origin:{kind:"proposed",proposal:"P"}};
  const assistant = {author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
  const select:unknown[] = [];
  const table = (extra:TableRow["fields"]) => <EngineeringTable
    rows={[row("support_choice","choice",{...fields,...extra}),row("case","hot")]}
    onSelect={key=>select.push(key)}/>;
  const view = render(table({}));
  const choice = view.getByRole("button",{name:"Select support choice choice"});
  assert.equal(choice.title,"Hot spring · choice · Entered");
  assert.match(choice.textContent!,/Behaviour · Not entered/);
  assert.doesNotMatch(choice.textContent!,/default/i);
  assert.doesNotMatch(view.getByRole("button",{name:"Select case hot"}).textContent!,/Behaviour/);
  view.rerender(table({behaviour:{offered}}));
  assert.match(choice.textContent!,/Behaviour · Not entered/);
  assert.match(choice.textContent!,/Default offered · As designed/);
  view.getByRole("button",{name:"Select support choice choice",
    description:/Hot spring.*Entered.*Behaviour · Not entered.*Default offered · As designed/});
  view.rerender(table({behaviour:entered("left_out")}));
  assert.match(choice.textContent!,/Behaviour · Left out \(Entered\)/);
  assert.doesNotMatch(choice.textContent!,/default/i);
  view.rerender(table({behaviour:{offered,...entered(offered,proposed)}}));
  assert.match(choice.textContent!,/Behaviour · As designed \(from proposal\)/);
  assert.match(choice.textContent!,/Default offered · As designed/);
  view.rerender(table({behaviour:{offered,...entered("locked")}}));
  within(choice).getByText("Behaviour · Locked (Entered)");
  within(choice).getByText("Default offered · As designed");
  view.rerender(table({behaviour:{offered,...entered("locked",assistant)}}));
  const pending = within(choice.getElementsByClassName("record-pending")[0] as HTMLElement);
  pending.getByText("Pending · Behaviour Locked");
  pending.getByText("Entered by assistant");
  assert.match(choice.textContent!,/Default offered · As designed/);
  assert.doesNotMatch(choice.textContent!,/Not entered|as_designed|Locked.*Locked/);
  fireEvent.click(choice);
  assert.deepEqual(select,[{kind:"support_choice",id:"choice"}]);
  view.unmount();
});

test("Find records and Enter use the visible support behaviour, default and original identifiers",()=>{
  const assistant = {author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
  const answer = (value:string,from=source) => ({entered:{value,source:from}});
  const rows = [
    row("support_choice","a",{behaviour:{...answer("as_designed",assistant),offered:"as_designed"}}),
    row("support_choice","b",{behaviour:answer("left_out",assistant)}),
    row("support_choice","c",{behaviour:answer("left_out")}),
    row("support_choice","d",{behaviour:{offered:"as_designed"}}),
    row("support_choice","e",{behaviour:{...answer("locked"),offered:"as_designed"}}),
    row("support_choice","friction-only",{friction_override:{entered:{value:false,source}}}),
  ];
  const selected:unknown[] = [];
  const view = render(<EngineeringTable rows={rows} onSelect={key=>selected.push(key)}/>);
  const table = within(view.container);
  const filter = table.getByLabelText("Find records");
  const find = (query:string,...ids:string[])=>{
    fireEvent.change(filter,{target:{value:query}});
    assert.deepEqual(table.getAllByRole("button").map(button=>button.dataset.recordId),ids,query);
    fireEvent.keyDown(filter,{key:"Enter"});
    assert.deepEqual(selected.pop(),{kind:"support_choice",id:ids[0]});
  };
  find("As designed","a","d","e");
  find("Pending · Behaviour As designed","a");
  find("left out","b","c");
  find("Pending · Behaviour Left out","b");
  find("Behaviour as_designed","a");
  find("left_out","b","c");
  find("not entered","d");
  find("Default offered","a","d","e");
  find("Locked","e");
  find("friction-only","friction-only");
  assert.doesNotMatch(table.getByRole("button",{name:"Select support choice friction-only"}).textContent!,/Behaviour|Default/);
  view.unmount();
});

test("a confirmed assistant answer keeps its own origin and loses only its pending mark",()=>{
  const pending = {origin:{kind:"entered_by_assistant"},author:"assistant",pending:true};
  const proposal = {...pending,origin:{kind:"proposed",proposal:"P"}};
  const confirm = (from:TableRow["source"]) => ({...from,pending:false,confirmation:{by:"person",change:"confirm"}});
  const table = (from:TableRow["source"],value:string) => <EngineeringTable rows={[row("support_choice","cs",{
    case:{entered:{value:"hot",source}},support:{entered:{value:"spring",source}},
    behaviour:{offered:"as_designed",entered:{value,source:from}},
    notes:{entered:{value:"Check travel",source:pending}},
  })]} onSelect={()=>{}}/>;
  const view = render(table(proposal,"as_designed"));
  const name = "Select support choice cs";
  const button = view.getByRole("button",{name});
  assert.equal(button.title,"cs · cs · Entered");
  const details = within(button);
  details.getByText("Pending · Behaviour As designed");
  details.getByText("Proposed · P");
  view.getByRole("button",{name,description:/Pending · Behaviour As designed.*Default offered · As designed/});
  view.rerender(table(confirm(proposal),"as_designed"));
  details.getByText("Behaviour · As designed (assistant applied proposal, confirmed by person)");
  view.rerender(table(confirm(pending),"locked"));
  details.getByText("Behaviour · Locked (Entered by assistant, confirmed by person)");
  assert.equal(button.querySelectorAll(".record-pending").length,1);
  const other = details.getByText("Pending · Notes Check travel");
  assert.ok(details.getByText("Default offered · As designed").compareDocumentPosition(other) & Node.DOCUMENT_POSITION_FOLLOWING);
  view.getByRole("button",{name,description:/Case hot · Support spring.*Behaviour · Locked.*Default offered · As designed/});
  view.rerender(table(source,"as_designed"));
  details.getByText("Behaviour · As designed (Entered)");
  assert.doesNotMatch(button.textContent!,/proposal|confirmed by person/);
  view.unmount();
});
