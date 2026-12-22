import {assert,cases,cell,enter,field,row,screen,submit,test,trial} from "./trial.js";

test("a hydrostatic choice and clearing the test are distinct native operations",async()=>{
  const {sent,publish}=trial(cases("trial"));
  enter("Load task","Edit case");
  enter("Existing case","trial");
  assert.equal(field("Hydrostatic test").value,"");
  await submit("Set test condition");
  assert.equal(sent.length,0);
  enter("Hydrostatic test","Yes");
  await submit("Set test condition");
  assert.deepEqual(sent[0].changes[0],{id:"entry-0",operation:"set_load_case_test_condition",
    arguments:{target:"trial",values:{hydrostatic:true}}});
  publish([row("case","trial",{hydrostatic:cell(true)})]);
  enter("Load task","Edit case");
  enter("Existing case","trial");
  await submit("Clear test condition");
  assert.deepEqual(sent[1].changes[0],{id:"entry-0",operation:"clear_load_case_test_condition",
    arguments:{target:"trial",field:"hydrostatic"}});
});

test("a case without a pressure treatment cannot be marked as a hydrostatic test",()=>{
  trial(cases("trial"),{project:row("project","example")});
  enter("Load task","Edit case");
  enter("Existing case","trial");
  assert.ok(screen.getByText(/Choose a pressure treatment/));
  const choices=field("Hydrostatic test") as unknown as HTMLSelectElement;
  assert.deepEqual(Array.from(choices.options,item=>item.value),["","No"]);
});

test("only condition findings from the requested revision reach the display",async()=>{
  trial([row("case","trial",{hydrostatic:cell(true)})],{
    read:async()=>({revision:3,resolution:{resolved:true,diagnostics:[]}})
  });
  enter("Load task","Edit case");
  enter("Existing case","trial");
  await submit("Check conditions");
  assert.match(screen.getByRole("alert").textContent!,/model changed/);
  assert.equal(screen.queryByText("Conditions resolved."),null);
});
