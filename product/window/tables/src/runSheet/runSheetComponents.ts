import type {Row} from "./runSheetModel.js";

export type Field = Readonly<{key:string; label:string; quantity?:boolean; choices?:string[]}>;

const named = (key:string, label:string):Field => ({key, label});
const measure = (key:string, label:string):Field => ({key,label,quantity:true});
const pick = (key:string, label:string, choices:string[]):Field => ({key,label,choices});

const rigid = ():Field[] => [
  measure("rigid_body_length","Body length"),
  measure("end_a_size","End A size"),
  measure("end_b_size","End B size"),
  measure("component_weight","Weight"),
  measure("centre_of_gravity_x","COG X"),
  measure("centre_of_gravity_y","COG Y"),
  measure("centre_of_gravity_z","COG Z"),
  named("stiffness_behaviour_reference","Stiffness behaviour reference"),
  named("geometry_source","Geometry source"),
  measure("stiffness_scale","Stiffness scale"),
  named("modifier_source","Stiffness scale source"),
];

const bend = ():Field[] => [
  measure("radius","Bend radius"), measure("angle","Bend angle"),
  named("geometry_source","Geometry source"),
  measure("flexibility_in_plane","In-plane flexibility"),
  measure("flexibility_out_of_plane","Out-of-plane flexibility"),
  named("modifier_source","Flexibility source"),
];

const branch = ():Field[] => [
  named("branch_node","Branch node"), named("connection_type","Connection type"),
  measure("connection_angle","Connection angle"), measure("run_size","Run size"),
  measure("header_size","Header size"), named("geometry_source","Geometry source"),
];

const joint = ():Field[] => [
  named("motion_basis","Motion basis"), named("reference_state","Reference state"),
  named("end_i_axes","Start axes ID"), named("end_j_axes","End axes ID"),
  named("joint_axes","Joint axes ID"), named("source_reference","Joint source"),
  named("measurement_restraints","Measurement restraints"),
  named("basis_transform_reference","Basis transform reference"),
  named("validity_statement","Validity statement"),
  named("temperature_applicability","Temperature applicability"),
  measure("installed_reference_temperature","Installed temperature"),
  named("calibration","Calibration"), named("installed_geometry","Installed geometry"),
  pick("includes_pressure_dependent_tangent","Pressure-dependent tangent",["true","false"]),
  named("stiffness_representation","Stiffness representation"),
  named("stiffness_source_reference","Stiffness source"),
  named("stiffness_measurement_restraints","Stiffness measurement restraints"),
  named("stiffness_basis_transform_reference","Stiffness basis transform"),
  measure("translation_scale","Translation scale"), measure("rotation_scale","Rotation scale"),
  named("pressure_model","Pressure model"), named("hardware","Hardware"),
];

const workAxes = ["tx","ty","tz","rx","ry","rz"];
const coordinates = ["x","y","z"];
function jointFields() {
  const list = joint();
  for (const [key,label] of [["end_i_offset","Start offset"],["end_j_offset","End offset"],
    ["reference_translation","Reference translation"],["reference_rotation","Reference rotation"]]) {
    for (const axis of coordinates) list.push(measure(key+"_"+axis,label+" "+axis.toUpperCase()));
  }
  for (const [i,x] of workAxes.entries()) {
    for (const y of workAxes.slice(i)) list.push(measure("work_"+x+"_"+y,"Work "+x+" / "+y));
  }
  return list;
}

const components = new Map([
  ["bend",bend], ["branch",branch], ["tee",branch], ["expansion_joint",jointFields],
  ["reducer",rigid], ["valve",rigid],
  ["flange",rigid], ["rigid",rigid],
]);
function describe(catalogue: ReadonlyMap<string, () => Field[]>, kind: string): Field[] {
  const makeFields = catalogue.get(kind) || emptyFields;
  return makeFields();
}

function emptyFields(): Field[] {
  return [];
}

export const componentFields = (kind:string):Field[] => describe(components,kind);
export const needsSectionChoice = (kind:string) => ["valve","flange"].includes(kind);

export const supportKinds = new Map([
  ["anchor","Anchor"], ["guide","Guide"], ["line_stop","Line stop"],
  ["rest","Rest with lift-off"], ["gap","Gap"], ["friction","Friction support"],
  ["linear_spring","Linear spring"], ["variable_spring_hanger","Variable spring"],
  ["constant_effort_support","Constant-effort hanger"], ["snubber","Snubber"],
]);

export const RESTRAINT_TOKENS = ["UX","UY","UZ","RX","RY","RZ"];
const sense = () => pick("sense","Sense",["positive","negative","both"]);
const spring = ():Field[] => [pick("stiffness_axis","Stiffness axis",["UX","UY","UZ"]),
  measure("spring_stiffness","Spring stiffness")];
const travel = ():Field[] => [measure("travel","Travel"),named("source_reference","Support source")];
const supports = new Map([
  ["rest",()=>[sense()]], ["gap",()=>[sense(),measure("gap","Clearance")]],
  ["friction",()=>[measure("friction_coefficient","Friction coefficient"),measure("reference_load","Normal load")]],
  ["linear_spring",spring],
  ["variable_spring_hanger",()=>[pick("hanger_type","Hanger type",["variable_spring_hanger"]),...spring(),
    measure("installed_load","Installed load"), measure("cold_load","Cold load"),measure("hot_load","Hot load"),...travel()]],
  ["constant_effort_support",()=>[pick("hanger_type","Hanger type",["constant_effort_support"]),
    measure("constant_load","Constant load"),...travel()]],
  ["snubber",()=>[pick("snubber_response","Response",["rigid","elastic"]),measure("snubber_stiffness","Elastic stiffness")]],
]);

export const supportFields = (family:string):Field[] => describe(supports,family);
export const nodeChoices = (rows:Row[]):string[] => rows.filter(row => row.kind==="node").map(row => row.id);
