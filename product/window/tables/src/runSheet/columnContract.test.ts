import {test} from "node:test";
import assert from "node:assert/strict";
import {componentFields,supportFields,type Field} from "./runSheetComponents.js";
import {elements} from "./runSheetModel.js";

function readings(list:Field[]) {
  assert.equal(new Set(list.map(item=>item.key)).size,list.length);
  assert.equal(new Set(list.map(item=>item.label)).size,list.length);
  return Object.fromEntries(list.map(({key,label,quantity,choices})=>[key,
    choices ? [label,...choices] : quantity ? label+" [unit]" : label]));
}

test("the row editor labels dimensions, source text and the separate connection at a tee or branch",()=>{
  const rigid={
    rigid_body_length:"Body length [unit]",end_a_size:"End A size [unit]",end_b_size:"End B size [unit]",
    component_weight:"Weight [unit]",centre_of_gravity_x:"COG X [unit]",centre_of_gravity_y:"COG Y [unit]",
    centre_of_gravity_z:"COG Z [unit]",stiffness_behaviour_reference:"Stiffness behaviour reference",
    geometry_source:"Geometry source",stiffness_scale:"Stiffness scale [unit]",modifier_source:"Stiffness scale source",
  };
  for(const kind of ["reducer","valve","flange","rigid"])assert.deepEqual(readings(componentFields(kind)),rigid,kind);
  assert.deepEqual(readings(componentFields("pipe")),{});
  assert.deepEqual(readings(componentFields("bend")),{
    radius:"Bend radius [unit]",angle:"Bend angle [unit]",geometry_source:"Geometry source",
    flexibility_in_plane:"In-plane flexibility [unit]",flexibility_out_of_plane:"Out-of-plane flexibility [unit]",
    modifier_source:"Flexibility source",
  });
  for(const kind of ["tee","branch"])assert.deepEqual(readings(componentFields(kind)),{
    branch_node:"Branch node",connection_type:"Connection type",connection_angle:"Connection angle [unit]",
    run_size:"Run size [unit]",header_size:"Header size [unit]",geometry_source:"Geometry source",
  });
  assert.deepEqual(Object.fromEntries(elements),{pipe:"Straight pipe",bend:"Bend",tee:"Tee",branch:"Branch",
    reducer:"Reducer",valve:"Valve",flange:"Flange",expansion_joint:"Expansion joint",rigid:"Rigid element",
    olet:"Olet",instrument:"Instrument",cap:"Cap",unclassified:"Unclassified"});
});

test("two attachments, a translation, a rotation and the whole symmetric six-axis joint matrix are distinct",()=>{
  const layout:Record<string,string|string[]>={
    motion_basis:"Motion basis",reference_state:"Reference state",end_i_axes:"Start axes ID",end_j_axes:"End axes ID",
    joint_axes:"Joint axes ID",source_reference:"Joint source",measurement_restraints:"Measurement restraints",
    basis_transform_reference:"Basis transform reference",validity_statement:"Validity statement",
    temperature_applicability:"Temperature applicability",installed_reference_temperature:"Installed temperature [unit]",
    calibration:"Calibration",installed_geometry:"Installed geometry",
    includes_pressure_dependent_tangent:["Pressure-dependent tangent","true","false"],
    stiffness_representation:"Stiffness representation",stiffness_source_reference:"Stiffness source",
    stiffness_measurement_restraints:"Stiffness measurement restraints",stiffness_basis_transform_reference:"Stiffness basis transform",
    translation_scale:"Translation scale [unit]",rotation_scale:"Rotation scale [unit]",pressure_model:"Pressure model",hardware:"Hardware",
  };
  for (const axis of ["x","y","z"]) {
    const suffix=" "+axis.toUpperCase()+" [unit]";
    layout["end_i_offset_"+axis]="Start offset"+suffix;
    layout["end_j_offset_"+axis]="End offset"+suffix;
    layout["reference_translation_"+axis]="Reference translation"+suffix;
    layout["reference_rotation_"+axis]="Reference rotation"+suffix;
  }
  for(const pair of ["tx tx","tx ty","tx tz","tx rx","tx ry","tx rz","ty ty","ty tz","ty rx","ty ry","ty rz",
    "tz tz","tz rx","tz ry","tz rz","rx rx","rx ry","rx rz","ry ry","ry rz","rz rz"]) {
    layout["work_"+pair.replace(" ","_")]="Work "+pair.replace(" "," / ")+" [unit]";
  }
  assert.deepEqual(readings(componentFields("expansion_joint")),layout);
});

test("each support prompts for its own hardware, load, source and direction",()=>{
  const direction=["Sense","positive","negative","both"];
  const spring={spring_stiffness:"Spring stiffness [unit]",stiffness_axis:["Stiffness axis","UX","UY","UZ"]};
  const travel={source_reference:"Support source",travel:"Travel [unit]"};
  const fields={
    anchor:{},guide:{},line_stop:{},
    rest:{sense:direction},gap:{sense:direction,gap:"Clearance [unit]"},
    friction:{friction_coefficient:"Friction coefficient [unit]",reference_load:"Normal load [unit]"},
    linear_spring:spring,
    variable_spring_hanger:{hanger_type:["Hanger type","variable_spring_hanger"],...spring,...travel,
      cold_load:"Cold load [unit]",hot_load:"Hot load [unit]",installed_load:"Installed load [unit]"},
    constant_effort_support:{hanger_type:["Hanger type","constant_effort_support"],...travel,constant_load:"Constant load [unit]"},
    snubber:{snubber_response:["Response","rigid","elastic"],snubber_stiffness:"Elastic stiffness [unit]"},
  };
  for (const [family,expected] of Object.entries(fields))assert.deepEqual(readings(supportFields(family)),expected,family);
});
