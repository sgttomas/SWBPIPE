//! The required forms come from PRD section 4 and the model part of section 15.
//! This inventory is independent of enumeration by the generator or the round-trip fixture.
use open_pipe_stress_canonical_json::model::definition::{Form, Offer, MODEL};
use std::collections::BTreeSet;

const ELEMENTS:&str="pipe bend tee branch reducer valve flange expansion_joint rigid olet instrument cap unclassified";
const LOADS:&str="weight_load pressure_load temperature_load point_load imposed_motion wind_load seismic_load occasional_load distributed_load";

fn fields(kind: &str, expected: &str) {
    let spec = MODEL
        .records
        .get(kind)
        .unwrap_or_else(|| panic!("missing record kind {kind}"));
    for term in expected.split_whitespace() {
        let (field, domain) = term.split_once(':').unwrap();
        assert_eq!(
            spec.fields.get(field).map(String::as_str),
            Some(domain),
            "{kind}.{field}"
        );
    }
}

fn domain(name: &str, form: Form, tokens: &str) {
    let actual = &MODEL.types[name];
    assert_eq!(actual.form, form, "{name}");
    let got: BTreeSet<_> = actual.of.iter().map(String::as_str).collect();
    assert_eq!(got.len(), actual.of.len(), "repeated {name} choice");
    assert_eq!(got, tokens.split_whitespace().collect(), "{name}");
}

#[test]
fn project_orientation_and_source_are_independent_of_import_and_geometry() {
    fields("project","up:axis pressure_treatment:treatment shear_model:shear gravity:acceleration near_node_distance:audit_length short_element_length:audit_length invented_values_statement:text");
    domain("audit_length", Form::Quantity, "length");
    fields(
        "import_frame",
        "file:file_name source_up:axis mapped_x:axis mapped_y:axis mapped_z:axis transformed:switch",
    );
    domain("file_name", Form::FileName, "");
    domain("axis", Form::Choice, "+X +Y +Z -X -Y -Z");
    domain("treatment", Form::Choice, "exact_pressure_v3");
    assert!(!MODEL.records["project"]
        .fields
        .contains_key("model_settings"));
    fields("node","number:node_number name:text tags:tags x:length y:length z:length source_frame:import_frame_ref");
    fields(
        "line",
        "number:text name:text tags:tags elements:element_list",
    );
    domain("element_list", Form::References, ELEMENTS);
    domain("node_ref", Form::Reference, "node");
    domain("section_ref", Form::Reference, "section");
    domain("material_ref", Form::Reference, "material");
    domain("line_ref", Form::Reference, "line");
}

#[test]
fn elements_carry_both_planes_and_run_specific_material_and_weight_data() {
    for kind in ELEMENTS.split_whitespace() {
        fields(kind,"from_node:node_ref to_node:node_ref line:line_ref material:material_ref section:section_ref ends:ends offset_x:length offset_y:length offset_z:length component_weight:weight");
        fields(
            kind,
            "local_y_x:dimensionless local_y_y:dimensionless local_y_z:dimensionless",
        );
        fields(kind,"installation_temperature:temperature insulation_thickness:length insulation_density:density lining_thickness:length lining_density:density coating_thickness:length coating_density:density exposed_to_wind:switch");
        fields(kind,"bare_basis:bare_basis imported_weight:linear_weight section_weight:linear_weight entered_weight:linear_weight conversion_gravity:acceleration conversion_basis:weight_basis");
        assert!(MODEL.records[kind].kept);
    }
    domain("bare_basis", Form::Choice, "from_section imported entered");
    domain(
        "weight_basis",
        Form::Choice,
        "mass_per_length force_per_length",
    );
    domain(
        "linear_weight",
        Form::Quantity,
        "force_per_length mass_per_length",
    );
    domain("weight", Form::Quantity, "force mass");
    fields("section","outside_diameter:length wall_thickness:length mill_tolerance:mill_tolerance corrosion_allowance:length nominal_size:text");
    domain("mill_tolerance", Form::Quantity, "length dimensionless");
    fields("material","constitutive_basis:constitutive_basis datum_temperature:temperature expansion_law:material_law");
    fields(
        "material_point",
        "material:material_ref temperature:temperature engineering_strain:dimensionless",
    );
    for kind in ["material", "material_point"] {
        fields(kind,"elastic_modulus:stress shear_modulus:stress poisson_ratio:dimensionless density:density expansion_coefficient:thermal_expansion_coefficient");
    }
    fields(
        "bend",
        "radius:length flexibility_in_plane:dimensionless flexibility_out_of_plane:dimensionless",
    );
    fields("intensification","element:element_ref place:station distance:length in_plane:dimensionless out_of_plane:dimensionless");
    domain("station", Form::Choice, "start end along header branch whole_bend");
    domain("material_basis_ref", Form::Reference, "material_basis");
    fields("material_basis", "name:text");
    fields("material_point", "basis:material_basis_ref");
    fields(
        "case",
        "modulus_basis:material_basis_ref modulus_basis_temperature:temperature",
    );
    for kind in ["valve", "flange"] {
        fields(kind, "use_pipe_section:switch");
    }
    fields("tee", "branch_node:node_ref branch_section:section_ref");
    fields("branch", "run_node:node_ref branch_node:node_ref");
    fields(
        "reducer",
        "outlet_section:section_ref outlet_wall_thickness:length outlet_outside_diameter:length",
    );
    fields(
        "reducer",
        "eccentric_offset_x:length eccentric_offset_y:length eccentric_offset_z:length",
    );
    for kind in ELEMENTS.split_whitespace() {
        fields(
            kind,
            "centre_of_gravity_x:length centre_of_gravity_y:length centre_of_gravity_z:length",
        );
    }
    fields("expansion_joint","axial:linear_stiffness lateral_y:linear_stiffness lateral_z:linear_stiffness torsional:rotational_stiffness angular_y:rotational_stiffness angular_z:rotational_stiffness effective_area:area");
}

#[test]
fn expansion_joints_retain_the_coupled_work_matrix_end_frames_and_explicit_hardware() {
    domain("replaced_span", Form::Reference, "pipe");
    domain("axes_ref", Form::Reference, "joint_axes");
    domain("rod_list", Form::References, "tie_rod");
    domain(
        "joint_hardware",
        Form::Choice,
        "untied explicit_axial_rods_v1",
    );
    domain(
        "joint_pressure",
        Form::Choice,
        "constant_effective_area_reference_v1 unpressurized",
    );
    domain("joint_reference", Form::Choice, "stress_free prestressed");
    fields("expansion_joint", "replaces_span:replaced_span joint_axes:axes_ref end_i_axes:axes_ref end_j_axes:axes_ref installed_reference_temperature:temperature reference_state:joint_reference");
    fields("expansion_joint", "translation_scale:length rotation_scale:angle hardware:joint_hardware rods:rod_list pressure_model:joint_pressure effective_area:area");
    fields(
        "tie_rod",
        "law:rod_law stiffness:linear_stiffness reference_extension:length source_reference:text",
    );
    for axis in ["x", "y", "z"] {
        fields("expansion_joint", &format!("reference_translation_{axis}:length reference_rotation_{axis}:angle end_i_offset_{axis}:length end_j_offset_{axis}:length"));
        fields(
            "tie_rod",
            &format!("offset_i_{axis}:length offset_j_{axis}:length"),
        );
        for column in ["x", "y", "z"] {
            fields("joint_axes", &format!("{axis}{column}:dimensionless"));
        }
    }
    let order = ["tx", "ty", "tz", "rx", "ry", "rz"];
    for (i, row) in order.iter().enumerate() {
        for col in &order[i..] {
            fields("expansion_joint", &format!("work_{row}_{col}:moment"));
        }
    }
}

#[test]
fn supports_and_each_case_have_distinct_parameters_and_overrides() {
    fields("support","cold_load:force hot_load:force constant_load:force stiffness_axis:translation movement_limit:length travel:length source_reference:text load_side_review_reference:text");
    domain("translation", Form::Choice, "UX UY UZ");
    fields("support","family:family node:node_ref number:text name:text tags:tags direction_x:dimensionless direction_y:dimensionless direction_z:dimensionless restraints:restraints");
    fields("support","gap:length friction_coefficient:dimensionless normal_support:friction_normal spring_stiffness:linear_stiffness installed_load:force hanger_type:hanger_type snubber_response:snubber_response snubber_stiffness:linear_stiffness hardware:text");
    domain("family",Form::Choice,"anchor guide line_stop rest gap friction linear_spring variable_spring_hanger spring_hanger constant_effort_support snubber undefined");
    domain("restraints", Form::Set, "UX UY UZ RX RY RZ");
    domain("snubber_response", Form::Choice, "rigid elastic");
    fields("hanger_sizing","support:support_ref load_cases:case_list travel_cases:case_list variation_limit:dimensionless travel_limit:length hardware:text");
    fields("case","loads:load_set category:category pressure_regions:region_list pressure_elongation:switch hydrostatic:switch friction_active:switch omit_lifted_in:case_ref snubbers_active:switch resisted_loads:snubber_set");
    fields("case","temperature_condition:condition_ref pressure_condition:condition_ref contents_condition:condition_ref use_added_weight:switch use_wind_exposure:switch");
    assert!(!MODEL.records["case"].fields.contains_key("kind"));
    fields(
        "support_choice",
        "case:case_ref support:support_ref behaviour:response friction_override:switch",
    );
    domain("response", Form::Choice, "as_designed locked left_out");
    domain("case_ref", Form::Reference, "case");
    domain("load_set", Form::References, LOADS);
    domain("snubber_set", Form::References, LOADS);
    fields(
        "intended_finding",
        "finding:text concerning:record_list intended:switch",
    );
}

#[test]
fn each_run_has_its_own_condition_and_separate_test_inputs() {
    fields("condition", "name:text");
    fields("operating_values","element:element_ref condition:condition_ref temperature:temperature pressure:gauge_pressure contents_density:density");
    fields("test_values","element:element_ref case:case_ref temperature:temperature pressure:gauge_pressure contents_density:density reuse_temperature:condition_source reuse_pressure:condition_source reuse_contents:condition_source");
    domain("element_ref", Form::Reference, ELEMENTS);
    domain("condition_source", Form::Reference, "operating_values");
    domain("condition_ref", Form::Reference, "condition");
    domain("region_list", Form::References, "pressure_region");
    fields(
        "pressure_region",
        "members:element_list terminals:ends pressure:stated_pressure",
    );
    fields("weight_load", "parts:parts gravity:acceleration");
    domain(
        "parts",
        Form::Set,
        "pipe contents insulation lining coating components",
    );
    fields(
        "pressure_load",
        "pressure:gauge_pressure regions:region_list",
    );
    fields(
        "temperature_load",
        "temperature:temperature interval:temperature_interval",
    );
    for kind in ["point_load", "occasional_load"] {
        fields(kind,"node:node_ref force_x:force force_y:force force_z:force moment_x:moment moment_y:moment moment_z:moment axes:coordinate_system");
        fields(kind, "element:element_ref distance:length eccentricity_x:length eccentricity_y:length eccentricity_z:length");
    }
    fields("imposed_motion","support:support_ref movement_x:length movement_y:length movement_z:length rotation_x:angle rotation_y:angle rotation_z:angle");
    fields("wind_profile", "datum_elevation:length");
    fields(
        "wind_level",
        "profile:wind_profile_ref elevation:length pressure:surface_pressure speed:velocity",
    );
    fields("wind_load","profile:wind_profile_ref direction_x:dimensionless direction_y:dimensionless direction_z:dimensionless elements:element_list spans:wind_span_list");
    fields(
        "wind_load",
        "uniform_pressure:surface_pressure shape_factor:dimensionless",
    );
    domain("wind_span_list", Form::References, "wind_span");
    fields(
        "wind_span",
        "element:element_ref start_fraction:dimensionless end_fraction:dimensionless",
    );
    fields(
        "pipe",
        "added_weight:force_per_length added_weight_axis:axis exposed_to_wind:switch",
    );
    fields("seismic_load","acceleration_x:acceleration acceleration_y:acceleration acceleration_z:acceleration g_x:dimensionless g_y:dimensionless g_z:dimensionless gravity:acceleration");
    fields(
        "spectrum",
        "abscissa:spectrum_x ordinate:spectrum_y damping_ratio:dimensionless",
    );
    fields("spectrum_point","spectrum:spectrum_ref period:time frequency:frequency g_multiple:dimensionless acceleration:acceleration");
}

#[test]
fn combinations_name_each_operand_and_a_factor_while_envelopes_have_no_factor() {
    fields("combination", "method:combination_method category:category");
    fields(
        "term",
        "combination:combination_ref operand:result_ref factor:factor",
    );
    domain(
        "combination_method",
        Form::Choice,
        "algebraic absolute srss",
    );
    domain("factor", Form::Quantity, "dimensionless");
    domain("result_ref", Form::Reference, "case combination envelope");
    fields("envelope", "operands:envelope_operands category:category");
    domain(
        "envelope_operands",
        Form::References,
        "case combination envelope",
    );
    assert!(!MODEL.records["envelope"].fields.contains_key("factor"));
    for (domain, expected) in [
        ("factor", Offer::ProposedFactor),
        ("audit_length", Offer::AuditLength),
        ("node_number", Offer::NextNumber),
        ("category", Offer::ProposedCategory),
        ("response", Offer::AsDesigned),
        ("snubber_set", Offer::OccasionalLoads),
    ] {
        assert_eq!(MODEL.types[domain].offer, Some(expected));
    }
}

#[test]
fn import_preserves_end_details_and_unclassified_geometry_without_inventing_sections() {
    fields("end","nominal_size:text nominal_system:nominal_system kind:end_kind equipment_name:text nozzle_name:text node:node_ref element:element_ref x:length y:length z:length");
    domain(
        "end_kind",
        Form::Choice,
        "open closed equipment nozzle branch_open connected",
    );
    domain("nominal_system", Form::Choice, "inch mm");
    domain("ends", Form::References, "end");
    fields("unclassified", "ends:ends source_type:text");
    fields(
        "olet",
        "open_connection:switch run_node:node_ref branch_node:node_ref",
    );
    fields("instrument", "source_type:text");
    fields("cap", "closed_end:end_ref");
    fields(
        "support",
        "source_name:text source_symbol:text source_frame:import_frame_ref",
    );
    for kind in ["line", "support", "unclassified"] {
        assert!(MODEL.records[kind].kept);
    }
    let mut offers = BTreeSet::new();
    for (kind, layout) in &MODEL.records {
        for (name, domain) in &layout.fields {
            let definition = &MODEL.types[domain];
            if definition.form == Form::Quantity && definition.offer.is_some() {
                offers.insert((kind.as_str(), name.as_str()));
            }
        }
    }
    assert_eq!(
        offers,
        BTreeSet::from([
            ("term", "factor"),
            ("project", "near_node_distance"),
            ("project", "short_element_length"),
        ])
    );
}

#[test]
fn the_library_component_edits_have_places_for_geometry_stiffness_and_source() {
    for kind in ["valve", "flange", "reducer", "rigid"] {
        fields(
            kind,
            "rigid_body_length:length end_a_size:length end_b_size:length stiffness_behaviour_reference:text",
        );
        fields(kind, "stiffness_scale:dimensionless linear_stiffness:linear_stiffness rotational_stiffness:rotational_stiffness");
        fields(
            kind,
            "component_weight:weight geometry_source:text modifier_source:text",
        );
    }
    for kind in ["branch", "tee", "olet"] {
        fields(kind, "run_size:length header_size:length connection_angle:angle connection_type:text reinforcement_area:area");
        fields(
            kind,
            "flexibility_factor:dimensionless geometry_source:text modifier_source:text",
        );
    }
    fields(
        "bend",
        "radius:length angle:angle geometry_source:text modifier_source:text",
    );
    fields("expansion_joint", "movement_limit:length geometry_source:text hardware_reference:text manufacturer_reference:text pressure_thrust_reference:text");
}

#[test]
fn the_carried_operations_have_a_place_for_stations_preferences_and_pack_references() {
    fields(
        "point_load",
        "node:node_ref element:element_ref distance:length",
    );
    fields(
        "rule_pack_ref",
        "version:text checksum:digest redistribution_status:rule_status source_notice:text",
    );
    for dimension in [
        "length",
        "force",
        "moment",
        "pressure",
        "stress",
        "temperature",
        "angle",
    ] {
        let key = format!("display_{dimension}");
        assert_eq!(MODEL.records["project"].fields[&key], key);
        domain(&key, Form::Unit, dimension);
    }
}

// Why: A field given the wrong basis would still satisfy the definition's own check.
#[test]
fn every_pressure_says_what_it_is_measured_from() {
    let mut found = BTreeSet::new();
    for (kind, layout) in &MODEL.records {
        for (name, domain) in &layout.fields {
            if let Some(basis) = MODEL.types[domain].basis {
                found.insert((kind.as_str(), name.as_str(), format!("{basis:?}")));
            }
        }
    }
    let expected = [
        ("operating_values", "pressure", "Gauge"),
        ("pressure_load", "pressure", "Gauge"),
        ("pressure_region", "pressure", "StatedInRecord"),
        ("test_values", "pressure", "Gauge"),
        ("wind_level", "pressure", "NotApplicable"),
        ("wind_load", "uniform_pressure", "NotApplicable"),
    ];
    assert_eq!(found, expected.map(|(k, f, b)| (k, f, b.to_owned())).into());
}
