//! Model document 0.9.0's operating-condition sets (DEL-02-01 Design
//! `model-document-0.9.0.md` §1): the closed records of `condition_sets[]`, a
//! load case's `condition_use` and its `test_condition` (§2.4), the
//! document-level admission rules of §1.3, and the lowering entry of §1.5.
//!
//! A set is a source of values; a case's use of it resolves into the per-case
//! records the solve already consumes. On the pressure-free route S2 resolves
//! temperature, added weight and wind exposure ([`resolution`]); contents
//! density and a pressure use stay refused by name there. On a document with a
//! pressure contract the only use admitted is a hydrostatic test case's
//! `contents_density` ([`crate::hydrostatic`]); every other use is refused
//! (`LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED`). Every set and reference is judged whether or not a case uses it,
//! so a document's admissibility does not depend on which cases use what.
//!
//! [`lower`] runs first in the solve. It applies the document-level rules of
//! every 0.9.0 member ([`crate::document_members`]), the interim refusals, and
//! then removes the members no later stage reads: `condition_sets`,
//! `condition_set_ref`, `condition_use`, `spectra`, and an exactly axis-aligned
//! support `direction` (its DOF token set to that axis, §2.1). Everything after
//! it is today's pipeline applied to the lowered model.
pub use open_pipe_stress_canonical_json::records::operating_conditions::*;
use crate::{Diagnostic, PreviewModel, PreviewPrimitiveLoad};
mod codes;
pub mod resolution;

/// A test case on the pressure-free route (DEL-05-01 REQ-014), refused by name.
pub use crate::hydrostatic::LOAD_CASE_TEST_CONDITION_PRESSURE_FREE;

/// What the lowering decides about a model, without changing it: the
/// diagnostics it adds, whether a document-level rule refused the document, and
/// the PF resolution plan, present only when the lowering refuses nothing (so a
/// refused document never carries part of the generated records). [`lower`]
/// (the solve and its pre-formation checks) and [`preview_operating_conditions`]
/// (the read-only preview) both take this one judgement, so they cannot differ.
pub(crate) struct Judgement {
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) document_refused: bool,
    pub(crate) plan: Option<resolution::ResolutionPlan>,
    /// The hydrostatic test cases' contents resolution, present only when the
    /// lowering refuses nothing; the solve applies it after checking the applied
    /// self-weight against its model (`hydrostatic::apply_contents`).
    pub(crate) test_contents: Vec<crate::hydrostatic::ContentsResolution>,
}

/// §1.3 and §1.5 on a model it reads only: the document-level rules of every
/// 0.9.0 member, the PF resolution of each case's `condition_use` (S2,
/// [`resolution`]) and the remaining interim refusals.
pub(crate) fn judge(model: &PreviewModel) -> Judgement {
    let found = crate::document_members::model_findings(model);
    if !found.is_empty() {
        return Judgement {
            diagnostics: found.into_vec().into_iter().map(|finding| crate::diag(&finding.id, finding.code, "blocking", finding.message, finding.refs)).collect(),
            document_refused: true,
            plan: None,
            test_contents: Vec::new(),
        };
    }
    let mut diagnostics = Vec::new();
    let exact = !crate::replaying() || model.pressure_contract.is_some();
    // The PF resolution (§1.5), read-only; the exact route's is S4's.
    #[cfg(not(any(test, swbpipe_replay)))]
    let planned: Option<resolution::ResolutionPlan> = None;
    #[cfg(any(test, swbpipe_replay))]
    let planned = if exact {
        None
    } else {
        match resolution::plan(model) {
            Ok(planned) => Some(planned),
            Err(refusals) => {
                diagnostics.extend(refusals);
                None
            }
        }
    };
    for case in &model.load_cases {
        // DEL-05-01 REQ-014: on the exact route a case's condition use is
        // admitted only as a hydrostatic test case's contents selection.
        if exact && !crate::hydrostatic::admits_exact_use(case) {
            diagnostics.push(crate::diag(&format!("diagnostic:load-case:{}:condition-use", crate::stable_suffix(&case.id)),
                LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED, "blocking",
                if model.pressure_contract.is_none() {
                    format!("load case `{}` uses operating conditions that the exact route cannot yet resolve, so nothing is solved", case.id)
                } else {
                    format!("load case `{}` uses operating conditions on a document with a pressure contract; the exact route resolves only a hydrostatic test case's contents_density, so nothing is solved", case.id)
                },
                vec![case.id.clone()]));
        }
    }
    // The hydrostatic test cases (DEL-05-01 REQ-014; DEL-04-07 REQ-011): their
    // refusals by name, and the contents resolution the solve applies.
    let test_contents = crate::hydrostatic::judge(model, &mut diagnostics);
    crate::document_members::interim_support_refusals(model, &mut diagnostics);
    crate::document_members::interim_exact_combination_refusals(model, &mut diagnostics);
    let refused = crate::has_blocking(&diagnostics);
    let plan = planned.filter(|_| !refused);
    let test_contents = if refused { Vec::new() } else { test_contents };
    Judgement { diagnostics, document_refused: false, plan, test_contents }
}

/// §1.5: the lowering. It runs first in the solve, before `validate_profile`:
/// it takes [`judge`]'s diagnostics, applies its plan when there is one, and then
/// removes every member no later stage reads. A document refused by a
/// document-level rule keeps its members; nothing after the refusal solves it.
/// Returns the added weights it appended, as (case index, load id): the
/// seismic model-check warning names exactly these as a condition's added
/// weight (DEL-05-01 REQ-008), whatever an authored load's id or provenance.
pub(crate) fn lower(model: &mut PreviewModel, diagnostics: &mut Vec<Diagnostic>) -> Vec<(usize, String)> {
    let judged = judge(model);
    diagnostics.extend(judged.diagnostics);
    if judged.document_refused {
        return Vec::new();
    }
    let added = judged.plan.map(|planned| planned.apply(model)).unwrap_or_default();
    model.test_contents = judged.test_contents;
    // The members no later stage reads.
    model.condition_sets.clear();
    model.spectra.clear();
    for pipe in &mut model.pipe_segments {
        pipe.condition_set_ref = None;
    }
    for case in &mut model.load_cases {
        case.condition_use = None;
    }
    crate::document_members::lower_axis_aligned_directions(model);
    added
}

/// The `document_kind` of [`preview_operating_conditions`]'s report.
pub const OPERATING_CONDITION_PREVIEW_DOCUMENT_KIND: &str = "openpipestress.operating_condition_preview";

fn generated_record(load: &PreviewPrimitiveLoad) -> serde_json::Value {
    let target = match &load.target {
        crate::LoadTargetInput::Element { pipe } => serde_json::json!({"type": "element", "pipe": pipe}),
        // The resolution generates element records only.
        other => serde_json::json!(format!("{other:?}")),
    };
    serde_json::json!({
        "id": load.id, "category": load.category, "target": target, "direction": load.direction,
        "magnitude": {"value": load.magnitude.value, "unit": load.magnitude.unit},
        "dimension": load.dimension, "provenance": load.provenance,
    })
}

/// The read-only preview of a model document's operating-condition resolution
/// (DEL-02-01 Design `model-document-0.9.0.md` §4.2): the document is read
/// through the solve's own request parse, judged by the lowering's own
/// [`judge`], and reported without changing it. With `resolved: true` the
/// cases list exactly the records the solve's lowering appends, in its order
/// (generated thermal, then added-weight records, and the resolved wind-exposed
/// pipe ids). A valid document with no condition use resolves to a no-op on
/// either route. The solve's namespace checks run before judgement here, so
/// retired/unsupported versions, wrong document kinds and invalid pressure
/// contracts cannot report a successful resolution. A refused preview lists no
/// generated records and names its diagnostics, or the request parse's text in
/// `refusal`. Later physical validation and formation do not run; `resolved`
/// reports condition resolution, never that the model can solve.
pub fn preview_operating_conditions(model_document: &serde_json::Value) -> serde_json::Value {
    let request = serde_json::json!({"model": model_document, "materials": []});
    let refusal = |text: String| serde_json::json!({
        "document_kind": OPERATING_CONDITION_PREVIEW_DOCUMENT_KIND, "resolved": false, "refusal": text,
        "cases": [], "diagnostics": [],
    });
    if let Some(text) = crate::model_fields::unknown_field_refusal(&request) {
        return refusal(text);
    }
    let parsed = match crate::source_receipt::CapturedInvocation::parse(request, crate::PreviewSolverMode::default()) {
        Ok((parsed, _)) => parsed,
        Err(error) => return refusal(error.0),
    };
    // Parsing establishes the wire shape, not the current model namespace.
    // Reuse the solve's version/pressure-contract checks; this does not move
    // their position in the solve or change any existing mechanics result.
    let mut namespace = Vec::new();
    crate::pressure_runtime::validate_profile(&parsed.model, &mut namespace);
    if parsed.model.document_kind != "openpipestress.product_preview.model" {
        namespace.push(crate::diag(
            "diagnostic:physics:document-kind", "PREVIEW_DOCUMENT_KIND_INVALID", "blocking",
            "physics adapter requires an openpipestress.product_preview.model document",
            vec!["model".to_string()],
        ));
    }
    if parsed.model.schema_version.is_empty() {
        namespace.push(crate::diag(
            "diagnostic:physics:schema-version", "PREVIEW_SCHEMA_VERSION_MISSING", "blocking",
            "preview model requires an explicit schema version", vec!["model".to_string()],
        ));
    }
    if crate::has_blocking(&namespace) {
        return serde_json::json!({
            "document_kind": OPERATING_CONDITION_PREVIEW_DOCUMENT_KIND,
            "resolved": false, "cases": [], "diagnostics": namespace,
        });
    }
    let judged = judge(&parsed.model);
    let cases: Vec<serde_json::Value> = judged.plan.iter().flat_map(|plan| plan.cases.iter()).map(|case| serde_json::json!({
        "case_id": case.case_id,
        "generated_primitive_loads": case.temperatures.iter().chain(&case.added_weights).map(generated_record).collect::<Vec<_>>(),
        "wind_exposed_pipe_refs": case.wind_exposed_pipe_refs,
    })).collect();
    serde_json::json!({
        "document_kind": OPERATING_CONDITION_PREVIEW_DOCUMENT_KIND,
        "resolved": !judged.document_refused && !crate::has_blocking(&judged.diagnostics),
        "cases": cases,
        "diagnostics": judged.diagnostics,
    })
}
