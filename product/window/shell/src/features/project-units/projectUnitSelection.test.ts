import {describe,it} from "node:test";
import assert from "node:assert/strict";
import {
  PROJECT_UNIT_KEYS, SI_PROJECT_UNITS, US_CUSTOMARY_PROJECT_UNITS, PROJECT_UNIT_PRESETS, type ProjectUnitMap,
  readProjectUnitKey, composedDefaultSymbol, composedDefaultsFor, projectUnitPresetFor, projectUnitSelectionProblems,
} from "./projectUnitSelection.js";

describe("project unit maps", () => {
  it("give exactly the seven keys, each a canonical catalog symbol for its dimension, for each preset", () => {
    for (const preset of PROJECT_UNIT_PRESETS) {
      assert.deepEqual(Object.keys(preset.units).sort(),[...PROJECT_UNIT_KEYS].sort());
      assert.deepEqual(projectUnitSelectionProblems(preset.units),[]);
    }
    assert.deepEqual(SI_PROJECT_UNITS,{ length: "m", force: "N", moment: "N*m", pressure: "Pa", stress: "Pa", temperature: "degC", angle: "rad" });
    assert.deepEqual(US_CUSTOMARY_PROJECT_UNITS,{ length: "in", force: "lbf", moment: "lbf*in", pressure: "psi", stress: "psi", temperature: "degF", angle: "deg" });
  });

  it("names the preset a map matches, else Custom", () => {
    assert.equal(projectUnitPresetFor(SI_PROJECT_UNITS),"si");
    assert.equal(projectUnitPresetFor(US_CUSTOMARY_PROJECT_UNITS),"us_customary");
    assert.equal(projectUnitPresetFor({ ...SI_PROJECT_UNITS, length: "mm" }),"custom");
  });

  it("refuses the legacy C, aliases, other spellings, unknown symbols and dimension mismatches", () => {
    const cases: Array<[keyof ProjectUnitMap, string]> = [
      ["temperature", "C"], ["temperature", "degc"], ["temperature", "°C"], ["temperature", " degC"],
      ["moment", "N.m"], ["moment", "Nm"], ["moment", "N*mm"], ["length", "metre"], ["length", "N"],
      ["angle", "degree"], ["pressure", "kip"], ["stress", "lbf"], ["force", ""]
    ];
    for (const [key, symbol] of cases) {
      const problems = projectUnitSelectionProblems({ ...SI_PROJECT_UNITS, [key]: symbol });
      assert.deepEqual(problems.map((problem) => problem.key), [key], `${key}=${JSON.stringify(symbol)}`);
    }
    assert.deepEqual(projectUnitSelectionProblems({ ...SI_PROJECT_UNITS, length: "mm", stress: "MPa", temperature: "K", angle: "deg" }),[]);
  });
});

describe("composed suggestions", () => {
  it("a present but invalid input key gives no composition", () => {
    assert.deepEqual(readProjectUnitKey({}, "length"), {state:"absent"});
    assert.deepEqual(readProjectUnitKey({length:undefined}, "length"), {state:"absent"});
    for (const length of ["", "  ", 1, null, {symbol:"m"}]) {
      assert.equal(readProjectUnitKey({length},"length").state,"invalid");
      assert.equal(composedDefaultSymbol("distributed_force",{length,force:"N"}),null);
      assert.equal(composedDefaultSymbol("moment",{length,force:"N"}),null);
    }
    assert.equal(composedDefaultSymbol("thermal_expansion", { temperature: "" }),null);
  });

  it("both presets give three composed symbols for reference", () => {
    for (const preset of PROJECT_UNIT_PRESETS) {
      const composed = composedDefaultsFor(preset.units);
      assert.equal(composed.length,3);
      assert.deepEqual(composed.map(item=>item.symbol),preset.id==="si" ? ["N/m","N/m","1/degC"] : ["lbf/in","lbf/in","1/degF"]);
    }
    assert.equal(composedDefaultSymbol("area", {length:"mm"}),"mm^2");
    assert.equal(composedDefaultSymbol("acceleration",{length:"m"}),"m/s^2");
  });
});
