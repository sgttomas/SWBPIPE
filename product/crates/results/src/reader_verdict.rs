//! b7-plan R2: the base-route readers' verdicts for callers outside Rust (the
//! desktop's wasm engine, the headless runner's `read` command). Rust is the only
//! product reader; the desktop presents these verdicts and keeps only its capture
//! and session state (the registered invocation, G4).
//!
//! What this module adds to the readers it calls, by the R2 rulings (T3 under the
//! owner's decision, 2026-10-11):
//! - G1: the desktop's standing findings, their codes and order as the TypeScript
//!   standing produced them, beside `numerical_use_standing_with_context`'s token
//!   (`standing`).
//! - G2: the model-bound physics checks (`MODEL_CASE_COVERAGE`,
//!   `MODEL_MEMBER_COVERAGE`, `SUPPORT_BINDING`; T4-U8: `SHEAR_MODEL_CONTRACT`
//!   and `ARC_BEAM_THEORY` against the model's contract), run after the
//!   unchanged reader when a model is given (`physics_model_checks`).
//! - G5: one header dispatch, the superset of both languages' (`route`): the
//!   TypeScript header's receipt-shape, evidence-presence and namespace checks
//!   around `for_source_metadata`, whose retained transport reading stays.
//! - pressure-2 (DEL-04-07 `pressure-contract.md`, "Reading pressure-2"): its
//!   own route, `pressure`, read by `validate_pressure_evidence` (the only
//!   product reader of `3.0.0/exact_pressure_v3`), with G2's model checks and
//!   the ordinary standing, so the desktop, Python product paths and the
//!   VP-STATIC `exact_pressure_1` gate take one verdict and one standing.
//!
//! No existing reader, table or published byte changes. Every function here is
//! reachable only from these callers.
//!
//! Outcomes follow `retained_precision::outcome_json`: `{"ok":true,…}` or
//! `{"ok":false,"error":{"code","detail"}}`, `detail` the reader's whole text when
//! it carries more than the code, else null.
use crate::semantic_contract as sc;
use serde_json::{json, Value};

/// The desktop's route names (its `SourceContract`), one per readable identity.
pub const ROUTES: [&str; 5] = [
    "pressure_source",
    "preview_physics",
    "pressure",
    "retained_preview_physics",
    "retained_physics",
];
/// A source the header dispatch refuses reads as unsupported.
pub const UNSUPPORTED: &str = "unsupported";
pub const SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED: &str = "SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED";
pub const SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED: &str =
    "SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED";
pub const LOAD_REFERENCE_SOURCE_NOT_NUMERICALLY_ELIGIBLE: &str =
    "LOAD_REFERENCE_SOURCE_NOT_NUMERICALLY_ELIGIBLE_IN_T1";
pub const RETAINED_PRECISION_NOT_NUMERICALLY_ELIGIBLE: &str =
    "RETAINED_PRECISION_NOT_NUMERICALLY_ELIGIBLE";
/// pressure-2 has no transport (metadata-only) reader: a transported
/// pressure-2 statement is refused by this name, never admitted unchecked.
pub const PRESSURE_TRANSPORT_UNSUPPORTED: &str = "SOURCE_PRESSURE_TRANSPORT_UNSUPPORTED";

/// Each route's pinned table bindings `{id, sha256}` (the table file's sha256;
/// `binding_hashes_are_the_table_files` checks them). A route's first binding is its
/// default; the preview-physics route admits two identities (pf-timoshenko.md §4), and a
/// source's binding is keyed by its `semantic_contract_id` (`binding_of`).
const BINDINGS: [(&str, &str, &str); 6] = [
    ("pressure_source", sc::PRESSURE_SOURCE_ID, sc::PRESSURE_SOURCE_TABLE_SHA256),
    ("preview_physics", sc::PREVIEW_PHYSICS_ID, sc::PREVIEW_PHYSICS_SHA256),
    ("preview_physics", sc::PREVIEW_PHYSICS_TIMOSHENKO_ID, sc::PREVIEW_PHYSICS_TIMOSHENKO_SHA256),
    ("pressure", sc::PRESSURE_ID, sc::PRESSURE_TABLE_SHA256),
    ("retained_preview_physics", sc::PREVIEW_PHYSICS_RETAINED_ID, sc::PREVIEW_PHYSICS_RETAINED_SHA256),
    ("retained_physics", sc::PHYSICS_RETAINED_ID, sc::PHYSICS_RETAINED_SHA256),
];

/// A reader's error text as `{code, detail}`: the code is the leading
/// upper-case token; `detail` is the whole text when it carries more.
pub fn error_json(text: &str) -> Value {
    let end = text
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_uppercase() || (*i > 0 && (c.is_ascii_digit() || *c == '_'))))
        .map_or(text.len(), |(i, _)| i);
    let code = &text[..end];
    json!({"code": code, "detail": if code == text { Value::Null } else { Value::from(text) }})
}
pub(crate) fn verdict_refusal(text: &str) -> Value {
    json!({"ok": false, "error": error_json(text)})
}
pub(crate) fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null())
}

/// G5: the header dispatch, the superset of both languages' header checks: the
/// route, and the table `for_source_metadata` selects. In order: the downgrade
/// guard (a receipt member or a W1 row token off the successor), a carrier
/// namespace, `for_source_metadata` (with its retained transport reading), then
/// the TypeScript header's checks: each source route's receipt shape, the evidence
/// object the load-reference and pressure routes require, and no identity
/// outside these routes.
pub fn route(source: &Value) -> Result<(&'static str, &'static Value), String> {
    sc::forbid_retained_member(source)?;
    sc::forbid_retained_rows(source)?;
    if source.get("carrier_evidence").is_some() {
        return Err(SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED.into());
    }
    let (table, _) = sc::for_source_metadata(source)?;
    let evidence_object = source.get("contract_evidence").is_some_and(Value::is_object);
    let receipt = &source["source_block_recovery"];
    let route = match source["producer"]["semantic_contract_id"].as_str() {
        Some(sc::PRESSURE_SOURCE_ID) => {
            // As the retired load-reference-source-1 route did: the composite
            // needs its evidence object before its receipt is read.
            if !evidence_object {
                return Err(SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED.into());
            }
            crate::physics_source::SourceContract::PressureV3.check_received(source)?;
            crate::physics_source::validate_receipt_shape_in(receipt, crate::physics_source::SourceContract::PressureV3)?;
            "pressure_source"
        }
        Some(sc::PREVIEW_PHYSICS_ID | sc::PREVIEW_PHYSICS_TIMOSHENKO_ID) => "preview_physics",
        Some(sc::PRESSURE_ID) => {
            if !evidence_object {
                return Err(SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED.into());
            }
            "pressure"
        }
        Some(sc::PREVIEW_PHYSICS_RETAINED_ID) => "retained_preview_physics",
        Some(sc::PHYSICS_RETAINED_ID) => "retained_physics",
        _ => return Err(SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED.into()),
    };
    Ok((route, table))
}
/// A route's default table binding `{id, sha256}`; null for unsupported.
pub fn binding(route: &str) -> Value {
    BINDINGS
        .iter()
        .find(|b| b.0 == route)
        .map_or(Value::Null, |b| json!({"id": b.1, "sha256": b.2}))
}
/// A routed source's table binding, keyed by its `semantic_contract_id` within its route's
/// admitted set (pf-timoshenko.md §4); null for unsupported or an identity outside the set.
/// RT-A4 §10.4: inside a recorded-run read under a variant of this identity, the
/// variant's binding (the record's); everywhere else the current table's.
pub fn binding_of(route: &str, source: &Value) -> Value {
    let id = source["producer"]["semantic_contract_id"].as_str().unwrap_or_default();
    BINDINGS
        .iter()
        .find(|b| b.0 == route && b.1 == id)
        .map_or(Value::Null, |b| {
            json!({"id": b.1, "sha256": crate::recorded_tables::selected_binding(b.1).unwrap_or(b.2)})
        })
}
/// The current table digest of an identity some route admits.
pub fn current_binding(id: &str) -> Option<&'static str> {
    BINDINGS.iter().find(|b| b.1 == id).map(|b| b.2)
}

/// RT-A4 §10.4 (DEL-05-02 `absolute-sum-srss-combinations.md`, "Recorded results from
/// before RT-A4"): the recorded-run read entries. Each is its current entry run inside
/// `recorded_tables::read_recorded` under the record's binding `{id, sha256}`: the current
/// binding reads as the current entry does; a registry variant of the statement's identity
/// is read under its own tables; any other binding is refused by name and nothing is read.
/// Only the recorded-run read, compare and re-save paths call these; no current admission
/// path does, so a statement carrying a variant's limitations stays refused there.
fn recorded(binding: &Value, source: &Value, read: impl FnOnce() -> Value, refusal: impl FnOnce(&str) -> Value) -> Value {
    let id = source["producer"]["semantic_contract_id"].as_str().unwrap_or_default();
    let current = current_binding(id).map(|sha| (id, sha));
    crate::recorded_tables::read_recorded(binding, source, current, read).unwrap_or_else(|code| refusal(&code))
}
/// [`dispatch`] of a recorded statement under its recorded binding. A refused binding is
/// refused as a header refusal is: unsupported, with its code as the standing's finding.
pub fn dispatch_recorded(source: &Value, binding: &Value, model: Option<&Value>, invocation: Option<&Value>) -> Value {
    recorded(binding, source, || dispatch(source, model, invocation), |code| {
        json!({"ok": false, "route": UNSUPPORTED, "binding": Value::Null, "error": error_json(code),
            "standing": {"route": UNSUPPORTED, "token": "unsupported", "status": "needs_recompute", "eligible": false, "findings": [code],
                "integrity_bound": integrity_bound()}})
    })
}
/// [`validate`] of a recorded statement under its recorded binding.
pub fn validate_recorded(reader: &str, source: &Value, binding: &Value, model: Option<&Value>, invocation: Option<&Value>) -> Value {
    recorded(binding, source, || validate(reader, source, model, invocation), verdict_refusal)
}
/// [`transport`] of a recorded statement under its recorded binding.
pub fn transport_recorded(reader: &str, source: &Value, binding: &Value) -> Value {
    recorded(binding, source, || transport(reader, source), verdict_refusal)
}
/// [`row_semantics`] under a recorded statement's recorded binding.
pub fn row_semantics_recorded(row: &Value, source: &Value, binding: &Value) -> Value {
    recorded(binding, source, || row_semantics(row, Some(source)), verdict_refusal)
}
/// [`row_semantics_each`] under a recorded statement's recorded binding.
pub fn row_semantics_each_recorded(rows: &[Value], source: &Value, binding: &Value) -> Value {
    recorded(binding, source, || row_semantics_each(rows, Some(source)), verdict_refusal)
}
/// `retained_precision::validate` (its outcome JSON) of a recorded successor under its
/// recorded binding; a refused binding is a G0 refusal.
pub fn retained_recorded(source: &Value, binding: &Value, invocation: Option<&Value>) -> Value {
    recorded(binding, source, || crate::retained_precision::outcome_json(&crate::retained_precision::validate(source, invocation)),
        |code| json!({"ok": false, "error": {"gate": "G0", "code": code, "detail": Value::Null}}))
}
/// `retained_precision::validate_transport_metadata` of a recorded successor under its
/// recorded binding; a refused binding is a G0 refusal.
pub fn retained_transport_recorded(source: &Value, binding: &Value) -> Value {
    recorded(binding, source, || crate::retained_precision::outcome_json(&crate::retained_precision::validate_transport_metadata(source)),
        |code| json!({"ok": false, "error": {"gate": "G0", "code": code, "detail": Value::Null}}))
}

/// pf-timoshenko.md §4 (model-bound): a preview-physics identity binds the beam theory
/// the model selects. `model_settings.shear_model = timoshenko_annulus_energy_v1` selects
/// the Timoshenko identity; an absent member (or an absent `model_settings`) or
/// `euler_bernoulli` selects preview-physics-2. A crossed pair is refused by name. A
/// present setting the producer and the document validator refuse is never a result, so
/// it binds neither identity and is refused naming their code: a `model_settings` that is
/// not an object, `null` included (`MODEL-SLOT-SHAPE`), and a `shear_model` that is not one
/// of the two names, `null` and non-strings included (`MODEL-SETTING-SHEAR-MODEL-UNKNOWN`).
pub const SHEAR_MODEL_IDENTITY: &str = "SOURCE_PREVIEW_PHYSICS_SHEAR_MODEL_IDENTITY";
pub fn bind_preview_shear_model(source: &Value, model: &Value) -> Result<(), String> {
    let selected = match model.get("model_settings") {
        None => None,
        Some(Value::Object(settings)) => settings.get("shear_model"),
        Some(_) => {
            return Err(format!("{SHEAR_MODEL_IDENTITY}: MODEL-SLOT-SHAPE: model_settings is not an object, so it selects no beam theory"));
        }
    };
    let expected = match selected.map(|value| value.as_str()) {
        None => sc::PREVIEW_PHYSICS_ID,
        Some(Some("euler_bernoulli")) => sc::PREVIEW_PHYSICS_ID,
        Some(Some("timoshenko_annulus_energy_v1")) => sc::PREVIEW_PHYSICS_TIMOSHENKO_ID,
        Some(_) => {
            return Err(format!("{SHEAR_MODEL_IDENTITY}: MODEL-SETTING-SHEAR-MODEL-UNKNOWN: model_settings.shear_model must be `euler_bernoulli` or `timoshenko_annulus_energy_v1`"));
        }
    };
    if source["producer"]["semantic_contract_id"] != expected {
        return Err(format!("{SHEAR_MODEL_IDENTITY}: the result's semantic contract is not the one the model's shear model selects ({expected})"));
    }
    Ok(())
}

/// G2: the checks against the current model, after the reader admitted the
/// evidence (TS `physicsResultEvidence.ts`: every solved exact case is a model
/// load case; each case's members are the model's pipes but those an objective
/// connector replaces; T4-U6, each case section's captured authored values are
/// the model's section of that pipe, [`model_section_bound`]; a support row
/// names a model support; T4-U8, each section entry states the beam theory the
/// model's `pressure_contract` selects for its member,
/// `section_basis::bind_shear_model`). Each runs only when the model carries
/// the member it reads.
pub fn physics_model_checks(source: &Value, model: &Value) -> Result<(), String> {
    fn ids<'a>(items: &'a Value, key: &str) -> Vec<&'a Value> {
        items.as_array().map(|a| a.iter().map(|x| &x[key]).collect()).unwrap_or_default()
    }
    fn same_set(a: &[&Value], b: &[&Value]) -> bool {
        a.len() == b.len() && a.iter().all(|x| b.contains(x))
    }
    let evidence = &source["contract_evidence"];
    let cases = evidence["exact_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if source["status"]["mechanics"] == "MECHANICS_SOLVED" {
        let case_ids: Vec<&Value> = cases.iter().map(|c| &c["load_case_id"]).collect();
        if !same_set(&case_ids, &ids(&model["load_cases"], "id")) {
            return Err("SOURCE_PHYSICS_MODEL_CASE_COVERAGE".into());
        }
        // DEL-05-01 REQ-008 (issue 452 decision 6): a solved case whose model
        // case generates static-equivalent loads carries its generation
        // record, and only such a case does; an absent record never reads as
        // "generated nothing". Which generated loads the record names (their
        // kinds, axes, members and extents, in order) is rederived from the
        // model below (`physics_evidence::equivalent_static_model_binding`);
        // how large they are is not, since no record carries a magnitude.
        for case in cases {
            let generates = model["load_cases"].as_array().into_iter().flatten().any(|authored| {
                authored["id"] == case["load_case_id"] && authored.get("equivalent_static").is_some_and(|v| !v.is_null())
            });
            if case.get("equivalent_static").is_some() != generates {
                return Err("SOURCE_PHYSICS_MODEL_GENERATION_RECORD".into());
            }
        }
    }
    if model.get("pipe_segments").is_some_and(|v| !v.is_null()) {
        let replaced = ids(&evidence["connector"], "replaced_pipe_id");
        let pipes: Vec<&Value> = ids(&model["pipe_segments"], "id")
            .into_iter()
            .filter(|id| !replaced.contains(id))
            .collect();
        for case in cases {
            if !same_set(&ids(&case["pipe_materials"], "pipe_id"), &pipes) {
                return Err("SOURCE_PHYSICS_MODEL_MEMBER_COVERAGE".into());
            }
        }
        // T4-U6 (§1, §5; FINAL-B): the evidence reader rederived each case
        // section's three geometries from its captured (D, t, c_m, c_a); those
        // are the model's, bit for bit.
        let segments = model["pipe_segments"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        for case in cases {
            for section in case["pipe_sections"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                if !model_section_bound(section, segments) {
                    return Err("SOURCE_PHYSICS_MODEL_SECTION_GEOMETRY".into());
                }
            }
        }
    }
    // T4-U8 (§3.6, §5): every section entry states the beam theory the model's
    // contract selects for its member (a realized arc, Euler-Bernoulli).
    if model.get("pressure_contract").is_some_and(|v| !v.is_null()) {
        crate::section_basis::bind_shear_model(evidence, model)?;
    }
    // DEL-04-07: a cancellation-screen exception's evidence is bound to the
    // model's geometry and settings (`exception_model_binding`).
    if model.get("nodes").is_some_and(|v| !v.is_null()) && model.get("pipe_segments").is_some_and(|v| !v.is_null()) {
        crate::physics_evidence::exception_model_binding(source, model)?;
    }
    // DEL-05-01 (issue 450 item 4): each component force entry, recomputed from the model.
    if model.get("load_cases").is_some_and(|v| !v.is_null()) {
        crate::physics_evidence::equivalent_static_model_binding(source, model)?;
    }
    if model.get("supports").is_some_and(|v| !v.is_null()) {
        let supports = ids(&model["supports"], "id");
        for row in source["results"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            if matches!(
                row["kind"].as_str(),
                Some(
                    "support_reaction_component_v2"
                        | "support_reaction_force_magnitude_v2"
                        | "support_reaction_moment_magnitude_v2"
                )
            ) && !supports.contains(&&row["entity_ref"])
            {
                return Err("SOURCE_PHYSICS_SUPPORT_BINDING".into());
            }
        }
    }
    // DEL-05-01 REQ-014: each exact case's hydrostatic test mark, bound to the
    // model's case (`test_condition_model_binding`).
    if model.get("load_cases").is_some_and(|v| !v.is_null()) {
        test_condition_model_binding(source, model)?;
    }
    Ok(())
}

/// The self-weight generation method whose loads a test case's contents enter
/// (PP `self_weight::GENERATED_METHOD`).
const GENERATED_SELF_WEIGHT_METHOD: &str = "pipe_mass_per_length_times_explicit_axis_acceleration/v2";

/// Whether a model support is of a family a hydrostatic test case holds, by
/// DEL-05-01 REQ-014 and DEL-04-07 REQ-011 ("each spring, variable spring and
/// constant-effort support"), as the record states it, whatever else it
/// carries: not a snubber, and a `spring`, or a support whose hanger type (the
/// hanger's non-blank `hanger_type`, otherwise its family, trimmed) is
/// `variable_spring_hanger`, `spring_hanger` or `constant_effort_support`. A
/// held record that also carries another action is one the solve refuses
/// (`LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED`; [`held_record_carries_another_action`]),
/// so it is never left out of the set.
fn held_family(support: &Value) -> bool {
    let family = support["family"].as_str();
    let hanger_type = support["hanger"]["hanger_type"]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| family.map(str::trim));
    family != Some("snubber")
        && (family == Some("spring")
            || matches!(hanger_type, Some("variable_spring_hanger" | "spring_hanger" | "constant_effort_support")))
}

/// A frame degree of freedom token as the solve reads it (`parse_dof`), named
/// in upper case; `None` for any other text.
fn frame_dof(token: &str) -> Option<&'static str> {
    match token {
        "UX" | "Ux" | "ux" => Some("UX"),
        "UY" | "Uy" | "uy" => Some("UY"),
        "UZ" | "Uz" | "uz" => Some("UZ"),
        "RX" | "Rx" | "rx" => Some("RX"),
        "RY" | "Ry" | "ry" => Some("RY"),
        "RZ" | "Rz" | "rz" => Some("RZ"),
        _ => None,
    }
}

/// Whether a record of a held family ([`held_family`]) carries an action its
/// rigid replacement would drop, the two reasons the solve refuses a held
/// record by `LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED` (`hydrostatic::held_set`):
/// a `nonlinear` member, or a restraint on a frame degree of freedom other than
/// the one it acts on. The acted degree of freedom is the solve's: for a
/// constant-effort support its one translational restraint, otherwise the
/// stiffness degree of freedom (the record's, then its hanger's) or else its
/// first restraint. A record whose acted degree of freedom the solve cannot
/// determine is refused by the solve for that reason, not this one.
fn held_record_carries_another_action(support: &Value) -> bool {
    if !support["nonlinear"].is_null() {
        return true;
    }
    let raw: Vec<&str> = support["restraints"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
    let hanger_type = support["hanger"]["hanger_type"]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| support["family"].as_str().map(str::trim));
    let acted = if hanger_type == Some("constant_effort_support") {
        let Some(dofs) = raw.iter().map(|token| frame_dof(token)).collect::<Option<Vec<_>>>() else { return false };
        match dofs.iter().filter(|dof| dof.starts_with('U')).collect::<Vec<_>>().as_slice() {
            [dof] => **dof,
            _ => return false,
        }
    } else {
        let token = support["stiffness"]["dof"].as_str()
            .or_else(|| support["hanger"]["stiffness"]["dof"].as_str())
            .or_else(|| raw.first().copied());
        let Some(dof) = token.and_then(frame_dof) else { return false };
        dof
    };
    raw.iter().filter_map(|token| frame_dof(token)).any(|dof| dof != acted)
}

/// The supports the model's load case `case` holds (DEL-05-01 REQ-014): when
/// its `test_condition` chooses `springs_and_constant_effort`, the identities of
/// the model's supports of a held family ([`held_family`]), sorted; otherwise
/// none. The one statement of the held set for the model-bound readers (this
/// module's mark binding and the constant-effort binding of
/// `exact_combination_evidence::model_checks`). It binds the model's held set;
/// it does not establish that the model was solvable as held.
pub(crate) fn held_supports<'a>(model: &'a Value, case: &Value) -> Vec<&'a str> {
    if case["test_condition"]["held_supports"] != "springs_and_constant_effort" {
        return Vec::new();
    }
    let mut held: Vec<&str> = model["supports"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter()
        .filter(|support| held_family(support))
        .filter_map(|support| support["id"].as_str())
        .collect();
    held.sort_unstable();
    held
}

/// DEL-05-01 REQ-014: a solved exact case carries `test_condition` exactly when
/// the model's case declares one, with the case's kind and held choice. Its
/// held supports are the model's supports of a held family
/// ([`held_family`]), sorted, when the choice is `springs_and_constant_effort`,
/// and none otherwise; its contents key is the case's
/// `condition_use.contents_density`; and its resolution has one item, in the
/// case's order, for each of the case's loads generated by the self-weight
/// method on a pipe, and none for any other load: the same load and pipe, the
/// pipe's condition set, the case's key and that condition's
/// `contents_density` in the model, bit for bit. The applied load is the item's
/// mass times the gravity the load's generation evidence records in the model,
/// in binary64. The reader binds presence, the choice, the held supports, the
/// contents key and each item's identity, set, key and density, and that the
/// applied load equals the mass times the model's recorded gravity. It does
/// not rederive the mass with the test contents (the exact route's mass per
/// length is the solve's): that rests on the reference comparisons and on the
/// join with the case's record of load sources. It binds the mark to the
/// model's held set and does not establish that the model was solvable as
/// held: the solve's refusals of a held set that cannot be formed are not
/// repeated here, and a refused case publishes no mark.
fn test_condition_model_binding(source: &Value, model: &Value) -> Result<(), String> {
    const PRESENCE: &str = "SOURCE_PHYSICS_MODEL_TEST_CONDITION";
    const HELD: &str = "SOURCE_PHYSICS_MODEL_TEST_HELD_SUPPORTS";
    const CONTENTS: &str = "SOURCE_PHYSICS_MODEL_TEST_CONTENTS";
    let fail = |code: &str| Err::<(), String>(code.to_string());
    let model_cases = model["load_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let cases = source["contract_evidence"]["exact_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    for case in cases {
        let Some(declared) = model_cases.iter().find(|c| c["id"] == case["load_case_id"]) else { continue };
        let test = &declared["test_condition"];
        let mark = &case["test_condition"];
        if test.is_null() != mark.is_null() {
            return fail(PRESENCE);
        }
        if test.is_null() {
            continue;
        }
        if mark["kind"] != test["kind"] || mark["held_supports"] != test["held_supports"] {
            return fail(PRESENCE);
        }
        // A held record that also carries a nonlinear action, or restrains a
        // degree of freedom besides the one it acts on, is refused by the
        // solve, so no mark of a case holding it can be published.
        let supports = model["supports"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        if mark["held_supports"] == "springs_and_constant_effort"
            && supports.iter().any(|support| held_family(support) && held_record_carries_another_action(support))
        {
            return fail(HELD);
        }
        let held = held_supports(model, declared);
        let refs: Vec<&str> = mark["held_support_refs"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
        if refs != held {
            return fail(HELD);
        }
        let key = &declared["condition_use"]["contents_density"];
        if key.is_null() || mark["contents_condition"] != *key {
            return fail(CONTENTS);
        }
        let generated: Vec<(&Value, Value)> = declared["primitive_loads"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter()
            .filter_map(|load| {
                let found = load["provenance"].as_str().and_then(|text| serde_json::from_str::<Value>(text).ok())?;
                (found["method"] == GENERATED_SELF_WEIGHT_METHOD && load["target"]["type"] == "element").then_some((load, found))
            })
            .collect();
        let items = mark["contents_resolution"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        if items.len() != generated.len() {
            return fail(CONTENTS);
        }
        for (item, (load, found)) in items.iter().zip(&generated) {
            let pipe = &load["target"]["pipe"];
            let set = model["pipe_segments"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter()
                .find(|segment| segment["id"] == *pipe)
                .map(|segment| &segment["condition_set_ref"])
                .filter(|set| !set.is_null());
            let density = set.and_then(|set| {
                model["condition_sets"].as_array()?.iter().find(|candidate| candidate["id"] == *set)?["conditions"]
                    .as_array()?.iter().find(|condition| condition["key"] == *key).map(|condition| &condition["contents_density"])
            });
            let bits = |v: &Value| v.as_f64().map(f64::to_bits);
            let applied = match (item["mass_kg_per_m"].as_f64(), found["normalized_acceleration_m_per_s2"].as_f64()) {
                (Some(mass), Some(acceleration)) => Some((mass * acceleration).to_bits()),
                _ => None,
            };
            let bound = item["load_id"] == load["id"]
                && item["pipe_id"] == *pipe
                && set.is_some_and(|set| item["condition_set_ref"] == *set)
                && item["condition_key"] == *key
                && density.is_some_and(|density| {
                    bits(&density["value"]).is_some() && bits(&density["value"]) == bits(&item["contents_density"]["value"])
                        && density["unit"] == item["contents_density"]["unit"]
                })
                && applied.is_some() && applied == bits(&item["applied_n_per_m"]);
            if !bound {
                return fail(CONTENTS);
            }
        }
    }
    Ok(())
}

/// T4-U6 (D-5 §1, §2.5, §5): one `pipe_sections` entry's captured authored
/// values are the model's section of the same pipe, bit for bit, as
/// pressure-source-1 binds them against its invocation
/// (`physics_source::actual_materials`): `outside_diameter_m`,
/// `wall_thickness_m`, `mill_tolerance_m` (0.0 where the model's section has
/// none) and `corrosion_allowance_m`, each the model's quantity in metres by
/// the units authority the producer normalizes with. A signed zero is not its
/// other zero. A pipe the model lacks, a quantity it lacks (the allowance is
/// required) or one that does not normalize to a finite length is unbound.
fn model_section_bound(section: &Value, segments: &[Value]) -> bool {
    use open_pipe_stress_units::Dimension;
    let Some(pipe) = segments.iter().find(|p| p["id"] == section["pipe_id"]) else {
        return false;
    };
    let authored = &pipe["section"];
    let length = |quantity: &Value| crate::physics_source::normalized_quantity(quantity, Dimension::Length).ok();
    let mill_tolerance = if authored["mill_tolerance"].is_null() { Some(0.0) } else { length(&authored["mill_tolerance"]) };
    [
        ("outside_diameter_m", length(&authored["outside_diameter"])),
        ("wall_thickness_m", length(&authored["wall_thickness"])),
        ("mill_tolerance_m", mill_tolerance),
        ("corrosion_allowance_m", length(&authored["corrosion_allowance"])),
    ]
    .into_iter()
    .all(|(key, model)| {
        model.is_some_and(|m| section[key].as_f64().is_some_and(|e| e.is_finite() && e.to_bits() == m.to_bits()))
    })
}

/// The readers by name: `(reader, source, model, invocation)` to an outcome.
pub const READERS: [&str; 4] = [
    "preview-physics",
    "pressure-source",
    "source-recovery",
    "pressure",
];

/// One current reader's raw validation. `model` (G2) reaches the pressure
/// reader; `invocation` reaches the retained-source reader. A pass is
/// `{"ok":true}`, with `eligible` from the readers that grant eligibility and
/// `findings` (the source readers' standing findings, G1) beside it.
pub fn validate(reader: &str, source: &Value, model: Option<&Value>, invocation: Option<&Value>) -> Value {
    let (model, invocation) = (present(model), present(invocation));
    let checked = |check: Result<(), String>| match check {
        Ok(()) => json!({"ok": true}),
        Err(e) => verdict_refusal(&e),
    };
    match reader {
        "source-recovery" => checked(source_recovery(source)),
        // T4-U4b (§5.1): with the captured model, τ bit for bit (G2).
        // pf-timoshenko.md §4: with the model, a crossed identity is refused first.
        // RT-A4 (review r1 P2): with the model, the combination gates and unsigned rows
        // are re-derived from it; without, refused where the document cannot verify them.
        // The route/profile boundary: a source stating an identity outside the preview-physics
        // route's (`sc::PREVIEW_PHYSICS_IDENTITIES`) is never read under preview-physics-2's table
        // (the inner readers' default for a source stating none): the header's own verdict refuses
        // it by name (the retired preview-physics-1 is SOURCE_PREVIEW_PHYSICS_1_RETIRED), and
        // another route's identity is not this reader's (SOURCE_PRODUCER_CONTRACT_UNSUPPORTED).
        "preview-physics" => checked(preview_route_identity(source).and_then(|()| crate::preview_physics_evidence::validate_preview_physics_evidence_with_model(source, model)).and_then(|()| {
            // Operating-case slice 1a (DEL-05-02 `pf-nonlinear-operand-standing.md` §3):
            // the operand records bound to the model's combinations.
            model.map_or(Ok(()), |m| {
                bind_preview_shear_model(source, m)
                    .and_then(|()| crate::u4b_evidence::preview_model_checks(source, m))
                    .and_then(|()| crate::preview_combination_operands::model_checks(source, m))
                    // RT-A4 (review r1 P2): the gates and unsigned rows, from the model.
                    .and_then(|()| crate::preview_combination_gates::check(source, Some(m)))
                    // RT-A3 §4: the certificate's records bound to the model's combinations.
                    .and_then(|()| crate::combination_certificate::model_checks(source, m))
                    // RT-A3 §4: the certificate last, after every other check.
                    .and_then(|()| crate::combination_certificate::check_with(source, Some(m)))
            })
        })),
        // Current pressure-2 reader, then G2's model checks (`pressure_outcome`).
        // RT-A3 §4: with the model, the certificate is read after the model checks.
        "pressure" => pressure_outcome(source, model, match model {
            None => sc::validate_pressure_evidence(source),
            Some(_) => crate::physics_evidence::validate_pressure_evidence_without_certificate(source),
        }),
        "pressure-source" => {
            let contract = crate::physics_source::SourceContract::PressureV3;
            match source_validate_in(source, invocation, contract) {
                Ok(eligible) => {
                    let findings = invocation
                        .map_or_else(Vec::new, |i| source_findings(source, i));
                    json!({"ok": true, "eligible": eligible, "findings": findings})
                }
                Err(e) => verdict_refusal(&e),
            }
        }
        other => verdict_refusal(&format!("READER_UNKNOWN: {other}")),
    }
}
/// The preview-physics reader's route boundary on the stated identity: none (the readers'
/// default) or one of `sc::PREVIEW_PHYSICS_IDENTITIES`; any other is refused by the header
/// dispatch's own verdict (`sc::for_source_metadata`), or, where that admits another route's
/// identity, as unsupported here.
fn preview_route_identity(source: &Value) -> Result<(), String> {
    match source["producer"]["semantic_contract_id"].as_str() {
        Some(id) if !sc::is_preview_physics_id(id) => {
            sc::for_source_metadata(source)?;
            Err("SOURCE_PRODUCER_CONTRACT_UNSUPPORTED".into())
        }
        _ => Ok(()),
    }
}
/// The pressure reader's outcome from pressure-2's evidence verdict
/// (`validate_pressure_evidence`'s, read by the caller for this source): the
/// verdict, then G2's model checks, which read only the cases, members,
/// connectors and support rows. RT-U4 (single pass): `standing` gives it the
/// evidence pass its token read; `validate` reads its own.
fn pressure_outcome(source: &Value, model: Option<&Value>, evidence: Result<(), String>) -> Value {
    // `evidence` is pressure-2's whole evidence verdict without the model, and its
    // verdict without the certificate with it (RT-A3 §4: the certificate is then read
    // after the model checks, with the model).
    let check = evidence.and_then(|()| {
        // W-16 slice b (§6): the combination records bound to the model's
        // combinations and its operands' modulus selections.
        // RT-A3 increment 4 (R-4 §2.4): the nonlinear supports bound to the
        // model's records and the DEC-067 laws that need their inputs.
        model.map_or(Ok(()), |m| physics_model_checks(source, m).and_then(|()| crate::u4b_evidence::exact_model_checks(source, m))
            .and_then(|()| crate::exact_combination_evidence::model_checks(source, m))
            .and_then(|()| crate::nonlinear_support_evidence::model_checks(source, m))
            .and_then(|()| crate::combination_certificate::model_checks(source, m))
            .and_then(|()| crate::combination_certificate::check_with(source, Some(m))))
    });
    match check {
        Ok(()) => json!({"ok": true}),
        Err(e) => verdict_refusal(&e),
    }
}
/// The current source reader's validation. With an invocation it also takes
/// G2's model checks against the invocation's model, as the TypeScript validation
/// ran its physics checks with that model.
pub(crate) fn source_validate_in(source: &Value, invocation: Option<&Value>, contract: crate::physics_source::SourceContract) -> Result<bool, String> {
    let eligible = crate::physics_source::validate_in(source, invocation, contract)?;
    if let Some(i) = invocation {
        physics_model_checks(source, &i["request"]["model"])?;
    }
    Ok(eligible)
}
/// Portable receipt/publication consistency for the analysis-run and derivative
/// builders. This deliberately reads only the checks they previously ran: the
/// header, the source route's transport metadata, and the publication commitment.
/// It does not validate raw rows, an invocation, or numerical eligibility.
pub fn source_recovery(source: &Value) -> Result<(), String> {
    match route(source).map(|r| r.0) {
        Ok("pressure_source") => crate::physics_source::validate_transport_metadata_in(source, crate::physics_source::SourceContract::PressureV3)?,
        _ => return Err("SOURCE_RECOVERY_METADATA_CONTRADICTION".into()),
    }
    crate::source_blocks::validate_publication_hash(source)
}

/// One reader's transport (metadata-only) checks; never eligible.
pub fn transport(reader: &str, source: &Value) -> Value {
    let result = match reader {
        "preview-physics" => {
            crate::retained_precision::validate_preview_physics_transport_metadata(source)
        }
        "pressure-source" => crate::physics_source::validate_transport_metadata_in(source, crate::physics_source::SourceContract::PressureV3),
        "pressure" => Err(PRESSURE_TRANSPORT_UNSUPPORTED.into()),
        other => Err(format!("READER_UNKNOWN: {other}")),
    };
    match result {
        Ok(()) => json!({"ok": true}),
        Err(e) => verdict_refusal(&e),
    }
}

/// G1: the findings of a pressure-source-1 validation with
/// its invocation, as the TypeScript validation produced them: per case in
/// order, an unqualified case and each inspection-only row of a physical (or
/// unknown) kind; then an envelope that is not qualified or whose model has
/// combinations; then an unsolved envelope. Each code once, first place kept.
pub fn source_findings(source: &Value, invocation: &Value) -> Vec<&'static str> {
    let table = sc::pressure_source_contract();
    let rows: std::collections::HashMap<&str, &Value> = source["results"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter_map(|r| r["id"].as_str().map(|id| (id, r)))
        .collect();
    // TS `semantic(row)`: the first table row of this kind and unit whose
    // component is null or the row's, and whose source_basis (if any) is the row's.
    let physical = |row: &Value| {
        table["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| {
                s["kind"] == row["kind"]
                    && s["unit"] == row["unit"]
                    && (s["component"].is_null() || s["component"] == row["metadata"]["component"])
                    && (s.get("source_basis").is_none() || s["source_basis"] == row["metadata"]["basis"])
            })
            .is_none_or(|s| s["category"] == "physical_quantity")
    };
    let mut findings = Vec::new();
    let body = &source["source_block_recovery"]["body"];
    for case in body["cases"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        if case["outcome"] != "qualified" {
            findings.push("SOURCE_BLOCKS_CASE_UNQUALIFIED");
        }
        for treatment in case["rows"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            // T4-U4b §4.3: `derived_not_qualified` is neutral for the two
            // derived kinds only: no finding, and no eligibility of its own.
            let neutral = treatment["treatment"] == crate::source_blocks::NOT_QUALIFIED
                && treatment["result_id"].as_str().and_then(|id| rows.get(id)).is_some_and(|row| {
                    row["kind"].as_str().is_some_and(|k| crate::source_blocks::NOT_QUALIFIED_KINDS.contains(&k))
                });
            let known = neutral
                || matches!(
                    treatment["treatment"].as_str(),
                    Some("qualified_projection" | "checked_derived" | "ordinary_physics_checked")
                );
            if !known {
                if let Some(row) = treatment["result_id"].as_str().and_then(|id| rows.get(id)) {
                    if physical(row) {
                        findings.push("SOURCE_BLOCKS_PHYSICAL_ROW_INSPECTION_ONLY");
                    }
                }
            }
        }
    }
    let combinations = invocation["request"]["model"]["combinations"]
        .as_array()
        .is_some_and(|a| !a.is_empty());
    if body["status"] != "qualified" || combinations {
        findings.push("SOURCE_BLOCKS_ENVELOPE_UNQUALIFIED");
    }
    if source["status"]["mechanics"] != "MECHANICS_SOLVED" {
        findings.push("MECHANICS_NOT_SOLVED");
    } else if crate::semantic_contract::carries_inspection_only(source) {
        // An inspection-only evaluation belongs only to a blocked document.
        findings.push("INTEGRITY_INSPECTION_ONLY_IN_SOLVED_DOCUMENT");
    }
    let mut seen = std::collections::HashSet::new();
    findings.retain(|f| seen.insert(*f));
    findings
}

/// The verdict's `status` for a result the solver's own checks found nothing
/// against. It states the solver's report, not a verified bound.
pub const SOLVER_CHECKS_PASSED: &str = "solver_checks_passed";

/// The verdict's `integrity_bound` member, the one place it is worded or
/// constructed (release exit criterion 18, LIM-026). The solver's integrity
/// check rests on an inverse-norm step (1,024 times an estimate of the inverse
/// norm of the scaled stiffness matrix, taken as an upper limit on that norm)
/// that the product verifies for no result, so in v1.0 every verdict, on every
/// route and whether eligible or not, states the bound as not verified. The
/// member is additive: `token`, `eligible` and every admission are unchanged,
/// and an admission asserts no bound.
pub fn integrity_bound() -> Value {
    json!({"status": "not_verified", "reason": "inverse_norm_bound_not_verified"})
}

/// G1: the desktop's numerical standing, `{route, token, status, eligible,
/// findings, integrity_bound}`. `token` is `numerical_use_standing_with_context` with the model's
/// load cases as the requested refs and the caller's invocation, unchanged.
/// `findings` are the TypeScript standing's codes in its order: a refusal's code;
/// a source route's validation findings (or
/// `SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED` without an invocation, G4); the
/// joined route's validation code or its T1 reason; a successor's reader code or
/// its not-eligible reason; otherwise the evidence reader's code and the
/// ordinary checks of `numerical_quality` against the model;
/// then, but for the joined and successor routes, an unsolved envelope.
/// `eligible` is no findings, and `status` is `solver_checks_passed` when
/// eligible: an admission standing under the route's own rules (DEL-05-02
/// Standing), which asserts no verified error bound; on the ordinary routes it
/// says the solver reports every load case checks passed. `integrity_bound` is
/// [`integrity_bound`], on every verdict this returns.
///
/// RT-U4 (single pass): on the pressure route, pressure-2's evidence verdict is
/// read once and given to both of its uses, the token's `for_source` and the
/// pressure reader's outcome; every other route reads as before. The verdict is a
/// function of the source alone (its loops run in array or ordered-map order; its
/// hash maps and sets only count, union, look up or refuse with one code), so the
/// one verdict is the one each use read before. RT-A3 §4: the one pass is the
/// evidence without the certificate; each use then reads the certificate as
/// `validate` does (without the model for the token).
pub fn standing(source: &Value, model: Option<&Value>, invocation: Option<&Value>) -> Value {
    let (model, invocation) = (present(model), present(invocation));
    let requested_ids: Vec<&Value> = model
        .and_then(|m| m["load_cases"].as_array())
        .map(|cases| cases.iter().map(|c| &c["id"]).collect())
        .unwrap_or_default();
    let requested_refs: Vec<Value> = requested_ids
        .iter()
        .map(|id| json!({"ref_type": "load_case", "ref_id": id}))
        .collect();
    let routed = route(source);
    // RT-A3 §4: the evidence pass without the certificate is the one pass; the token reads
    // it with the certificate (`validate_pressure_evidence`'s verdict), and the outcome
    // reads it so with no model, or with the model-bound certificate after the model checks.
    let uncertified = matches!(routed, Ok(("pressure", _)))
        .then(|| crate::physics_evidence::validate_pressure_evidence_without_certificate(source));
    let pressure = uncertified.clone().map(|verdict| verdict.and_then(|()| crate::combination_certificate::check(source)));
    let token = sc::numerical_use_standing_given(source, &requested_refs, invocation, pressure.as_ref());
    let mut findings: Vec<String> = Vec::new();
    let route = match routed {
        Ok((route, _)) => route,
        Err(code) => {
            // A pressure-2 result is refused with its message: it predates the pressure elongation
            // setting and must be re-solved (DEL-04-07). Every other route error is unsupported.
            findings.push(
                if matches!(code.as_str(), sc::RETAINED_PRECISION_DOWNGRADE_FORBIDDEN | "SOURCE_BLOCKS_DOWNGRADE_FORBIDDEN")
                    || code == sc::MECHANICS_RESULT_VERSION_RETIRED
                    || code == sc::SOURCE_PRESSURE_2_RETIRED_TEXT
                {
                    code
                } else {
                    SOURCE_NUMERICAL_CONTRACT_UNSUPPORTED.into()
                },
            );
            UNSUPPORTED
        }
    };
    let done = |findings: Vec<String>| {
        let eligible = findings.is_empty();
        json!({"route": route, "token": token, "status": if eligible { SOLVER_CHECKS_PASSED } else { "needs_recompute" },
            "eligible": eligible, "findings": findings, "integrity_bound": integrity_bound()})
    };
    match route {
        UNSUPPORTED => {}
        "pressure_source" => match invocation {
            None => findings.push(SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED.into()),
            Some(i) => {
                let contract = crate::physics_source::SourceContract::PressureV3;
                match source_validate_in(source, Some(i), contract) {
                    Err(code) => findings.push(code),
                    Ok(_) => {
                        findings.extend(source_findings(source, i).into_iter().map(String::from));
                        if source["contract_evidence"].get("load_reference_states").is_some() {
                            findings.push(LOAD_REFERENCE_SOURCE_NOT_NUMERICALLY_ELIGIBLE.into());
                        }
                    }
                }
            }
        },
        "retained_preview_physics" | "retained_physics" => {
            let eligible = token == "numerically_eligible";
            if !eligible {
                findings.push(match crate::retained_precision::validate(source, invocation) {
                    Err(e) => e.code,
                    Ok(_) => RETAINED_PRECISION_NOT_NUMERICALLY_ELIGIBLE.into(),
                });
            }
            return done(findings);
        }
        _ => {
            let checked = match route {
                "pressure" => if model.is_some() { uncertified } else { pressure }.map(|verdict| pressure_outcome(source, model, verdict)),
                "preview_physics" => Some(validate("preview-physics", source, model, None)),
                _ => None,
            };
            if let Some(outcome) = checked.filter(|o| o["ok"] == false) {
                let error = &outcome["error"];
                findings.push(error["detail"].as_str().or(error["code"].as_str()).unwrap_or_default().into());
            }
            findings.extend(ordinary_findings(source, &requested_ids));
        }
    }
    if source["status"]["mechanics"] != "MECHANICS_SOLVED" {
        findings.push("MECHANICS_NOT_SOLVED".into());
    } else if crate::semantic_contract::carries_inspection_only(source) {
        // An inspection-only evaluation belongs only to a blocked document.
        findings.push("INTEGRITY_INSPECTION_ONLY_IN_SOLVED_DOCUMENT".into());
    }
    done(findings)
}
/// The ordinary checks of `numerical_quality` (TS `numericalResultStanding`'s
/// generic branch), in its order.
pub(crate) fn ordinary_findings(source: &Value, requested: &[&Value]) -> Vec<String> {
    const ORDER: [&str; 5] = ["checks_passed", "sensitive", "not_assessed", "unresolved", "failed"];
    let q = &source["numerical_quality"];
    let cases = q["cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut findings = Vec::new();
    if q["status"] != "checks_passed" {
        findings.push("NUMERICAL_INTEGRITY_NOT_QUALIFIED".to_string());
    }
    let nonempty = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    let results = source["results"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let diagnostics = source["diagnostics"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let (emitted_ids, emitted) = emitted_evidence(source);
    if !results.iter().all(|r| nonempty(&r["id"]))
        || !diagnostics.iter().all(|d| nonempty(&d["id"]))
        || emitted.len() != emitted_ids.len()
    {
        findings.push("NUMERICAL_EVIDENCE_ID_AMBIGUOUS".into());
    }
    let mut distinct = Vec::new();
    for id in requested {
        if !distinct.contains(id) {
            distinct.push(*id);
        }
    }
    if requested.is_empty() || distinct.len() != requested.len() {
        findings.push("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE".into());
    }
    if cases.len() != requested.len()
        || requested.iter().any(|id| {
            cases
                .iter()
                .filter(|c| c["basis_ref"]["ref_type"] == "load_case" && c["basis_ref"]["ref_id"] == **id)
                .count()
                != 1
        })
    {
        findings.push("NUMERICAL_CASE_COVERAGE_INCOMPLETE".into());
    }
    if cases.iter().any(|c| !ordinary_case_eligible(c, &emitted)) {
        findings.push("NUMERICAL_CASE_EVIDENCE_INCOMPLETE".into());
    }
    // TS: the worst case's position in ORDER (an unknown status counts as none),
    // or not_assessed with no cases.
    let aggregate = if cases.is_empty() {
        "not_assessed"
    } else {
        ORDER[cases
            .iter()
            .filter_map(|c| ORDER.iter().position(|s| c["solve_quality"] == *s))
            .max()
            .unwrap_or(0)]
    };
    if q["status"] != aggregate {
        findings.push("NUMERICAL_AGGREGATE_CONTRADICTION".into());
    }
    findings
}
/// The distinct emitted ids, by `Value` equality, as a list scan kept them: a string
/// id equals exactly the string ids of the same text, so those are hashed; any other
/// id is compared with the other ids as before.
#[derive(Default)]
pub(crate) struct IdSet<'a> {
    strings: std::collections::HashSet<&'a str>,
    others: Vec<&'a Value>,
}
impl<'a> IdSet<'a> {
    pub(crate) fn insert(&mut self, id: &'a Value) {
        match id {
            Value::String(text) => {
                self.strings.insert(text.as_str());
            }
            other if !self.others.contains(&other) => self.others.push(other),
            _ => {}
        }
    }
    pub(crate) fn contains(&self, id: &Value) -> bool {
        match id {
            Value::String(text) => self.strings.contains(text.as_str()),
            other => self.others.iter().any(|kept| *kept == other),
        }
    }
    pub(crate) fn len(&self) -> usize {
        self.strings.len() + self.others.len()
    }
}
/// The ids a `numerical_quality` case's evidence may name: every result row's id and
/// every diagnostic's truthy id, in order, and their distinct set.
fn emitted_evidence(source: &Value) -> (Vec<&Value>, IdSet<'_>) {
    let results = source["results"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let diagnostics = source["diagnostics"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    // TS: a diagnostic contributes its id only when it has a truthy one.
    let truthy = |v: &Value| !(v.is_null() || v == &json!(false) || v == &json!(0) || v == &json!(""))
        && !v.as_f64().is_some_and(|n| n == 0.0);
    let emitted_ids: Vec<&Value> = results
        .iter()
        .map(|r| &r["id"])
        .chain(diagnostics.iter().map(|d| &d["id"]).filter(|id| truthy(id)))
        .collect();
    let mut emitted = IdSet::default();
    for id in &emitted_ids {
        emitted.insert(id);
    }
    (emitted_ids, emitted)
}
/// Whether the reader's case check accepts each `numerical_quality` case's record, in the
/// order of `numerical_quality.cases`: the check whose failure on any case is
/// `NUMERICAL_CASE_EVIDENCE_INCOMPLETE` in [`ordinary_findings`]. It returns no finding
/// and decides no standing.
pub fn ordinary_case_records(source: &Value) -> Vec<bool> {
    let cases = source["numerical_quality"]["cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let (_, emitted) = emitted_evidence(source);
    cases.iter().map(|c| ordinary_case_eligible(c, &emitted)).collect()
}
/// One `numerical_quality` case's ordinary eligibility (TS `ordinaryCaseEligible`).
fn ordinary_case_eligible(case: &Value, emitted: &IdSet<'_>) -> bool {
    case.is_object()
        && case["structural_status"] == "passive_model_basis"
        && case["solve_quality"] == "checks_passed"
        && case["model_matrix_fidelity"] == "represented_equations_retained"
        && matches!(case["accuracy_evidence"].as_str(), Some("not_claimed" | "reference_verified"))
        && case["evidence_refs"]
            .as_array()
            .is_some_and(|refs| !refs.is_empty() && refs.iter().all(|r| emitted.contains(r)))
}

/// The dispatch entry: the route, its table binding, the header refusal (or
/// null), and the standing (`standing`).
pub fn dispatch(source: &Value, model: Option<&Value>, invocation: Option<&Value>) -> Value {
    let (route_name, refusal) = match route(source) {
        Ok((route, _)) => (route, Value::Null),
        Err(code) => (UNSUPPORTED, error_json(&code)),
    };
    json!({"ok": refusal.is_null(), "route": route_name, "binding": binding_of(route_name, source),
        "error": refusal, "standing": standing(source, model, invocation)})
}

/// One result row's semantics under its source's table: its signature or null,
/// its complete-metadata flag and canonical metadata. No source, a source the
/// dispatch refuses, or a contradictory row, is refused.
pub fn row_semantics(row: &Value, source: Option<&Value>) -> Value {
    row_semantics_in(row_table(source), row)
}
/// [`row_semantics`] of each row, in order, with the source read once: the
/// outcome array a call per row returns.
pub fn row_semantics_each(rows: &[Value], source: Option<&Value>) -> Value {
    let table = row_table(source);
    Value::Array(rows.iter().map(|row| row_semantics_in(table, row)).collect())
}
/// The table of a source the dispatch admits.
fn row_table(source: Option<&Value>) -> Option<&'static Value> {
    match present(source).map(route) {
        Some(Ok((_, table))) => Some(table),
        _ => None,
    }
}
fn row_semantics_in(table: Option<&'static Value>, row: &Value) -> Value {
    let Some(table) = table else {
        return verdict_refusal("SOURCE_SEMANTIC_CONTRACT_UNSUPPORTED");
    };
    match sc::signature_in(table, row) {
        Ok(signature) => json!({"ok": true, "signature": signature,
            "complete_metadata": sc::complete_metadata(row),
            "canonical_metadata": sc::canonical_metadata_in(table, row)}),
        Err(e) => verdict_refusal(&e),
    }
}
