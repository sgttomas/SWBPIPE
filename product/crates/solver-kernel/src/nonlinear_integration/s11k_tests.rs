//! S11-K tests for this crate (S11 section 9, K7 and K12, and the T3 manager's
//! conformance terms for the typed nonlinear siblings). The crate is serialized
//! with T5: only the typed signatures, the bit-for-bit force check and the
//! adapter's audit seam are added; the loop is unchanged.
use crate::open_pipe_stress_nonlinear_integration::structural_adapter::AssemblyEvidence;
use crate::open_pipe_stress_nonlinear_integration::*;
use open_pipe_stress_frame_kernel::load_ledger::{ForceTerm, ForceTermKind, LoadLedger};
use open_pipe_stress_frame_kernel::structural::SolveQuality;
use open_pipe_stress_frame_kernel::{assemble_global_stiffness, FrameDof, FrameNode, FrameSection};
use open_pipe_stress_nonlinear_supports::{
    ActiveSetState, GapDirection, NonlinearSupport, SupportStateRecord,
};

fn adjacent_input() -> NonlinearFrameSolveInput {
    let section = FrameSection::new(100.0, 40.0, 1.0, 1.0, 1.0, 1.0).unwrap();
    let elements = (0..2)
        .map(|i| {
            FrameElement::new(
                FrameNode::new(i, [i as f64, 0.0, 0.0]).unwrap(),
                FrameNode::new(i + 1, [(i + 1) as f64, 0.0, 0.0]).unwrap(),
                section,
                [0.0, 1.0, 0.0],
            )
            .unwrap()
        })
        .collect();
    let mut force = vec![0.0; 18];
    force[12] = 12.5;
    NonlinearFrameSolveInput {
        base_prescribed: Vec::new(),
        ground_motion: Vec::new(),
        node_count: 3,
        elements,
        connectors: Vec::new(),
        curved_bend_elements: vec![],
        force,
        base_restrained_dofs: (0..18).filter(|&i| i != 6 && i != 12).collect(),
        nonlinear_supports: vec![
            NonlinearSupport::gap(
                "g1",
                1,
                FrameDof::Ux,
                f64::from_bits(0.125_f64.to_bits() - 1),
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
            NonlinearSupport::gap(
                "g2",
                2,
                FrameDof::Ux,
                0.25,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
        ],
        initial_states: vec![
            SupportStateRecord::new("g1", ActiveSetState::Active),
            SupportStateRecord::new("g2", ActiveSetState::Inactive),
        ],
        friction_normal_reactions: vec![],
        derived_friction_normal_reactions: vec![],
        convergence: ConvergenceControl::new(
            "DEC-046-fixture-active-set-count-tightening",
            ConvergencePolicyStatus::Accepted,
            0.0,
            0.0,
            4,
        )
        .unwrap(),
    }
}

fn ledger_force(values: &[f64]) -> open_pipe_stress_frame_kernel::load_ledger::AssembledForce {
    let mut ledger = LoadLedger::new();
    for (dof, &v) in values.iter().enumerate() {
        if v != 0.0 {
            ledger.push(format!("load:{dof}"), dof, v);
        }
    }
    ledger.finish(values.len()).unwrap()
}

type Sibling = fn(
    &NonlinearFrameSolveInput,
    &open_pipe_stress_frame_kernel::load_ledger::AssembledForce,
) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError>;
type Untyped =
    fn(&NonlinearFrameSolveInput) -> Result<NonlinearFrameSolveResult, NonlinearIntegrationError>;

fn siblings() -> Vec<(&'static str, Sibling, Untyped)> {
    vec![
        (
            "solve_active_set_frame",
            |i, f| solve_active_set_frame_assembled(i, f),
            |i| solve_active_set_frame(i),
        ),
        (
            "solve_active_set_frame_with_mode",
            |i, f| {
                solve_active_set_frame_with_mode_assembled(i, f, LinearSolveMode::SparseInteractive)
            },
            |i| solve_active_set_frame_with_mode(i, LinearSolveMode::SparseInteractive),
        ),
        (
            "solve_active_set_frame_with_mode_and_springs",
            |i, f| {
                solve_active_set_frame_with_mode_and_springs_assembled(
                    i,
                    f,
                    LinearSolveMode::DenseScrutiny,
                    &[(7, 5.0)],
                )
            },
            |i| {
                solve_active_set_frame_with_mode_and_springs(
                    i,
                    LinearSolveMode::DenseScrutiny,
                    &[(7, 5.0)],
                )
            },
        ),
    ]
}

#[test]
fn k12_typed_nonlinear_siblings_delegate_on_bit_equal_force() {
    let input = adjacent_input();
    let force = ledger_force(&input.force);
    for (name, typed, untyped) in siblings() {
        assert_eq!(typed(&input, &force), untyped(&input), "{name}");
    }
}

#[test]
fn k12_typed_nonlinear_siblings_refuse_a_one_ulp_difference_in_any_entry() {
    let input = adjacent_input();
    for dof in [0, 6, 12, 17] {
        let mut shifted = input.force.clone();
        shifted[dof] = if shifted[dof] == 0.0 {
            f64::from_bits(1)
        } else {
            f64::from_bits(shifted[dof].to_bits() + 1)
        };
        let force = ledger_force(&shifted);
        for (name, typed, _) in siblings() {
            assert!(
                matches!(
                    typed(&input, &force),
                    Err(NonlinearIntegrationError::InvalidInput { .. })
                ),
                "{name} dof {dof}"
            );
        }
    }
    // A different length is refused too.
    let force = ledger_force(&input.force[..17]);
    for (name, typed, _) in siblings() {
        assert!(
            matches!(
                typed(&input, &force),
                Err(NonlinearIntegrationError::InvalidInput { .. })
            ),
            "{name}"
        );
    }
}

#[test]
fn k12_typed_nonlinear_siblings_treat_negative_zero_as_different_bits() {
    // The ledger's zero is +0.0; an input carrying -0.0 differs bit for bit.
    let mut input = adjacent_input();
    input.force[3] = -0.0;
    let force = ledger_force(&input.force);
    assert_eq!(force.values()[3].to_bits(), 0);
    for (name, typed, _) in siblings() {
        assert!(
            matches!(
                typed(&input, &force),
                Err(NonlinearIntegrationError::InvalidInput { .. })
            ),
            "{name}"
        );
    }
}

// ------------------------------------------------------------- adapter

fn cantilever_evidence() -> (AssemblyEvidence, Vec<Vec<f64>>) {
    let section = FrameSection::new(2.0e11, 7.7e10, 0.01, 8.0e-6, 9.0e-6, 1.7e-5).unwrap();
    let element = FrameElement::new(
        FrameNode::new(0, [0.0, 0.0, 0.0]).unwrap(),
        FrameNode::new(1, [2.0, 0.0, 0.0]).unwrap(),
        section,
        [0.0, 1.0, 0.0],
    )
    .unwrap();
    let k = assemble_global_stiffness(2, &[element.clone()]).unwrap();
    (
        AssemblyEvidence::new(2, &[element], &[], &[], &[]).unwrap(),
        k,
    )
}

fn cancelling_tip_terms(order: [f64; 3]) -> Vec<ForceTerm> {
    order
        .iter()
        .enumerate()
        .map(|(i, &v)| ForceTerm {
            source: format!("load:{i}"),
            dof: 7,
            kind: ForceTermKind::Term(v),
        })
        .collect()
}

#[test]
fn k7_adapter_with_force_terms_flags_the_folded_force_in_both_modes() {
    let (evidence, k) = cantilever_evidence();
    let free: Vec<usize> = (6..12).collect();
    let fixed: Vec<(usize, f64)> = (0..6).map(|d| (d, 0.0)).collect();
    for (g, n) in [(1e8, 0.3), (1e80, 1e-8)] {
        let terms = cancelling_tip_terms([g, n, -g]);
        let mut folded = vec![0.0; 12];
        folded[7] = g + n - g;
        assert_ne!(folded[7], n, "precondition");
        let audited = evidence.clone().with_force_terms(&terms);
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let legacy = evidence.solve(&k, &folded, &free, &fixed, mode).unwrap();
            let detect = audited.solve(&k, &folded, &free, &fixed, mode).unwrap();
            assert_eq!(legacy.load_fidelity, None);
            assert_eq!(detect.displacements, legacy.displacements);
            let report = detect.load_fidelity.expect("flagged");
            assert!(report.rows.iter().any(|r| r.global_dof == 7));
            assert_eq!(detect.report.quality, SolveQuality::Sensitive);
            // The typed route solves the exact net and passes.
            let mut ledger = LoadLedger::new();
            for t in &terms {
                if let ForceTermKind::Term(v) = t.kind {
                    ledger.push(t.source.clone(), t.dof, v);
                }
            }
            let force = ledger.finish(12).unwrap();
            assert_eq!(force.values()[7], n);
            let typed = evidence
                .solve_assembled(&k, &force, &free, &fixed, mode)
                .unwrap();
            assert!(typed.load_fidelity.is_none());
            assert_eq!(typed.report.quality, SolveQuality::Passed);
            let mut net = vec![0.0; 12];
            net[7] = n;
            let reference = evidence.solve(&k, &net, &free, &fixed, mode).unwrap();
            assert_eq!(typed.displacements, reference.displacements);
            assert_eq!(
                format!("{:?}", typed.report),
                format!("{:?}", reference.report)
            );
        }
    }
}

// ------------------------------------ ROOT option (c): the loop's legacy pin

/// Comment- and string-aware stripper, copied from the S11 site table's `lex`
/// (`frame_kernel/tests/s11_site_table.rs`; that file is another crate's
/// integration test and cannot be imported). Comments are removed and string
/// and char literal contents blanked, keeping line structure (RV1-S1).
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

/// Blanks every `#[cfg(test)]` item (copied from the site table as above).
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

fn function_body<'a>(code: &'a str, signature: &str) -> &'a str {
    let start = code.find(signature).expect("function present");
    let body_start = start + code[start..].find('{').unwrap();
    let mut depth = 0usize;
    for (k, ch) in code[body_start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &code[body_start..body_start + k];
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced body of {signature}");
}

/// Every exact kernel entry point (S11-K KS1-KS3 and the typed seams).
const EXACT_ENTRY_POINTS: &[&str] = &[
    "reduce_system_with_prescribed_displacements(",
    "reduce_assembled_system",
    ".solve(",
    ".solve_assembled(",
    // RV1-B-N1: fully qualified call syntax, `AssemblyEvidence::solve(`.
    "::solve(",
    "::solve_assembled(",
    "solve_structural_dense(",
    "solve_structural_sparse(",
    "prepare_structural(",
    "prepare_assembled_structural(",
    "solve_assembled_structural_dense(",
    "evaluate_assembled_original_residual(",
    "_with_force_terms(",
    "with_force_terms(",
    "StructuralSystem::assembled(",
    // K1 (pin extension): the pattern path's exact entries.
    "reduce_assembled_sparse_system(",
    "SparseStructuralSystem::new(",
    "SparseStructuralSystem::assembled(",
    "prepare_sparse_structural(",
    "prepare_assembled_sparse_structural(",
    "solve_sparse_structural(",
    "solve_assembled_sparse_structural(",
    "solve_sparse_prepared(",
];

/// K1 (pin extension): the occurrences of `token` in `code` that begin on an
/// identifier boundary when `token` begins with a letter, so that
/// `SparseStructuralSystem::assembled(` is not counted as
/// `StructuralSystem::assembled(`. A token beginning with `_`, `.` or `:`
/// matches anywhere, as before (`_with_force_terms(` still matches
/// `prepare_structural_with_force_terms(`).
fn token_indices(code: &str, token: &str) -> Vec<usize> {
    let letter = token.starts_with(|c: char| c.is_ascii_alphabetic());
    code.match_indices(token)
        .map(|(at, _)| at)
        .filter(|&at| {
            !letter
                || !code[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
        .collect()
}

/// K1 (pin extension): the body of `signature` inside the impl block that
/// begins with `header`, located in `code` (byte range).
fn body_in_impl(code: &str, header: &str, signature: &str) -> std::ops::Range<usize> {
    let block = function_body(code, header);
    let body = function_body(block, signature);
    let at = body.as_ptr() as usize - code.as_ptr() as usize;
    at..at + body.len()
}

/// The two structural-adapter impls whose named entries define the exact and
/// formation-checked variants: the dense originals and (K1) their pattern
/// siblings, and nothing else.
const ADAPTER_IMPLS: [&str; 2] = ["impl AssemblyEvidence {", "impl SparseAssemblyEvidence {"];

/// The nonlinear active-set loop's closed-gap prescribed solves go through
/// `solve_linearized_system_evidence` (the loop, the influence solves and the
/// unit-force solves). ROOT's option (c) keeps them on the named, unchanged
/// binary64 kernel path. The source is lexed first (comments and literals
/// removed, `#[cfg(test)]` items blanked): the four legacy targets must be
/// real calls in that function, and no exact kernel entry point may appear
/// anywhere in `lib.rs` outside test code (RV1-S1), so neither a comment nor a
/// helper can hide one. The behavioural pin below backs it.
///
/// RV1-B-N1: this is a text scan. The behavioural pins
/// (`option_c_closed_gap_loop_solves_are_bit_equal_to_the_binary64_legacy_path`
/// and `option_c_active_set_loop_first_closed_gap_iteration_is_binary64`) are
/// authoritative; a same-named helper defined in another file is caught only
/// by them. S11-F narrowed `AssemblyEvidence::solve` to `pub(crate)`, which
/// closes the fully qualified route for callers outside this crate at compile
/// time, but not inside it, where the behavioural pins remain the guarantee.
#[test]
fn option_c_nonlinear_loop_is_pinned_to_the_binary64_kernel_path() {
    let code = strip_cfg_test(&lex(include_str!("lib.rs")));
    let body = function_body(&code, "fn solve_linearized_system_evidence(");
    for required in [
        "product_equilibrium::evaluate(",
        "reduce_system_with_prescribed_displacements_binary64(",
        "assembly.solve_binary64(",
        "structural::solve_structural_dense_binary64(",
        "structural_adapter::solve_structural_sparse_binary64(",
    ] {
        assert!(
            body.contains(required),
            "missing legacy call target {required}"
        );
    }
    // RT-A3 P (pin extension): the loop's pattern sibling reaches the same
    // binary64 kernel path on the pattern: the binary64 reduction, the
    // adapter's pattern `solve_binary64` and its binary64 product equilibrium
    // (both pinned in the adapter scan below).
    let pattern = function_body(&code, "fn solve_linearized_pattern_evidence(");
    for required in [
        "reduce_sparse_system_with_prescribed_displacements_binary64(",
        "assembly.solve_binary64(",
        "assembly.solve_binary64_shared(",
        "assembly.product_equilibrium_binary64(",
    ] {
        assert!(
            pattern.contains(required),
            "missing pattern binary64 call target {required}"
        );
    }
    for forbidden in EXACT_ENTRY_POINTS {
        assert!(
            !code.contains(forbidden),
            "exact kernel entry point {forbidden} in nonlinear_integration/src/lib.rs"
        );
    }
    // The stripper itself: a commented or quoted call is not a call.
    let probe =
        lex("// assembly.solve_binary64(\nlet s = \"solve_structural_dense(\";\na.solve(k)");
    assert!(!probe.contains("solve_binary64(") && !probe.contains("dense("));
    assert!(probe.contains(".solve("));
}

/// RV1-B-N1: the scan extended to `structural_adapter.rs`. Outside the
/// functions that define the exact variants (`solve`, `solve_assembled`, the
/// `with_force_terms` C3-detect binding, and K-D5's typed linear entry
/// `solve_assembled_with_formation_check`, which is `solve_assembled` plus the
/// D-5 check), no exact kernel entry point may
/// appear, so the named legacy variants (`solve_binary64`,
/// `solve_structural_sparse_binary64`) and the rest of the adapter reach only
/// the binary64 kernel path. The behavioural pins remain authoritative.
#[test]
fn option_c_structural_adapter_legacy_variants_reach_only_binary64_entry_points() {
    let mut code = strip_cfg_test(&lex(include_str!("structural_adapter.rs")));
    // K1 (pin extension, ROOT): the defining bodies are blanked by impl block:
    // `impl AssemblyEvidence`'s originals, as before, and
    // `impl SparseAssemblyEvidence`'s pattern siblings of the same names only.
    // The two `solve`s are `#[cfg(test)]`, so the scan never sees them.
    for header in ADAPTER_IMPLS {
        for defining in [
            "fn solve_assembled(",
            "fn with_force_terms(",
            "fn solve_assembled_with_formation_check(",
        ] {
            let range = body_in_impl(&code, header, defining);
            code.replace_range(range, "{");
        }
    }
    // K2b (pin extension, ROOT's K2b ruling 5): the force-scaled siblings of
    // `solve_assembled` and `solve_assembled_with_formation_check` are the same
    // exact variants at 2^b; their bodies are blanked the same way, by impl
    // block (their single definition per impl is pinned in
    // `k2b_force_scaled_entries_are_reached_by_neither_the_loop_nor_the_product`).
    for header in ADAPTER_IMPLS {
        for defining in K2B_EXACT_SIBLINGS {
            let range = body_in_impl(&code, header, defining);
            code.replace_range(range, "{");
        }
    }
    // R2 (DEL-04-01 kd5-nonlinear-active-set.md, 2026-10-12): the nonlinear
    // route's single confirmation entry prepares the converged state's system
    // exactly as `solve_assembled` does; it is an exact variant, defined once,
    // in `impl AssemblyEvidence` only, and its body is blanked the same way.
    // RT-A3 P step 5 (pin extension): and its pattern sibling, defined once
    // in `impl SparseAssemblyEvidence`, blanked the same way.
    assert_eq!(code.matches(CONFIRMATION_ENTRY).count(), 2);
    // S-K1 A-1: the skew entry, once, in the pattern impl only, blanked the same way.
    assert_eq!(code.matches(SKEW_ENTRY).count(), 1);
    assert_eq!(function_body(&code, ADAPTER_IMPLS[0]).matches(SKEW_ENTRY).count(), 0);
    let range = body_in_impl(&code, ADAPTER_IMPLS[1], SKEW_ENTRY);
    code.replace_range(range, "{");
    for header in ADAPTER_IMPLS {
        let range = body_in_impl(&code, header, CONFIRMATION_ENTRY);
        code.replace_range(range, "{");
    }
    // RT-A3 P (pin extension): `impl SparseAssemblyEvidence`'s pattern
    // siblings of the binary64 variant build the legacy-vector pattern system
    // (`SparseStructuralSystem::new(`) and reach only the binary64 kernel
    // path: `solve_binary64` the pattern's binary64 preparation (and, in dense
    // scrutiny, the dense one) completed by `solve_sparse_prepared(`/
    // `solve_prepared(`, `product_equilibrium_binary64` the binary64 residual
    // (`evaluate_sparse(`). No other exact entry point is in either body,
    // which is then blanked.
    for (defining, required) in [
        (
            "fn solve_binary64(",
            &["prepare_sparse_structural_binary64(", "prepare_structural_binary64("][..],
        ),
        ("fn product_equilibrium_binary64(", &["evaluate_sparse("][..]),
        (
            "fn solve_binary64_shared(",
            &["prepare_sparse_structural_binary64(", "finish_sparse_structural_on("][..],
        ),
    ] {
        let range = body_in_impl(&code, ADAPTER_IMPLS[1], defining);
        let body = code[range.clone()].to_string();
        for token in required {
            assert!(body.contains(token), "{defining} misses {token}");
        }
        for forbidden in EXACT_ENTRY_POINTS
            .iter()
            .filter(|p| !matches!(**p, "SparseStructuralSystem::new(" | "solve_sparse_prepared("))
        {
            assert!(
                token_indices(&body, forbidden).is_empty(),
                "exact kernel entry point {forbidden} in the pattern sibling {defining}"
            );
        }
        code.replace_range(range, "{");
    }
    for required in ["fn solve_binary64(", "fn solve_structural_sparse_binary64("] {
        assert!(code.contains(required), "missing legacy variant {required}");
    }
    let legacy = function_body(&code, "fn solve_binary64(");
    assert!(legacy.contains("prepare_structural_binary64("));
    let sparse = function_body(&code, "fn solve_structural_sparse_binary64(");
    assert!(sparse.contains("prepare_structural_binary64("));
    // `.solve(` is replaced by `self.solve(` here: the adapter's
    // `scrutinize_gaps` calls the exact-boundary retained context's own
    // `context.solve()` (exact rationals, not a KS1-KS3 entry point).
    let forbidden_list = EXACT_ENTRY_POINTS
        .iter()
        .copied()
        .filter(|p| *p != ".solve(")
        .chain(["self.solve("]);
    for forbidden in forbidden_list {
        // The defining signatures themselves remain (`fn solve(` is a
        // definition, not a call); only their bodies were blanked.
        let hits = token_indices(&code, forbidden)
            .into_iter()
            .filter(|at| !code[..*at].trim_end().ends_with("fn"))
            .count();
        assert_eq!(
            hits, 0,
            "exact kernel entry point {forbidden} in structural_adapter.rs outside the exact variants"
        );
    }
}

// -------------------------------- ROOT option (c): the behavioural pin

/// A probe-P-like closed-gap active-set case: members of 2 m and 4 m along x,
/// both end nodes restrained except UY, which is a gap closed at g on the
/// left and 4g on the right (the loop prescribes UY at DOFs 1 and 13; the
/// middle RZ row's two couplings, 27 * 2^18 * g and -27 * 2^16 * 4g, are
/// exact negatives), a 0.0137 N*m moment and a 100 N UY
/// force at the middle node (the force keeps both gap reactions admissible).
/// Invented section data (E = 2^38 Pa, Iz = 9 * 2^-19 m^4) make the formed
/// coefficients exact dyadics. The unequal lengths couple the middle node's
/// UY and RZ, so the reduced system is not diagonal and the loop's sparse
/// observation (the only consumer of its reduced force) depends on that
/// force's bits.
const PROBE_M: f64 = 0.0137;
const PROBE_F: f64 = 100.0;

fn probe_p_elements() -> Vec<FrameElement> {
    let section = FrameSection::new(
        2.0_f64.powi(38),
        7.7e10,
        0.01,
        1.0e-5,
        9.0 * 2.0_f64.powi(-19),
        1.7e-5,
    )
    .unwrap();
    let x = [0.0, 2.0, 6.0];
    (0..2)
        .map(|i| {
            FrameElement::new(
                FrameNode::new(i, [x[i], 0.0, 0.0]).unwrap(),
                FrameNode::new(i + 1, [x[i + 1], 0.0, 0.0]).unwrap(),
                section,
                [0.0, 1.0, 0.0],
            )
            .unwrap()
        })
        .collect()
}

const PROBE_BASE_RESTRAINTS: [usize; 10] = [0, 2, 3, 4, 5, 12, 14, 15, 16, 17];

fn probe_boundary(g: f64) -> BoundaryState {
    // The loop's active boundary: base restraints at 0.0 plus the two closed
    // gaps at +g, sorted by DOF (`active_boundary`).
    let mut pairs: Vec<(usize, f64)> = PROBE_BASE_RESTRAINTS.iter().map(|&d| (d, 0.0)).collect();
    pairs.push((1, g));
    pairs.push((13, 4.0 * g));
    pairs.sort_by_key(|p| p.0);
    BoundaryState {
        dofs: pairs.iter().map(|p| p.0).collect(),
        displacements: pairs.iter().map(|p| p.1).collect(),
    }
}

fn probe_force() -> Vec<f64> {
    let mut force = vec![0.0; 18];
    force[7] = PROBE_F;
    force[11] = PROBE_M;
    force
}

/// Exact `f_r - sum_c K_rc * g_c`, one exact sum rounded once (S11-K's
/// accumulator, verified against Fraction references by frame_kernel K1).
fn exact_reduced_row(k: &[Vec<f64>], f: &[f64], boundary: &BoundaryState, r: usize) -> f64 {
    let mut acc = open_pipe_stress_frame_kernel::exact_sum::ExactAccumulator::new();
    acc.add(f[r]).unwrap();
    for (&c, &g) in boundary.dofs.iter().zip(&boundary.displacements) {
        acc.add_product(-k[r][c], g).unwrap();
    }
    acc.round().unwrap()
}

/// The legacy reduced system, folded in the test in the legacy order:
/// `b = f_r; b -= K_rc * g_c` over the boundary in DOF order.
fn legacy_reduced(
    k: &[Vec<f64>],
    f: &[f64],
    boundary: &BoundaryState,
) -> (Vec<usize>, Vec<Vec<f64>>, Vec<f64>) {
    let free: Vec<usize> = (0..f.len())
        .filter(|d| !boundary.dofs.contains(d))
        .collect();
    let mut stiffness = Vec::new();
    let mut force = Vec::new();
    for &r in &free {
        let mut b = f[r];
        for (&c, &g) in boundary.dofs.iter().zip(&boundary.displacements) {
            b -= k[r][c] * g;
        }
        force.push(b);
        stiffness.push(free.iter().map(|&c| k[r][c]).collect());
    }
    (free, stiffness, force)
}

struct Expected {
    displacements: Vec<f64>,
    residual_rows: String,
    sparse_evidence: String,
}

fn expected_binary64(
    k: &DenseMatrix,
    f: &[f64],
    boundary: &BoundaryState,
    assembly: Option<&AssemblyEvidence>,
    mode: LinearSolveMode,
) -> Expected {
    let (free, reduced_k, reduced_f) = legacy_reduced(k, f, boundary);
    let prescribed: Vec<(usize, f64)> = boundary
        .dofs
        .iter()
        .copied()
        .zip(boundary.displacements.iter().copied())
        .collect();
    let system = open_pipe_stress_frame_kernel::structural::StructuralSystem {
        stiffness: k,
        force: f,
        free_dofs: &free,
        prescribed: &prescribed,
        contributions: None,
        contribution_groups: None,
        symmetry: None,
    };
    // The legacy kernel path (its right-hand side is pinned to today's fold
    // by frame_kernel's option_c_binary64_variants_keep_todays_fold_on_probe_p).
    let checked = match (assembly, mode) {
        (Some(a), mode) => a.solve_binary64(k, f, &free, &prescribed, mode).unwrap(),
        (None, LinearSolveMode::DenseScrutiny) => {
            open_pipe_stress_frame_kernel::structural::solve_structural_dense_binary64(&system)
                .unwrap()
        }
        (None, LinearSolveMode::SparseInteractive) => {
            crate::open_pipe_stress_nonlinear_integration::structural_adapter::solve_structural_sparse_binary64(&system).unwrap()
        }
    };
    let dense_reference = match mode {
        LinearSolveMode::DenseScrutiny => {
            Some(open_pipe_stress_frame_kernel::solve_dense(&reduced_k, &reduced_f).unwrap())
        }
        LinearSolveMode::SparseInteractive => None,
    };
    let sparse = crate::open_pipe_stress_nonlinear_integration::observe_sparse_linearized_solve(
        k,
        &free,
        &reduced_f,
        dense_reference.as_deref(),
        mode,
    );
    Expected {
        displacements: checked.displacements,
        residual_rows: format!("{:?}", checked.report.residual_rows),
        sparse_evidence: format!("{sparse:?}"),
    }
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

#[test]
fn option_c_closed_gap_loop_solves_are_bit_equal_to_the_binary64_legacy_path() {
    let elements = probe_p_elements();
    let k = assemble_global_stiffness(3, &elements).unwrap();
    let f = probe_force();
    for g in [0.05, 0.20] {
        let boundary = probe_boundary(g);
        // Precondition: the legacy fold of the RZ row differs from the
        // correctly rounded exact value.
        let (free, _, legacy_f) = legacy_reduced(&k, &f, &boundary);
        let rz = free.iter().position(|&d| d == 11).unwrap();
        let exact_rz = exact_reduced_row(&k, &f, &boundary, 11);
        assert_ne!(
            legacy_f[rz].to_bits(),
            exact_rz.to_bits(),
            "precondition g={g}"
        );
        // The exact path gives a different answer, so the pins discriminate.
        let exact_reduced =
            open_pipe_stress_frame_kernel::reduce_system_with_prescribed_displacements(
                &k,
                &f,
                &boundary.dofs,
                &boundary.displacements,
            )
            .unwrap();
        assert_eq!(exact_reduced.force[rz].to_bits(), exact_rz.to_bits());
        let assembly = AssemblyEvidence::new(3, &elements, &[], &[], &[]).unwrap();
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            for with_assembly in [false, true] {
                let a = with_assembly.then_some(&assembly);
                let expected = expected_binary64(&k, &f, &boundary, a, mode);
                let ctx = format!("g={g} {mode:?} assembly={with_assembly}");
                // Discrimination: the exact solve and the exact reduced force
                // would give different displacements and sparse evidence.
                let prescribed: Vec<(usize, f64)> = boundary
                    .dofs
                    .iter()
                    .copied()
                    .zip(boundary.displacements.iter().copied())
                    .collect();
                let exact = assembly.solve(&k, &f, &free, &prescribed, mode).unwrap();
                assert_ne!(
                    bits(&exact.displacements),
                    bits(&expected.displacements),
                    "{ctx}"
                );
                let exact_sparse = crate::open_pipe_stress_nonlinear_integration::observe_sparse_linearized_solve(
                    &k,
                    &free,
                    &exact_reduced.force,
                    None,
                    LinearSolveMode::SparseInteractive,
                );
                let legacy_sparse = crate::open_pipe_stress_nonlinear_integration::observe_sparse_linearized_solve(
                    &k,
                    &free,
                    &legacy_f,
                    None,
                    LinearSolveMode::SparseInteractive,
                );
                assert_ne!(
                    format!("{exact_sparse:?}"),
                    format!("{legacy_sparse:?}"),
                    "{ctx}"
                );
                // The loop's linearized solve.
                let solved =
                    crate::open_pipe_stress_nonlinear_integration::solve_linearized_system_evidence(a, &k, &f, &boundary, mode).unwrap();
                assert_eq!(
                    bits(&solved.displacements),
                    bits(&expected.displacements),
                    "{ctx}"
                );
                assert_eq!(
                    format!("{:?}", solved.structural_report.residual_rows),
                    expected.residual_rows,
                    "{ctx}"
                );
                assert_eq!(
                    format!("{:?}", solved.sparse_evidence),
                    expected.sparse_evidence,
                    "{ctx}"
                );
            }
        }
    }
}

/// The same probe through the public active-set loop: both gaps start closed.
/// The loop always carries AssemblyEvidence. Its first iteration's ordinary
/// solve (retained by the strict-gap evidence as `ordinary_displacements`,
/// before any exact-ratio gap projection replaces the published displacement),
/// its structural residual rows and its sparse observation equal the binary64
/// legacy values bit for bit.
#[test]
fn option_c_active_set_loop_first_closed_gap_iteration_is_binary64() {
    let elements = probe_p_elements();
    let k = assemble_global_stiffness(3, &elements).unwrap();
    for g in [0.05, 0.20] {
        let input = NonlinearFrameSolveInput {
            base_prescribed: Vec::new(),
            ground_motion: Vec::new(),
            node_count: 3,
            elements: elements.clone(),
            connectors: Vec::new(),
            curved_bend_elements: vec![],
            force: probe_force(),
            base_restrained_dofs: PROBE_BASE_RESTRAINTS.to_vec(),
            nonlinear_supports: vec![
                NonlinearSupport::gap(
                    "gap:i",
                    0,
                    FrameDof::Uy,
                    g,
                    GapDirection::PositiveDisplacement,
                )
                .unwrap(),
                NonlinearSupport::gap(
                    "gap:j",
                    2,
                    FrameDof::Uy,
                    4.0 * g,
                    GapDirection::PositiveDisplacement,
                )
                .unwrap(),
            ],
            initial_states: vec![
                SupportStateRecord::new("gap:i", ActiveSetState::Active),
                SupportStateRecord::new("gap:j", ActiveSetState::Active),
            ],
            friction_normal_reactions: vec![],
            derived_friction_normal_reactions: vec![],
            convergence: ConvergenceControl::new(
                "DEC-046-fixture-active-set-count-tightening",
                ConvergencePolicyStatus::Accepted,
                0.0,
                0.0,
                4,
            )
            .unwrap(),
        };
        let boundary = probe_boundary(g);
        let assembly = AssemblyEvidence::new(3, &elements, &[], &[], &[]).unwrap();
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            let first = &result.iterations[0];
            assert_eq!(first.active_restrained_dofs, boundary.dofs);
            assert_eq!(
                bits(&first.active_prescribed_displacements),
                bits(&boundary.displacements)
            );
            let expected = expected_binary64(&k, &input.force, &boundary, Some(&assembly), mode);
            let ctx = format!("g={g} {mode:?}");
            let ordinary = match &first.strict_gap {
                StrictGapEvidence::Qualified(report) => report.ordinary_displacements.clone(),
                _ => first.displacements.clone(),
            };
            assert_eq!(bits(&ordinary), bits(&expected.displacements), "{ctx}");
            assert_eq!(
                format!("{:?}", first.structural_report.residual_rows),
                expected.residual_rows,
                "{ctx}"
            );
            assert_eq!(
                format!("{:?}", first.sparse_evidence),
                expected.sparse_evidence,
                "{ctx}"
            );
        }
    }
}

/// ROOT on V1 R5-3: `product_equilibrium::evaluate` (the loop's final
/// equilibrium and the gap scrutiny) measures with the public, binary64
/// `structural::evaluate_original_residual`; FK pins that function's bytes
/// (`option_c_public_original_residual_stays_binary64_on_coupled_rows`).
#[test]
fn option_c_product_equilibrium_uses_the_binary64_residual() {
    let src = include_str!("product_equilibrium.rs");
    assert!(src.contains("structural::evaluate_original_residual(system, u)"));
    // RT-A3 P: the pattern sibling uses FK's binary64 pattern entry, pinned
    // with the dense one in FK's option-(c) residual test.
    assert!(src.contains("structural::evaluate_sparse_original_residual(system, u)"));
    assert!(!src.contains("evaluate_assembled_original_residual"));
    let adapter = include_str!("structural_adapter.rs");
    assert!(adapter.contains("crate::product_equilibrium::evaluate(&system, &u)"));
}

// ---------------------------- K-D5: the nonlinear loop reaches no formation check
// (T3 D1 §4.3.1 callers; mutation 32). Source pin backed by a behavioural pin
// whose precondition shows the formation-checked and loop paths differ.

/// Every K-D5 entry point: none may appear in the loop's sources.
const FORMATION_ENTRY_POINTS: &[&str] = &[
    "solve_assembled_with_formation_check",
    "with_formation_source",
    "prepare_formation_checked_structural",
    "solve_formation_checked_structural_dense",
    "FormationSource",
    "FormationCheckedSystem",
    // K1 (pin extension): the pattern path's formation-check plumbing.
    "FormationCheckedSparseSystem",
    "prepare_formation_checked_sparse_structural",
    "solve_formation_checked_sparse_structural",
];

/// The non-test source of the crate rooted at `src_dir`. The module tree is
/// walked from `lib.rs` through every `mod name;` declaration (honouring
/// `#[path]`, `mod.rs` and enclosing inline modules). A module is a test
/// module when it is declared under `#[cfg(test)]` (the declaration
/// disappears under `strip_cfg_test`) or declared inside a test module:
/// `s11k_tests`, `kd5_tests` and its `kd5_models`, and the product crate's
/// test modules are excluded by their own declarations, never by file path.
/// A non-test module added later is scanned. Every `.rs` file under
/// `src_dir` must be reached, so nothing is skipped silently (RV5 E4).
/// Returns (path relative to `src_dir`, non-test code with comments,
/// literals and `#[cfg(test)]` items blanked).
fn non_test_modules(src_dir: &std::path::Path) -> Vec<(String, String)> {
    use std::path::{Path, PathBuf};
    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rs_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    // `mod name;` declarations in lexed code: (name, byte offset).
    fn declarations(code: &str) -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for (at, _) in code.match_indices("mod ") {
            if at > 0 {
                let prev = code[..at].chars().next_back().unwrap();
                if prev.is_alphanumeric() || prev == '_' {
                    continue;
                }
            }
            let rest = code[at + 4..].trim_start();
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() && rest[name.len()..].trim_start().starts_with(';') {
                out.push((name, at));
            }
        }
        out
    }
    fn child_dir(file: &Path) -> PathBuf {
        let stem = file.file_stem().unwrap();
        if stem == "lib" || stem == "mod" {
            file.parent().unwrap().to_path_buf()
        } else {
            file.with_extension("")
        }
    }
    // The inline modules (`mod name { ... }`) enclosing byte offset `at` in
    // lexed code, outermost first. Braces in lexed code are code braces.
    fn enclosing(code: &str, at: usize) -> Vec<String> {
        let mut open: Vec<Option<String>> = Vec::new();
        for (k, c) in code[..at].char_indices() {
            if c == '{' {
                let head = code[..k].trim_end();
                let start = head
                    .char_indices()
                    .rev()
                    .find(|&(_, c)| !(c.is_alphanumeric() || c == '_'))
                    .map_or(0, |(i, c)| i + c.len_utf8());
                let name = &head[start..];
                let before = head[..head.len() - name.len()].trim_end();
                let keyword = before.strip_suffix("mod").is_some_and(|rest| {
                    !rest
                        .chars()
                        .next_back()
                        .is_some_and(|p| p.is_alphanumeric() || p == '_')
                });
                open.push((keyword && !name.is_empty()).then(|| name.to_string()));
            } else if c == '}' {
                open.pop();
            }
        }
        open.into_iter().flatten().collect()
    }
    // The file a declaration names. `lex` keeps line structure, so a
    // `#[path = "..."]` attribute is read from the raw lines before it.
    // Inside inline modules, rustc resolves both forms under one directory
    // per enclosing module (the Reference, "Modules": the path attribute).
    fn target(file: &Path, raw: &str, code: &str, name: &str, at: usize) -> PathBuf {
        let head = &code[..at];
        let inline = enclosing(code, at);
        let from = head.rfind([';', '}', '{']).map_or(0, |k| k + 1);
        if head[from..].contains("#[path") {
            let line = head.matches('\n').count();
            let raw_lines: Vec<&str> = raw.lines().collect();
            let attr = (0..=line)
                .rev()
                .map(|l| raw_lines[l])
                .find(|l| l.contains("#[path"))
                .unwrap();
            let base = if inline.is_empty() {
                file.parent().unwrap().to_path_buf()
            } else {
                inline.iter().fold(child_dir(file), |d, m| d.join(m))
            };
            return base.join(attr.split('"').nth(1).unwrap());
        }
        let dir = inline.iter().fold(child_dir(file), |d, m| d.join(m));
        let flat = dir.join(format!("{name}.rs"));
        if flat.is_file() {
            flat
        } else {
            dir.join(name).join("mod.rs")
        }
    }
    let mut reached: Vec<(PathBuf, bool, String)> = Vec::new();
    let mut stack = vec![(src_dir.join("lib.rs"), false)];
    while let Some((file, test)) = stack.pop() {
        let raw =
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let lexed = lex(&raw);
        let code = strip_cfg_test(&lexed);
        let non_test: Vec<PathBuf> = declarations(&code)
            .into_iter()
            .map(|(name, at)| target(&file, &raw, &code, &name, at))
            .collect();
        for (name, at) in declarations(&lexed) {
            let child = target(&file, &raw, &lexed, &name, at);
            let child_test = test || !non_test.contains(&child);
            stack.push((child, child_test));
        }
        reached.push((file, test, code));
    }
    let mut all = Vec::new();
    rs_files(src_dir, &mut all);
    for path in &all {
        assert!(
            reached.iter().any(|(f, _, _)| f == path),
            "{} is not reached from lib.rs by any module declaration",
            path.display()
        );
    }
    reached
        .into_iter()
        .filter(|(_, test, _)| !test)
        .map(|(f, _, code)| {
            let rel = f.strip_prefix(src_dir).unwrap().display().to_string();
            (rel, code)
        })
        .collect()
}

/// Occurrences of `name` in `code` outside the body of the function whose
/// signature is `allowed_in` (the whole text when `None`).
fn occurrences_outside(code: &str, name: &str, allowed_in: Option<&str>) -> usize {
    let mut code = code.to_string();
    if let Some(signature) = allowed_in {
        if code.contains(signature) {
            // K1 (pin extension, ROOT): the entry is allowed in each adapter
            // impl that defines it (the dense original and its pattern
            // sibling), and nowhere else.
            for header in ADAPTER_IMPLS {
                if code.contains(header) {
                    let range = body_in_impl(&code, header, signature);
                    code.replace_range(range, "{");
                }
            }
        }
    }
    token_indices(&code, name).len()
}

/// RV5 E4 (strengthened): every non-test module of this crate (not only
/// `lib.rs` and `product_equilibrium.rs`) and of product_physics is scanned.
/// - `solve_assembled_with_formation_check` appears once in this crate: its
///   definition in `structural_adapter.rs`. No call to it exists here, under
///   any name, helper or fully qualified form.
/// - The formation-check plumbing (`with_formation_source`,
///   `prepare_formation_checked_structural`, `.formation_source(`,
///   `FormationCheckedSystem`, `solve_formation_checked_structural_dense`,
///   `formation_check::`) appears only inside that definition's body, and
///   `FormationSource` only in `structural_adapter.rs`. No `solve_with_formation…`
///   name exists (the legacy entry is removed).
/// - In product_physics the entry is called exactly once, inside
///   `solve_preview_reduced_system`.
/// The behavioural pins below back this scan.
#[test]
fn kd5_nonlinear_sources_name_no_formation_check_entry_point() {
    // The stripper itself: a commented, quoted or test-only call is not a call.
    let control = strip_cfg_test(&lex(
        "fn a() { b.solve_binary64(); } // solve_assembled_with_formation_check(\n\
         const S: &str = \"solve_assembled_with_formation_check\";\n\
         #[cfg(test)]\nmod t { fn c() { d.solve_assembled_with_formation_check(); } }\n",
    ));
    assert!(control.contains("solve_binary64("));
    assert!(!control.contains("solve_assembled_with_formation_check"));
    const SA_ENTRY: &str = "fn solve_assembled_with_formation_check(";
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let modules = non_test_modules(&manifest.join("src/nonlinear_integration"));
    let names: Vec<&str> = modules.iter().map(|(n, _)| n.as_str()).collect();
    // The walk reaches the known modules and none of the test modules.
    for known in ["lib.rs", "product_equilibrium.rs", "structural_adapter.rs", "confirmation.rs"] {
        assert!(names.contains(&known), "{known} not reached: {names:?}");
    }
    assert!(!names
        .iter()
        .any(|n| n.contains("tests") || n.contains("kd5_models")));
    for (name, code) in &modules {
        let sa = name == "structural_adapter.rs";
        // K1 (pin extension, ROOT): two definitions, one in each adapter impl
        // (the dense entry and its pattern sibling); a third anywhere fails.
        let defined = if sa { 2 } else { 0 };
        assert_eq!(
            token_indices(code, "solve_assembled_with_formation_check").len(),
            defined,
            "{name}: the formation-checked entry is named outside its definitions"
        );
        if sa {
            assert_eq!(code.matches(SA_ENTRY).count(), 2, "{name}");
            for header in ADAPTER_IMPLS {
                assert_eq!(
                    function_body(code, header).matches(SA_ENTRY).count(),
                    1,
                    "{name}: {header} defines the formation-checked entry once"
                );
            }
        }
        // K2b (pin extension, ROOT's K2b ruling 5): the force-scaled sibling
        // of the formation-checked entry holds the same plumbing, in its body
        // only; it is defined once in each adapter impl and nowhere else.
        let blanked;
        let code = if sa {
            // R2: the confirmation entry's body holds the nonlinear route's
            // formation plumbing; it is blanked like the K2b sibling.
            let mut confirmation_blanked = k2b_blank_formation_siblings(code);
            // RT-A3 P step 5: and its pattern sibling's.
            for header in ADAPTER_IMPLS {
                let range = body_in_impl(&confirmation_blanked, header, CONFIRMATION_ENTRY);
                confirmation_blanked.replace_range(range, "{");
            }
            // S-K1 A-1: the skew entry's body holds the transformed system's
            // formation plumbing; defined once, in the pattern impl, blanked alike.
            assert_eq!(confirmation_blanked.matches(SKEW_ENTRY).count(), 1, "{name}");
            let range = body_in_impl(&confirmation_blanked, ADAPTER_IMPLS[1], SKEW_ENTRY);
            confirmation_blanked.replace_range(range, "{");
            blanked = confirmation_blanked;
            &blanked
        } else {
            code
        };
        for plumbing in FORMATION_ENTRY_POINTS
            .iter()
            .copied()
            .filter(|p| *p != "solve_assembled_with_formation_check" && *p != "FormationSource")
            .chain([
                ".formation_source(",
                "formation_check::",
                "solve_with_formation",
            ])
        {
            assert_eq!(
                occurrences_outside(code, plumbing, sa.then_some(SA_ENTRY)),
                0,
                "{name} reaches {plumbing} outside the typed formation-checked entry"
            );
        }
        if !sa {
            assert_eq!(code.matches("FormationSource").count(), 0, "{name}");
        }
    }
    // product_physics: the one product call, inside solve_preview_reduced_system.
    let product = non_test_modules(&manifest.join("../case-solving/src"));
    // R2: exactly one confirmation entry, after convergence, never in the loop.
    let violations = r2_confirmation_entry_violations(&modules, &product);
    assert!(violations.is_empty(), "{violations:?}");
    assert!(product.iter().any(|(n, _)| n == "lib.rs"));
    let mut calls = 0;
    for (name, code) in &product {
        assert_eq!(code.matches("solve_with_formation").count(), 0, "{name}");
        for plumbing in FORMATION_ENTRY_POINTS
            .iter()
            .filter(|p| **p != "solve_assembled_with_formation_check" && !(name == "certified_publication.rs" && **p == "FormationSource"))
        {
            assert_eq!(
                code.matches(plumbing).count(),
                0,
                "{name} reaches {plumbing}"
            );
        }
        let here = code
            .matches("solve_assembled_with_formation_check(")
            .count();
        if here > 0 {
            assert_eq!(name, "lib.rs");
            let body = function_body(code, "fn solve_preview_reduced_system(");
            assert_eq!(
                body.matches(".solve_assembled_with_formation_check(").count(),
                here,
                "product_physics calls the formation-checked entry outside solve_preview_reduced_system"
            );
        }
        calls += here;
    }
    assert_eq!(
        calls, 1,
        "product_physics calls the formation-checked entry {calls} times"
    );
    // K-D5 repair needs a pure source view for restrained-row recovery. This
    // names primitives, not a formation-check invocation. Its only product
    // constructor call is gated by an existing member bound on a linear solve.
    let (_,product_lib)=product.iter().find(|(name,_)|name=="lib.rs").unwrap();
    let wrapper=function_body(product_lib,"fn solve_load_case_observed(");
    let wrapper_compact=wrapper.split_whitespace().collect::<String>();
    let selection="letload_case=load_state.map_or(load_case,|state|&state.effective_case);";
    let preparation="letexact_pressure=pressure_runtime::build_pressure_case_with_members(model,built,materials,load_case,load_state.map(|state|&state.pairs),diagnostics,);";
    let delegation="solve_prepared_load_case(model,built,materials,stiffness,restrained_dofs,spring_entries,load_case,modulus_basis_record,solver_mode,capture,source_budget,load_state,exact_pressure,diagnostics,role)";
    assert_eq!(wrapper_compact.matches(selection).count(),1);
    assert_eq!(wrapper_compact.matches(preparation).count(),1);
    assert_eq!(wrapper_compact.matches(delegation).count(),1);
    assert!(wrapper_compact.find(selection).unwrap()<wrapper_compact.find(preparation).unwrap());
    assert!(wrapper_compact.find(preparation).unwrap()<wrapper_compact.find(delegation).unwrap());
    assert_eq!(product_lib.matches("\nfn solve_prepared_load_case(").count(),1);
    let prepared_sites:Vec<_>=product.iter().filter_map(|(name,code)| {
        let count=token_indices(code,"solve_prepared_load_case").len();
        (count>0).then_some((name.as_str(),count))
    }).collect();
    assert_eq!(prepared_sites,vec![("lib.rs",2)]);
    let case_body=function_body(product_lib,"fn solve_prepared_load_case(");
    let compact=case_body.split_whitespace().collect::<String>();
    assert!(compact.contains("letlinear_bound=linear_solve.as_ref().filter(|solve|pre_guard_passed&&load_row_finding.is_none()&&built.nonlinear_supports.is_empty()&&solve.structural_report.quality==SolveQuality::Passed&&selected_source.is_none()).and_then(|solve|solve.member_bound.as_ref());"));
    // R2 (§3.1): the nonlinear route's member bound is the confirmed state's
    // Stage B, present only for an established confirmation of a nonlinear
    // case, and its recovery view takes Stage B's force.
    assert!(compact.contains("letconfirmed_candidate=confirmed_state.as_deref().filter(|_|pre_guard_passed&&load_row_finding.is_none()&&!built.nonlinear_supports.is_empty());"));
    // DEL-04-07 Published displacement: PR-A preserves those candidate gates
    // and additionally withdraws both bases on correction failure, before the
    // bound union and pure recovery source. Neither path gains an entry point.
    let linear_gate = compact.find("letmember_bound=linear_bound.filter(|_|correction_failure.is_none());").expect("linear withdrawal gate");
    let nonlinear_gate = compact.find("letconfirmed=confirmed_candidate.filter(|_|correction_failure.is_none());").expect("nonlinear withdrawal gate");
    let union = compact.find("letmember_bound=member_bound.or(confirmed.map(|state|&state.member_bound));").expect("publication bound union");
    let source = compact.find("letcertified_source=member_bound.map(|_|certified_publication::source(built,certified_force,spring_entries));").expect("pure recovery source");
    assert!(linear_gate < union && nonlinear_gate < union && union < source);
    assert!(compact.contains("letmember_bound=member_bound.or(confirmed.map(|state|&state.member_bound));"));
    assert!(compact.contains("letcertified_force=confirmed.map_or(&force,|state|&state.force);"));
    assert!(compact.contains("letcertified_source=member_bound.map(|_|certified_publication::source(built,certified_force,spring_entries));"));
    assert_eq!(product.iter().map(|(_,code)|code.matches("certified_publication::source(").count()).sum::<usize>(),1);
    let (_,recovery)=product.iter().find(|(name,_)|name=="certified_publication.rs").unwrap();
    let view=function_body(recovery,"fn source<'a>(").split_whitespace().collect::<String>();
    assert!(view.contains("FormationSource{"));
    assert!(view.contains("force.load_primitives().into("));
    for entry in FORMATION_ENTRY_POINTS.iter().filter(|entry|**entry!="FormationSource") {
        assert!(!recovery.contains(entry),"pure recovery view invoked {entry}");
    }

    // The loop's structural solve stays the named binary64 variant.
    let lib = strip_cfg_test(&lex(include_str!("lib.rs")));
    assert!(lib.contains("assembly.solve_binary64("));
}

/// P1's 122 skew cantilever with an open gap support at the tip: the loop
/// solves the same linear system in its first iteration.
fn kd5_loop_input(built: &crate::open_pipe_stress_nonlinear_integration::structural_adapter::kd5_tests::Built) -> NonlinearFrameSolveInput {
    NonlinearFrameSolveInput {
        base_prescribed: Vec::new(),
        ground_motion: Vec::new(),
        node_count: 2,
        elements: built.frames.clone(),
        connectors: Vec::new(),
        curved_bend_elements: vec![],
        force: built.f.clone(),
        base_restrained_dofs: crate::open_pipe_stress_nonlinear_integration::structural_adapter::kd5_tests::skew_122_rigid().to_vec(),
        nonlinear_supports: vec![NonlinearSupport::gap(
            "kd5-open-gap",
            1,
            FrameDof::Uz,
            1.0,
            GapDirection::PositiveDisplacement,
        )
        .unwrap()],
        initial_states: vec![SupportStateRecord::new(
            "kd5-open-gap",
            ActiveSetState::Inactive,
        )],
        friction_normal_reactions: vec![],
        derived_friction_normal_reactions: vec![],
        convergence: ConvergenceControl::new(
            "DEC-046-fixture-active-set-count-tightening",
            ConvergencePolicyStatus::Accepted,
            0.0,
            0.0,
            4,
        )
        .unwrap(),
    }
}

#[test]
fn kd5_nonlinear_loop_reaches_no_formation_check() {
    use crate::open_pipe_stress_nonlinear_integration::structural_adapter::kd5_tests::{bits, skew_122, MODES};
    let built = skew_122();
    let input = kd5_loop_input(&built);
    for mode in MODES {
        // Precondition: the same linear system demotes through the formation
        // check and is Passed through the ordinary typed solve.
        assert_eq!(
            built.checked(mode).report.quality,
            SolveQuality::Sensitive,
            "{mode:?}"
        );
        assert_eq!(
            built.plain(mode).report.quality,
            SolveQuality::Passed,
            "{mode:?}"
        );
        // The loop: its solve is the unchanged binary64 path, never the check.
        let result =
            solve_active_set_frame_with_mode_and_springs(&input, mode, &built.springs).unwrap();
        assert!(result.converged, "{mode:?}");
        let first = result.iterations.first().expect("iteration");
        assert_eq!(
            first.structural_report.quality,
            SolveQuality::Passed,
            "{mode:?}"
        );
        let binary64 = built
            .assembly()
            .solve_binary64(&built.k, &built.f, &built.free, &built.prescribed, mode)
            .unwrap();
        assert_eq!(binary64.formation_check, None);
        assert!(binary64.member_bound.is_none(), "nonlinear binary64 route has no formation-bound inputs");
        assert_eq!(
            bits(&first.displacements),
            bits(&binary64.displacements),
            "{mode:?}"
        );
        assert_eq!(
            format!("{:?}", first.structural_report),
            format!("{:?}", binary64.report),
            "{mode:?}"
        );
    }
}

// ------------- RV5 E4: the derived-friction unit-force solves (behavioural)

/// Probe P's beam and gaps (seeded closed at g and 4g) with a sliding friction
/// support at the middle node's UX, whose normal is derived from the left
/// gap's UY reaction, and a 50 N UX load there. Seeded sliding defers the
/// friction force past the first iterate, so from the second iteration on the
/// loop runs its derived-friction base and unit-force solves. The right gap
/// opens after the first iterate; the left stays closed at g, and for
/// g = 0.03 and 0.09 m its prescribed fold makes the exact and binary64
/// reductions give different displacement bits (asserted below). Invented
/// inputs.
fn kd5_friction_probe_input(g: f64) -> NonlinearFrameSolveInput {
    let mut force = probe_force();
    force[6] = 50.0;
    NonlinearFrameSolveInput {
        base_prescribed: Vec::new(),
        ground_motion: Vec::new(),
        node_count: 3,
        elements: probe_p_elements(),
        connectors: Vec::new(),
        curved_bend_elements: vec![],
        force,
        base_restrained_dofs: PROBE_BASE_RESTRAINTS.to_vec(),
        nonlinear_supports: vec![
            NonlinearSupport::gap(
                "gap:i",
                0,
                FrameDof::Uy,
                g,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
            NonlinearSupport::gap(
                "gap:j",
                2,
                FrameDof::Uy,
                4.0 * g,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
            NonlinearSupport::friction("friction:m", 1, FrameDof::Ux, 0.3).unwrap(),
        ],
        initial_states: vec![
            SupportStateRecord::new("gap:i", ActiveSetState::Active),
            SupportStateRecord::new("gap:j", ActiveSetState::Active),
            SupportStateRecord::new("friction:m", ActiveSetState::Sliding),
        ],
        friction_normal_reactions: vec![],
        derived_friction_normal_reactions: vec![
            DerivedFrictionNormalReaction::from_support_reaction(
                "friction:m",
                0,
                FrameDof::Uy,
                "gap:i",
            )
            .unwrap(),
        ],
        convergence: ConvergenceControl::new(
            "DEC-046-fixture-active-set-count-tightening",
            ConvergencePolicyStatus::Accepted,
            0.0,
            0.0,
            6,
        )
        .unwrap(),
    }
}

/// The derived sliding force of one iteration, recomputed from the loop's own
/// previous iterate and boundary with the given base reactions and the
/// reactions of the unit load alone (the loop's one-candidate Coulomb
/// coupling, in its operation order).
fn kd5_derived_force(
    previous: &NonlinearFrameIteration,
    base_reactions: &[f64],
    unit_reactions: &[f64],
) -> f64 {
    const TANGENT: usize = 6;
    const SOURCE: usize = 1;
    let direction = if previous.displacements[TANGENT] != 0.0 {
        previous.displacements[TANGENT].signum()
    } else {
        -previous.reactions[TANGENT].signum()
    };
    // The loop's normalized sign: zero stays zero.
    let sign = |r: f64| if r == 0.0 { 0.0 } else { r.signum() };
    let reaction = previous.reactions[SOURCE];
    let branch = if reaction == 0.0 {
        sign(base_reactions[SOURCE])
    } else {
        sign(reaction)
    };
    let c = direction * 0.3 * branch;
    let right_hand_side = -c * base_reactions[SOURCE];
    let mut coupling = c * unit_reactions[SOURCE];
    coupling += 1.0;
    open_pipe_stress_frame_kernel::solve_dense(&[vec![coupling]], &[right_hand_side]).unwrap()[0]
}

/// RV5 E4: the loop's derived-friction solves stay on the binary64 legacy
/// path. For every iteration after the first that applies the derived
/// friction force, the force is recomputed from the loop's own previous
/// iterate and boundary with the base solve and the unit-load-alone solve on
/// the binary64 path (`solve_linearized_system_evidence`, pinned above), and
/// the loop's force must equal it bit for bit. Precondition (the paths
/// differ): the base solve through `solve_assembled_with_formation_check`,
/// with the binary64 unit solve, gives different displacement bits and a
/// different derived force, so the assertion shows the base solve stays on
/// the binary64 path. It shows nothing about the unit solve: on this straight
/// bar the tangent DOF is axial and the normal's source is in bending, so the
/// unit load's reaction at the source is exactly zero on both paths and in
/// both modes, and the unit solve's path cannot reach the derived force. (The
/// unit solve's source reaction and the derived force have the same bits on
/// both paths in all four combinations; its displacement bits match in the
/// dense comparisons and differ in the sparse ones only because the checked
/// solve below runs in DenseScrutiny.) The unit solve is held by source
/// scans instead, which are lexical and name their entry points:
/// `kd5_nonlinear_sources_name_no_formation_check_entry_point` (the
/// formation-checked entry and its plumbing) and
/// `k2b_force_scaled_entries_are_reached_by_neither_the_loop_nor_the_product`
/// (the force-scaled sibling), each over the present non-test modules of this
/// crate and of product_physics; and
/// `structural_adapter::skew_tests::the_loop_never_carries_a_basis` (the skew
/// sibling), a substring check of `lib.rs` and `confirmation.rs` only.
#[test]
fn kd5_nonlinear_loop_derived_friction_solves_reach_no_formation_check() {
    const TANGENT: usize = 6;
    let elements = probe_p_elements();
    let k = assemble_global_stiffness(3, &elements).unwrap();
    let assembly = AssemblyEvidence::new(3, &elements, &[], &[], &[]).unwrap();
    for g in [0.03, 0.09] {
        let input = kd5_friction_probe_input(g);
        for mode in [
            LinearSolveMode::DenseScrutiny,
            LinearSolveMode::SparseInteractive,
        ] {
            let ctx = format!("g={g} {mode:?}");
            let result = solve_active_set_frame_with_mode(&input, mode).unwrap();
            let mut checked_iterations = 0;
            for pair in result.iterations.windows(2) {
                let (previous, current) = (&pair[0], &pair[1]);
                let Some(applied) = current
                    .applied_sliding_friction_forces
                    .iter()
                    .find(|a| a.global_dof == TANGENT)
                else {
                    continue;
                };
                let boundary = BoundaryState {
                    dofs: current.active_restrained_dofs.clone(),
                    displacements: current.active_prescribed_displacements.clone(),
                };
                assert!(!boundary.dofs.contains(&TANGENT), "{ctx}: friction sliding");
                // The unit load alone, on the same restrained set with zero
                // prescribed values.
                let mut unit_force = vec![0.0; input.force.len()];
                unit_force[TANGENT] = 1.0;
                let unit_boundary = BoundaryState {
                    dofs: boundary.dofs.clone(),
                    displacements: vec![0.0; boundary.displacements.len()],
                };
                // RT-A3 P step 4: the coupling solves run in the loop's mode
                // (they were DenseScrutiny in both modes before P).
                let legacy = |force: &Vec<f64>, boundary: &BoundaryState| {
                    crate::open_pipe_stress_nonlinear_integration::solve_linearized_system_evidence(
                        Some(&assembly),
                        &k,
                        force,
                        boundary,
                        mode,
                    )
                    .unwrap()
                };
                let base = legacy(&input.force, &boundary);
                let unit = legacy(&unit_force, &unit_boundary);
                let expected = kd5_derived_force(previous, &base.reactions, &unit.reactions);
                // Precondition: the base solve through the formation-checked
                // typed entry, with the binary64 unit solve, gives a different
                // derived force.
                let free: Vec<usize> = (0..unit_force.len())
                    .filter(|d| !boundary.dofs.contains(d))
                    .collect();
                let checked = |force: &Vec<f64>, boundary: &BoundaryState| {
                    let prescribed: Vec<(usize, f64)> = boundary
                        .dofs
                        .iter()
                        .copied()
                        .zip(boundary.displacements.iter().copied())
                        .collect();
                    let solved = assembly
                        .solve_assembled_with_formation_check(
                            &k,
                            &ledger_force(force),
                            &free,
                            &prescribed,
                            LinearSolveMode::DenseScrutiny,
                            &[],
                            true,
                        )
                        .unwrap();
                    let reactions: Vec<f64> =
                        crate::open_pipe_stress_nonlinear_integration::multiply_matrix_vector(&k, &solved.displacements)
                            .unwrap()
                            .into_iter()
                            .zip(force)
                            .map(|(internal, applied)| internal - applied)
                            .collect();
                    (solved.displacements, reactions)
                };
                let (checked_base, checked_base_reactions) = checked(&input.force, &boundary);
                assert_ne!(
                    bits(&checked_base),
                    bits(&base.displacements),
                    "{ctx}: precondition, the base solve paths differ"
                );
                let through_check =
                    kd5_derived_force(previous, &checked_base_reactions, &unit.reactions);
                assert_ne!(
                    through_check.to_bits(),
                    expected.to_bits(),
                    "{ctx}: precondition, the derived force differs through the check"
                );
                // The loop: its derived force is the binary64 path's, bit for bit.
                assert_eq!(
                    applied.force.to_bits(),
                    expected.to_bits(),
                    "{ctx} iteration {}: derived friction force {} (binary64 path {}, formation-checked path {})",
                    current.iteration,
                    applied.force,
                    expected,
                    through_check
                );
                checked_iterations += 1;
            }
            // Not vacuous: the derived-friction solves ran in at least one
            // iteration after the first.
            assert!(
                checked_iterations >= 1 && result.iterations.len() >= 2,
                "{ctx}: {} iterations, {checked_iterations} with a derived friction force",
                result.iterations.len()
            );
        }
    }
}

// ------------------------- K2b: the force-scaled entries (pin extension)
// (T3 D1 revision 5a.2 §4.7; ROOT's K2b rulings 5 and 6, on K1's precedent.)
// Additive: no existing list, count or assertion above changes meaning.

/// K2b: the force-scaled siblings that define exact variants (blanked by
/// impl block in the option (c) adapter scan above).
const K2B_EXACT_SIBLINGS: [&str; 2] = [
    "fn solve_force_scaled(",
    "fn solve_force_scaled_with_formation_check(",
];

/// K2b: every force-scaled entry and option. None may be named by the
/// nonlinear loop's sources (the loop stays on the unscaled binary64 path,
/// option (c)) or by product_physics until F1b wires them.
///
/// The publication helpers `force_scaled_end_actions` and
/// `force_scaled_spring_action` are named explicitly (RV11D-N1, ROOT's
/// rulings on RV11's delta check), because a caller can reach them without
/// naming the `ForceScale` token: the scale can be written
/// `Default::default()` and its type inferred. That is this text pin's limit
/// (as RV8-N4 records for the other text pins). A new function taking a
/// `ForceScale` reached that way must be added here by name.
const FORCE_SCALED_ENTRY_POINTS: &[&str] = &[
    "solve_force_scaled",
    "new_force_scaled",
    "solve_with_force_scaling",
    "ForceScalingCase",
    "with_force_scale",
    "force_scaled_reactions",
    "force_scaled(",
    "ForceScale",
    "force_scaled_end_actions",
    "force_scaled_spring_action",
];

/// K2b (pin extension): `code` with the body of the force-scaled
/// formation-checked sibling blanked in each adapter impl, after checking that
/// it is defined exactly once in each impl and nowhere else.
fn k2b_blank_formation_siblings(code: &str) -> String {
    const SIBLING: &str = "fn solve_force_scaled_with_formation_check(";
    assert_eq!(
        code.matches(SIBLING).count(),
        2,
        "the force-scaled formation-checked sibling is defined once in each adapter impl, and nowhere else"
    );
    let mut code = code.to_string();
    for header in ADAPTER_IMPLS {
        assert_eq!(
            function_body(&code, header).matches(SIBLING).count(),
            1,
            "{header} defines the force-scaled formation-checked sibling once"
        );
        let range = body_in_impl(&code, header, SIBLING);
        code.replace_range(range, "{");
    }
    code
}

/// L1a's complete adapter blast radius, including both confirmation views.
#[test]
fn formation_sources_borrow_each_evaluated_force() {
    let code = strip_cfg_test(&lex(include_str!("structural_adapter.rs")));
    for header in ADAPTER_IMPLS {
        let adapter = function_body(&code, header);
        for (name, force) in [("fn solve_assembled_with_formation_check(", "f"),
            ("fn solve_force_scaled_with_formation_check(", "force")] {
            let body = function_body(adapter, name).split_whitespace().collect::<String>();
            assert!(body.contains(&format!("source.loads={force}.load_primitives().into();")), "{header} {name}");
            assert!(!body.contains("load_primitives().to_vec()"), "{header} {name}");
        }
    }
    let confirmation = function_body(&code, "fn confirm_with_formation_check(").split_whitespace().collect::<String>();
    assert_eq!(confirmation.matches("source.loads=force.load_primitives().into();").count(), 2,
        "the evaluated displacement and restrained-row recovery each borrow their evaluated force");
}

/// L1c's source warrant: Rust's local-drop semantics apply to the real owned
/// force and its Vec/String children. This is a source control, not runtime Drop instrumentation.
#[test]
fn force_scaled_owner_is_call_local_and_unscaled_borrows() {
    let code = strip_cfg_test(&lex(include_str!("structural_adapter.rs")));
    let selected = "letowned;letforce=ifself.force_scale.is_unscaled(){f}else{owned=f.force_scaled(self.force_scale).map_err(ForceScaledError::refused)?;&owned};";
    for header in ADAPTER_IMPLS {
        let adapter = function_body(&code, header);
        for name in ["fn solve_force_scaled(", "fn solve_force_scaled_with_formation_check("] {
            let body = function_body(adapter, name).split_whitespace().collect::<String>();
            assert_eq!(body.matches(selected).count(), 1, "{header} {name}: b=0 borrows; only b!=0 initializes the local owner");
            assert!(body.ends_with("force_scaled_outcome(solved,self.force_scale,f)"), "{header} {name}: the owner does not escape the return tail");
            for escape in ["forget(", "ManuallyDrop", "Box::leak", "thread::", ".await"] {
                assert!(!body.contains(escape), "{header} {name}: {escape}");
            }
        }
    }
    let caller = function_body(&code, "fn solve_with_force_scaling(").split_whitespace().collect::<String>();
    assert!(caller.find("evaluate_force_scaled(case,ForceScale::UNSCALED)").unwrap()
        < caller.find("evaluate_force_scaled(case,force_scale)").unwrap());
    assert_eq!(caller.matches("evaluate_force_scaled(").count(), 2);
    let returned = function_body(&code, "pub struct ForceScalingOutcome").split_whitespace().collect::<String>();
    assert_eq!(returned, "{pubsolution:ForceScaledSolution,pubstiffness:SparseStiffness,");
}

/// L2's source warrant: one synchronous single-load constructor returns before
/// the per-term attachment loop, and each attachment returns before the next.
#[test]
fn uniform_constructor_and_attach_staging_is_sequential() {
    let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: &str| strip_cfg_test(&lex(&std::fs::read_to_string(core.join(path)).unwrap()));
    let product = read("case-solving/src/lib.rs");
    let caller = function_body(&product, "fn add_uniform_element_loads(").split_whitespace().collect::<String>();
    assert_eq!(caller.matches("forloadinloads{").count(), 1);
    let construct = "letequivalent=straight_global_uniform_load(load).and_then(|global|pipe.equivalent_global_nodal_loads_with_spans_formed(&[global]));";
    let attach = "for((slot,global),formation)inelement_dof_map(pipe.node_i.index,pipe.node_j.index).iter().enumerate().zip(formations)";
    assert!(caller.find(construct).unwrap() < caller.find(attach).unwrap());
    assert_eq!(caller.matches("equivalent_global_nodal_loads_with_spans_formed(").count(), 1);
    for concurrent in ["thread::", "spawn(", ".await", "par_iter("] { assert!(!caller.contains(concurrent)); }
    let straight = read("solver-kernel/src/straight_pipe/lib.rs");
    let constructor = function_body(&straight, "fn equivalent_global_nodal_loads_with_spans_formed(").split_whitespace().collect::<String>();
    assert!(constructor.contains("letformations=matchexact_scaled_intended(&orientation,length,uniform_loads){"));
    assert!(constructor.contains("None=>monomial_bounds(&orientation,length,uniform_loads)"));
    assert!(constructor.ends_with("Ok((values,formations))"));
    let staging = function_body(&straight, "fn exact_scaled_intended(").split_whitespace().collect::<String>();
    assert!(staging.contains("letmutslot_accumulators:Vec<ExactAccumulator>="));
    assert!(staging.ends_with("Some(rows)"));
    let certified = read("case-solving/src/certified_loads.rs");
    let last = function_body(&certified, "fn attach_last(").split_whitespace().collect::<String>();
    assert!(last.contains("attach(ledger,ledger.term_count()-1,vec![source]);"));
    let attach = function_body(&certified, "fn attach(").split_whitespace().collect::<String>();
    assert!(attach.find("letexpected=").unwrap() < attach.find("letmutsupplied:").unwrap());
    assert!(attach.ends_with("forprimitiveinsupplied{ledger.attach_load_primitive(primitive);}"));
}

/// R2 (DEL-04-01 kd5-nonlinear-active-set.md, HELP_HUMAN 2026-10-12): the
/// nonlinear route's single formation-check entry.
const CONFIRMATION_ENTRY: &str = "confirm_with_formation_check";

/// R-6/R-7 S-K1 A-1 (DEL-04-03 Work `skew-restraints.md` §11.1): the PF linear skew
/// entry, the formation-checked exact variant on the transformed system. It is
/// defined once, in `impl SparseAssemblyEvidence` only; the loop never reaches it
/// (`structural_adapter::skew_tests::the_loop_never_carries_a_basis`). R2's
/// confirmation-entry rule is not widened: it is no confirmation entry.
const SKEW_ENTRY: &str = "fn solve_skew_with_formation_check(";

/// FK's confirmation plumbing, which only the adapter's confirmation entry
/// reaches (implementation review I1); RT-A3 P step 5 adds the pattern's.
const CONFIRMATION_PLUMBING: [&str; 4] = [
    "finish_confirmation",
    "ConfirmationAttempt",
    "finish_sparse_confirmation",
    "SparseConfirmationAttempt",
];

/// R2's re-scope of `kd5_nonlinear_sources_name_no_formation_check_entry_point`:
/// no formation-check entry inside the nonlinear iteration, and exactly one
/// source-qualified confirmation entry after convergence.
/// - The adapter defines `confirm_with_formation_check` once in each adapter
///   impl (`impl AssemblyEvidence`, and since RT-A3 P step 5 its pattern
///   sibling in `impl SparseAssemblyEvidence`), and never calls it.
/// - `confirmation.rs` calls it exactly twice, both in
///   `fn confirm_with_applied(` (one per representation, in exclusive match
///   arms, so one attempt runs), which is called once, from
///   `fn confirm_converged_state(`.
/// - No other non-test module of this crate (the loop's `lib.rs` included)
///   names the entry, `confirm_with_applied` or `confirm_converged_state`.
/// - No non-adapter module of this crate, and no product module, names FK's
///   confirmation plumbing (`CONFIRMATION_PLUMBING`).
/// - product_physics names neither the adapter entry nor
///   `confirm_with_applied`, and calls `confirm_converged_state` exactly once,
///   inside `fn append_nonlinear_support_loop_results(`, after the loop's call.
/// - RT-A5 `minuend_final` (R2 amended, option A, approved by RT-A3): this
///   crate's `lib.rs` names `confirm_converged_state` exactly once, as the
///   held-status wrapper's own attempt strictly after its tail
///   (`complete_iteration`) has finished the one held iterate, and never for a
///   gap state; nowhere else, and never in the loop or its tail.
fn r2_confirmation_entry_violations(
    modules: &[(String, String)],
    product: &[(String, String)],
) -> Vec<String> {
    let mut out = Vec::new();
    let count = |code: &str, token: &str| token_indices(code, token).len();
    for (name, code) in modules {
        if name != "structural_adapter.rs" {
            for token in CONFIRMATION_PLUMBING {
                if count(code, token) != 0 {
                    out.push(format!("{name} names {token}: confirmation plumbing outside the adapter's entry"));
                }
            }
        }
        match name.as_str() {
            "structural_adapter.rs" => {
                if count(code, CONFIRMATION_ENTRY) != 2
                    || code.matches("fn confirm_with_formation_check(").count() != 2
                    || ADAPTER_IMPLS.iter().any(|header| {
                        function_body(code, header)
                            .matches("fn confirm_with_formation_check(")
                            .count()
                            != 1
                    })
                {
                    out.push(format!("{name}: the confirmation entry is defined once in each adapter impl, and never called"));
                }
            }
            "confirmation.rs" => {
                let body = function_body(code, "fn confirm_with_applied(");
                if count(code, CONFIRMATION_ENTRY) != 2
                    || body.matches(".confirm_with_formation_check(").count() != 2
                {
                    out.push(format!("{name}: one confirmation entry per representation, in confirm_with_applied"));
                }
                let outer = function_body(code, "fn confirm_converged_state(");
                if count(code, "confirm_with_applied") != 2
                    || outer.matches("confirm_with_applied(").count() != 1
                {
                    out.push(format!("{name}: confirm_with_applied is reached only from confirm_converged_state"));
                }
                if count(code, "confirm_converged_state") != 1 {
                    out.push(format!("{name}: confirm_converged_state is defined once and not called here"));
                }
            }
            _ => {
                for token in [CONFIRMATION_ENTRY, "confirm_with_applied"] {
                    if count(code, token) != 0 {
                        out.push(format!("{name} names {token}: a formation-check entry inside the nonlinear iteration"));
                    }
                }
                // RT-A5 `minuend_final` (DEL-05-02 Work `operating-case.md` §7.3; R2 amended,
                // option A, approved by RT-A3): the held-status wrapper's one confirmation
                // attempt, strictly after the loop's own tail has finished its one held
                // iterate. lib.rs names the entry exactly once, inside that wrapper; nothing
                // else in the crate names it: never the loop, never `complete_iteration`.
                let named = count(code, "confirm_converged_state");
                let wrapper = name == "lib.rs" && code.contains("fn solve_held_status_iteration(");
                let held_rule_holds = wrapper && named == 1 && {
                    let body = function_body(code, "fn solve_held_status_iteration(");
                    let tail = body.find("complete_iteration(");
                    let entry = body.find("confirm_converged_state(");
                    body.matches("confirm_converged_state(").count() == 1
                        && matches!((tail, entry), (Some(a), Some(b)) if a < b)
                };
                if (wrapper || named != 0) && !held_rule_holds {
                    out.push(format!(
                        "{name} names confirm_converged_state: only the held-status wrapper's one attempt, after its tail, is admitted"
                    ));
                }
            }
        }
    }
    let mut calls = 0;
    for (name, code) in product {
        // I1: the product reaches the confirmation only through
        // `confirm_converged_state`, never the adapter entry or its plumbing.
        for token in [CONFIRMATION_ENTRY, "confirm_with_applied"].into_iter().chain(CONFIRMATION_PLUMBING) {
            if count(code, token) != 0 {
                out.push(format!("product_physics {name} names {token}: a confirmation entry outside confirm_converged_state"));
            }
        }
        let here = code.matches("confirm_converged_state(").count();
        if here == 0 {
            continue;
        }
        calls += here;
        let body = function_body(code, "fn append_nonlinear_support_loop_results(");
        let guard = "if solve.converged {";
        let guarded = body.split_once(guard).is_some_and(|(before, _)| {
            before.contains("solve_active_set_frame_with_mode_and_springs_assembled(")
                && before.contains("solve_dense_moving_contact_assembled(")
                && function_body(body, guard).contains("confirm_converged_state(")
        });
        if name != "lib.rs" || !guarded {
            out.push(format!("{name}: confirmation must be inside the converged branch after either active-set solve"));
        }
    }
    if calls != 1 {
        out.push(format!("product_physics calls confirm_converged_state {calls} times"));
    }
    out
}

/// R2's kept mutant: a second confirmation entry, or an entry inside the
/// loop, fails the re-scoped pin; so does a product call of the adapter entry
/// or a name of FK's confirmation plumbing outside the adapter (I1).
#[test]
fn r2_confirmation_entry_pin_kills_a_second_or_in_loop_entry() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let modules = non_test_modules(&manifest.join("src/nonlinear_integration"));
    let product = non_test_modules(&manifest.join("../case-solving/src"));
    assert!(r2_confirmation_entry_violations(&modules, &product).is_empty());
    let mutate = |file: &str, from: &str, to: &str| {
        let mut out = modules.clone();
        let (_, code) = out.iter_mut().find(|(n, _)| n == file).unwrap();
        assert!(code.contains(from), "{file}: {from}");
        *code = code.replacen(from, to, 1);
        out
    };
    // A second entry in the confirmation module.
    let second = mutate(
        "confirmation.rs",
        "let evidence = AssemblyEvidence::new(",
        "let _ = evidence.confirm_with_formation_check(); let evidence = AssemblyEvidence::new(",
    );
    assert!(!r2_confirmation_entry_violations(&second, &product).is_empty());
    // An entry inside the loop's iteration.
    let in_loop = mutate(
        "lib.rs",
        "let trial_states = build_trial_states(",
        "let _ = confirmation::confirm_converged_state(); let trial_states = build_trial_states(",
    );
    assert!(!r2_confirmation_entry_violations(&in_loop, &product).is_empty());
    // RT-A5 (R2 amended, option A): the held wrapper's attempt is admitted exactly once and
    // only after its tail; a second attempt, one before the tail, the one attempt moved before
    // the tail, or one in the tail is killed.
    if modules.iter().any(|(n, code)| n == "lib.rs" && code.contains("fn solve_held_status_iteration(")) {
        let twice = mutate(
            "lib.rs",
            "    let passed = result\n",
            "    let _ = confirmation::confirm_converged_state();\n    let passed = result\n",
        );
        assert!(!r2_confirmation_entry_violations(&twice, &product).is_empty());
        let before_tail = mutate(
            "lib.rs",
            "    let context = IterationContext {\n        input: &held_input,",
            "    let _ = confirmation::confirm_converged_state();\n    let context = IterationContext {\n        input: &held_input,",
        );
        assert!(!r2_confirmation_entry_violations(&before_tail, &product).is_empty());
        // The one attempt moved before the tail (the count alone stays 1).
        let mut moved = before_tail.clone();
        let (_, code) = moved.iter_mut().find(|(n, _)| n == "lib.rs").unwrap();
        let real = "Some(confirm) if passed && !gap => confirmation::confirm_converged_state(";
        assert!(code.contains(real));
        *code = code.replacen(real, "Some(confirm) if passed && !gap => confirmation::confirm_elsewhere(", 1);
        assert_eq!(token_indices(code, "confirm_converged_state").len(), 1);
        assert!(!r2_confirmation_entry_violations(&moved, &product).is_empty());
        let in_tail = mutate(
            "lib.rs",
            "    let blocked = active_set.is_blocked();\n",
            "    let _ = confirmation::confirm_converged_state();\n    let blocked = active_set.is_blocked();\n",
        );
        assert!(!r2_confirmation_entry_violations(&in_tail, &product).is_empty());
    }
    // A direct adapter call from the loop.
    let direct = mutate(
        "lib.rs",
        "let trial_states = build_trial_states(",
        "let _ = assembly.confirm_with_formation_check(); let trial_states = build_trial_states(",
    );
    assert!(!r2_confirmation_entry_violations(&direct, &product).is_empty());
    // A product call before the loop has converged.
    for anchor in [
        "solve_active_set_frame_with_mode_and_springs_assembled(",
        "solve_dense_moving_contact_assembled(",
        "if solve.converged {",
    ] {
        let mut early = product.clone();
        let (_, code) = early.iter_mut().find(|(n, _)| n == "lib.rs").unwrap();
        let body = function_body(code, "fn append_nonlinear_support_loop_results(");
        let at = body.as_ptr() as usize - code.as_ptr() as usize + body.find(anchor).unwrap();
        assert_eq!(code.matches("confirm_converged_state(").count(), 1);
        *code = code.replacen("confirm_converged_state(", "other_call(", 1);
        code.insert_str(at, "confirm_converged_state(); ");
        assert_eq!(code.matches("confirm_converged_state(").count(), 1);
        assert!(!r2_confirmation_entry_violations(&modules, &early).is_empty(), "{anchor}");
    }
    // Why: A call in the opposite branch or past the closing brace still follows the convergence test in the file.
    for misplaced_branch in ["} else {", "} {"] {
        let mut misplaced = product.clone();
        let (_, code) = misplaced.iter_mut().find(|(n, _)| n == "lib.rs").unwrap();
        let body = function_body(code, "fn append_nonlinear_support_loop_results(");
        let guard = function_body(body, "if solve.converged {");
        let at = guard.as_ptr() as usize - code.as_ptr() as usize + 1;
        code.insert_str(at, misplaced_branch);
        assert_eq!(code.matches("confirm_converged_state(").count(), 1);
        assert!(!r2_confirmation_entry_violations(&modules, &misplaced).is_empty(), "{misplaced_branch}");
    }
    // I1: the product calls the adapter entry directly, or names FK's
    // confirmation plumbing, beside its one `confirm_converged_state` call.
    for inserted in [
        "let _ = evidence.confirm_with_formation_check(); ",
        "let _ = structural::finish_confirmation(&factor); ",
        "let _: Option<ConfirmationAttempt> = None; ",
    ] {
        let mut direct = product.clone();
        let (_, code) = direct.iter_mut().find(|(n, _)| n == "lib.rs").unwrap();
        let anchor = "let certified_force = confirmed.map_or(&force, |state| &state.force);";
        assert!(code.contains(anchor));
        *code = code.replacen(anchor, &format!("{inserted}{anchor}"), 1);
        assert!(!r2_confirmation_entry_violations(&modules, &direct).is_empty(), "{inserted}");
    }
    // I1: a non-adapter module of this crate names FK's confirmation plumbing.
    let plumbing = mutate(
        "confirmation.rs",
        "let evidence = AssemblyEvidence::new(",
        "let _ = finish_confirmation(); let evidence = AssemblyEvidence::new(",
    );
    assert!(!r2_confirmation_entry_violations(&plumbing, &product).is_empty());
    // RT-A3 P step 5: the pattern's plumbing likewise.
    let plumbing = mutate(
        "confirmation.rs",
        "let evidence = AssemblyEvidence::new(",
        "let _ = finish_sparse_confirmation(); let evidence = AssemblyEvidence::new(",
    );
    assert!(!r2_confirmation_entry_violations(&plumbing, &product).is_empty());
}

/// K2b: the force-scaled entries are defined in the structural adapter only
/// (each sibling and constructor once in each adapter impl, the orchestrator
/// once), and no other non-test module of this crate (the nonlinear loop
/// included) names any of them. Backed by the behavioural pin
/// `k2b_nonlinear_loop_reaches_no_force_scaled_entry`.
///
/// F1b (ROOT's rulings on I13's plan, OQ3 and the K2b pin): product_physics
/// names them at exactly the declared sites `F1B_PRODUCT_SITES`, counted by
/// module, enclosing top-level item and token, and never names the entries in
/// `F1B_PRODUCT_NEVER`. The name is kept for K2b's records; the loop half is
/// unchanged.
#[test]
fn k2b_force_scaled_entries_are_reached_by_neither_the_loop_nor_the_product() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let modules = non_test_modules(&manifest.join("src/nonlinear_integration"));
    for known in ["lib.rs", "product_equilibrium.rs", "structural_adapter.rs"] {
        assert!(
            modules.iter().any(|(n, _)| n == known),
            "{known} not reached"
        );
    }
    for (name, code) in &modules {
        if name == "structural_adapter.rs" {
            for definition in [
                "fn solve_force_scaled(",
                "fn solve_force_scaled_with_formation_check(",
                "fn new_force_scaled(",
            ] {
                assert_eq!(code.matches(definition).count(), 2, "{definition}");
                for header in ADAPTER_IMPLS {
                    assert_eq!(
                        function_body(code, header).matches(definition).count(),
                        1,
                        "{header} defines {definition} once"
                    );
                }
            }
            assert_eq!(code.matches("fn solve_with_force_scaling(").count(), 1);
            continue;
        }
        for token in FORCE_SCALED_ENTRY_POINTS {
            assert_eq!(
                token_indices(code, token).len(),
                0,
                "{name} names the force-scaled entry {token}"
            );
        }
    }
    let product = non_test_modules(&manifest.join("../case-solving/src"));
    assert!(product.iter().any(|(n, _)| n == "lib.rs"));
    let mut found: Vec<(String, String, &str, usize)> = Vec::new();
    for (name, code) in &product {
        for token in F1B_PRODUCT_NEVER {
            assert_eq!(
                token_indices(code, token).len(),
                0,
                "product_physics {name} names the force-scaled entry {token}"
            );
        }
        for token in FORCE_SCALED_ENTRY_POINTS {
            let mut by_item = std::collections::BTreeMap::<String, usize>::new();
            for at in token_indices(code, token) {
                *by_item.entry(top_level_item(code, at)).or_default() += 1;
            }
            for (item, count) in by_item {
                found.push((name.clone(), item, token, count));
            }
        }
    }
    let declared: Vec<(String, String, &str, usize)> = F1B_PRODUCT_SITES
        .iter()
        .map(|&(module, item, token, count)| (module.to_string(), item.to_string(), token, count))
        .collect();
    assert_eq!(
        found, declared,
        "product_physics names the force-scaled entries at exactly the declared F1b sites"
    );
}

/// F1b: force-scaled entries product_physics never names: the product reaches
/// the scaled solve through the orchestrator `solve_with_force_scaling` only.
const F1B_PRODUCT_NEVER: [&str; 4] = [
    "force_scaled(",
    "new_force_scaled",
    "solve_force_scaled",
    "with_force_scale",
];

/// F1b: every product_physics site naming a `FORCE_SCALED_ENTRY_POINTS`
/// token, as (module, enclosing top-level item, token, count), in the order
/// the scan reports them (module, then token as listed, then item). A token
/// matches on its leading identifier boundary only, so `ForceScale` also
/// counts `ForceScaleReason`, `ForceScaledError` and the product's own
/// `ForceScaledPublication`.
const F1B_PRODUCT_SITES: &[(&str, &str, &str, usize)] = &[
    (
        "lib.rs",
        "fn force_scaling_attempt",
        "solve_with_force_scaling",
        1,
    ),
    (
        "lib.rs",
        "use open_pipe_stress_nonlinear_integration",
        "solve_with_force_scaling",
        1,
    ),
    ("lib.rs", "fn force_scaling_attempt", "ForceScalingCase", 1),
    (
        "lib.rs",
        "use open_pipe_stress_nonlinear_integration",
        "ForceScalingCase",
        1,
    ),
    (
        "lib.rs",
        "fn force_scaled_publication",
        "force_scaled_reactions",
        1,
    ),
    ("lib.rs", "enum ForceScalingFailure", "ForceScale", 1),
    ("lib.rs", "fn append_force_scaling_refusal", "ForceScale", 4),
    ("lib.rs", "fn append_integrity_report", "ForceScale", 1),
    ("lib.rs", "fn force_scaled_publication", "ForceScale", 8),
    ("lib.rs", "fn force_scaling_attempt", "ForceScale", 3),
    ("lib.rs", "fn range_scaling_evidence_line", "ForceScale", 1),
    ("lib.rs", "fn solve_prepared_load_case", "ForceScale", 1),
    ("lib.rs", "impl ForceScaledPublication", "ForceScale", 1),
    ("lib.rs", "struct ForceScaledPublication", "ForceScale", 1),
    (
        "lib.rs",
        "use open_pipe_stress_frame_kernel",
        "ForceScale",
        3,
    ),
    (
        "lib.rs",
        "fn force_scaled_publication",
        "force_scaled_end_actions",
        1,
    ),
    (
        "lib.rs",
        "fn force_scaled_publication",
        "force_scaled_spring_action",
        1,
    ),
    (
        "lib.rs",
        "use open_pipe_stress_frame_kernel",
        "force_scaled_spring_action",
        1,
    ),
    // S-K1 §2.2 item 10 (DEL-04-03 skew-restraints.md): the skew refusal names
    // `SkewCode::ForceScaledUnsupported` only; it reaches no force-scaled entry.
    ("skew.rs", "fn force_scaled_refusal", "ForceScale", 1),
    ("source_recovery.rs", "fn solve_ordinary", "ForceScale", 1),
    (
        "source_recovery.rs",
        "use open_pipe_stress_frame_kernel",
        "ForceScale",
        1,
    ),
    // S-K1 M-1: the §2.2 code strings' one source (`SkewCode::ForceScaledUnsupported`).
    ("document_members.rs", "fn skew_code", "ForceScale", 1),
];

/// F1b: `top_level_item` names the enclosing item across the shapes the
/// product uses (a `use` tree, a bracketed `;` inside a const, a struct field,
/// an impl, a `const fn` and nested blocks).
#[test]
fn f1b_top_level_item_names_the_enclosing_item() {
    let code = lex(concat!(
        "use a::{b, ForceScale};\n",
        "const X: [u8; 2] = [0; 2];\n",
        "struct S { f: ForceScale }\n",
        "impl<T> Tr for S { fn g() { ForceScale::UNSCALED; } }\n",
        "pub(crate) const fn h() -> u8 { let _ = ForceScale; 0 }\n",
        "fn k(x: (u8, u8)) { if true { ForceScale; } }\n",
    ));
    let names: Vec<String> = token_indices(&code, "ForceScale")
        .into_iter()
        .map(|at| top_level_item(&code, at))
        .collect();
    assert_eq!(
        names,
        ["use a", "struct S", "impl<T> Tr for S", "fn h", "fn k"]
    );
}

/// F1b: the top-level item of lexed, test-stripped `code` enclosing byte `at`,
/// named by its keyword and first identifier (`fn solve_load_case`,
/// `struct ForceScaledPublication`, `use open_pipe_stress_frame_kernel`); an
/// `impl` is named by its header. Brackets of every kind nest, so a `;` or
/// `}` ends an item only at depth zero.
fn top_level_item(code: &str, at: usize) -> String {
    let mut depth = 0usize;
    let mut start = 0usize;
    for (k, ch) in code[..at].char_indices() {
        match ch {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth -= 1;
                if depth == 0 && ch == '}' {
                    start = k + 1;
                }
            }
            ';' if depth == 0 => start = k + 1,
            _ => {}
        }
    }
    let item = &code[start..];
    let words: Vec<&str> = item
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    const KEYWORDS: [&str; 10] = [
        "fn", "struct", "enum", "const", "static", "type", "trait", "mod", "use", "impl",
    ];
    let k = words
        .iter()
        .position(|w| KEYWORDS.contains(w))
        .expect("a top-level item keyword");
    match words[k] {
        "impl" => {
            let header = &item[item.find("impl").unwrap()..];
            let header = &header[..header.find('{').unwrap_or(header.len())];
            header.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        "const" if words.get(k + 1) == Some(&"fn") => format!("fn {}", words[k + 2]),
        keyword => format!("{keyword} {}", words[k + 1]),
    }
}


#[test]
fn kd5_member_bound_exists_only_on_the_selected_linear_adapter() {
    let frame=probe_p_elements()[0];
    let k=assemble_global_stiffness(2,&[frame]).unwrap();
    let assembly=AssemblyEvidence::new(2,&[frame],&[],&[],&[]).unwrap();
    let mut f=vec![0.0;12];f[7]=100.0;let force=ledger_force(&f);
    let free=(6..12).collect::<Vec<_>>();let prescribed=(0..6).map(|dof|(dof,0.0)).collect::<Vec<_>>();
    for mode in [LinearSolveMode::DenseScrutiny,LinearSolveMode::SparseInteractive] {
        let selected=assembly.solve_assembled_with_formation_check(&k,&force,&free,&prescribed,mode,&[],true).unwrap();
        assert_eq!(selected.report.quality,SolveQuality::Passed,"{:?}",selected.formation_check);
        assert!(selected.member_bound.is_some());
        let unselected=assembly.solve_assembled_with_formation_check(&k,&force,&free,&prescribed,mode,&[],false).unwrap();
        assert!(unselected.member_bound.is_none());
        assert!(unselected.formation_check.is_none());
        assert_eq!(unselected,assembly.solve_assembled(&k,&force,&free,&prescribed,mode).unwrap());
    }
}

use crate::{open_pipe_stress_frame_kernel, open_pipe_stress_nonlinear_supports};
