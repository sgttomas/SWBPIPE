"""DEL-02-01 VER-008. Classification of the exact runner's case rows.

Keys are the kind and its published unit together. A support component may
be a force or a moment, and a support movement may be a rotation. Unlisted
signatures are errors, even if the unit alone appears to identify a kind.
"""

# REQ-040 includes member actions (including the joint and its rods),
# relative as well as absolute movements, support loads, their components
# and published magnitudes. Keep the runner's sign on each. The applied
# hanger forces and the derived contact normal are physical case loads.
REQUIRED = {
    "mm": {
        "displacement_magnitude",
        "global_nodal_displacement_x",
        "global_nodal_displacement_y",
        "global_nodal_displacement_z",
        "nonlinear_support_final_displacement",
        "nonlinear_support_final_relative_displacement",
    },
    "m": {"connector_generalized_translation_v1"},
    "rad": {
        "global_nodal_rotation_x",
        "global_nodal_rotation_y",
        "global_nodal_rotation_z",
        "connector_generalized_rotation_v1",
        "nonlinear_support_final_displacement",
        "nonlinear_support_final_relative_displacement",
    },
    "N": {
        "constant_effort_support_applied_load",
        "variable_spring_hanger_applied_load",
        "nonlinear_support_final_reaction",
        "nonlinear_support_friction_normal_reaction_derived",
        "support_reaction_component_v2",
        "support_reaction_force_magnitude_v2",
        "element_local_axial_force",
        "element_local_shear_force_y",
        "element_local_shear_force_z",
        "element_global_end_force_v1",
        "pipe_wall_axial_force_v2",
        "pipe_effective_axial_force_v2",
        "pipe_wall_endpoint_action_v2",
        "connector_endpoint_force_v1",
        "connector_generalized_force_v1",
        "connector_effective_axial_force_v1",
        "connector_pressure_force_v1",
        "connector_tie_rod_force_v1",
    },
    "N*m": {
        "nonlinear_support_final_reaction",
        "support_reaction_component_v2",
        "support_reaction_moment_magnitude_v2",
        "element_global_end_moment_v1",
        "element_local_bending_moment_y",
        "element_local_bending_moment_z",
        "element_local_torsional_moment",
        "connector_endpoint_moment_v1",
        "connector_generalized_moment_v1",
    },
    # REQ-040 and REQ-044. Keep all published stations, physical stress
    # extremes and maxima on each section (DEL-03-08 AC-012), including
    # reference pipe sections. Wall membrane Nw/As keeps its own meaning.
    "MPa": {
        "element_local_axial_normal_stress",
        "element_local_bending_normal_stress_y",
        "element_local_bending_normal_stress_z",
        "element_local_torsional_shear_stress",
        "element_local_normal_stress_extreme",
        "element_local_transverse_shear_stress_maximum",
        "pipe_section_pressure_hoop_stress",
        "pipe_section_pressure_longitudinal_stress",
    },
    "Pa": {
        "pipe_axial_membrane_stress_v2",
        "pipe_elastic_normal_stress_maximum_v2",
        "pipe_lame_hoop_stress_v2",
        "pipe_lame_radial_stress_v2",
        "pipe_toroidal_membrane_hoop_stress_v1",
        "pipe_toroidal_radial_surface_stress_v1",
        "curved_bend_directional_intensified_bending_stress_v1",
        "curved_bend_directional_intensified_bending_maximum_v1",
        "branch_intensified_bending_stress_v1",
    },
}
KINDS = {
    "mm": "displacement", "m": "displacement", "rad": "rotation",
    "N": "force", "N*m": "moment", "MPa": "stress", "Pa": "stress",
}

# Input echo only. Keep the original request, exclude the echo from physical results.
# It repeats a prescribed friction parameter. Neither REQ-040 nor REQ-044
# asks for that input to be returned as a result.
INPUT_FORCE = ("nonlinear_support_friction_normal_reaction_input", "N")

# Descriptive records, convergence observations and solver residuals
# describe the calculation. Even when dimensioned they give no physical
# movement, load or stress at an entity. In particular, work is energy.
DIAGNOSTICS = {
    ("linear_solver_mode_basis", "mode_code"),
    ("modulus_basis_record", "record"),
    ("nonlinear_support_active_set_converged_flag", "boolean"),
    ("nonlinear_support_active_set_final_residual_count", "count"),
    ("nonlinear_support_active_set_iteration_count", "count"),
    ("nonlinear_support_free_dof_work_residual", "N*m"),
    ("nonlinear_support_observed_free_dof_force_residual", "N"),
    ("nonlinear_support_observed_free_dof_moment_residual", "N*m"),
    ("nonlinear_support_observed_max_force_reaction_delta", "N"),
    ("nonlinear_support_observed_max_moment_reaction_delta", "N*m"),
    ("nonlinear_support_observed_max_rotation_delta", "rad"),
    ("nonlinear_support_observed_max_translation_delta", "mm"),
}

# These rows describe the model and its inputs. They have no load case.
MODEL_REVIEWS = {
    ("curved_bend_macro_element_review", "unitless"),
    ("constant_effort_user_input_review", "N"),
    ("constant_effort_user_input_review", "m"),
    ("spring_hanger_user_input_review", "N"),
    ("spring_hanger_user_input_review", "m"),
    ("spring_hanger_user_input_review", "N/m"),
    ("spring_hanger_user_input_review", "N*m/rad"),
}

# The state code is categorical. Preserve the exact distinction the
# runner made without inferring a state from a reaction or its sign.
STATE = ("nonlinear_support_active_set_state_code", "state_code")
STATE_NAMES = {0: "inactive", 1: "active", 2: "sticking", 3: "sliding"}
