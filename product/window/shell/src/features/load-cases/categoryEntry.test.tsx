import {readFileSync} from "node:fs";
import {assert,cases,cell,click,combo,enter,field,fireEvent,row,screen,submit,test,trial} from "./trial.js";

const labels = ["sustained","operating","expansion","occasional","test"];
function checkChoices() {
  const list = field("Category choices") as unknown as HTMLSelectElement;
  assert.equal(list.value,"");
  assert.deepEqual(Array.from(list.options,item=>item.value),["",...labels]);
}

test("category choices agree with the model's offered labels",()=>{
  const types=readFileSync(new URL("../../../../../../app/generated/model/model.d.ts",import.meta.url),"utf8");
  const offers=types.match(/^export type Field_category = .*?readonly offered\?: ([^}]+)/m);
  assert.ok(offers);
  assert.deepEqual(offers[1].split("|").map(value=>JSON.parse(value)),labels);
});

for (const kind of ["case","combination","envelope"]) {
  test("new "+kind+" uses a single editable category without selecting a load or method",async()=>{
    const {sent}=trial(cases("A","B"));
    enter("Load task","New "+kind);
    enter(kind[0].toUpperCase()+kind.slice(1)+" ID","new");
    checkChoices();
    assert.equal(field("Category").value,"");
    for (const value of labels) {
      enter("Category choices",value);
      assert.equal(field("Category").value,value);
    }
    enter("Category","operating-upset");
    assert.equal(field("Category choices").value,"");
    if (kind==="case") {
      assert.equal(field("Initial loads").value,"");
      assert.equal(field("Pressure regions").value,"");
      enter("Initial loads","Start empty");
      enter("Pressure regions","No pressure regions");
    } else if (kind==="combination") {
      assert.equal(field("Combination method").value,"");
      enter("Combination method","absolute");
      click("Add term");
      enter("Operand 1","B");
      enter("Factor 1 (dimensionless)","-0.7");
    } else {
      assert.equal(screen.queryByLabelText(/Factor/),null);
      click("Include B");
    }
    await submit("Create "+kind);
    const values=sent[0].changes[0].arguments.values;
    assert.deepEqual(values, {category:"operating-upset",...(kind==="case" ? {loads:[],pressure_regions:[]} :
      kind==="combination" ? {method:"absolute"} : {operands:["B"]})});
  });

  test("editing "+kind+" leaves offers unanswered and preserves exact custom names",async()=>{
    const {sent}=trial([row(kind,"original",{category:{offered:"test"}}),row(kind,"second")]);
    enter("Load task","Edit "+kind);
    enter("Existing "+kind,"original");
    assert.equal(field("original · Category").textContent,"Not entered");
    assert.ok(screen.getByText("Offered · test"));
    enter("Change "+kind+" field","category");
    checkChoices();
    assert.equal(field("New category").value,"");
    await submit("Change Category");
    assert.equal(sent.length,0);
    for (const name of [...labels,"Operating","  Seismic OBE  ","test: ΔP"]) {
      enter(labels.includes(name) ? "Category choices" : "New category",name);
      assert.equal(field("New category").value,name);
      await submit("Change Category");
      assert.deepEqual(sent.at(-1)?.changes,[{id:"entry-0",operation:"set_field",
        arguments:{target:"original",record:kind,values:{category:name}}}]);
    }
    enter("Existing "+kind,"second");
    assert.equal(field("second · Category").textContent,"Not entered");
    enter("Change "+kind+" field","category");
    assert.equal(field("New category").value,"");
    checkChoices();
  });
}

test("an empty case category is absent after clearing a choice and whitespace is refused",async()=>{
  const {sent}=trial([]);
  enter("Load task","New case");
  enter("Case ID","unfinished");
  enter("Initial loads","Start empty");
  enter("Pressure regions","No pressure regions");
  enter("Category choices","operating");
  enter("Category","   ");
  await submit("Create case");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Enter a category name/);
  enter("Category","");
  await submit("Create case");
  assert.deepEqual(sent[0].changes[0].arguments.values,{loads:[],pressure_regions:[]});
});

for (const edit of [false,true]) test((edit ? "editing" : "creating")+" an envelope clears the empty selection refusal on Include",async()=>{
  const {sent}=trial([...cases("A","B"),row("envelope","existing",{operands:cell(["A"])})]);
  const action=edit ? "Change Operands" : "Create envelope";
  enter("Load task",edit ? "Edit envelope" : "New envelope");
  if (edit) {
    enter("Existing envelope","existing");
    enter("Change envelope field","operands");
  } else {
    enter("Envelope ID","new");
    enter("Category","Route check");
  }
  await submit(action);
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Choose at least one operand/);
  const button=screen.getByRole("button",{name:"Include B"});
  assert.equal(button.getAttribute("type"),"button");
  button.focus();
  fireEvent.click(button,{detail:1});
  assert.equal(field("Envelope status").textContent,"B");
  assert.equal(button.getAttribute("aria-pressed"),"true");
  assert.equal(screen.queryByRole("alert")?.textContent,undefined);
  assert.equal(document.activeElement,button);
  click("Remove B");
  assert.equal(button.getAttribute("aria-pressed"),"false");
  assert.equal(field("Envelope status").textContent,"Choose at least one operand.");
  await submit(action);
  assert.match(screen.getByRole("alert").textContent!,/Choose at least one operand/);
  fireEvent.click(button,{detail:0});
  assert.equal(screen.queryByRole("alert")?.textContent,undefined);
  click("Include A");
  assert.equal(field("Envelope status").textContent,"A, B");
  assert.equal(sent.length,0);
  await submit(action);
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].changes[0].arguments,edit
    ? {target:"existing",record:"envelope",values:{operands:["A","B"]}}
    : {target:"new",position:3,values:{operands:["A","B"],category:"Route check"}});
});

test("nested envelopes review and submit source identities in model order, with no factor",async()=>{
  const records=[...cases("A","B"),combo("sum"),row("envelope","inner",{operands:cell(["A","B"])})];
  const {sent}=trial(records);
  enter("Load task","New envelope");
  enter("Envelope ID","outer");
  await submit("Create envelope");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Choose at least one operand/);
  for (const id of ["inner","B","A","sum"]) click("Include "+id);
  click("Remove B");
  click("Include B");
  const operands=records.map(record=>record.id);
  assert.equal(field("Envelope status").textContent,operands.join(", "));
  assert.equal(screen.queryByLabelText(/factor/i),null);
  await submit("Create envelope");
  assert.deepEqual(sent[0].changes[0].arguments.values,{operands});
});

test("a bad factor or duplicate operand cannot commit part of a combination",async()=>{
  const {sent}=trial(cases("A","B"));
  enter("Load task","New combination");
  enter("Combination ID","sum");
  enter("Combination method","algebraic");
  click("Add term");
  enter("Operand 1","B");
  for (const raw of ["","NaN","1e309","1e-999"]) {
    enter("Factor 1 (dimensionless)",raw);
    await submit("Create combination");
    assert.match(screen.getByRole("alert").textContent!,/factor/);
    assert.equal(sent.length,0);
  }
  enter("Factor 1 (dimensionless)","1.5");
  click("Add term");
  enter("Operand 2","B");
  enter("Factor 2 (dimensionless)","-0.7");
  await submit("Create combination");
  assert.match(screen.getByRole("alert").textContent!,/repeats load case B/);
  assert.equal(sent.length,0);
  enter("Operand 2","A");
  await submit("Create combination");
  assert.equal(sent.length,1);
  assert.equal(sent[0].changes.length,3);
});
