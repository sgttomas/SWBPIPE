import assert from "node:assert/strict";
import * as THREE from "three";
import { testWithPalette as test } from "./renderer.test.js";
import { array, fixture, reading, record } from "./fixture.test.js";
import { entityKey, geometry } from "./geometry.js";
import { drawModel, drawResults } from "./layers.js";
import { buildResultColourOverlay } from "./resultColourOverlay.js";
import { buildResultContourMesh, contourMeshMembers, paintResultContourTheme } from "./resultContourMesh.js";
import { resultNoValueHex, resultScaleHex, viewportRoleHex } from "./viewportPalette.js";
import { disposeObjectChildren } from "./viewportResource.js";

const stations = ["end_i", "quarter_1", "midspan", "quarter_3", "end_j"];
const origin = { x: 10, y: 20, z: 30 };
const key = entityKey({ type: "component", id: "pipe:span" });

function example(kind: string, length: number, values: (number | null)[], locations = stations) {
  const ends = { from_node: "a", to_node: "b" };
  const joint = kind === "expansion_joint";
  const view = fixture(new Map([["a", origin], ["b", { ...origin, x: origin.x + length }]]), [
    ...(joint ? [{ kind: "pipe", id: "replaced", nodes: ends }] : []),
    { kind, id: "pipe:span", nodes: ends },
  ], joint ? [record(kind, "pipe:span", { replaces_span: "replaced" })] : []);
  // Why: With +Z up the bend lies in the XZ plane even with both endpoints on X.
  const model = geometry({ ...view, document: { ...view.document, project: record("project", "project", { up: "+Z" }) } });
  const rows = locations.map((location, i) => reading("r" + i,
    joint ? "connector_endpoint_force_v1" : "element_local_axial_force", "pipe:span", values[i], "N", {
    component: joint ? "Fx" : "axial_force", coordinate_system: joint ? "model" : "element_local",
    location, basis: "invented", sign_convention: joint ? "The node acts on the connector at the stated i or j end." : "j-side section action",
  }));
  const colours = buildResultColourOverlay(model, array(joint ? "connector" : "member", rows.reverse()), "station");
  const draw = (excluded = new Set<string>()) => drawResults(model, origin, new Map(), { colours }, excluded);
  return { model, colours, draw };
}

// Why: Inspect a copy because the display mesh is excluded from picking.
function surface(mesh: THREE.Mesh, model: THREE.Object3D[], x: number, z = 0) {
  // Why: The slight offset avoids the seam between adjacent facets.
  const ray = new THREE.Raycaster(new THREE.Vector3(x, -1, z + .0001), new THREE.Vector3(0, 1, 0));
  const [hit] = ray.intersectObject(new THREE.Mesh(mesh.geometry, mesh.material));
  assert.ok(hit?.face, "no station surface at " + x);
  const [base] = ray.intersectObjects(model);
  if (base) {
    assert.ok(hit.distance <= base.distance + 1e-6, "station hidden at " + x);
    if (hit.distance >= base.distance - 1e-6) {
      assert.ok(!Array.isArray(mesh.material) && mesh.material.polygonOffset && mesh.material.polygonOffsetUnits < 0);
    }
  }
  const colour = mesh.geometry.getAttribute("color");
  return [hit.face.a, hit.face.b, hit.face.c].map(i => new THREE.Color().fromBufferAttribute(colour, i).getHex());
}

for (const [kind, length] of [["bend", .405 * Math.SQRT2], ["flange", .15], ["valve", .6]] as const) {
  test(kind + " shows its five station bands on the actual fitting and straight runs", () => {
    const { model, draw } = example(kind, length, [1, 2, 3, 4, 5]);
    const base = drawModel(model, origin, new Map());
    const [mesh] = draw();
    assert.ok(mesh instanceof THREE.Mesh);
    try {
      assert.deepEqual(mesh.userData.viewportContourMembers, [key]);
      assert.deepEqual(draw(new Set([key])), []);
      const rise = kind === "bend" ? .17 - .09 * Math.SQRT2 : 0;
      for (const theme of ["light", "dark"] as const) {
        paintResultContourTheme(mesh, theme);
        for (const [i, fraction] of [.05, .25, .5, .75, .95].entries()) {
          const colour = resultScaleHex(theme, (i + 1) / 5);
          assert.deepEqual(surface(mesh, base, length * fraction, i === 2 ? rise : 0), [colour, colour, colour]);
        }
      }
    } finally { disposeObjectChildren(new THREE.Group().add(mesh, ...base)); }
  });
}

test("a short bend follows the symbol arc from i to j with no tube through the chord", () => {
  const { draw, model } = example("bend", .17 * Math.SQRT2, [1, -2, null, 4, 5]);
  const [mesh] = draw();
  assert.ok(mesh instanceof THREE.Mesh);
  const base = drawModel(model, origin, new Map());
  try {
    for (const [fraction, hex] of [
      [.125, resultNoValueHex("light")],
      [.25, resultScaleHex("light", .4)],
      [.375, resultNoValueHex("light")],
      [.5, resultNoValueHex("light")],
      [.75, resultScaleHex("light", .8)]
    ] as const) {
      const angle = (fraction - .5) * Math.PI / 2;
      const x = .17 / Math.SQRT2 + .17 * Math.sin(angle);
      const z = .17 * Math.cos(angle) - .09 * Math.SQRT2;
      assert.deepEqual(surface(mesh, base, x, z), [hex, hex, hex]);
    }
    // Why: At the crown the inner wall clears this point below the chord.
    const ray = new THREE.Raycaster(new THREE.Vector3(.17 / Math.SQRT2, -1, -.045), new THREE.Vector3(0, 1, 0));
    assert.deepEqual(ray.intersectObject(new THREE.Mesh(mesh.geometry, mesh.material)), []);
  } finally { disposeObjectChildren(new THREE.Group().add(mesh, ...base)); }
});

test("the station colours of a bend shorter than its symbol stay in front of both nodes", () => {
  const half = .10 / Math.SQRT2;
  const { draw, model } = example("bend", 2 * half, [1, 2, 3, 4, 5]);
  const base = drawModel(model, origin, new Map());
  const [mesh] = draw();
  assert.ok(mesh instanceof THREE.Mesh);
  try {
    for (const theme of ["light", "dark"] as const) {
      paintResultContourTheme(mesh, theme);
      for (const [i, fraction] of [[1, .25], [2, .5], [3, .75]] as const) {
        const angle = (fraction - .5) * Math.PI / 2;
        const hex = resultScaleHex(theme, (i + 1) / 5);
        const at = surface(mesh, base, half + .17 * Math.sin(angle), .17 * Math.cos(angle) - .09 * Math.SQRT2);
        assert.deepEqual(at, [hex, hex, hex]);
      }
    }
  } finally { disposeObjectChildren(new THREE.Group().add(mesh, ...base)); }
});

test("a joint paints its own ends and leaves an unknown sign interval unblended", () => {
  const { model, draw } = example("expansion_joint", .38, [1, 2], ["end_i", "end_j"]);
  const [mesh] = draw();
  assert.ok(mesh instanceof THREE.Mesh);
  const base = drawModel(model, origin, new Map());
  try {
    assert.deepEqual(mesh.userData.viewportContourMembers, [key]);
    for (const [x, hex] of [
      [.014, resultScaleHex("light", .5)], [.19, resultNoValueHex("light")], [.366, resultScaleHex("light", 1)]
    ] as const) {
      assert.deepEqual(surface(mesh, base, x), [hex, hex, hex]);
    }
    const pick = new THREE.Raycaster(new THREE.Vector3(.19, -1, .0001), new THREE.Vector3(0, 1, 0));
    assert.deepEqual(pick.intersectObject(mesh), []);
  } finally { disposeObjectChildren(new THREE.Group().add(mesh, ...base)); }
});

test("component faces stop at stated stations and preserve threshold edges", () => {
  const { model, colours } = example("flange", .15, [1, 3], ["quarter_1", "quarter_3"]);
  const nodes = new Map(model.nodes.map(n => [n.id, n.position]));
  const members = contourMeshMembers(model, colours, { nodes, radii: new Map(), defaultRadius: .052, threshold: 2 });
  const mesh = buildResultContourMesh([...members.values()], "light");
  assert.ok(mesh);
  try {
    const position = mesh.geometry.getAttribute("position");
    for (let i = 0; i < position.count; i++) {
      assert.ok(position.getX(i) >= 10.0375 - 1e-6 && position.getX(i) <= 10.1125 + 1e-6);
    }
    mesh.geometry.translate(-10, -20, -30);
    const below = viewportRoleHex("light", "pipe");
    assert.deepEqual(surface(mesh, [], .074), [below, below, below]);
    assert.ok(surface(mesh, [], .076).every(hex => hex !== below));
  } finally { disposeObjectChildren(new THREE.Group().add(mesh)); }
});

test("a component uses the radius of its own key and needs two stated positions and usable endpoints", () => {
  const { model, colours } = example("valve", 2, [1, 2], ["end_i", "end_j"]);
  const nodes = new Map(model.nodes.map(n => [n.id, n.position]));
  const radii = new Map([[key, .12], [entityKey({ type: "pipe", id: "pipe:span" }), .21]]);
  const options = { nodes, radii, defaultRadius: .052 };
  const members = contourMeshMembers(model, colours, options);
  assert.equal(members.get(key)?.radius, .12);
  const single = example("valve", 2, [2], ["midspan"]);
  assert.deepEqual(single.draw(), []);
  assert.equal(contourMeshMembers(model, colours, { ...options, nodes: new Map() }).size, 0);
  nodes.set("b", origin);
  assert.equal(contourMeshMembers(model, colours, options).size, 0);
});
