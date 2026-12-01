//! S11 site test, S11-K part (S11 section 4.3 rule 7, ROOT R3-3, V1 R3B-5;
//! RV1-N1 in S11-F).
//!
//! The section 2.5 table is this test's constant. Outside `#[cfg(test)]` items,
//! the scanner counts, per enclosing function:
//! - every compound assignment (`+=`, `-=`), floating-point or integer;
//! - every `.sum(`, `.sum::<` and `fold(`;
//! - (RV1-N1, S11-F) every self-assignment fold written `x = x + ...`,
//!   `x = x - ...`, `x = checked_value(x + ...)` or `x = checked_value(x - ...)`,
//!   where `x` is a place expression (an identifier, possibly with `let`,
//!   `mut`, a type, indexing, field access or a leading `*`) repeated verbatim
//!   at the start of the right-hand side.
//!
//! The table below is keyed by (file, function) and records the exact count
//! and the disposition of each match: an E-site / KS-site, or an explicit
//! exemption with its reason. A new accumulation of these shapes anywhere,
//! including inside an already-listed function, changes a count and fails the
//! test, so extending the table is a visible edit. The E-site functions of
//! S11-K are listed with count 0: they sum through
//! `exact_sum::ExactAccumulator`.
//!
//! Limits (what the scan cannot see; S11 section 4.3, RV1-N1). It is a source
//! scan, not a type check. It does not see a fold written in any other shape:
//! `s = v + s`, `s = t + v` with `t` a copy of `s`, a fold through a helper
//! function or closure, `iter().product()`, `map(..).collect()` followed by a
//! later sum, or a sum formed in another file. KS1 and KS3 keep their legacy
//! binary64 expressions (option (c) and uncoupled rows), so their rows are
//! nonzero and a restored fold on the exact rows would not change the count:
//! the numeric K4/K11 tests and the option (c) pins, not this table, kill
//! those mutants. The `product_physics` part of the site test is
//! `product_physics/tests/s11f_site_test.rs` (S11-F).
use std::collections::BTreeMap;

struct Source {
    name: &'static str,
    text: &'static str,
}

const SOURCES: &[Source] = &[
    Source {
        name: "FK/structural/retained/declared.rs",
        text: include_str!("../src/structural/retained/declared.rs"),
    },
    Source {
        name: "FK/structural/retained/product_certificate/loaded_maximum.rs",
        text: include_str!("../src/structural/retained/product_certificate/loaded_maximum.rs"),
    },
    Source {
        name: "FK/structural/retained/product_certificate/final_case.rs",
        text: include_str!("../src/structural/retained/product_certificate/final_case.rs"),
    },
    Source {
        name: "FK/lib.rs",
        text: include_str!("../src/lib.rs"),
    },
    Source {
        name: "FK/structural.rs",
        text: include_str!("../src/structural.rs"),
    },
    Source {
        name: "FK/structural/exact_boundary.rs",
        text: include_str!("../src/structural/exact_boundary.rs"),
    },
    // K1 (manager-approved additive extension): the sparse representation.
    Source {
        name: "FK/structural/sparse.rs",
        text: include_str!("../src/structural/sparse.rs"),
    },
    Source {
        name: "FK/load_ledger.rs",
        text: include_str!("../src/load_ledger.rs"),
    },
    // T4-U3 (slot table S15): the objective connector.
    Source {
        name: "FK/connector.rs",
        text: include_str!("../src/connector.rs"),
    },
    // T4-U5b (declared, additive): the explicit elastic tie rod.
    Source {
        name: "FK/tie_rod.rs",
        text: include_str!("../src/tie_rod.rs"),
    },
    Source {
        name: "FK/exact_sum.rs",
        text: include_str!("../src/exact_sum.rs"),
    },
    Source {
        name: "SA/structural_adapter.rs",
        text: include_str!("../../nonlinear_integration/src/structural_adapter.rs"),
    },
    Source {
        name: "nonlinear_integration/lib.rs",
        text: include_str!("../../nonlinear_integration/src/lib.rs"),
    },
    Source {
        name: "nonlinear_integration/shared_dof.rs",
        text: include_str!("../../nonlinear_integration/src/shared_dof.rs"),
    },
    Source {
        name: "SP/lib.rs",
        text: include_str!("../../straight_pipe/src/lib.rs"),
    },
    Source {
        name: "CB/lib.rs",
        text: include_str!("../../curved_bend/src/lib.rs"),
    },
    // T4-U1 (T4-RV12 N-1, a declared extension): CB's stable small-angle
    // series (stiffness formation). Its Horner and power updates are not a
    // counted shape today; a later fold there changes a count here.
    Source {
        name: "CB/arc_integrals.rs",
        text: include_str!("../../curved_bend/src/arc_integrals.rs"),
    },
    Source {
        name: "load_case_algebra/lib.rs",
        text: include_str!("../../../loads/load_case_algebra/src/lib.rs"),
    },
    // K-D5's formation check (ROOT, on K1's PR, a separate item).
    Source {
        name: "FK/structural/formation_check.rs",
        text: include_str!("../src/structural/formation_check.rs"),
    },
    Source {
        name: "FK/structural/certified_recovery.rs",
        text: include_str!("../src/structural/certified_recovery.rs"),
    },
    // T4-U1b (declared additive extension; O-11): the arc
    // load certificate.
    Source {
        name: "FK/structural/arc_certificate.rs",
        text: include_str!("../src/structural/arc_certificate.rs"),
    },
    Source {
        name: "FK/structural/retained/work.rs",
        text: include_str!("../src/structural/retained/work.rs"),
    },
    Source {
        name: "FK/structural/retained/origins.rs",
        text: include_str!("../src/structural/retained/origins.rs"),
    },
    // K4 (ROOT's K4 ruling Q8, a declared extension): the W1a kernel method.
    Source {
        name: "FK/structural/retained/wide_sum.rs",
        text: include_str!("../src/structural/retained/wide_sum.rs"),
    },
    Source {
        name: "FK/structural/retained/source.rs",
        text: include_str!("../src/structural/retained/source.rs"),
    },
    Source {
        name: "FK/structural/retained/ledger.rs",
        text: include_str!("../src/structural/retained/ledger.rs"),
    },
    Source {
        name: "FK/structural/retained/assemble.rs",
        text: include_str!("../src/structural/retained/assemble.rs"),
    },
    Source {
        name: "FK/structural/retained/factor.rs",
        text: include_str!("../src/structural/retained/factor.rs"),
    },
    Source {
        name: "FK/structural/retained/recover.rs",
        text: include_str!("../src/structural/retained/recover.rs"),
    },
    Source {
        name: "FK/structural/retained/adaptive.rs",
        text: include_str!("../src/structural/retained/adaptive.rs"),
    },
    Source {
        name: "FK/structural/retained/combine.rs",
        text: include_str!("../src/structural/retained/combine.rs"),
    },
    // I42: new private numerical entries participate in the same source scan.
    Source {
        name: "FK/structural/retained/product_certificate.rs",
        text: include_str!("../src/structural/retained/product_certificate.rs"),
    },
    Source {
        name: "FK/structural/retained/product_certificate/bridge.rs",
        text: include_str!("../src/structural/retained/product_certificate/bridge.rs"),
    },
    Source {
        name: "FK/structural/retained/directed/certificate.rs",
        text: include_str!("../src/structural/retained/directed/certificate.rs"),
    },
    Source {
        name: "FK/structural/retained/product_certificate/source_residual.rs",
        text: include_str!("../src/structural/retained/product_certificate/source_residual.rs"),
    },
    // K4, D1 revision 5a.3 (ROOT's A3-0 rulings): directed rounding, the
    // certified bounds and the verification.
    Source {
        name: "FK/structural/retained/directed.rs",
        text: include_str!("../src/structural/retained/directed.rs"),
    },
    Source {
        name: "FK/structural/retained/bound.rs",
        text: include_str!("../src/structural/retained/bound.rs"),
    },
    Source {
        name: "FK/structural/retained/verify.rs",
        text: include_str!("../src/structural/retained/verify.rs"),
    },
];

/// (file, function, exact match count, disposition of each match).
const TABLE: &[(&str, &str, usize, &str)] = &[
    ("FK/structural/retained/declared.rs", "form", 1, "integer: canonical authored term cursor; every D1-D5 product and sum uses actual wide/sum work"),
    ("FK/structural/retained/product_certificate/loaded_maximum.rs", "search", 1, "integer: bounded split count; every objective/control/tangent arithmetic operation is directed and metered"),
    ("FK/structural/retained/wide_sum.rs", "canonical_net", 1, "integer: top limb scan; each low/top/shift limb is charged explicitly, at most three used-limb passes"),
    ("FK/structural/retained/product_certificate/loaded_maximum.rs", "evidence", 0, "exact dyadic symmetric/half-upper evidence with actual helper arithmetic collected before completion"),
    ("FK/structural/retained/product_certificate/final_case.rs", "corners", 0, "fixed four-corner signed product/quotient; directed arithmetic with producing work"),
    ("FK/structural/retained/product_certificate/final_case.rs", "exact_test", 0, "exact final allowance/decimal comparison; producing sum collected on every exit"),
    ("FK/structural/retained/product_certificate/final_case.rs", "gate", 0, "fixed raw/SI endpoint distances and unchanged final predicates"),
    ("FK/structural/retained/directed/certificate.rs", "compare_owned", 1, "integer: comparison counter increment after the explicit 64-comparison guard; each comparison uses one exact sum"),
    ("FK/structural/retained/product_certificate.rs", "status", 1, "integer: joins checked entry/work status; no floating reduction"),
    ("FK/structural/retained/product_certificate.rs", "round", 1, "integer: actual preparation conversion prefix advances only after the fixed nine-slot pre-call guard; no floating reduction"),
    ("FK/structural/retained/product_certificate.rs", "scalar_owned", 0, "fixed directed arithmetic; each actual context and exact sum collected on all exits"),
    ("FK/structural/retained/product_certificate.rs", "r4_owned", 0, "four separate products in one exact sum with sign before lower rounding"),
    ("FK/structural/retained/product_certificate/bridge.rs", "b_forward", 0, "I33 nonnegative majorant: each product and accumulation directed upward with actual owner work"),
    ("FK/structural/retained/product_certificate/bridge.rs", "d_apply", 0, "I33 ten-entry nonnegative constitutive contraction, directed upward"),
    ("FK/structural/retained/product_certificate/bridge.rs", "transpose", 0, "I33 full Bbar/Hbar nonnegative contractions, directed upward"),

    ("FK/structural/retained/product_certificate/source_residual.rs", "apply", 0, "signed outward source B and D contractions, each arithmetic entry owns its actual work"),
    ("FK/structural/retained/product_certificate/source_residual.rs", "transpose", 0, "signed outward source H/B transpose contraction"),
    ("FK/structural/retained/product_certificate/source_residual.rs", "residual", 0, "full source residual: directed member, individual load and spring terms"),
    ("FK/structural/retained/product_certificate/source_residual.rs", "recover", 0, "source actions, complete constrained ledger, stations and mapped magnitudes"),
    ("FK/structural/retained/wide_sum.rs", "checked_lme", 1, "integer: checked sum of raw work components"),
    ("FK/structural/retained/wide_sum.rs", "charge", 1, "integer: actual component increment after prospective checked reservation"),
    ("FK/structural/retained/adaptive.rs", "checked_total", 1, "integer: checked sum of stage totals"),
    ("FK/structural/retained/adaptive.rs", "finish_terminal", 1, "integer: union of retained attempt accounting status before terminal projection"),
    // ---- FK/lib.rs
    ("FK/lib.rs", "reduced_right_hand_side", 1, "KS2: legacy row with no nonzero prescribed product; b - (+-0) is exact (keeps today's zero sign); coupled and ledger rows use the exact accumulator"),
    ("FK/lib.rs", "solve_dense", 3, "exempt: generic linear-algebra kernel (S11 section 4.3 limit 1), elimination and back substitution, no case force"),
    ("FK/lib.rs", "add_terms", 1, "exempt: stiffness formation"),
    ("FK/lib.rs", "assemble_element_contribution", 1, "exempt: stiffness assembly (audited exactly by M03 contribution expansions)"),
    ("FK/lib.rs", "multiply_transpose_left", 2, "exempt: stiffness transform T^T K T"),
    // ---- FK/structural.rs
    ("FK/structural.rs", "radix_scale", 1, "integer: exponent step"),
    ("FK/structural.rs", "add", 1, "integer: expansion operation count"),
    ("FK/structural.rs", "add_product", 1, "integer: expansion operation count"),
    ("FK/structural.rs", "add_product_charged", 1, "integer: expansion operation count (RF §5.1: add_product's sequence for the metered exact Work::mul)"),
    ("FK/structural.rs", "exact_radix", 1, "integer: exponent step"),
    ("FK/structural.rs", "audit_contributions", 7, "exempt: two descriptive ContributionRounding low-part sums of stiffness expansions and one delta-norm of stiffness differences (section 2.5 contribution_differences); RV1-N1: the column magnitude/delta norms and the rhs magnitude norms (self-assignment), stiffness and |rhs| norms of the perturbation estimate, not load sums"),
    ("FK/structural.rs", "audit_intended_action", 2, "integer: denominator operation count (the audit itself is exact, section 4.3 rule 6); RV1-N1: the same-sign denominator |f|+sum|K||u| (a magnitude bound, not a load sum)"),
    ("FK/structural.rs", "audit_load_row", 2, "integer: denominator operation count; RV1-N1: the same-sign denominator |f_exact|+sum|K||u| (the load term is the exact net)"),
    ("FK/structural.rs", "cholesky", 2, "RV1-N1: exempt, generic factorization (section 4.3 limit 1): pivot sum and its magnitude scale"),
    ("FK/structural.rs", "factor_structural_profile", 3, "RV1-N1: exempt, generic skyline factorization (section 4.3 limit 1)"),
    ("FK/structural.rs", "solve", 4, "RV1-N1: exempt, the dense and profile factors' forward/back substitution (section 4.3 limit 1)"),
    ("FK/structural.rs", "transform_roundoff", 4, "RV1-N1: exempt, transform roundoff bound (stiffness formation evidence)"),
    ("FK/structural.rs", "physical_residual_record", 1, "integer: exponent step"),
    ("FK/structural.rs", "evaluate_original_residual_bound", 3, "integer: product count; RV1-N1: KS3's legacy binary64 numerator `r = r + p` (option (c) Binary64 binding and rows with no nonzero prescribed coupling, whose only load operand is the one force value) and the same-sign denominator d; the numerator is exact on prescribed-coupled rows"),
    ("FK/structural.rs", "estimate_condition", 4, "exempt: condition-estimate probe norms and dot (section 4.3 limit 1); RV1-N1: a row 1-norm"),
    ("FK/structural.rs", "finish_checked_factor", 3, "exempt: max fold of residual ratios; integer refinement count; RV1-N1: the refinement update y = y + delta (a correction of the solution, not a load sum)"),
    ("FK/structural.rs", "verify_negative_direction", 3, "integer: term count; RV1-N1: energy and magnitude sums of the witness direction (stiffness quadratic form)"),
    // KF2 (ROOT's KF2 checkpoint-0 ruling Q5: declared, additive).
    ("FK/structural.rs", "negative_pair_witness_counted", 6, "KF2: integer: visited-pair, evaluated-term and verification counts and the term count; energy and magnitude sums of a pair direction (stiffness quadratic form), as verify_negative_direction"),
    ("FK/structural.rs", "exact_scaled_rhs", 0, "KS1: exact accumulator, scaled before one rounding"),
    ("FK/structural.rs", "prepare_bound", 1, "KS1 dispatch; RV1-N1: the legacy expression `b = checked_value(b - K*u)` kept for the option (c) Binary64 binding and for legacy rows without a nonzero prescribed product (b - (+-0) is exact); ledger and coupled rows use exact_scaled_rhs"),
    // ---- FK/structural/sparse.rs (K1: the sparse representation; the
    // residual, intended-action and load audits, KS1 and the completion are
    // FK/structural.rs's functions above, run on it)
    // RT-A3 P: the option (c) binary64 binding on the pattern (the nonlinear loop's).
    ("FK/structural/sparse.rs", "prepare_sparse_bound", 1, "KS1 dispatch, RT-A3 P: the legacy expression `b = checked_value(b - K*u)` for the option (c) Binary64 binding, over every prescribed entry with an unstored K as +0.0, prepare_bound's fold term for term; ledger and coupled rows use exact_scaled_rhs and legacy uncoupled rows legacy_zero_product_fold"),
    ("FK/structural/sparse.rs", "reduce_sparse_system_with_prescribed_displacements_binary64", 1, "RT-A3 P: the named option (c) binary64 reduction `adjusted -= K*g`, reduced_right_hand_side's Binary64 arm term for term; its value feeds only the DEC-050/053 observation"),
    ("FK/structural/sparse.rs", "from_pattern_and_contributions", 1, "exempt: stiffness assembly, one coalesced value per pattern entry summed in contribution order (audited exactly by M03 contribution expansions)"),
    ("FK/structural/sparse.rs", "scatter_block", 1, "exempt: stiffness assembly, one addition per element entry (the dense assemble_element_contribution; audited exactly by M03 contribution expansions)"),
    ("FK/structural/sparse.rs", "assemble_sparse_stiffness", 2, "exempt: stiffness assembly (spring diagonal, as the product adds it; R-7 skew spring node blocks after every spring, one addition per block entry, charged in K-D5's epsilon_e as formation)"),
    ("FK/structural/sparse.rs", "lower_entry_count", 1, "integer: storage count"),
    ("FK/structural/sparse.rs", "multiply", 1, "exempt: formed elastic action K*u (bit-identical to the product's multiply_matrix_vector, E12's formed term)"),
    ("FK/structural/sparse.rs", "sparse_audit_contributions", 7, "exempt, as audit_contributions: two descriptive ContributionRounding low-part sums of stiffness expansions and one delta-norm of stiffness differences; the column magnitude/delta norms and the |rhs| magnitude norms (self-assignment) of the perturbation estimate, not load sums"),
    ("FK/structural/sparse.rs", "verify_sparse_negative_direction", 3, "integer: term count; energy and magnitude sums of the witness direction (stiffness quadratic form), as verify_negative_direction"),
    ("FK/structural/sparse.rs", "pair_energy", 3, "integer: term count; energy and magnitude sums of a pair direction (stiffness quadratic form), as verify_negative_direction"),
    ("FK/structural/sparse.rs", "sparse_negative_pair_witness_counted", 1, "integer: visited-pair count"),
    ("FK/structural/sparse.rs", "reactions", 0, "E12 from sparse rows: the formed K*u and the DOF's ledger terms in one exact sum"),
    ("FK/structural/sparse.rs", "reduce_assembled_sparse_system", 0, "KS2 over the pattern: one exact sum per free row"),
    ("FK/structural/sparse.rs", "legacy_zero_product_fold", 0, "KS1 legacy rows (no nonzero prescribed product): the dense b - (+-0) fold reduced to its range check and zero-sign rule; no accumulation"),
    // ---- FK/structural/exact_boundary.rs
    ("FK/structural/exact_boundary.rs", "approximate_projection", 2, "exempt: proposal quotient, verified exactly afterwards (section 4.1.2)"),
    ("FK/structural/exact_boundary.rs", "ratio_add", 1, "exempt: exact expansion sum (Context::sum)"),
    ("FK/structural/exact_boundary.rs", "new_charged", 8, "coverage checks :361/:387: ordered stiffness/force folds and naive projections are accepted alongside the correctly rounded sum (S11-K); the rest are exact expansion sums, an integer cursor and (RF §2.6) the order-3/4 witness precharge's integer length fold"),
    ("FK/structural/exact_boundary.rs", "solve_charged", 7, "exempt: exact expansion sums (Context::sum), including RF §2.4's order-3/4 numerators and grouped reaction numerators"),
    ("FK/structural/exact_boundary.rs", "scalar_count", 1, "integer: witness scalar count (RF §2.6 upper and minor lengths)"),
    ("FK/structural/exact_boundary.rs", "without", 1, "integer: index cursor (RF §2.4 block indices)"),
    ("FK/structural/exact_boundary.rs", "ensure", 1, "exempt: exact expansion sum (Context::sum): an order-3/4 block's 2x2 minor (RF §2.4)"),
    ("FK/structural/exact_boundary.rs", "det3", 1, "exempt: exact expansion sum (Context::sum): a 3x3 cofactor expansion over exact minors (RF §2.4)"),
    ("FK/structural/exact_boundary.rs", "det4", 1, "exempt: exact expansion sum (Context::sum): Δ4's Laplace expansion over exact minors (RF §2.4)"),
    ("FK/structural/exact_boundary.rs", "congruence_entries", 2, "exempt: exact expansion sums (Context::sum): a congruence member's two-stage Tᵀ·(K·T) over exact products (RF §3.3)"),
    ("FK/structural/exact_boundary.rs", "project", 3, "exempt: exact expansion sums (Context::sum)"),
    ("FK/structural/exact_boundary.rs", "gap_sign_with_work", 2, "exempt: exact expansion sums (Context::sum)"),
    ("FK/structural/exact_boundary.rs", "verify_candidate_charged", 2, "exempt: min/max folds of interval corners"),
    ("FK/structural/exact_boundary.rs", "contact_charged", 3, "exempt: exact expansion sums (Context::sum)"),
    // ---- FK/exact_sum.rs
    ("FK/exact_sum.rs", "add_word", 1, "integer: limb index"),
    ("FK/exact_sum.rs", "project", 2, "integer: significand rounding and quantum carry"),
    ("FK/exact_sum.rs", "exact_rounded_sum", 0, "the one correctly rounded function"),
    ("FK/load_ledger.rs", "finish", 0, "ledger: one exact sum per DOF"),
    ("FK/load_ledger.rs", "with_appended", 1, "integer: an appended load primitive's term index offset by the base ledger's term count (nonlinear K-D5, kd5-nonlinear-active-set.md section 1.6); the forces themselves are summed once by finish"),
    // ---- SA
    ("SA/structural_adapter.rs", "new", 6, "exempt: symmetry-roundoff provenance and integer counts (S-K1 A-1: plus each skew spring node block's directed allowance gamma(4)*|v| and its count, DEL-04-03 skew-restraints.md §6.1)"),
    ("SA/structural_adapter.rs", "element", 2, "exempt: symmetry-roundoff provenance and integer counts"),
    ("SA/structural_adapter.rs", "geometry", 1, "integer: queue index"),
    ("SA/structural_adapter.rs", "gap_attempt", 1, "integer: B7a D6's checked WorkTotal of refused reservations; an overflow joins its status and nothing saturates"),
    ("SA/structural_adapter.rs", "scrutinize_gaps", 3, "exempt: max folds of gap-scrutiny observations (T5's in-loop scrutiny)"),
    // ---- nonlinear_integration (signatures only in S11-K; serialized with T5)
    // RT-A3 P: the dense loop's assembly moved from the loop entry into `LoopSystem::assemble`.
    ("nonlinear_integration/lib.rs", "assemble", 1, "exempt: linear spring stiffness formation"),
    ("nonlinear_integration/lib.rs", "add_curved_bend_stiffness_contributions", 1, "exempt: stiffness assembly"),
    ("nonlinear_integration/lib.rs", "solve_iteration_with_sliding_friction_grouped", 1, "allow-listed as T5's: the identity term added to the coupling matrix's diagonal for the unit-force influence solves (the unit load itself is stored into a zeroed vector, not accumulated); moved from solve_iteration_with_sliding_friction_evidence, which now delegates here and accumulates nothing (DEL-04-04 groups)"),
    ("nonlinear_integration/lib.rs", "group_advance", 1, "allow-listed (DEL-04-04 groups): the sum of a group's written shares, quoted only in the construction check's error message; forms no force"),
    ("nonlinear_integration/lib.rs", "add_applied_forces", 1, "allow-listed as T5's: E14 in-loop sliding-friction forces (S11 section 10 item 1)"),
    ("nonlinear_integration/lib.rs", "max_abs_free_dof_work_residual", 1, "exempt: max fold of residual observation"),
    ("nonlinear_integration/lib.rs", "max_abs_delta_by_dof_group", 1, "exempt: max fold of delta observation"),
    ("nonlinear_integration/lib.rs", "max_abs_delta", 1, "exempt: max fold of delta observation"),
    ("nonlinear_integration/lib.rs", "max_abs_value", 1, "exempt: max fold (DEC-050/053 sparse parity observation lane)"),
    ("nonlinear_integration/lib.rs", "max_abs_entry_residual", 3, "allow-listed: DEC-050/053 sparse parity observation lane (section 4.3 limit 2)"),
    ("nonlinear_integration/lib.rs", "max_abs_by_dof_group", 1, "exempt: max fold of residual observation"),
    ("nonlinear_integration/lib.rs", "multiply_matrix_vector", 1, "exempt: formed elastic action K*u"),
    // DEL-04-04 (supports that share a DOF): the group's law sums over its members at one node DOF,
    // a handful of terms, in binary64 as the sliding forces it adds (add_applied_forces).
    ("nonlinear_integration/shared_dof.rs", "seated_capacity", 1, "allow-listed (DEL-04-04 groups): the capacities mu*N of the friction supports seated at one position"),
    ("nonlinear_integration/shared_dof.rs", "held_remainder", 1, "allow-listed (DEL-04-04 groups): the published own forces of the members that do not hold at b, summed in member order as write_back sums the applied forces; the remainder the judgment and the transition read"),
    ("nonlinear_integration/shared_dof.rs", "shares_balance", 2, "allow-listed (DEL-04-04 groups): the construction check's sum of a group's written shares and the magnitudes its rounding bound scales"),
    ("nonlinear_integration/shared_dof.rs", "write_back", 4, "allow-listed (DEL-04-04 groups): the allocation of the DOF's reaction among its members, the sliding forces, the seated capacity and the other holders' range bounds at one DOF"),
    ("nonlinear_integration/shared_dof.rs", "case_force_scale", 1, "exempt (DEL-04-04 groups): max fold of the case's force scale, the largest magnitude among its translational nodal loads, restrained rows' reactions and group capacities; forms no force"),
    // ---- SP
    ("SP/lib.rs", "transform_global_displacements_to_local", 1, "exempt: formed transform (section 2.2 declared formation)"),
    ("SP/lib.rs", "transform_local_element_vector_to_global", 1, "exempt: formed transform (section 2.2 declared formation)"),
    ("SP/lib.rs", "multiply_matrix_vector", 1, "exempt: formed elastic term K_e*u (section 2.2 declared formation)"),
    ("SP/lib.rs", "equivalent_nodal_loads_with_spans", 0, "E1: exact sum of per-load terms"),
    ("SP/lib.rs", "equivalent_local_axial_effect_loads", 0, "E2: exact sum of per-effect pairs"),
    ("SP/lib.rs", "exact_loaded_local_forces", 0, "E3: local - load terms - axial terms, one exact sum"),
    ("SP/lib.rs", "exact_array_sum", 0, "E1-E3 accumulator"),
    ("SP/lib.rs", "station_resultants_from_i_end_with_spans", 0, "E4/E6: one exact sum per station component"),
    ("SP/lib.rs", "exact_terms_sum", 0, "E4/E6 accumulator"),
    // ---- CB
    ("CB/lib.rs", "consistent_uniform_nodal_loads", 2, "exempt: one source's consistent equivalent (section 2.2 declared formation)"),
    ("CB/lib.rs", "cross_quad", 1, "exempt: flexibility quadrature (stiffness formation)"),
    ("CB/lib.rs", "rotate_to_global", 1, "exempt: formed rotation"),
    ("CB/lib.rs", "multiply6", 1, "exempt: stiffness formation"),
    ("CB/lib.rs", "multiply6_transpose_right", 1, "exempt: stiffness formation"),
    ("CB/lib.rs", "flexibility_scale", 1, "exempt: max fold of the flexibility diagonal (one exact power-of-two scale; T4-U1)"),
    ("CB/lib.rs", "arc_section_resultant_terms", 0, "E11 terms API: exact sum of single-input section values"),
    // ---- load_case_algebra
    ("load_case_algebra/lib.rs", "evaluate_linear_combination", 1, "E13: the binary64 fold is kept only as today's non-finite value; the published value is the exact sum of exact products"),
    // ---- FK/structural/formation_check.rs (K-D5; its residual rho is one
    // ExactAccumulator sum per free row, so the check has no load fold)
    ("FK/structural/formation_check.rs", "pow2", 1, "integer: exponent step"),
    // ---- K-D5 closed intended-system and repaired recovery sites.
    ("FK/structural/formation_check.rs", "curved_geometry_values", 0, "K-D5 raw fit closure: stack p128 geometry shared verbatim with K_int; no lift of a derived binary64 reference length"),
    ("FK/structural/formation_check.rs", "curved_radius_angle", 0, "K-D5 raw fit closure: selects the shared intended radius and angle; the fit length midpoint is R*phi at p128 with a recentered directed ball enclosure"),
    ("FK/structural/formation_check.rs", "evaluate", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "subtract_action", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "correction", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "load_reformation", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "pressure_force", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "uniform_straight_balls", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "curved_strain_balls", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "eigenstrain_is_exact_zero", 0, "K-D5 replaced-span admission: known zero only when the source-reformed p128 midpoint and its enclosure radius are both zero; arithmetic failure never establishes zero"),
    ("FK/structural/formation_check.rs", "eigenstrain_reformation", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "table_value", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "table_integral", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "ball_pi", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "ball_chord_axes", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "ball_lift3", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "intensity_reformation", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "intensity_balls", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "mass_reformation", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "connector_b", 0, "K-D5 closed intended loads: exact residual sums; p128 stack reformation and ball midpoints with conservative directed radii; formed ledger values excluded"),
    ("FK/structural/formation_check.rs", "epsilon_e", 3, "K-D5: two integer contribution cursor advances; one max over rigorous upward row/column triangle sums, never a load fold"),
    ("FK/structural/formation_check.rs", "ball_exp", 1, "K-D5: integer scaling count; p128 Taylor midpoint with directed ball radii and proved geometric tail"),
    ("FK/structural/formation_check.rs", "scale_up", 1, "K-D5: integer exponent stepping; every radius scaling uses a directed nonnegative product"),
    ("FK/structural/arc_certificate.rs", "curved_uniform_load_balls", 0, "K-D5: stack arc-load balls consume re-formed intensity and preserve R-1 directed enclosure radii"),
    ("FK/structural/arc_certificate.rs", "pow2", 1, "K-D5: integer radius exponent stepping; exact midpoint scaling and upward radius scaling"),
    ("FK/structural/certified_recovery.rs", "from_primitives", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "from_member_primitives", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "uniform_loads", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "local_operator", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "arc_end_axes", 0, "U4a: exact binary64 geometry re-formed at p in ball arithmetic; directed coefficient radii"),
    ("FK/structural/certified_recovery.rs", "tangent_end_operator_and_loads", 0, "U4a: end tangent rotation enters intended operator and loads before certified single-rounding evaluation; ball arithmetic and directed radii"),
    ("FK/structural/certified_recovery.rs", "local_loads", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "corrected_ball", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "evaluate_row", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "evaluate_ends", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certify_straight_recovery", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certify_arc_recovery", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certify_connector_recovery", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certify_support_reaction", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certify_spring_reaction", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certified_pressure_area_product", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "certified_group", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "norm_up", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "midpoint_publication", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "add_ball", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "finish", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "scaled", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "divided", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "add_value", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "product", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "difference", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "fraction_trig", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "ball_magnitude", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "cross_operators", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "connector_b", 0, "K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball transformations and all radii/remainders directed; publication rounded once"),
    ("FK/structural/certified_recovery.rs", "scale_up", 1, "K-D5: integer exponent step; nonnegative remainder radius products upward"),
    ("FK/structural/certified_recovery.rs", "sum_ball", 1, "K-D5: integer significand exponent carry; exact accumulator projection with guard and sticky bits, radius encloses discarded bits"),
    ("FK/structural/certified_recovery.rs", "certified_magnitude", 1, "K-D5: maximum published component chooses an exact power-of-two scaling; ball squares and root at p128 with directed radii, followed by one magnitude publication"),
    ("FK/structural/certified_recovery.rs", "straight_section_evaluation_envelopes", 2, "K-D5 (review F5): integer counts of each section row's separate load addends, one TINY split allowance each in the positive majorant; no published value or force row accumulates here"),
    ("FK/structural/certified_recovery.rs", "certify_straight_stress_spans", 1, "K-D5 repaired stress controls (kd5-member-relative-bound.md §3.2): nonnegative ball radii of the section-factor envelope summed upward (add_up) into the evaluation radius; no published value or force row accumulates here"),
    // ---- T4-U1b (declared additive extension, O-11): the arc load certificate
    ("FK/structural/arc_certificate.rs", "certify_curved_uniform_load", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "invert_verified", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "gauss_jordan", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "finish_component", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "quad", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "dot", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "energy", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "operand_bound", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "add_up", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "add_dn", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "sub_dn", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "mul_up", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "mul_dn", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "div_up", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "abs_up", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "abs_dn", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "u_term", 0, "T4-U1b: ball arithmetic: Wide midpoints (rounding covered by the proved radius), binary64 radii through directed helpers; nothing published"),
    ("FK/structural/arc_certificate.rs", "arc_geometry", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "arc_flexibility", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "invert_equilibrated", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "certify_curved_recovery", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "bound_end_actions", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "group", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    ("FK/structural/arc_certificate.rs", "with_resolution", 0, "O-13: ball arithmetic as T4-U1b's (Wide midpoints, binary64 radii through directed helpers); a bound, nothing published"),
    // ---- K2b (ROOT's K2b ruling 5: declared, additive; no row above changes).
    // The force-scaled load and publication sites sum through ExactAccumulator.
    ("FK/load_ledger.rs", "force_scaled", 0, "K2b: the ledger's terms times 2^b, exactly; each DOF's net one exact sum, rounded once (as finish)"),
    ("FK/structural/sparse.rs", "force_scaled_reactions", 0, "K2b: E12 at 2^b, the formed K*u and the DOF's ledger terms at 2^b in one exact sum, rounded once at 2^-b"),
    ("FK/structural.rs", "unscale_structural_solution", 0, "K2b: a flagged load-audit row's exact net, one exact sum of the unscaled ledger terms; the records are rescaled by single roundings"),
    // ---- K2b, RV11-1 (ROOT's rulings on RV11's review: declared, additive).
    ("FK/structural/sparse.rs", "row_product_stays_normal", 1, "K2b (RV11-1): a range check, not a published value: the partial sums of multiply's row K*u at 2^b, each required normal or an exact zero (the reaction itself is multiply's row in one exact sum with the ledger terms)"),
    ("FK/lib.rs", "force_scaled_end_actions", 2, "exempt: formed elastic end actions K_local*(T*u_e) at 2^b in the straight pipe's order, no case force; every product and partial sum checked normal (or an exact zero), else refused; each action unscaled once"),
    // ---- K4 (ROOT's K4 ruling Q8): the W1a kernel method. Every sum of
    // stiffness, load, residual or recovered terms is an exact expansion
    // rounded once (zero rows); the counted matches are integer counts.
    ("FK/structural/retained/wide_sum.rs", "add_raw", 3, "integer: limb index and work counts (the exact sum itself is a limb-wise add with carry on the stack magnitudes, never a binary64 fold)"),
    ("FK/structural/retained/wide_sum.rs", "add_scaled", 0, "integer: work count"),
    ("FK/structural/retained/wide_sum.rs", "add_wide_scaled", 0, "integer: work count"),
    ("FK/structural/retained/wide_sum.rs", "net", 0, "integer: work count"),
    ("FK/structural/retained/wide_sum.rs", "round", 0, "integer: work count; the exact value is rounded once to p (from_integer)"),
    ("FK/structural/retained/wide_sum.rs", "shift_up", 1, "integer: work count"),
    ("FK/structural/retained/wide_sum.rs", "signum", 0, "integer: work count"),
    ("FK/structural/retained/source.rs", "new", 1, "integer: body count"),
    ("FK/structural/retained/ledger.rs", "from_source", 0, "K4: the exact load ledger (ExactAccumulator per DOF, netted once)"),
    ("FK/structural/retained/ledger.rs", "combined", 0, "K4: the combination ledger, exact products c_i*v per term in one accumulator per DOF"),
    ("FK/structural/retained/ledger.rs", "add_to", 0, "K4: the ledger enters a wider exact sum exactly, never rounded first"),
    ("FK/structural/retained/assemble.rs", "<module>", 1, "integer: const index table of the 12x12 upper triangle"),
    ("FK/structural/retained/assemble.rs", "new", 3, "integer: counting sort of pattern contributions"),
    ("FK/structural/retained/assemble.rs", "form_member", 0, "K4: p-bit exact expansion, rounded once (dots, DB and K_e entries)"),
    ("FK/structural/retained/assemble.rs", "assemble", 0, "K4: each pattern entry one p-bit exact expansion of its contributions, rounded once"),
    ("FK/structural/retained/assemble.rs", "reduced_rhs", 0, "K4: each rhs entry one exact expansion (ledger + products -K_ic*u_c), rounded once"),
    ("FK/structural/retained/factor.rs", "bfs_eccentricity", 1, "integer: level count (RCM)"),
    ("FK/structural/retained/factor.rs", "order_free", 1, "integer: profile entry count"),
    ("FK/structural/retained/recover.rs", "recover", 0, "K4: every action, reaction and magnitude one p-bit exact expansion, rounded once (reactions include the ledger exactly)"),
    ("FK/structural/retained/adaptive.rs", "residual_rows", 0, "integer: product count m_i of the exact residual at p + 64 (the residual itself is one exact expansion)"),
    ("FK/structural/retained/adaptive.rs", "solve_case_at", 1, "integer: correction count"),
    ("FK/structural/retained/adaptive.rs", "run_schedule_inner", 4, "integer: schedule index; stop-rule totals now use checked custody"),
    ("FK/structural/retained/adaptive.rs", "add", 0, "integer: StageWork::add delegates to checked StageWork::merge"),
    ("FK/structural/retained/adaptive.rs", "bounded_fallback", 1, "integer: product count m_i; a max over the rows' 64-bit approximate ratios (a prefilter: the worst bounded ratio is compared exactly) (5a.3)"),
    ("FK/structural/retained/adaptive.rs", "combination", 0, "K4 (ROOT's F-1 ruling): a combination's exact ledger (products c_i*v in one accumulator per DOF) and prescribed terms"),
    ("FK/structural/retained/adaptive.rs", "prescribed_at", 0, "K4: each prescribed value one exact expansion of its terms c*v, rounded once"),
    // ---- K4, D1 revision 5a.3 (declared, additive; no row above changes).
    ("FK/structural/retained/assemble.rs", "gram_exponent", 1, "integer: g's exponent search (each test one exact expansion)"),
    ("FK/structural/retained/assemble.rs", "bounded_block", 0, "K4 (5a.3): |D|B-bar and B-bar^T(|D|B-bar), each entry one exact expansion rounded once"),
    ("FK/structural/retained/assemble.rs", "assemble_bounded", 0, "K4 (5a.3): each A-bar entry one exact expansion of its contributions, rounded once"),
    ("FK/structural/retained/directed.rs", "round_toward", 0, "K4 (5a.3): an exact value rounded once, then one exact step when on the wrong side"),
    ("FK/structural/retained/bound.rs", "ceil_sqrt", 2, "integer: the square-root search"),
    ("FK/structural/retained/bound.rs", "shift_schedule", 2, "integer: shift tries and factorization count"),
    ("FK/structural/retained/bound.rs", "u_pass", 0, "K4 (5a.3): comparison-matrix pass, each operation rounded upward (bounds, not load sums)"),
    ("FK/structural/retained/bound.rs", "nl_pass", 0, "K4 (5a.3): |L|D|L^T|e pass, each operation rounded upward (bounds, not load sums)"),
    ("FK/structural/retained/verify.rs", "formation_scale", 0, "K4 (5a.3): E's stages, each one exact expansion rounded once (the ledger's net enters exactly)"),
    // ---- KF1 (declared, additive; no row above changes).
    ("FK/structural/retained/adaptive.rs", "offer", 0, "integer: tracker sequence and capacity use checked arithmetic"),
    // ---- T4-U3 (slot table S13-S15, declared, additive; no row above
    // changes): the objective connector sums through ExactAccumulator only.
    ("FK/connector.rs", "b", 0, "T4-U3: each rotational entry of B one exact dot of Q with the once-rounded S(a) + S(r)/2, rounded once"),
    ("FK/connector.rs", "global_stiffness", 0, "T4-U3 (S1): each Ke entry sum_kl B_ki K_kl B_lj one exact sum (error-free split of K*B) rounded once"),
    ("FK/connector.rs", "formation_roundoff", 0, "T4-U3 (S4): the allowance, upward products in one exact sum rounded upward"),
    ("FK/connector.rs", "stress_free", 0, "T4-U3 (N-7): K q_ref = 0 decided exactly"),
    ("FK/connector.rs", "reference_load", 0, "T4-U3 (S13): each +B^T K q_ref entry one exact sum rounded once"),
    ("FK/connector.rs", "connector_reference_load_bound", 0, "T4-U3 (S13): the bound, upward products in exact sums rounded upward"),
    ("FK/connector.rs", "rotational_operand_bound", 0, "T4-U3 (S13): |B-hat - B| operand bound, upward products in exact sums rounded upward"),
    ("FK/connector.rs", "recover", 0, "T4-U3 (S14): each q - q_ref one exact sum rounded once; g, B^T g, Q g and U exact sums rounded once"),
    // ---- T4-U5b (declared, additive; no row above changes): the explicit
    // elastic tie rod sums through ExactAccumulator only, and its K-D5
    // re-formations and certified recovery are stack p128/ball arithmetic.
    ("FK/tie_rod.rs", "c", 0, "T4-U5b: each rotational entry of C one exact dot of n with the binary64 offset cross product, rounded once"),
    ("FK/tie_rod.rs", "global_stiffness", 0, "T4-U5b: each Ke entry C_a k C_b one exact sum (error-free split of k*C_b) rounded once"),
    ("FK/tie_rod.rs", "formation_roundoff", 0, "T4-U5b: the allowance, upward products rounded upward"),
    ("FK/tie_rod.rs", "reference_load", 0, "T4-U5b: each +C^T k e_ref entry one exact sum rounded once; bound from K-D5's enclosure"),
    ("FK/tie_rod.rs", "recover", 0, "T4-U5b: e = C d and e - e_ref one exact sum rounded once; T = k(e - e_ref) and C^T T exact products rounded once"),
    ("FK/structural/formation_check.rs", "tie_rod_c", 0, "T4-U5b K-D5: p128 stack reformation of C from the authored operands"),
    ("FK/structural/formation_check.rs", "tie_rod_matrix", 0, "T4-U5b K-D5: p128 stack reformation of C^T k C"),
    ("FK/structural/formation_check.rs", "tie_rod_balls", 0, "T4-U5b K-D5: ball C, n and l with directed radii"),
    ("FK/structural/formation_check.rs", "tie_rod_reference_balls", 0, "T4-U5b K-D5 closed intended load: ball +C^T k e_ref with directed radii"),
    ("FK/structural/formation_check.rs", "tie_rod_reference_load_bounds", 0, "T4-U5b: |v - m| at p plus its rounding and the ball radius, every step upward"),
    ("FK/structural/certified_recovery.rs", "certify_tie_rod_recovery", 0, "T4-U5b K-D5 repaired recovery: exact split products and corrected displacements in exact row sums; ball C and k C; radii/remainders directed; publication rounded once"),
    // ---- T4-S5 (declared, additive; no row above changes): the epoch's
    // integer counters. None forms a load at p or a recovery at p, so none is
    // a force site (S11-F site table).
    ("FK/structural.rs", "record", 3, "T4-U5b (S3): integer: the per-element absorbed-diagonal refusal's candidate, absorbed-candidate and element-group counts; it reads stiffness assembly flags, no load or force value"),
    ("FK/structural/retained/product_certificate/final_case.rs", "project", 1, "T4-U4b (S4): integer: count of ProductRecipe::NotCovered rows left pending (NaN slot, no projection); no value is formed or summed"),
    ("FK/structural/retained/product_certificate/final_case.rs", "complete_not_covered", 1, "T4-U4b (S4): integer: decrement of the pending not-covered count when PP completes one row; the completed value is stored, not accumulated"),
    ("SA/structural_adapter.rs", "body", 1, "T4-U5b (S3): integer: the tie-rod edge index offset, the sum of the connectors' rod counts; no load or force value"),
];

// ------------------------------------------------------------- scanner

/// Removes comments and blanks string and char literal contents, keeping
/// line structure.
fn lex(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    while i < n {
        let c = b[i];
        if c == '/' && i + 1 < n && b[i + 1] == '/' {
            while i < n && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < n && b[i + 1] == '*' {
            let mut depth = 1;
            i += 2;
            while i < n && depth > 0 {
                if b[i] == '/' && i + 1 < n && b[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == '*' && i + 1 < n && b[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if b[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        let prev_ident = i > 0 && ident(b[i - 1]);
        // Raw strings r"..", r#".."#, br"..".
        let raw_start = if !prev_ident && c == 'r' {
            Some(i + 1)
        } else if !prev_ident && c == 'b' && i + 1 < n && b[i + 1] == 'r' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = raw_start {
            let mut hashes = 0;
            while j < n && b[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < n && b[j] == '"' {
                j += 1;
                loop {
                    if j >= n {
                        break;
                    }
                    if b[j] == '"' && (0..hashes).all(|h| j + 1 + h < n && b[j + 1 + h] == '#') {
                        j += 1 + hashes;
                        break;
                    }
                    if b[j] == '\n' {
                        out.push('\n');
                    }
                    j += 1;
                }
                out.push_str("\"\"");
                i = j;
                continue;
            }
        }
        if c == '"' || (!prev_ident && c == 'b' && i + 1 < n && b[i + 1] == '"') {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            while j < n && b[j] != '"' {
                if b[j] == '\\' {
                    j += 1;
                }
                if j < n && b[j] == '\n' {
                    out.push('\n');
                }
                j += 1;
            }
            out.push_str("\"\"");
            i = j + 1;
            continue;
        }
        if c == '\'' {
            // Char literal 'x' or '\..'; otherwise a lifetime.
            if i + 2 < n && b[i + 1] != '\\' && b[i + 2] == '\'' {
                out.push_str("' '");
                i += 3;
                continue;
            }
            if i + 1 < n && b[i + 1] == '\\' {
                let mut j = i + 2;
                while j < n && b[j] != '\'' {
                    j += 1;
                }
                out.push_str("' '");
                i = j + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Blanks every `#[cfg(test)]` item (a braced block, or up to `;`).
fn strip_cfg_test(code: &str) -> String {
    const ATTR: &str = "#[cfg(test)]";
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = rest.find(ATTR) {
        out.push_str(&rest[..at]);
        let item = &rest[at..];
        let mut depth = 0usize;
        let mut started = false;
        let mut end = item.len();
        for (k, ch) in item.char_indices().skip(ATTR.len()) {
            match ch {
                '{' => {
                    depth += 1;
                    started = true;
                }
                '}' => {
                    depth -= 1;
                    if started && depth == 0 {
                        end = k + 1;
                        break;
                    }
                }
                ';' if !started => {
                    end = k + 1;
                    break;
                }
                _ => {}
            }
        }
        out.extend(item[..end].chars().filter(|&c| c == '\n'));
        rest = &item[end..];
    }
    out.push_str(rest);
    out
}

/// Per-function counts of accumulation matches.
fn scan(src: &str) -> BTreeMap<String, usize> {
    let code = strip_cfg_test(&lex(src));
    let b = code.as_bytes();
    let mut counts = BTreeMap::new();
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut pending: Option<String> = None;
    let (mut depth, mut nest) = (0usize, 0usize);
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i < b.len() {
        let rest = &code[i..];
        let boundary = i == 0 || !ident(b[i - 1]);
        if boundary
            && rest.starts_with("fn")
            && rest.len() > 2
            && (b[i + 2] as char).is_whitespace()
        {
            let name: String = rest[2..]
                .trim_start()
                .chars()
                .take_while(|&c| c.is_alphanumeric() || c == '_')
                .collect();
            if !name.is_empty() {
                pending = Some(name);
            }
            i += 2;
            continue;
        }
        let matched = ["+=", "-=", ".sum(", ".sum::<"]
            .iter()
            .find(|p| rest.starts_with(**p))
            .map(|p| p.len())
            .or_else(|| (boundary && rest.starts_with("fold(")).then_some(5));
        if let Some(len) = matched {
            let name = stack.last().map_or("<module>".to_string(), |s| s.0.clone());
            *counts.entry(name).or_insert(0) += 1;
            if rest[..len].ends_with('(') {
                nest += 1;
            }
            i += len;
            continue;
        }
        if b[i] == b'=' && self_assignment_at(&code, i) {
            let name = stack.last().map_or("<module>".to_string(), |s| s.0.clone());
            *counts.entry(name).or_insert(0) += 1;
        }
        match b[i] {
            b'(' | b'[' => nest += 1,
            b')' | b']' => nest = nest.saturating_sub(1),
            b';' if nest == 0 => pending = None,
            b'{' => {
                depth += 1;
                if let Some(name) = pending.take() {
                    stack.push((name, depth));
                }
            }
            b'}' => {
                if stack.last().is_some_and(|s| s.1 == depth) {
                    stack.pop();
                }
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        i += 1;
    }
    counts
}

/// RV1-N1: whether the `=` at `i` is a self-assignment fold `x = x + ...`,
/// `x = x - ...`, `x = checked_value(x + ...)` or `x = checked_value(x - ...)`.
fn self_assignment_at(code: &str, i: usize) -> bool {
    let b = code.as_bytes();
    let prev = if i > 0 { b[i - 1] } else { b' ' };
    let next = b.get(i + 1).copied().unwrap_or(b' ');
    if b"=!<>+-*/%&|^".contains(&prev) || next == b'=' || next == b'>' {
        return false;
    }
    let start = code[..i]
        .rfind(|c| c == ';' || c == '{' || c == '}' || c == '\n')
        .map_or(0, |k| k + 1);
    let mut lhs = code[start..i].trim();
    if let Some(rest) = lhs.strip_prefix("let ") {
        lhs = rest.trim_start();
        if let Some(rest) = lhs.strip_prefix("mut ") {
            lhs = rest.trim_start();
        }
        if let Some(colon) = lhs.find(':') {
            lhs = lhs[..colon].trim_end();
        }
    }
    if lhs.is_empty()
        || !lhs
            .chars()
            .all(|c| c.is_alphanumeric() || "_.[]* ".contains(c))
    {
        return false;
    }
    let mut rhs = code[i + 1..].trim_start();
    if let Some(rest) = rhs.strip_prefix("checked_value(") {
        rhs = rest.trim_start();
    }
    let Some(after) = rhs.strip_prefix(lhs) else {
        return false;
    };
    if after
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '[' || c == '.')
    {
        return false;
    }
    let after = after.trim_start();
    after.starts_with('+') || (after.starts_with('-') && !after.starts_with("->"))
}

fn functions(src: &str) -> Vec<String> {
    let code = strip_cfg_test(&lex(src));
    code.split("fn ")
        .skip(1)
        .map(|s| {
            s.chars()
                .take_while(|&c| c.is_alphanumeric() || c == '_')
                .collect()
        })
        .collect()
}

#[test]
fn site_table_is_exactly_the_accumulations_of_the_scanned_files() {
    let mut actual: BTreeMap<(String, String), usize> = BTreeMap::new();
    for source in SOURCES {
        for (function, count) in scan(source.text) {
            actual.insert((source.name.to_string(), function), count);
        }
    }
    let mut expected: BTreeMap<(String, String), usize> = BTreeMap::new();
    for &(file, function, count, disposition) in TABLE {
        assert!(!disposition.is_empty());
        assert!(
            SOURCES.iter().any(|s| s.name == file),
            "unknown file {file}"
        );
        let previous = expected.insert((file.to_string(), function.to_string()), count);
        assert!(previous.is_none(), "duplicate table row {file} {function}");
        if count == 0 {
            // A zero row names an exact site: the function must exist.
            let source = SOURCES.iter().find(|s| s.name == file).unwrap();
            assert!(
                functions(source.text).iter().any(|f| f == function),
                "{file}: {function} not found"
            );
        }
    }
    let nonzero_expected: BTreeMap<_, _> = expected
        .iter()
        .filter(|(_, &c)| c > 0)
        .map(|(k, &c)| (k.clone(), c))
        .collect();
    let mut problems = Vec::new();
    for (key, count) in &actual {
        match nonzero_expected.get(key) {
            Some(expected_count) if expected_count == count => {}
            Some(expected_count) => {
                problems.push(format!("{key:?}: table {expected_count}, source {count}"))
            }
            None => problems.push(format!("{key:?}: {count} unlisted accumulation(s)")),
        }
    }
    for (key, count) in &nonzero_expected {
        if !actual.contains_key(key) {
            problems.push(format!("{key:?}: table {count}, source 0"));
        }
    }
    for (key, &count) in &expected {
        if count == 0 && actual.contains_key(key) {
            problems.push(format!(
                "{key:?}: exact site now accumulates {}",
                actual[key]
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "site table mismatch:\n{}",
        problems.join("\n")
    );
}

#[test]
fn scanner_counts_what_it_claims() {
    let src = r#"
        fn a(x: &mut [f64; 3]) { x[0] += 1.0; let s: f64 = x.iter().sum(); x.iter().fold(0.0, |p, q| p + q); }
        // fn commented() { y += 1.0; }
        fn b() -> [f64; 2] { let t = "+= inside a string"; let c = '{'; [0.0; 2] }
        #[cfg(test)]
        mod tests { fn c() { z -= 1.0; } }
        fn d() { w -= 2.0; w.iter().sum::<f64>(); }
    "#;
    let counts = scan(src);
    assert_eq!(counts.get("a"), Some(&3));
    assert_eq!(counts.get("b"), None);
    assert_eq!(counts.get("c"), None);
    assert_eq!(counts.get("d"), Some(&2));
    assert_eq!(counts.len(), 2);
}

/// RV1-N1: RV1's mutants RV-M1a, RV-M1c and RV-M1d wrote the fold as a
/// self-assignment; the scanner now counts that shape, and nothing else.
#[test]
fn scanner_counts_self_assignment_folds() {
    let src = r#"
        fn e1(a: &mut [f64; 12], t: &[f64; 12]) { for d in 0..12 { a[d] = a[d] + t[d]; } }
        fn e3(b: f64, k: f64) -> f64 { let mut b = b; b = checked_value(b - k)?; b }
        fn e4(mut s: f64, v: f64) -> f64 { s = s + v; let s = s - v; *p = *p + 1.0; s }
        fn controls(s: f64, v: f64) -> bool { let t = s + v; let u = v + s; let w = s.max(v); let q = s_other + v; s == s + v || s <= s - v }
        fn arrow() -> impl Fn(f64) -> f64 { |x| x }
    "#;
    let counts = scan(src);
    assert_eq!(counts.get("e1"), Some(&1));
    assert_eq!(counts.get("e3"), Some(&1));
    assert_eq!(counts.get("e4"), Some(&3));
    assert_eq!(counts.get("controls"), None);
    assert_eq!(counts.get("arrow"), None);
}
