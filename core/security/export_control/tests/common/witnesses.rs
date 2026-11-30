//! Every committed report witness the vectors name, as a literal compile read. The vectors list
//! them by path; `witness` refuses a path that is not here, so a witness added to the vitest
//! fails until it is added here too.
#![allow(dead_code)]

const WITNESSES: &[(&str, &str)] = &[
    ("fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json", include_str!("../../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json")),
    ("fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json", include_str!("../../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json")),
    ("fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.app_render_request.json", include_str!("../../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.app_render_request.json")),
    ("fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json", include_str!("../../../../../fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json")),
    ("fixtures/reports/invented/report_members_vectors/coordinate_system_not_text.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/coordinate_system_not_text.json")),
    ("fixtures/reports/invented/report_members_vectors/coordinate_systems_order_and_trim.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/coordinate_systems_order_and_trim.json")),
    ("fixtures/reports/invented/report_members_vectors/empty_rows.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/empty_rows.json")),
    ("fixtures/reports/invented/report_members_vectors/exact_unknown_kind_units.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/exact_unknown_kind_units.json")),
    ("fixtures/reports/invented/report_members_vectors/section_basis_nel_alone.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/section_basis_nel_alone.json")),
    ("fixtures/reports/invented/report_members_vectors/section_basis_trim.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/section_basis_trim.json")),
    ("fixtures/reports/invented/report_members_vectors/session_diagnostics_after_results.json", include_str!("../../../../../fixtures/reports/invented/report_members_vectors/session_diagnostics_after_results.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_2_connector.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_connector.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_2_connector_combinations.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_connector_combinations.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_2_load_reference_states.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_load_reference_states.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_2_realized_bend.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_realized_bend.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_2_straight.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_straight.json")),
    ("fixtures/reports/invented/exact_report_package_requests/pressure_source_1.json", include_str!("../../../../../fixtures/reports/invented/exact_report_package_requests/pressure_source_1.json")),
    ("fixtures/reports/invented/user_release_exact/pressure_2_straight.json", include_str!("../../../../../fixtures/reports/invented/user_release_exact/pressure_2_straight.json")),
    ("fixtures/reports/invented/user_release_exact/pressure_source_1.json", include_str!("../../../../../fixtures/reports/invented/user_release_exact/pressure_source_1.json")),
    ("fixtures/reports/invented/user_release_runner_refusal_request.json", include_str!("../../../../../fixtures/reports/invented/user_release_runner_refusal_request.json")),
    ("fixtures/reports/invented/user_release_derivation_vectors.json", include_str!("../../../../../fixtures/reports/invented/user_release_derivation_vectors.json")),
    ("fixtures/reports/invented/report_by_handle_vectors/health_lines.json", include_str!("../../../../../fixtures/reports/invented/report_by_handle_vectors/health_lines.json")),
    ("fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion.json", include_str!("../../../../../fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion.json")),
    ("fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion_carried.json", include_str!("../../../../../fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion_carried.json")),
    ("fixtures/reports/invented/calculation_report_fixture.json", include_str!("../../../../../fixtures/reports/invented/calculation_report_fixture.json")),
    // The headless runner's export-results witness: a package request and its render input.
    ("validation/witness/inputs/del1005_export_results_success_input.json", include_str!("../../../../../validation/witness/inputs/del1005_export_results_success_input.json")),
    // The model the runner refusal request and the export-results witness were derived with.
    ("fixtures/model_operations/precision_connected_ui_model.json", include_str!("../../../../../fixtures/model_operations/precision_connected_ui_model.json")),
];

/// The committed witness at `path`, parsed.
pub fn witness(path: &str) -> serde_json::Value {
    let (_, text) = WITNESSES.iter().find(|(known, _)| *known == path).unwrap_or_else(|| panic!("witness {path} is not compiled into the tests"));
    serde_json::from_str(text).expect("committed JSON")
}

/// Every compiled-in path.
pub fn paths() -> Vec<&'static str> {
    WITNESSES.iter().map(|(path, _)| *path).collect()
}
