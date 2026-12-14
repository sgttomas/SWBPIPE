use open_pipe_stress_mechanics_benchmarks as mech;
use open_pipe_stress_nonlinear_benchmarks as nl;
use open_pipe_stress_stress_benchmarks as stress;
use open_pipe_stress_stress_recovery::recover_stresses;
use serde_json::{json, Value};

fn nonlinear() -> Vec<Value> {
    let mut rows = Vec::new();
    for f in nl::fixture_inventory() {
        let run = f.run().unwrap();
        let expected = f
            .expected_states
            .iter()
            .map(|s| (s.support_id, s.state.as_str()))
            .collect::<Vec<_>>();
        let states = run
            .states
            .iter()
            .map(|s| (&s.support_id, s.state.as_str()))
            .collect::<Vec<_>>();
        rows.push(
            json!({"id":f.fixture_id,"source":f.provenance.source_location,
            "states":states,"expected":expected,"changes":run.changed_supports,
            "expected_changes":f.expected_changed_supports,
            "residual":run.residual_norm,"expected_residual":f.expected_residual_norm,
            "converged":run.converged,"expected_converged":f.expected_converged,
            "matched":f.matches_expected_outcome()}),
        );
    }
    for f in nl::assembled_fixture_inventory()
        .into_iter()
        .chain(nl::assembled_multisupport_depth_inventory())
        .chain(nl::assembled_multisupport_acceptance_inventory())
    {
        let run = f.run().unwrap();
        let expected = f
            .expected_final_states
            .iter()
            .map(|s| (s.support_id, s.state.as_str()))
            .collect::<Vec<_>>();
        let states = run
            .final_states
            .iter()
            .map(|s| (&s.support_id, s.state.as_str()))
            .collect::<Vec<_>>();
        rows.push(json!({"id":f.fixture_id,"source":f.provenance.source_location,
            "states":states,"expected":expected,
            "residual":run.iterations.last().unwrap().active_set.residual_norm,
            "expected_residual":f.expected_final_residual_norm,
            "details":run.iterations.iter().map(|it|json!({
                "u":it.displacements,"r":it.reactions,
                "slide":it.applied_sliding_friction_forces.iter().map(|f| (f.global_dof,f.force)).collect::<Vec<_>>(),
                "changes":it.active_set.changed_supports.len(),
                "force":it.residuals.max_abs_free_dof_force_residual,
                "moment":it.residuals.max_abs_free_dof_moment_residual,
                "work":it.residuals.max_abs_free_dof_work_residual,
                "delta":[it.residuals.max_abs_translation_delta_from_previous,it.residuals.max_abs_rotation_delta_from_previous,
                         it.residuals.max_abs_force_reaction_delta_from_previous,it.residuals.max_abs_moment_reaction_delta_from_previous]
            })).collect::<Vec<_>>(),
            "iterations":run.iterations.len(),"expected_iterations":f.expected_iteration_count,
            "converged":run.converged,"expected_converged":f.expected_converged,
            "diagnostics":format!("{:?}",run.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>()),
            "expected_diagnostics":format!("{:?}",f.expected_diagnostic_codes),
            "matched":f.matches_expected_outcome()}));
    }
    rows
}

fn blocked() -> Value {
    let a = stress::recover_tp_phys_008_thermal_axial_effect_to_stress_fixture();
    let b = stress::recover_tp_phys_009_combined_axial_bending_to_stress_fixture();
    let hot = recover_stresses(&stress::modulusbasis_hot_state_input());
    let range = stress::recover_modulusbasis_range_fixture();
    assert!(!a.end_stress.is_blocked() && !a.station_stress.is_blocked());
    assert!(!b.station_stress.is_blocked() && !hot.is_blocked() && !range.is_blocked());
    let basis = range.modulus_basis.unwrap();
    assert_eq!(
        basis.first_state_basis_ref,
        stress::MODULUSBASIS_HOT_BASIS_LABEL
    );
    assert_eq!(
        basis.second_state_basis_ref,
        stress::MODULUSBASIS_COLD_BASIS_LABEL
    );
    assert_eq!(
        a.station_sweep_resultants.len(),
        a.station_sweep_stresses.len()
    );
    let sweep = a
        .station_sweep_resultants
        .iter()
        .zip(a.station_sweep_stresses)
        .map(|(r, s)| {
            assert!(!s.is_blocked());
            (
                r.station_fraction,
                s.station_fraction,
                r.axial_force,
                s.stress.components.axial_normal.unwrap(),
            )
        })
        .collect::<Vec<_>>();
    json!({
       "STRESS-TP-PHYS-008-THERMAL-AXIAL-EFFECT-TO-STRESS":{
         "end_j_axial_force":a.end_resultants.axial_force,
         "end_j_axial_normal":a.end_stress.components.axial_normal.unwrap(),
         "station_midspan_axial_force":a.station_resultants.axial_force,
         "station_midspan_axial_normal":a.station_stress.stress.components.axial_normal.unwrap(),
         "station_sweep_count":sweep.len()
       },
       "STRESS-TP-PHYS-009-COMBINED-AXIAL-BENDING-TO-STRESS":{
         "station_midspan_axial_force":b.station_resultants.axial_force,
         "station_midspan_bending_z":b.station_resultants.bending_moment_z,
         "station_midspan_axial_normal":b.station_stress.stress.components.axial_normal.unwrap(),
         "station_midspan_bending_normal_z":b.station_stress.stress.components.bending_normal_z.unwrap()
       },
       "STRESS-TP-PMM-P3-MODULUSBASIS-RANGE-STRESS":{
          "hot_axial_normal":hot.components.axial_normal.unwrap(),
          "axial_normal_range":range.ranges.axial_normal_range.unwrap()
       },
       "sweep":sweep,
       "crown":stress::recover_pressure_crown_membrane_hoop().unwrap()
    })
}

// Why: The benchmark fills both stiffness fields from its hand calculation.
fn branch_stiffness() -> Value {
    use open_pipe_stress_frame_kernel::{
        assemble_global_stiffness, FrameElement, FrameNode, FrameSection,
    };
    let s = FrameSection::new(1200., 500., 2., 3., 4., 1.5).unwrap();
    let a = FrameNode::new(0, [-2., 0., 0.]).unwrap();
    let j = FrameNode::new(1, [0., 0., 0.]).unwrap();
    let b = FrameNode::new(2, [3., 0., 0.]).unwrap();
    let t = FrameNode::new(3, [0., 4., 0.]).unwrap();
    let elements = [
        FrameElement::new(a, j, s, [0., 1., 0.]).unwrap(),
        FrameElement::new(j, b, s, [0., 1., 0.]).unwrap(),
        FrameElement::new(j, t, s, [1., 0., 0.]).unwrap(),
    ];
    let k = assemble_global_stiffness(4, &elements).unwrap();
    json!({"branch_axial_stiffness": k[19][19],
           "header_lateral_stiffness": k[7][7] + k[7][19]})
}

fn main() {
    let mechanics = mech::fixture_inventory()
        .into_iter()
        .map(|f| {
            let values = f
                .expected_values
                .into_iter()
                .map(|v| (v.name, v.value, v.unit, v.dimension))
                .collect::<Vec<_>>();
            json!({"id":f.fixture_id,"values":values,"source":f.provenance.source_location})
        })
        .collect::<Vec<_>>();
    let stresses = stress::fixture_inventory()
        .into_iter()
        .map(|f| {
            let values = f
                .expected_values
                .into_iter()
                .map(|v| (v.name, v.value, v.unit, v.dimension))
                .collect::<Vec<_>>();
            json!({"id":f.fixture_id,"values":values,"source":f.provenance.source_location})
        })
        .collect::<Vec<_>>();
    let pressure=stress::recover_pressure_hoop_longitudinal_fixture().unwrap()
        .into_iter().map(|run|json!({"restrained":run.restrained,"mode":run.mode.as_str(),"status":run.envelope["status"]["mechanics"],"rows":run.envelope["results"],
        "regions":run.envelope["contract_evidence"]["pressure"],
        "assembly":run.envelope["contract_evidence"]["exact_cases"].as_array().unwrap().iter().map(|v|(&v["load_case_id"],&v["pressure_rhs_assembly"]["pressure_elongation"])).collect::<Vec<_>>()}))
        .collect::<Vec<_>>();
    let mut tips = Vec::new();
    for k in mech::CBDFE_FLEXIBILITY_FACTORS {
        for (plane, case) in [
            ("in", mech::CurvedBendDistributedLoadCase::InPlane),
            ("out", mech::CurvedBendDistributedLoadCase::OutOfPlane),
        ] {
            let result = mech::solve_curved_bend_distributed_fixed_end(k, case).unwrap();
            tips.push((result.flexibility_factor, plane, result.tip_displacements));
        }
    }
    let loops = mech::EXPANSION_LOOP_FLEXIBILITY_FACTORS.map(|k| {
        let r = mech::solve_expansion_loop_curved_bend_thermal(k).unwrap();
        (
            r.in_plane_flexibility_factor,
            r.h_a,
            r.v_a,
            r.t2_ux_displacement,
        )
    });
    let eight = mech::solve_tp_phys_008_thermal_pressure_axial_effects().unwrap();
    let nine = mech::solve_tp_phys_009_combined_load_axial_effects().unwrap();
    let fourteen = mech::solve_tp_phys_014_canonical_analytical_payload().unwrap();
    let sweep = |items: Vec<mech::AxialEffectStationResultant>| {
        items
            .into_iter()
            .map(|v| (v.station_fraction, v.axial_force, v.shear_y, v.bending_z))
            .collect::<Vec<_>>()
    };
    let results = mech::tp_phys_015a_canonical_solve_result_envelope().unwrap();
    let data = json!({"mechanics":mechanics,"stress":stresses,"nonlinear":nonlinear(),
        "tips":tips,"loops":loops,
        "mech8":sweep(eight.station_sweep),"mech9":sweep(nine.station_sweep),
        "ends8":[eight.end_i_axial_force,eight.end_j_axial_force],
        "reactions14":[fourteen.support_reaction_node_0_uy_force,fourteen.support_reaction_node_0_rz_moment],
        "branch":branch_stiffness(),
        "fixed_end":mech::solve_cantilever_tip_force_fixed_end_moment().unwrap(),
        "portal":mech::solve_portal_frame_sway().unwrap(),
        "thermal":mech::solve_fixed_fixed_thermal_restraint_force().unwrap(),
        "tp015":results.envelope.result_sets.iter().flat_map(|s|s.values.iter().map(|r|(&r.result_id,r.magnitude,&r.unit))).collect::<Vec<_>>(),"pressure":pressure,"blocked":blocked()});
    serde_json::to_writer(std::io::stdout(), &data).unwrap();
}
