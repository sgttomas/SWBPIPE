// Element axis triads (A7). The local frame must be the solver's: the strongest check here
// rotates the bundled invented reference's published element-local end rows with the drawn
// axes and recovers the solver's own published global end rows (W-7: F = R^T f), member by
// member, case by case, end by end. The other tests pin the convention's cases.
import { describe } from "node:test";
import { expect, testWithPalette as it } from "./renderer.test.js";
import * as THREE from "three";
import { entityKey, geometry, type Vec3 } from "./geometry.js";
import { fixture, record } from "./fixture.test.js";
import { buildElementAxesView, straightMemberLocalAxes, WITHHELD_REASONS } from "./elementAxes.js";
import kernelCases from "./frameKernelOrientationCases.fixture.json" with { type: "json" };
import demo from "./memberFrames.fixture.json" with { type: "json" };
import { elementAxisArrowMatrices, elementAxisDisplayLength, ELEMENT_AXIS_MAX_LENGTH, instancedElementAxisMeshes } from "./viewportElementAxes.js";

function direction(id:string, axes:Vec3) {
  return record("pipe",id,Object.fromEntries(Object.entries(axes).map(([key,value])=>["local_y_"+key,{unit:"1",value}])));
}

function demoView() {
  return fixture(new Map(Object.entries(demo.points)),demo.members.map(m=>({
    id:m.id,kind:"pipe",nodes:{from_node:m.from,to_node:m.to},
  })), demo.members.map(m=>direction(m.id,m.y_reference)));
}

function rotate(axes: { x: Vec3; y: Vec3; z: Vec3 }, local: [number, number, number]): [number, number, number] {
  const [a, b, c] = local;
  return [
    a * axes.x.x + b * axes.y.x + c * axes.z.x,
    a * axes.x.y + b * axes.y.y + c * axes.z.y,
    a * axes.x.z + b * axes.y.z + c * axes.z.z
  ];
}

function expectAxes(actual: ReturnType<typeof straightMemberLocalAxes>, expected: { x: Vec3; y: Vec3; z: Vec3 }) {
  expect("reason" in actual).toBe(false);
  if ("reason" in actual) return;
  for (const axis of ["x", "y", "z"] as const) {
    for (const component of ["x", "y", "z"] as const) expect(actual[axis][component], `${axis}.${component}`).toBeCloseTo(expected[axis][component], 15);
  }
}

describe("the local frame is the solver's", () => {
  it("rotates the published local end rows onto the published global end rows of every member", async () => {
    const model = demoView();
    const view = buildElementAxesView(geometry(model), model, "local");
    expect(view.withheld.size).toBe(0);
    let compared = 0;
    for (const member of demo.members) {
      const axes = view.triads.get(member.id)!;
      for (const row of member.rows) {
        const rotated = rotate(axes, row.local as [number,number,number]);
        const scale = Math.max(1,...row.projected.map(value=>Math.abs(value)));
        rotated.forEach((value,i)=>expect(Math.abs(value-row.projected[i]),
          [member.id,row.case,row.end,row.quantity,i].join(" ")).toBeLessThanOrEqual(1e-9*scale));
        compared++;
      }
    }
    expect(compared).toBe(32);
    expect(compared).toBe(demo.members.length * demo.cases.length * 2 * 2);
  });

  it("forms x along the member, y from y_reference without its x part, and z = x cross y", () => {
    const along = straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 3, y: 0, z: 0 }, { x: 0, y: 0, z: 1 });
    expectAxes(along, { x: { x: 1, y: 0, z: 0 }, y: { x: 0, y: 0, z: 1 }, z: { x: 0, y: -1, z: 0 } });
    const oblique = straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 2, y: 0, z: 0 }, { x: 5, y: 1, z: 1 });
    expect("reason" in oblique).toBe(false);
    if (!("reason" in oblique)) {
      expect(oblique.y.x).toBe(0);
      expect(oblique.y.y).toBeCloseTo(Math.SQRT1_2, 15);
      expect(oblique.y.z).toBeCloseTo(Math.SQRT1_2, 15);
    }
    // Reversing the member reverses x and z, and keeps y.
    const reversed = straightMemberLocalAxes({ x: 3, y: 0, z: 0 }, { x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 1 });
    expectAxes(reversed, { x: { x: -1, y: 0, z: 0 }, y: { x: 0, y: 0, z: 1 }, z: { x: 0, y: 1, z: 0 } });
  });

  it("uses no default orientation and gives a bend no straight triad", () => {
    const view = fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),
      ["first","second","bend"].map(id=>({kind:id==="bend"?"bend":"pipe",id,nodes:{from_node:"a",to_node:"b"}})),
      [direction("second",{x:1,y:0,z:0})]);
    const index = geometry(view);
    const local = buildElementAxesView(index,view,"local");
    expect(local.withheld.get("first")).toBe(WITHHELD_REASONS.noYReference);
    expect(local.withheld.get("second")).toBe(WITHHELD_REASONS.parallelYReference);
    expect(local.triads.size).toBe(0);
    const global = buildElementAxesView(index,view,"global");
    expect(global.withheld.size).toBe(0);
    expect([...global.triads.keys()]).toEqual(["first","second"]);
    expect(global.triads.get("first")).toMatchObject({ x:{x:1,y:0,z:0},y:{x:0,y:1,z:0},z:{x:0,y:0,z:1} });
  });

  it("never changes its native projection or reference results", () => {
    const model=demoView();
    const before = structuredClone({model,demo});
    buildElementAxesView(geometry(model),model,"local");
    expect({model,demo}).toEqual(before);
  });
});

describe("element axis meshes", () => {
  it("draws three owned arrows per member along its axes", () => {
    const key = entityKey({ type: "pipe", id: "pipe:A" });
    const meshes = instancedElementAxisMeshes([[{ ownerKey: key, anchor: { x: 1, y: 2, z: 3 }, axes: [{ x: 1, y: 0, z: 0 }, { x: 0, y: 0, z: 1 }, { x: 0, y: -1, z: 0 }], displayLength: 0.5 }]]);
    expect(meshes.map((mesh) => mesh.name)).toEqual([
      "viewport-element-axis-x-shaft", "viewport-element-axis-x-head",
      "viewport-element-axis-y-shaft", "viewport-element-axis-y-head",
      "viewport-element-axis-z-shaft", "viewport-element-axis-z-head"
    ]);
    expect(meshes.map((mesh) => mesh.userData.viewportPaletteRole)).toEqual(["elementAxisX", "elementAxisX", "elementAxisY", "elementAxisY", "elementAxisZ", "elementAxisZ"]);
    for (const mesh of meshes) expect(mesh.userData.instanceEntityKeys).toEqual([key]);
    // The y head sits along +Z from the anchor, at the arrow's far end.
    const head = new THREE.Vector3().setFromMatrixPosition(elementAxisArrowMatrices({ x: 1, y: 2, z: 3 }, { x: 0, y: 0, z: 1 }, 0.5).head);
    expect(head.x).toBeCloseTo(1, 12);
    expect(head.y).toBeCloseTo(2, 12);
    expect(head.z).toBeGreaterThan(3.4);
    expect(head.z).toBeLessThan(3.5);
    expect(elementAxisDisplayLength(100)).toBe(ELEMENT_AXIS_MAX_LENGTH);
    expect(elementAxisDisplayLength(1)).toBeCloseTo(0.35, 12);
  });
});

// Review r1 (#1667): the kernel's whole validation, on coordinates in metres.
describe("members the kernel would refuse get no triad", () => {
  it("refuses axes that are not orthogonal to 1e-12, as FrameOrientation::new does", () => {
    const axes = straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 1, y: 1, z: 0 }, { x: 1, y: 1.000001, z: 0 });
    expect(axes).toEqual({ reason: WITHHELD_REASONS.notOrthonormal });
    // A well-conditioned reference on the same member is accepted.
    expect("reason" in straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 1, y: 1, z: 0 }, { x: 0, y: 0, z: 1 })).toBe(false);
  });

  it("measures the member in native metres", () => {
    const local = (x:number) => {
      const view=fixture(new Map([["i",{x:0,y:0,z:0}],["j",{x,y:0,z:0}]]),
        [{id:"span",kind:"pipe",nodes:{from_node:"i",to_node:"j"}}], [direction("span",{x:0,y:0,z:1})]);
      return buildElementAxesView(geometry(view),view,"local");
    };
    expect(local(5e-10).triads.has("span")).toBe(true);
    expect(local(5e-13).withheld.get("span")).toBe(WITHHELD_REASONS.zeroLength);
  });

  it("refuses a non-finite y_reference", () => {
    expect(straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 1, y: 0, z: 0 }, { x: 0, y: Number.NaN, z: 1 })).toEqual({ reason: WITHHELD_REASONS.nonFinite });
  });
});

// Review r2 (#1667): the compiled frame kernel's own outcomes (an invented table it produced).
describe("the drawn frame equals the compiled kernel's", () => {
  type KernelCase = { id: string; unit: string; from: number[]; to: number[]; y_reference: number[]; metres: number[][] } &
    ({ accepted: true; axes: number[][] } | { accepted: false; refusal: string; detail: string });
  const vec = (values: number[]) => ({ x: values[0], y: values[1], z: values[2] });
  const reasonFor = (detail: string) => detail === "local axes must be mutually orthogonal" || detail.startsWith("local axes must")
    ? WITHHELD_REASONS.notOrthonormal
    : detail === "element length" || detail === "local x axis" ? WITHHELD_REASONS.zeroLength : WITHHELD_REASONS.parallelYReference;

  it("accepts and refuses exactly as the kernel does, with its axes to the bit", () => {
    const cases = (kernelCases as { cases: KernelCase[] }).cases;
    expect(cases).toHaveLength(48);
    for (const item of cases) {
      const axes = straightMemberLocalAxes(vec(item.metres[0]),vec(item.metres[1]),vec(item.y_reference));
      expect("reason" in axes, `${item.id} refused`).toBe(!item.accepted);
      if (item.accepted && !("reason" in axes)) {
        [axes.x, axes.y, axes.z].forEach((axis, row) => (["x", "y", "z"] as const).forEach((component, column) =>
          expect(axis[component] === item.axes[row][column], `${item.id} axis ${row} ${component}`).toBe(true)));
      }
      if (!item.accepted && "reason" in axes) expect(axes.reason, item.id).toBe(reasonFor(item.detail));
    }
  });

  it("follows the kernel on the two references a single normalization got wrong", () => {
    // Accepted by the kernel (its second normalization of x), withheld by one normalization.
    expect("reason" in straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 1, y: 1, z: 0 }, { x: 1, y: 1.00006, z: 0 })).toBe(false);
    // Refused by the kernel, drawn by one normalization.
    expect(straightMemberLocalAxes({ x: 0, y: 0, z: 0 }, { x: 1, y: 2, z: 0 }, { x: 1, y: 2.001, z: 0 })).toEqual({ reason: WITHHELD_REASONS.notOrthonormal });
  });
});
