import {describe,it} from "node:test";
import assert from "node:assert/strict";
import {row,cell} from "./trial.js";
import {
  loadRowDirection,
  primitiveLoadCategoryFromValue,
  primitiveLoadDefaultUnitChoice as primitiveLoadDefaultUnit,
  primitiveLoadDirectionOptions,
  primitiveLoadDofIsRotational,
  primitiveLoadDraftDimension,
  primitiveLoadUsesPipeTarget,
  primitiveLoadUsesSupportTarget,
  type PrimitiveLoadCategory
} from "./primitiveLoadVocabulary.js";


function withUnits(units:Record<string,string>) {
  return row("project","study",Object.fromEntries(Object.entries(units).map(([key,value])=>["display_"+key,cell(value)])));
}

const CATEGORIES: PrimitiveLoadCategory[] = ["concentrated_force", "distributed_force", "concentrated_moment", "thermal", "imposed_displacement"];

describe("primitive load category vocabulary", () => {
  it("maps each category to its target kind, direction choices, and dimension", () => {
    const table = CATEGORIES.map((category) => {
      const direction = primitiveLoadDirectionOptions(category)[0] ?? "";
      return {
        category,
        target: primitiveLoadUsesSupportTarget(category) ? "support" : primitiveLoadUsesPipeTarget(category) ? "pipe" : "node",
        options: primitiveLoadDirectionOptions(category).join(","),
        dimension: primitiveLoadDraftDimension(category, direction)
      };
    });
    assert.deepEqual(table,[
      { category: "concentrated_force", target: "node", options: "global_x,global_y,global_z", dimension: "force" },
      { category: "distributed_force", target: "pipe", options: "global_x,global_y,global_z", dimension: "force_per_length" },
      { category: "concentrated_moment", target: "node", options: "rotation_x,rotation_y,rotation_z", dimension: "moment" },
      { category: "thermal", target: "pipe", options: "", dimension: "temperature_interval" },
      { category: "imposed_displacement", target: "support", options: "UX,UY,UZ,RX,RY,RZ", dimension: "displacement" }
    ]);
  });

  it("splits imposed displacement into displacement and rotation by DOF", () => {
    for (const dof of ["UX", "UY", "UZ"]) {
      assert.equal(primitiveLoadDofIsRotational(dof),false);
      assert.equal(primitiveLoadDraftDimension("imposed_displacement", dof),"displacement");
    }
    for (const dof of ["RX", "RY", "RZ"]) {
      assert.equal(primitiveLoadDofIsRotational(dof),true);
      assert.equal(primitiveLoadDraftDimension("imposed_displacement", dof),"rotation");
    }
    // Only the imposed-displacement category reads the DOF.
    assert.equal(primitiveLoadDofIsRotational("rotation_z"),false);
    assert.equal(primitiveLoadDraftDimension("concentrated_moment", "RX"),"moment");
  });

  it("rejects unknown category values", () => {
    for (const category of CATEGORIES) assert.equal(primitiveLoadCategoryFromValue(category),category);
    for (const unknown of ["","pressure","Thermal"]) assert.throws(()=>primitiveLoadCategoryFromValue(unknown));
  });

  it("derives default units only from declared project units", () => {
    const model = withUnits({ force: "kN", length: "mm", moment: "kN*m", temperature: "C", angle: "rad" });
    assert.equal(primitiveLoadDefaultUnit(model, "concentrated_force", "global_y"),"kN");
    assert.equal(primitiveLoadDefaultUnit(model, "distributed_force", "global_y"),"kN/mm");
    // the moment reads the moment key; it is not composed as kN*mm.
    assert.equal(primitiveLoadDefaultUnit(model, "concentrated_moment", "rotation_z"),"kN*m");
    // Preserve the actual declared spelling.
    assert.equal(primitiveLoadDefaultUnit(model, "thermal", "global_z"),"C");
    assert.equal(primitiveLoadDefaultUnit(model, "imposed_displacement", "UZ"),"mm");
    assert.equal(primitiveLoadDefaultUnit(model, "imposed_displacement", "RX"),"rad");
    assert.equal(primitiveLoadDefaultUnit(withUnits({ temperature: "degF" }), "thermal", "global_z"),"degF");
  });

  it("returns no offer instead of inventing a unit when the project does not declare one", () => {
    const empty = withUnits({});
    for (const [category, direction] of [
      ["concentrated_force", "global_y"], ["distributed_force", "global_y"], ["concentrated_moment", "rotation_z"],
      ["thermal", "global_z"], ["imposed_displacement", "UZ"], ["imposed_displacement", "RZ"]
    ] as const) {
      assert.equal(primitiveLoadDefaultUnit(empty, category, direction),undefined);
    }
    // A compound unit needs both parts. W-17 §2.4: a present but blank part is not
    // absent; the compositions give no default ("", unselected) rather than TBD.
    const forceOnly = withUnits({ force: "N", length: "  " });
    assert.equal(primitiveLoadDefaultUnit(forceOnly, "concentrated_force", "global_y"),"N");
    assert.equal(primitiveLoadDefaultUnit(forceOnly, "distributed_force", "global_y"),undefined);
    assert.equal(primitiveLoadDefaultUnit(forceOnly, "concentrated_moment", "rotation_z"),undefined);
    assert.equal(primitiveLoadDefaultUnit(withUnits({ force: "N" }), "distributed_force", "global_y"),undefined);
    assert.equal(primitiveLoadDefaultUnit(withUnits({ force: "N" }), "concentrated_moment", "rotation_z"),undefined);
  });
});

describe("a load row's Direction cell", () => {
  it("shows the direction only for a dimension that acts along one, a dash for every other dimension of the model", () => {
    // Every LoadDimension of the model schema.
    const dimensions = ["force", "moment", "force_per_length", "pressure", "temperature_change", "temperature_interval", "acceleration", "displacement", "rotation"];
    assert.deepEqual(Object.fromEntries(dimensions.map((dimension) => [dimension, loadRowDirection(dimension, "Global Z")])),{
      force: "Global Z", moment: "Global Z", force_per_length: "Global Z", displacement: "Global Z", rotation: "Global Z", acceleration: "Global Z",
      pressure: "—", temperature_change: "—", temperature_interval: "—"
    });
  });

  it("leaves a record that states no dimension as it reads", () => {
    assert.equal(loadRowDirection(undefined, "TBD"),"TBD");
    assert.equal(loadRowDirection(7, "global_y"),"global_y");
  });
});
