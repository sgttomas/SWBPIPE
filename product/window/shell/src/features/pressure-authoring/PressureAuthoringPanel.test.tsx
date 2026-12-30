import {assert,test,formTrial,enter,screen,click,row,waitFor,fireEvent,within} from "../support-configuration/formTrial.js";
import pressure, {pressureProfileLine, pressureRegionsCountLine, pressureRegionsFact} from "./PressureAuthoringPanel.js";
import {PRESSURE_V3} from "./pressureContract.js";

const project = row("project","P",{pressure_treatment:PRESSURE_V3,shear_model:"euler_bernoulli"});
const missing = row("case","c");
const none = row("case","none",{pressure_regions:[]});
const some = row("case","some",{pressure_regions:["r"]});

test("names the selected theory and distinguishes omitted, empty and nonempty pressure regions", () => {
  assert.match(pressureProfileLine(project)!,/Euler–Bernoulli/);
  assert.match(pressureProfileLine(row("project","p",{pressure_treatment:PRESSURE_V3,shear_model:"timoshenko_annulus_energy_v1"}))!,/Timoshenko/);
  assert.match(pressureRegionsFact(missing),/not been given/);
  assert.match(pressureRegionsFact(none),/no pressure regions/);
  assert.equal(pressureRegionsFact(some),"1 pressure region.");
  assert.equal(pressureRegionsCountLine(project,[some,missing,none]),"1 of 3 load cases have pressure regions.");
  assert.equal(pressureRegionsCountLine(project,[some]),null);
  assert.equal(pressureRegionsCountLine(project,[missing,none]),"No load case has a pressure region yet.");
});

test("enters explicit empty regions for an undeclared case without changing its loads",async () => {
  const {apply} = await formTrial(pressure,["set_field"],[missing],project);
  enter("Pressure case","c");
  screen.getByText(/This case has not/);
  const [change] = await apply("Set no pressure regions");
  assert.deepEqual(change.arguments,{target:"c",record:"case",values:{pressure_regions:[]}});
});

test("keeps signed pressure, ordered terminals, pipe and connector membership together in one edit",async () => {
  const records = [missing,row("pipe","span"),row("expansion_joint","joint"),row("node","a"),row("node","b")];
  const {apply} = await formTrial(pressure,["create_end","create_pressure_region","set_field"],records,project);
  enter("Pressure case","c");enter("Region ID","reg");enter("Region members","span\njoint");
  enter("Region pressure basis","gauge");enter("Region pressure","-0.7");enter("Region pressure unit","bar");
  for (const [index,id,element] of [["1","a","span"],["2","b","joint"]]) {
    click("Create terminal "+index);
    const prefix = "Terminal "+index;
    enter(prefix+" ID","end-"+id);enter(prefix+" node",id);enter(prefix+" element",element);enter(prefix+" kind","closed");
  }
  const changes = await apply("Add pressure region");
  assert.deepEqual(changes.map(change => change.operation),["create_end","create_end","create_pressure_region","set_field"]);
  assert.deepEqual(changes[2].arguments,{target:"reg",position:7,values:{
    pressure_basis:"gauge",pressure:{value:-0.7,unit:"bar"},members:["span","joint"],terminals:["end-a","end-b"],
  }});
  assert.deepEqual(changes[3].arguments,{target:"c",record:"case",values:{pressure_regions:["reg"]}});
});

test("a pressure-only edit leaves members and ordered terminals untouched",async () => {
  const region = row("pressure_region","r",{members:["pipe","joint"],terminals:["end-a","end-b"],pressure:{value:30,unit:"psi"}});
  const {apply} = await formTrial(pressure,["set_field"],[some,region],project);
  enter("Pressure case","some");enter("Pressure region to edit","r");
  enter("Region pressure","2");enter("Region pressure unit","bar");
  const [change] = await apply("Apply pressure region");
  assert.deepEqual(change.arguments,{target:"r",record:"pressure_region",values:{pressure:{value:2,unit:"bar"}}});
});

test("one submission even when the profile button is pressed twice before the reply",async () => {
  let finish!:(value:unknown) => void;
  const waiting = new Promise(resolve => {finish=resolve;});
  const {edits} = await formTrial(pressure,["set_model_setting"],[],undefined,() => waiting);
  enter("Pressure treatment",PRESSURE_V3);enter("Shear deformation in straight members","euler_bernoulli");
  click("Apply pressure profile");click("Apply pressure profile");
  await waitFor(() => assert.equal(edits().length,1));
  finish({});
  await waitFor(() => assert.equal(screen.getByText("Apply pressure profile").matches(":disabled"),false));
  assert.equal(edits().length,1);
});

test("open pressure items distinguish fallback IDs and keep entered labels",async () => {
  const escaped = '"c\\u0020\\u00201"';
  const records = [
    row("case","c 1"),row("case","c  1"),row("case",escaped),row("case","Choose…"),
    row("section","s 1"),row("section","s  1"),row("section","s\r1"),
    row("section","rated",{corrosion_allowance:{value:0,unit:"mm"}}),
    row("section","None",{name:"None"}),row("section","numbered",{number:"N  1",name:"Supply"}),
    row("case","\ufeff"),row("case","case-name",{name:"Cold  side"}),none,
  ];
  const {edits} = await formTrial(pressure,["set_field"],records,project);
  const panel = within(screen.getByRole("region",{name:"Pressure profile"}));
  assert.deepEqual(panel.getAllByRole("listitem").map(item=>item.textContent),[
    ...["s 1",'"s\\u0020\\u00201"','"s\\r1"',"None","N  1 · Supply"].map(label=>label+" has not been given a corrosion allowance"),
    ...["c 1",escaped,JSON.stringify(escaped),'"Choose…"','"\\ufeff"',"Cold  side"].map(label=>label+" has not been given pressure regions"),
  ]);
  const field = panel.getByRole("combobox",{name:"Pressure case"}) as HTMLSelectElement;
  const matches = [...field.options].filter(option=>option.label===escaped);
  assert.equal(matches.length,1);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
  fireEvent.click(panel.getByRole("button",{name:"Set no pressure regions"}));
  await waitFor(()=>assert.equal(edits().length,1));
  assert.deepEqual(JSON.parse(edits()[0].source).arguments.changes[0].arguments,
    {target:"c  1",record:"case",values:{pressure_regions:[]}});
});
