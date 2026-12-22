import {assert,test,formTrial,enter,screen,waitFor,encode} from "../support-configuration/formTrial.js";
import pressure from "./PressureAuthoringPanel.js";
import {DERIVED_SHEAR_MODULUS_PENDING, derivedShearModulusText, enteredPoissonRatio} from "./exactMaterialEntry.js";

test("the exact material editor asks the native reader for G only with E, nu and explicit units",async () => {
  const {calls} = await formTrial(pressure,[],[],undefined,() => ({value:8e10,unit:"Pa"}));
  const line = () => screen.getByTestId("exact-material-derived-shear").textContent;
  assert.equal(line(),DERIVED_SHEAR_MODULUS_PENDING);
  enter("Elastic modulus E","200");enter("Poisson ratio nu","0.25");enter("Poisson ratio nu unit","1");
  assert.equal(line(),DERIVED_SHEAR_MODULUS_PENDING);
  enter("Elastic modulus E unit","GPa");
  await waitFor(() => assert.equal(line(),"Derived shear modulus · 80000000000 Pa"));
  const reads = calls.filter(call => call.name === "derive_shear_modulus");
  assert.equal(reads.length,1);
  assert.deepEqual(JSON.parse(reads[0].source).arguments,{elastic_modulus:200,poisson_ratio:0.25,unit:"GPa"});
  enter("Poisson ratio nu unit","");
  await waitFor(() => assert.equal(line(),DERIVED_SHEAR_MODULUS_PENDING));
});

test("refuses non-decimal and out-of-range Poisson ratios and never derives G with a stress unit on nu",async () => {
  for (const input of ["","0x0","0.5","-1","1e999","1e-999"]) assert.equal(enteredPoissonRatio(input),null);
  assert.equal(enteredPoissonRatio("-0.1"),-0.1);
  const fail = async () => {throw Error("unexpected read");};
  for (const [nu,unit] of [["0.5","1"],["","1"],["0.25","MPa"],["0.25",""]]) {
    assert.equal(await derivedShearModulusText(fail,"200",nu,"GPa",unit),DERIVED_SHEAR_MODULUS_PENDING);
  }
});

test("a late shear response cannot replace a more recent input",async () => {
  let release!:(answer:unknown)=>void;
  const first = new Promise(resolve => {release=resolve;});
  let count=0;
  await formTrial(pressure,[],[],undefined,() => ++count === 1 ? first : {value:2,unit:"Pa"});
  enter("Elastic modulus E","9007199254740993");enter("Elastic modulus E unit","Pa");
  enter("Poisson ratio nu","0.25");enter("Poisson ratio nu unit","1");
  enter("Elastic modulus E","5");
  await screen.findByText("Derived shear modulus · 2 Pa");
  release({value:10,unit:"Pa"});
  await first;
  assert.equal(screen.getByTestId("exact-material-derived-shear").textContent,"Derived shear modulus · 2 Pa");
});

test("the native reading receives the unrounded digits of E",async () => {
  const text = await derivedShearModulusText(async (_,args) => {
    assert.match(encode(args),/9007199254740993/);
    return {value:1,unit:"Pa"};
  },"9007199254740993","0.3","Pa","1");
  assert.match(text,/1 Pa/);
});
