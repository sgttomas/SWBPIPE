import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { resolve, join } from "node:path";

export const root = resolve(import.meta.dirname, "../../..");
export const rackPath = "product/reference/rack/generated/rack.json";
export const digest = bytes => createHash("sha256").update(bytes).digest("hex");

export function rack(head, bytes = readFileSync(join(root, rackPath))) {
  const original = execFileSync("git", ["show", head + ":" + rackPath], {cwd: root, maxBuffer: 32 << 20});
  if (!original.equals(bytes)) throw Error("Rack differs from the committed file");
  const model = JSON.parse(original);
  const rows = kind => model.records.filter(record => record.kind === kind);
  const cases = rows("case");
  const nodes = rows("node").length;
  const field = (record, name) => record.fields[name]?.entered?.value;
  if (nodes !== 1000 || cases.map(c => field(c, "category")).sort().join() !== "operating,operating,sustained" ||
      Object.keys(model).sort().join() !== "project,records,schema_version") throw Error("Unexpected rack inputs");
  const directory = join(root, "product/crates/results/kinds");
  const kinds = readdirSync(directory).filter(file => file.endsWith(".json")).sort().map(file => {
    const {example, ...declaration} = JSON.parse(readFileSync(join(directory, file)));
    return declaration;
  });
  // Why: Native engineering canonicalization preserves negative zero in the sorted rack file.
  const canonical = JSON.stringify(model, (_, value) => Object.is(value, -0) ? JSON.rawJSON("-0.0") : value);
  const supports = rows("support");
  const count = {
    nodes, supports: supports.length, bends: rows("bend").length,
    members: ["bend","pipe","flange","valve"].reduce((sum,k) => sum + rows(k).length, 0),
    friction: supports.filter(r => field(r,"family") === "friction" && field(r,"normal_support")).length,
    nonlinear: supports.filter(r => ["gap","friction"].includes(field(r,"family")) ||
      (field(r,"family") === "rest" && field(r,"sense") !== "both")).length,
  };
  return {sha256: digest(original), bytes: original.length, state: digest(canonical), count, kinds,
    supports: Object.fromEntries(supports.map(s => [s.id, field(s,"family")])),
    bends: rows("bend").map(b => ({member:b.id, component:"component:" + Buffer.byteLength(b.id) + ":" + b.id, value:field(b,"flexibility_in_plane").value})),
    cases: cases.map(c => ({id:c.id, category:field(c,"category"),
      modulus:!!field(c,"modulus_basis_temperature"), pressure:!!field(c,"pressure_regions")?.length}))};
}

// Why: The rack uses nominal and reduced sections at five stations with two surfaces per section.
export function workload({count, kinds}, item, iterations) {
  const {nodes, supports, members, bends, nonlinear, friction} = count;
  const stations = members * 5;
  const required = {};
  const excluded = {};
  const add = (n, ...names) => { for (const name of names) required[name] = n; };
  if (!item.pressure || !friction || !bends || !Number.isSafeInteger(iterations) || iterations < 1) {
    throw Error("Missing pressure, bends, derived friction or iteration count");
  }
  add(nodes, "displacement_magnitude", ...["x","y","z"].flatMap(axis =>
    ["global_nodal_displacement_" + axis, "global_nodal_rotation_" + axis]));
  add(6 * members, "element_global_end_force_v1", "element_global_end_moment_v1");
  add(stations, "element_local_bending_moment_y", "element_local_bending_moment_z",
    "element_local_shear_force_y", "element_local_shear_force_z", "element_local_torsional_moment",
    "pipe_wall_axial_force_v2", "pipe_effective_axial_force_v2");
  add(2 * stations, "element_local_bending_normal_stress_y", "element_local_bending_normal_stress_z",
    "element_local_torsional_shear_stress", "element_local_transverse_shear_stress_maximum",
    "pipe_axial_membrane_stress_v2");
  add(4 * stations, "element_local_normal_stress_extreme");
  add(2 * members, "pipe_elastic_normal_stress_maximum_v2", "pipe_wall_endpoint_action_v2");
  add(20 * (members - bends), "pipe_lame_hoop_stress_v2", "pipe_lame_radial_stress_v2");
  add(30 * bends, "pipe_toroidal_membrane_hoop_stress_v1");
  add(20 * bends, "pipe_toroidal_radial_surface_stress_v1");
  add(2 * bends, "curved_bend_directional_intensified_bending_maximum_v1");
  add(10 * bends, "curved_bend_directional_intensified_bending_stress_v1");
  add(supports, "support_reaction_force_magnitude_v2", "support_reaction_moment_magnitude_v2");
  add(6 * supports, "support_reaction_component_v2");
  add(nonlinear, "nonlinear_support_active_set_state_code", "nonlinear_support_final_displacement",
    "nonlinear_support_final_reaction");
  add(friction, "nonlinear_support_friction_normal_reaction_derived");
  add(1, "linear_solver_mode_basis", "nonlinear_support_active_set_iteration_count",
    "nonlinear_support_active_set_converged_flag", "nonlinear_support_active_set_final_residual_count",
    "nonlinear_support_free_dof_work_residual", "nonlinear_support_observed_free_dof_force_residual",
    "nonlinear_support_observed_free_dof_moment_residual");
  if (item.modulus) add(1, "modulus_basis_record");
  if (iterations > 1) for (const key of ["force_reaction","moment_reaction","translation","rotation"]) {
    add(1, "nonlinear_support_observed_max_" + key + "_delta");
  }
  const reasons = [
    [/^connector_/, "No connector"], [/^branch_/, "No branch"],
    [/^(constant_effort|spring_hanger|variable_spring)/, "No hanger"],
    [/^combination_/, "Cases only"], [/^component_equal_/, "Directional bend intensification"],
    [/^curved_bend_macro_element_review$/, "Model-level row without case"],
    [/^(element_local_axial_|pipe_section_pressure_)/, "Replaced by exact-pressure quantities"],
    [/^modulus_basis_record$/, "No modulus basis temperature"],
    [/^nonlinear_support_final_relative_/, "No moving support reference"],
    [/^nonlinear_support_friction_normal_reaction_input$/, "Derived from normal support"],
    [/^nonlinear_support_observed_max_/, "No previous iteration"],
    [/^retained_precision_/, "Sparse interactive mode without retained precision"],
    [/^support_reaction_along_/, "No inclined support"],
  ];
  const names = new Set(kinds.map(d => d.kind));
  if (names.size !== kinds.length) throw Error("Duplicate declaration");
  for (const name of Object.keys(required)) if (!names.has(name)) throw Error("Undeclared " + name);
  for (const name of names) {
    if (required[name]) continue;
    const reason = reasons.find(([pattern]) => pattern.test(name));
    if (!reason) throw Error("Unclassified quantity " + name);
    excluded[name] = reason[1];
  }
  return {required, excluded};
}

export function verifyOpen(rack, snapshot) {
  if (snapshot.revision !== 2 || snapshot.state !== rack.state || snapshot.nodes !== 1000 ||
      snapshot.previous !== 0 || snapshot.queued !== 0 || snapshot.cached !== false) {
    throw Error("Substituted inputs or existing solve");
  }
}

export function verifyCase(item, expected, actual) {
  if (actual.id !== item.id || actual.converged !== 1) throw Error("Unsolved " + item.id);
  const required = expected.required;
  if (Object.keys(actual.counts).length !== Object.keys(required).length) throw Error("Wrong kind count");
  for (const [kind,n] of Object.entries(required)) {
    if (actual.counts[kind] !== n) throw Error(item.id + " missing or extra rows for " + kind);
  }
}
