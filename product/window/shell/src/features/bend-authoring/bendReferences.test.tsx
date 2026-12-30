import {assert, fireEvent, it, node, props, row, screen, trial} from "../geometry-tools/trial.js";
import {BendAuthoringForms} from "./BendAuthoringForms.js";

function choose(name:string,label:string) {
  const field = screen.getByRole("combobox",{name}) as HTMLSelectElement;
  const matches = [...field.options].filter(option => option.label === label);
  assert.equal(matches.length,1,label);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

const spaced = '"M\\u0020\\u00201"';
const invisible = '"\\ufeff"';
const references = {material:"M  1",section:"\ufeff",line:"L\r1",ends:["A, B"]};
const literals = {material:spaced,section:invisible,line:'"L\\r1"',ends:["A","B"]};
const reading = (name:string) => screen.getByLabelText(name).textContent;

it("distinguishes bend reference labels from literal twins without rewriting notes, factors or sources",() => {
  const bend = row("bend","bend  1",{
    ...references,from_node:"a",to_node:"b",centre:"Choose…",tangent:"T\r1",
    geometry_source:'Drawing "R"',modifier_source:"Choose…",notes:"Notes  from entry",
    radius:{value:85,unit:"mm"},flexibility_in_plane:{value:1.3,unit:"1"},
  });
  const note = 'Source "M"';
  const marked = {...bend,fields:{...bend.fields,material:{entered:{value:references.material,
    source:{author:"assistant",origin:{kind:"entered_by_assistant"},pending:true,note}}}}};
  const other = row("bend","bend 1",{...literals,centre:'"Choose…"',tangent:'"T\\r1"'});
  const records = [marked,other];
  const before = structuredClone(records);
  const {calls} = trial(BendAuthoringForms,props(records));
  const name = '"bend\\u0020\\u00201"';
  choose("Existing bend",name);
  assert.equal(reading(name+" · Material"),spaced);
  assert.equal(reading(name+" · Section"),invisible);
  assert.equal(reading(name+" · Line"),'"L\\r1"');
  assert.equal(reading(name+" · Centre"),'"Choose…"');
  assert.equal(reading(name+" · Tangent"),'"T\\r1"');
  assert.equal(reading(name+" · Ends"),'"A, B"');
  assert.equal(reading(name+" · Material source"),"Pending · Entered · assistant · "+note);
  assert.equal(reading(name+" · Geometry source"),'Drawing "R"');
  assert.equal(reading(name+" · Modifier source"),"Choose…");
  assert.equal(reading(name+" · Notes"),"Notes  from entry");
  assert.equal(reading(name+" · Radius"),"85 mm");
  assert.equal(reading(name+" · Flexibility in plane"),"1.3 1");
  choose("Existing bend","bend 1");
  assert.equal(reading("bend 1 · Material"),JSON.stringify(spaced));
  assert.equal(reading("bend 1 · Section"),JSON.stringify(invisible));
  assert.equal(reading("bend 1 · Line"),JSON.stringify(literals.line));
  assert.equal(reading("bend 1 · Centre"),JSON.stringify('"Choose…"'));
  assert.equal(reading("bend 1 · Tangent"),JSON.stringify('"T\\r1"'));
  assert.equal(reading("bend 1 · Ends"),"A, B");
  assert.deepEqual(records,before);
  assert.equal(calls.length,0);
});

it("reads both legs at a corner with the exact material, section, line and ordered ends",() => {
  const {calls} = trial(BendAuthoringForms,props([
    node("turn",0,0,0),node("a",-1,0,0),node("b",0,1,0),
    row("pipe","in",{...references,from_node:"a",to_node:"turn"}),
    row("pipe","out",{...literals,from_node:"turn",to_node:"b"}),
  ]));
  choose("Corner node","turn");
  fireEvent.click(screen.getByText("in · a → turn"));
  fireEvent.click(screen.getByText("out · turn → b"));
  assert.equal(reading("in · Material"),spaced);
  assert.equal(reading("out · Material"),JSON.stringify(spaced));
  assert.equal(reading("in · Section"),invisible);
  assert.equal(reading("out · Section"),JSON.stringify(invisible));
  assert.equal(reading("in · Line"),'"L\\r1"');
  assert.equal(reading("out · Line"),JSON.stringify(literals.line));
  assert.equal(reading("in · Ends"),'"A, B"');
  assert.equal(reading("out · Ends"),"A, B");
  assert.equal(calls.length,0);
});
