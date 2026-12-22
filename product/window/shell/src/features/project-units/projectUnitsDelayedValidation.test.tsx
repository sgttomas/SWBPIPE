import {it,assert,act,choose,input,open,press,project,screen} from "./trial.js";

it("ignores late work from a superseded revision, with no duplicate during the send",async()=>{
  let release!:()=>void;
  const gate=new Promise<void>(resolve=>{release=resolve;});
  const {sent,publish}=await open(project({force:"N"}),()=>gate);
  choose("Project force unit","lbf");
  await press("Set force unit");
  await press("Set force unit");
  assert.equal(sent().length,1);
  await publish(project({force:"kN"}),2);
  await act(async()=>{release();});
  assert.equal(screen.getByLabelText("study · Display force").textContent,"kN");
  assert.equal(input("Project force unit").value,"");
  assert.equal(sent().length,1);
  choose("Project force unit","lbf");
  await press("Set force unit");
  assert.deepEqual(sent().map(x=>x.expected.model),[1,2]);
});

it("does not send an old draft when the session has moved ahead of the visible form",async()=>{
  const {sent,advance}=await open(project({angle:"rad"}));
  choose("Project angle unit","deg");
  advance(2);
  await press("Set angle unit");
  assert.deepEqual(sent(),[]);
});
