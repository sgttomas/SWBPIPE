//! C1 slice 2: the summary tables of a held result (DEL-04-05
//! `c1-native-custody-plan.md`, slice 2), ported from the TypeScript builders
//! that remain their oracle until the webview switches (slice 4):
//!
//! | Table | Builder (apps/desktop/src/features) |
//! |---|---|
//! | `support_load_cases`, `support_load_summaries` | `results/supportLoadSummary.ts` |
//! | `displacement_extremes` | `results/displacementExtremes.ts` (`buildDisplacementExtremes`) |
//! | `stress_ratio` (emitted stress groups) | `results/stressRatioTable.ts` (`buildStressRatioTable` without a rule-check run) |
//! | `component_bodies` | `results/componentBody.ts` (`componentBodies`) |
//! | `key_results` | `results/keyResults.ts` (`buildKeyResults` without a rule-check run; no `standingText`) |
//! | `support_state_row_standings` | `results/keyResults.ts` (`supportStateRowStandings`) |
//! | each summary value's standing | `results/summaryStanding.ts` (`summaryStanding`, `summaryStandingLine`) |
//! | `overlay_cases`, `colour_quantities` | `viewport/resultColourOverlay.ts` (`resultOverlayCases`, `availableResultColourQuantities` without a ratio table) |
//! | `results_panel` | `results/ResultsPanel.tsx` (`countResultFamilies`, `countResultFrames`), `results/resultsNavigator.ts` (`navigatorCases`) |
//!
//! Each port reads the parsed envelope as the TypeScript reads `JSON.parse`'s
//! output: absent and `null` members are told apart, comparisons are strict,
//! a tie keeps the first row, strings sort by UTF-16 code units, and nothing
//! is computed from a value except comparisons and magnitudes (no new
//! engineering quantity, unit conversion or rounding). Values, units and row
//! ids are copied unchanged. A table's shape is the builder's output shape,
//! so the parity leg (`resultSummaryParity.test.ts`) compares them directly.
//!
//! Not here, because they are session state or user choice rather than rows:
//! the rule-check run's groups and ratios (they look rows up by id: slice 3),
//! the numerical health's presentation text (`standingText`), and the
//! viewport overlays' per-choice drawing, which read the display planes
//! (`result_planes`).
use serde_json::{json, Map, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

pub(crate) const RANGE_ENVELOPE_BASIS: &str = "explicit_user_range_envelope";
/// RT-A4 (DEL-05-02 `absolute-sum-srss-combinations.md` §4; `resultColourOverlay.ts`): an
/// absolute sum or SRSS is an unsigned value over its terms, and decision OQ-1's mechanics rows
/// are a solved state plus derived differences or bounds; neither is one solved state either.
pub(crate) const ABSOLUTE_SUM_BASIS: &str = "explicit_user_absolute_sum";
pub(crate) const SRSS_BASIS: &str = "explicit_user_srss";
const SOLVED_STATE_PLUS_INCREMENTS_SIGN: &str =
    "positive value follows explicit user linear combination of matching source result sign conventions; a solved state plus derived differences or bounds; not an equilibrium state";
const ABSOLUTE_SUM_SIGN: &str = "unsigned value: the absolute sum of |factor × source result| over explicit user terms; not an equilibrium state";
const SRSS_SIGN: &str = "unsigned value: the square root of the sum of squares of factor × source result over explicit user terms; not an equilibrium state";
/// The range-envelope sign convention's fixed part, after its mode token.
const RANGE_ENVELOPE_SIGN_SUFFIX: &str =
    " mode-selected source result across explicit user range-envelope operands and keeps that source result sign convention";
pub(crate) const NOTE_RANGE_ENVELOPE: &str = "range envelope";

/// `derivedRowNote(row)`: what a row is when it is not one solved state, as its own metadata
/// states it. A combination row is recognized by its sign convention as well as by its basis.
pub(crate) fn derived_row_note(row: &Value) -> Option<&'static str> {
    let basis = meta(row, "basis");
    let sign = str_of(meta(row, "sign_convention"));
    let combination = is_str(row.get("basis_ref").and_then(|basis| basis.get("ref_type")), "combination");
    if is_str(basis, RANGE_ENVELOPE_BASIS) || (combination && sign.is_some_and(|s| s.starts_with("value is the ") && s.ends_with(RANGE_ENVELOPE_SIGN_SUFFIX))) {
        return Some(NOTE_RANGE_ENVELOPE);
    }
    if is_str(basis, ABSOLUTE_SUM_BASIS) || (combination && sign == Some(ABSOLUTE_SUM_SIGN)) {
        return Some("absolute sum, unsigned");
    }
    if is_str(basis, SRSS_BASIS) || (combination && sign == Some(SRSS_SIGN)) {
        return Some("SRSS, unsigned");
    }
    (sign == Some(SOLVED_STATE_PLUS_INCREMENTS_SIGN)).then_some("solved state plus derived bounds")
}

/// Operating-case slice 1b (DEL-05-02 `operating-case.md` §1.3 c5, §5 B option 3):
/// `OPERATING_MINUS_SUSTAINED_SIGN` of `resultColourOverlay.ts`, the sign convention a subtraction
/// declaring `difference_basis = "operating_minus_sustained"` states. Its rows are a signed
/// difference of two independently solved states, as a plain subtraction's are, so
/// [`derived_row_note`] does not name them (they are drawn, counted and summarized as a plain
/// subtraction's); only the navigator names them ([`declared_difference_note`]).
const OPERATING_MINUS_SUSTAINED_SIGN: &str = "positive value follows explicit user result-state subtraction (minuend minus subtrahend) of matching source result sign conventions; operating minus sustained difference: a signed difference of two independently solved states, each using its own reported support state and carrying its own numerical standing under the static, history-free friction model; derived from case results; not an equilibrium state";
pub(crate) const NOTE_OPERATING_MINUS_SUSTAINED: &str = "operating minus sustained difference";

/// `declaredDifferenceNote(row)`: the navigator's name for a declared operating comparison's
/// rows (a combination row stating [`OPERATING_MINUS_SUSTAINED_SIGN`] exactly), or None.
pub(crate) fn declared_difference_note(row: &Value) -> Option<&'static str> {
    let combination = is_str(row.get("basis_ref").and_then(|basis| basis.get("ref_type")), "combination");
    (combination && str_of(meta(row, "sign_convention")) == Some(OPERATING_MINUS_SUSTAINED_SIGN)).then_some(NOTE_OPERATING_MINUS_SUSTAINED)
}

/// `combinationNotes(rows)`: each combination's note, from the first of its rows that states
/// one, keyed by `basisKey`.
pub(crate) fn combination_notes(rows: &[Value]) -> HashMap<String, &'static str> {
    let mut notes = HashMap::new();
    for row in rows {
        let basis = row.get("basis_ref");
        if !is_str(basis.and_then(|basis| basis.get("ref_type")), "combination") {
            continue;
        }
        if let (Some(key), Some(note)) = (basis_key(basis), derived_row_note(row)) {
            notes.entry(key).or_insert(note);
        }
    }
    notes
}

/// `isOneSolvedState(row, rows)`, the result's combination notes given.
pub(crate) fn is_one_solved_state(row: &Value, notes: &HashMap<String, &'static str>) -> bool {
    if derived_row_note(row).is_some() {
        return false;
    }
    let basis = row.get("basis_ref");
    !is_str(basis.and_then(|basis| basis.get("ref_type")), "combination") || !basis_key(basis).is_some_and(|key| notes.contains_key(&key))
}
pub(crate) const REACTION_COMPONENT_KIND: &str = "support_reaction_component_v2";
pub(crate) const REACTION_FORCE_MAGNITUDE_KIND: &str = "support_reaction_force_magnitude_v2";
pub(crate) const REACTION_MOMENT_MAGNITUDE_KIND: &str = "support_reaction_moment_magnitude_v2";
pub(crate) const SUPPORT_STATE_ROW_KIND: &str = "nonlinear_support_active_set_state_code";
/// `supportLoadSummary.ts` `SUPPORT_ALONG_DIRECTION_KIND`: S-K1's along-direction reaction (R-6/R-7).
pub(crate) const SUPPORT_ALONG_DIRECTION_KIND: &str = "support_reaction_along_direction_v1";
/// `supportLoadSummary.ts` `SUPPORT_ALONG_MULTIPLE`.
const SUPPORT_ALONG_MULTIPLE: &str = "more than one along-direction row was emitted for this case; none is listed";
const SUPPORT_LOAD_FRAME: &str = "global";
const MECHANICS_SOLVED: &str = "MECHANICS_SOLVED";

// ---------------------------------------------------------------------------
// JavaScript's reading of a parsed JSON value
// ---------------------------------------------------------------------------

/// `row.metadata?.[key]`: absent unless the metadata is an object holding the key.
pub(crate) fn meta<'a>(row: &'a Value, key: &str) -> Option<&'a Value> {
    row.get("metadata").and_then(|metadata| metadata.get(key))
}

/// `Number.isFinite(value)`: a JSON number (serde_json reads none that is not finite).
pub(crate) fn finite(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64(),
        _ => None,
    }
}

/// JavaScript truthiness.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// `value === text`.
fn is_str(value: Option<&Value>, text: &str) -> bool {
    matches!(value, Some(Value::String(s)) if s == text)
}

/// `typeof value === "string" ? value : null`.
fn str_of(value: Option<&Value>) -> Option<&str> {
    match value {
        Some(Value::String(text)) => Some(text),
        _ => None,
    }
}

/// `Number.prototype.toString()` (radix 10).
pub(crate) fn js_number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x < 0.0 {
        return format!("-{}", js_number(-x));
    }
    // Rust's `{:e}` writes the shortest digits that read back to `x`, as the
    // ECMAScript algorithm chooses them.
    let text = format!("{x:e}");
    let (mantissa, exponent) = text.split_once('e').expect("{:e} has an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exponent.parse::<i32>().expect("an integer exponent") + 1;
    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n - 1 >= 0 { '+' } else { '-' };
        let exp = (n - 1).abs();
        if k == 1 {
            format!("{digits}e{sign}{exp}")
        } else {
            format!("{}.{}e{sign}{exp}", &digits[..1], &digits[1..])
        }
    }
}

/// `String(value)`, as a template literal writes it (`undefined` when absent).
pub(crate) fn js_string(value: Option<&Value>) -> Cow<'_, str> {
    match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(flag)) => flag.to_string().into(),
        Some(Value::Number(number)) => js_number(number.as_f64().unwrap_or(f64::NAN)).into(),
        Some(Value::String(text)) => Cow::Borrowed(text),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => Cow::Borrowed(""),
                other => js_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(",")
            .into(),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// A value as a `Map` or `Set` key, or under `===`: strings by content,
/// numbers by value (0 and -0 alike), objects and arrays by identity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum JsKey<'a> {
    Undefined,
    Null,
    Bool(bool),
    Number(u64),
    String(&'a str),
    Identity(usize),
}

impl std::hash::Hash for JsKey<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            JsKey::Undefined => state.write_u8(0),
            JsKey::Null => state.write_u8(1),
            JsKey::Bool(flag) => {
                state.write_u8(2);
                flag.hash(state);
            }
            JsKey::Number(bits) => {
                state.write_u8(3);
                bits.hash(state);
            }
            JsKey::String(text) => {
                state.write_u8(4);
                text.hash(state);
            }
            JsKey::Identity(address) => {
                state.write_u8(5);
                address.hash(state);
            }
        }
    }
}

pub(crate) fn js_key(value: Option<&Value>) -> JsKey<'_> {
    match value {
        None => JsKey::Undefined,
        Some(Value::Null) => JsKey::Null,
        Some(Value::Bool(flag)) => JsKey::Bool(*flag),
        Some(Value::Number(number)) => {
            let x = number.as_f64().unwrap_or(f64::NAN);
            JsKey::Number(if x == 0.0 { 0.0f64.to_bits() } else { x.to_bits() })
        }
        Some(Value::String(text)) => JsKey::String(text),
        Some(other) => JsKey::Identity(other as *const Value as usize),
    }
}

/// UTF-16 code unit order: JavaScript's string comparison and default sort.
pub(crate) fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `[...values].sort()` of distinct values: by their string forms in UTF-16
/// order, `undefined` last.
fn js_default_sort<'a>(values: &mut [Option<&'a Value>]) {
    values.sort_by(|a, b| match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        (_, None) => std::cmp::Ordering::Less,
        (Some(_), Some(_)) => utf16_cmp(&js_string(*a), &js_string(*b)),
    });
}

/// `array.join(", ")`: `null` and `undefined` as empty.
fn js_join(values: &[Option<&Value>]) -> String {
    values
        .iter()
        .map(|value| match value {
            None | Some(Value::Null) => Cow::Borrowed(""),
            other => js_string(*other),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Distinct values in first-seen order, as a `Set` keeps them.
fn distinct<'a>(values: impl IntoIterator<Item = Option<&'a Value>>) -> Vec<Option<&'a Value>> {
    let mut seen = HashSet::new();
    values.into_iter().filter(|value| seen.insert(js_key(*value))).collect()
}

/// JavaScript's `String.prototype.trim` white space: WhiteSpace and LineTerminator.
pub(crate) fn js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
            | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// An object from members, leaving out the absent ones (as `JSON.stringify`
/// leaves out `undefined`).
fn object<'a>(members: impl IntoIterator<Item = (&'static str, Option<Value>)>) -> Value {
    let mut map = Map::new();
    for (key, value) in members {
        if let Some(value) = value {
            map.insert(key.into(), value);
        }
    }
    Value::Object(map)
}

fn copied(value: Option<&Value>) -> Option<Value> {
    value.cloned()
}

fn array(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// `value || fallback`.
fn or<'a>(value: Option<&'a Value>, fallback: Option<&'a Value>) -> Option<&'a Value> {
    if truthy(value) {
        value
    } else {
        fallback
    }
}

/// `basisKey(basis)`: `ref_type:ref_id` of a truthy basis, else none.
pub(crate) fn basis_key(basis: Option<&Value>) -> Option<String> {
    truthy(basis).then(|| {
        let basis = basis.expect("truthy");
        format!("{}:{}", js_string(basis.get("ref_type")), js_string(basis.get("ref_id")))
    })
}

fn result_solved(source: &Value) -> bool {
    is_str(source.get("status").and_then(|status| status.get("mechanics")), MECHANICS_SOLVED)
}

pub(crate) fn rows(source: &Value) -> &[Value] {
    array(source.get("results"))
}

// ---------------------------------------------------------------------------
// The reader's standing and the numerical health, as the overlays read them
// ---------------------------------------------------------------------------

const HEALTH_STATES: [&str; 5] = ["checks_passed", "sensitive", "quality_unresolved", "solve_failed", "not_assessed"];
const HEALTH_ROUTES: [&str; 4] = ["generic", "pressure_source", "retained", "unsupported"];
const CAUSE_KINDS: [&str; 8] = [
    "conditioning",
    "load_fidelity",
    "formation",
    "formation_recovery",
    "curved_bend_short",
    "recovery_basis_unqualified",
    "mechanism",
    "negative_energy",
];

/// The parts of `numericalHealthView` the tables read: whether rows carry
/// badges (the generic route), each case's and admitted combination's state, and
/// each admitted combination's load cases.
#[derive(Debug)]
pub(crate) struct HealthView {
    row_badges: bool,
    cases: HashMap<String, &'static str>,
    /// Each case's `record_eligible` (the reader's case check, through the projection).
    records: HashMap<String, bool>,
    combinations: HashMap<String, &'static str>,
    combination_cases: HashMap<String, Vec<String>>,
}

impl HealthView {
    /// Whether the reader's case check accepts a case's record (`reader_verdict.rs`
    /// `ordinary_case_records`, carried per case by the projection;
    /// `numericalHealth.ts` `recordAccepted`).
    fn record_accepted(&self, case_id: &str) -> bool {
        self.records.get(case_id) == Some(&true)
    }
}

/// `ResultOverlayStanding`: the reader's numerical standing of the result and
/// the health view of it, if any, with the reader's standing findings the
/// health was read with (the health view's `findings`).
#[derive(Debug)]
pub(crate) struct Standing {
    pub(crate) eligible: bool,
    pub(crate) health: Option<HealthView>,
    pub(crate) findings: Vec<String>,
}

/// `numericalHealthView(parseNumericalHealth(value), …)`'s existence and the
/// states it reads: none for anything `parseNumericalHealth` refuses, and for
/// the retained and unsupported routes.
pub(crate) fn health_view(value: &Value) -> Option<HealthView> {
    fn field<'a>(o: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
        o.get(key)
    }
    fn nonempty(value: Option<&Value>) -> Option<&str> {
        str_of(value).filter(|s| !s.is_empty())
    }
    fn str_or_null(value: Option<&Value>) -> Option<()> {
        match value? {
            Value::Null => Some(()),
            other => nonempty(Some(other)).map(drop),
        }
    }
    fn state(value: Option<&Value>) -> Option<&'static str> {
        let text = str_of(value)?;
        HEALTH_STATES.iter().copied().find(|s| *s == text)
    }
    fn num_or_null(value: Option<&Value>) -> Option<Option<f64>> {
        match value? {
            Value::Null => Some(None),
            Value::Number(n) => n.as_f64().map(Some),
            _ => None,
        }
    }
    fn location(value: &Value) -> Option<()> {
        let o = value.as_object()?;
        match str_of(field(o, "kind"))? {
            "node_dof" => nonempty(field(o, "node")).and(nonempty(field(o, "dof"))).map(drop),
            "ref" => nonempty(field(o, "ref")).map(drop),
            "text" => nonempty(field(o, "text")).map(drop),
            _ => None,
        }
    }
    fn cause(value: &Value) -> Option<()> {
        let o = value.as_object()?;
        let kind = str_of(field(o, "kind"))?;
        CAUSE_KINDS.contains(&kind).then_some(())?;
        str_or_null(field(o, "diagnostic_id"))?;
        field(o, "locations")?.as_array()?.iter().try_for_each(location)
    }
    let o = value.as_object()?;
    let route = str_of(field(o, "route")).filter(|r| HEALTH_ROUTES.contains(r))?;
    let verdict_only = field(o, "verdict_only")?.as_bool()?;
    if verdict_only && route != "generic" {
        return None;
    }
    let mut cases = HashMap::new();
    let mut records = HashMap::new();
    for case in field(o, "cases")?.as_array()? {
        let c = case.as_object()?;
        let id = nonempty(field(c, "case_id"))?;
        let s = state(field(c, "state"))?;
        str_or_null(field(c, "code"))?;
        str_or_null(field(c, "integrity_diagnostic_id"))?;
        // The projection's rcond is 0 < rcond <= 1 (its parse refuses any other);
        // the webview prints its figure from it, so any other value is refused here.
        if let Some(rcond) = num_or_null(field(c, "rcond"))? {
            if !(rcond > 0.0 && rcond <= 1.0) {
                return None;
            }
        }
        field(c, "conditioning_sensitive")?.as_bool()?;
        field(c, "causes")?.as_array()?.iter().try_for_each(cause)?;
        records.insert(id.to_string(), field(c, "record_eligible")?.as_bool()?);
        if cases.insert(id.to_string(), s).is_some() {
            return None;
        }
    }
    let mut combinations = HashMap::new();
    let mut combination_cases = HashMap::new();
    let mut ids = HashSet::new();
    for combination in field(o, "combinations")?.as_array()? {
        let m = combination.as_object()?;
        let id = nonempty(field(m, "combination_id"))?;
        let s = match field(m, "state")? {
            Value::Null => None,
            other => Some(state(Some(other))?),
        };
        let members = field(m, "cases")?.as_array()?.iter().map(|c| nonempty(Some(c)).map(str::to_string)).collect::<Option<Vec<_>>>()?;
        let withheld = field(m, "withheld")?.as_bool()?;
        if !ids.insert(id.to_string()) {
            return None;
        }
        // A withheld combination, or one with no state, gets no view entry.
        if let (false, Some(s)) = (withheld, s) {
            combinations.insert(id.to_string(), s);
            combination_cases.insert(id.to_string(), members);
        }
    }
    (route == "generic" || route == "pressure_source").then(|| HealthView { row_badges: route == "generic", cases, records, combinations, combination_cases })
}

/// `rowHealthState(health, { basis_ref })`.
fn row_health_state(health: &HealthView, basis: Option<&Value>) -> Option<&'static str> {
    if !health.row_badges || !truthy(basis) {
        return None;
    }
    let basis = basis.expect("truthy");
    let id = str_of(basis.get("ref_id"))?;
    match str_of(basis.get("ref_type")) {
        Some("load_case") => health.cases.get(id).copied(),
        Some("combination") => health.combinations.get(id).copied(),
        _ => None,
    }
}

/// `overlayMayShowRow(standing, { basis_ref })`.
pub(crate) fn overlay_may_show(standing: Option<&Standing>, basis: Option<&Value>) -> bool {
    let Some(standing) = standing else { return false };
    let Some(health) = standing.health.as_ref().filter(|_| standing.eligible) else { return false };
    !health.row_badges || row_health_state(health, basis) == Some("checks_passed")
}

// ---------------------------------------------------------------------------
// A summary value's standing (`summaryStanding.ts`, DEL-07-05 REQ-019)
// ---------------------------------------------------------------------------

const SUMMARY_COMBINATION_NOT_ASSESSED: &str = "Numerical health: not assessed (the numerical health gives this combination no state)";
const SUMMARY_COMBINATION_NOT_ASSESSED_SHORT: &str = "not assessed (no state given)";
const SUMMARY_STANDING_UNAVAILABLE: &str =
    "Numerical standing unavailable: no numerical health is available for this result, so its values are historical.";
const SUMMARY_STANDING_UNAVAILABLE_SHORT: &str = "standing unavailable; historical";
const SUMMARY_RESULT_ELIGIBLE: &str =
    "Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.";
/// For a case the health view does not hold as recovered: an ordinary companion of a mixed run, or a
/// combination.
const SUMMARY_RESULT_ELIGIBLE_NOT_RECOVERED: &str = "Result standing: numerically eligible.";
const SUMMARY_RESULT_ELIGIBLE_SHORT: &str = "result numerically eligible";
/// The two reader findings a result's cases can account for (DEL-07-05 REQ-023,
/// `numericalHealth.ts`); every other finding is of the whole result.
const NOT_QUALIFIED_FINDING: &str = "NUMERICAL_INTEGRITY_NOT_QUALIFIED";
const CASE_EVIDENCE_INCOMPLETE_FINDING: &str = "NUMERICAL_CASE_EVIDENCE_INCOMPLETE";
/// The findings a reading made without a model raises of itself (a restored run;
/// `numericalHealth.ts` `READING_WITHOUT_MODEL_FINDINGS`): the reading's, not the
/// result's. Written once here, and held by `numericalReadingCorpus.test.ts` and
/// `core/model_operations/operation_applier/tests/numerical_reading_corpus.rs`: every
/// committed result document on the ordinary routes read without a model raises
/// exactly these beyond what it raises read with its model.
pub(crate) const READING_WITHOUT_MODEL_FINDINGS: [&str; 2] = ["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"];
const SUMMARY_RECORD_NOT_ELIGIBLE_SHORT: &str = "record not numerically eligible";
/// `integrityStatus.ts` `SOURCE_RECOVERY_METHOD`.
const SOURCE_RECOVERY_METHOD: &str = "retained_source_blocks_exact_v1";
const SUMMARY_RESULT_NOT_ELIGIBLE_SHORT: &str = "result not numerically eligible";
const SUMMARY_NO_CASE_PASSED: &str = "No case here has \"solver checks found no problem\": each value is shown with its case's numerical health, and there is no value among such cases to give beside it.";

/// `SummaryStanding`: the standing JSON and whether it is one whose solver
/// checks found no problem (`checksPassed`).
#[derive(Clone, Debug)]
pub(crate) struct SummaryStanding {
    pub(crate) json: Value,
    pub(crate) checks_passed: bool,
    basis: &'static str,
    text: String,
}

fn summary_standing_of(basis: &'static str, state: Option<&str>, checks_passed: bool, text: String, short: &str) -> SummaryStanding {
    let json = json!({"basis": basis, "state": state, "checksPassed": checks_passed, "text": text, "short": short});
    SummaryStanding { json, checks_passed, basis, text }
}

fn summary_state_standing(state: &'static str) -> SummaryStanding {
    summary_standing_of("case_health", Some(state), state == "checks_passed", format!("Numerical health: {}", state_text(state)), state_text(state))
}

/// `recoveredCaseIds(result)` (`integrityStatus.ts`): the load cases whose
/// `contract_evidence.exact_cases[].recovery_method` is the producer's
/// recovery, which the health view holds as recovered (`caseRecovered`).
pub(crate) fn recovered_case_ids(source: &Value) -> HashSet<String> {
    array(source.get("contract_evidence").and_then(|e| e.get("exact_cases")))
        .iter()
        .filter(|item| is_str(item.get("recovery_method"), SOURCE_RECOVERY_METHOD))
        .filter_map(|item| str_of(item.get("load_case_id")).map(str::to_string))
        .collect()
}

/// `numericalHealthView`'s `wholeResult` (DEL-07-05 REQ-023): on the ordinary route,
/// the result is not eligible and the reader finds against it what its cases'
/// own states and records do not account for. NUMERICAL_INTEGRITY_NOT_QUALIFIED is
/// accounted for only where some case is not checks passed or has a rejected
/// record, NUMERICAL_CASE_EVIDENCE_INCOMPLETE only where some case's record is
/// rejected; every other finding is of the whole result. (Why a document cannot
/// carry either of the two otherwise: `numericalHealth.ts` `unaccountedFindings`.)
/// `standing.findings` are the result's: a restored run's reading's own are
/// already taken out (`result_summary.rs`).
fn whole_result(standing: &Standing, health: &HealthView) -> bool {
    if !health.row_badges || standing.eligible {
        return false;
    }
    let any_rejected = health.cases.keys().any(|id| !health.record_accepted(id));
    let any_not_passed = health.cases.values().any(|s| *s != "checks_passed");
    standing.findings.iter().any(|f| {
        !((f == NOT_QUALIFIED_FINDING && (any_not_passed || any_rejected)) || (f == CASE_EVIDENCE_INCOMPLETE_FINDING && any_rejected))
    })
}

/// A case whose own record the reader does not find eligible (`summaryStanding.ts`
/// `caseRecordNotEligibleText`).
fn record_not_eligible() -> SummaryStanding {
    summary_standing_of(
        "case_health",
        Some("not_eligible"),
        false,
        format!("Numerical standing: this case's record is not numerically eligible ({CASE_EVIDENCE_INCOMPLETE_FINDING})."),
        SUMMARY_RECORD_NOT_ELIGIBLE_SHORT,
    )
}

/// `summaryStanding(standing, basis)`: the case's stated health on the ordinary
/// routes (`statedCase`, REQ-023: its own state, a combination's, or not assessed
/// where the health gives none; "not numerically eligible" where the reader's case
/// check rejects its record, a combination's taken from any of its load cases); the
/// result's standing and findings on the pressure-source route (that the values are
/// the producer's recovery only of a load case in `recovered`), and on an ordinary
/// route where a finding of the whole result is why the result is not eligible
/// (`whole_result`); unavailable with no health view.
pub(crate) fn summary_standing(standing: Option<&Standing>, basis: Option<&Value>, recovered: &HashSet<String>) -> SummaryStanding {
    let Some((standing, health)) = standing.and_then(|s| s.health.as_ref().map(|h| (s, h))) else {
        return summary_standing_of("unavailable", None, false, SUMMARY_STANDING_UNAVAILABLE.into(), SUMMARY_STANDING_UNAVAILABLE_SHORT);
    };
    let not_eligible = || {
        let findings = if standing.findings.is_empty() { "no finding stated".to_string() } else { standing.findings.join(", ") };
        summary_standing_of("result_standing", None, false, format!("Result standing: not numerically eligible ({findings})."), SUMMARY_RESULT_NOT_ELIGIBLE_SHORT)
    };
    if !health.row_badges {
        if !standing.eligible {
            return not_eligible();
        }
        let is_recovered = basis.is_some_and(|b| is_str(b.get("ref_type"), "load_case") && str_of(b.get("ref_id")).is_some_and(|id| recovered.contains(id)));
        let text = if is_recovered { SUMMARY_RESULT_ELIGIBLE } else { SUMMARY_RESULT_ELIGIBLE_NOT_RECOVERED };
        return summary_standing_of("result_standing", None, true, text.into(), SUMMARY_RESULT_ELIGIBLE_SHORT);
    }
    // REQ-023: a finding of the whole result is why the result is not eligible; every value carries it.
    if whole_result(standing, health) {
        return not_eligible();
    }
    let id = basis.and_then(|b| str_of(b.get("ref_id")));
    match basis.and_then(|b| str_of(b.get("ref_type"))) {
        Some("combination") => match id.and_then(|id| health.combinations.get(id).copied().map(|s| (id, s))) {
            // A combination takes "not numerically eligible" from any of its load cases.
            Some((id, "checks_passed")) if health.combination_cases.get(id).is_some_and(|cases| cases.iter().any(|c| health.cases.get(c) == Some(&"checks_passed") && !health.record_accepted(c))) => record_not_eligible(),
            Some((_, state)) => summary_state_standing(state),
            None => summary_standing_of("case_health", Some("not_assessed"), false, SUMMARY_COMBINATION_NOT_ASSESSED.into(), SUMMARY_COMBINATION_NOT_ASSESSED_SHORT),
        },
        Some("load_case") => match id.and_then(|id| health.cases.get(id).copied().map(|s| (id, s))) {
            Some((id, "checks_passed")) if !health.record_accepted(id) => record_not_eligible(),
            Some((_, state)) => summary_state_standing(state),
            None => summary_state_standing("not_assessed"),
        },
        _ => summary_state_standing("not_assessed"),
    }
}

/// `summaryStandingLine(standings)`.
pub(crate) fn summary_standing_line(standings: &[&SummaryStanding]) -> Value {
    if standings.is_empty() {
        return Value::Null;
    }
    // A standing that covers the whole result (`wholeResultLine`).
    let whole = standings.iter().find_map(|s| match s.basis {
        "unavailable" => Some(s.text.clone()),
        "result_standing" if !s.checks_passed => Some(format!("{} Every value here carries this standing.", s.text)),
        _ => None,
    });
    if let Some(line) = whole {
        return json!(line);
    }
    let not_passed: Vec<&&SummaryStanding> = standings.iter().filter(|s| !s.checks_passed).collect();
    if not_passed.is_empty() {
        return Value::Null;
    }
    if not_passed.len() == standings.len() {
        return json!(SUMMARY_NO_CASE_PASSED);
    }
    let (n, total) = (not_passed.len(), standings.len());
    json!(format!(
        "{n} of {total} case{} here {} not have \"solver checks found no problem\": each value is shown with its case's numerical health, and where such a case governs a value, the value among cases with \"solver checks found no problem\" is given beside it.",
        if total == 1 { "" } else { "s" },
        if n == 1 { "does" } else { "do" }
    ))
}

pub(crate) const WITHHELD_NO_HEALTH: &str = "Withheld: numerical health is not available for this result.";
pub(crate) const WITHHELD_NOT_ELIGIBLE: &str = "Withheld: the result's numerical standing does not admit it.";
const WITHHELD_NO_STATE: &str = "Withheld: this case has no numerical health state.";

/// `NUMERICAL_HEALTH_STATE_TEXT`: the solver's `checks_passed` reads "solver
/// checks found no problem" (release exit criterion 18).
fn state_text(state: &str) -> &'static str {
    match state {
        "checks_passed" => "solver checks found no problem",
        "sensitive" => "sensitive",
        "quality_unresolved" => "quality unresolved",
        "solve_failed" => "solve failed",
        _ => "not assessed",
    }
}

/// `caseWithheldReason(standing, basis)`: the viewport overlays' rule's reason,
/// which the stress and ratio table states; the summaries withhold no case.
pub(crate) fn case_withheld_reason(standing: Option<&Standing>, basis: Option<&Value>) -> String {
    let Some(health) = standing.and_then(|s| s.health.as_ref()) else { return WITHHELD_NO_HEALTH.into() };
    if !standing.expect("has health").eligible {
        return WITHHELD_NOT_ELIGIBLE.into();
    }
    match row_health_state(health, basis) {
        Some(state) => format!("Withheld: numerical health {}.", state_text(state)),
        None => WITHHELD_NO_STATE.into(),
    }
}

// ---------------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------------

/// `SupportLoadCase`.
#[derive(Clone, Debug)]
pub(crate) struct Case<'a> {
    pub(crate) key: String,
    ref_type: &'static str,
    ref_id: Option<&'a Value>,
    /// The basis as the builders freeze it: `{ ref_type, ref_id }`.
    pub(crate) basis: Value,
    pub(crate) label: Option<Value>,
    pub(crate) envelope: bool,
    /// RT-A4: what the case is when it is not a range envelope but not one solved state either.
    pub(crate) note: Option<&'static str>,
}

impl Case<'_> {
    fn to_json(&self) -> Value {
        object([
            ("key", Some(json!(self.key))),
            ("basis", Some(self.basis.clone())),
            ("label", self.label.clone()),
            ("envelope", Some(json!(self.envelope))),
            ("note", self.note.map(|note| json!(note))),
        ])
    }
}

fn frozen_basis(ref_type: &str, ref_id: Option<&Value>) -> Value {
    object([("ref_type", Some(json!(ref_type))), ("ref_id", copied(ref_id))])
}

fn case_ref_type(basis: Option<&Value>) -> Option<&'static str> {
    match str_of(basis?.get("ref_type")) {
        Some("load_case") => Some("load_case"),
        Some("combination") => Some("combination"),
        _ => None,
    }
}

/// A `Map` of a model array's items by `id` to one member (the last item wins).
fn by_id<'a>(items: &'a [Value], member: &str) -> HashMap<JsKey<'a>, Option<&'a Value>> {
    items.iter().map(|item| (js_key(item.get("id")), item.get(member))).collect()
}

/// Load cases first, then combinations, each in first-seen order.
fn load_cases_first<T>(cases: Vec<T>, ref_type: impl Fn(&T) -> &'static str) -> Vec<T> {
    let (load, combination): (Vec<T>, Vec<T>) = cases.into_iter().partition(|case| ref_type(case) == "load_case");
    load.into_iter().chain(combination).collect()
}

/// `supportLoadCases(model, result)`.
pub(crate) fn support_load_cases<'a>(model: &'a Value, source: &'a Value) -> Vec<Case<'a>> {
    let case_labels = by_id(array(model.get("load_cases")), "label");
    let combination_labels = by_id(array(model.get("combinations")), "label");
    let mut order: Vec<Case<'a>> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for row in rows(source) {
        let basis = row.get("basis_ref");
        let Some(ref_type) = truthy(basis).then(|| case_ref_type(basis)).flatten() else { continue };
        if finite(row.get("value")).is_none() {
            continue;
        }
        let key = basis_key(basis).expect("truthy");
        let index = *seen.entry(key.clone()).or_insert_with(|| {
            let ref_id = basis.and_then(|b| b.get("ref_id"));
            order.push(Case { key, ref_type, ref_id, basis: frozen_basis(ref_type, ref_id), label: None, envelope: false, note: None });
            order.len() - 1
        });
        // RT-A4: a range envelope, an absolute sum or SRSS, or a solved state plus derived bounds.
        if let Some(note) = derived_row_note(row) {
            order[index].envelope = true;
            if note != NOTE_RANGE_ENVELOPE && order[index].note.is_none() {
                order[index].note = Some(note);
            }
        }
    }
    for case in &mut order {
        let labels = if case.ref_type == "load_case" { &case_labels } else { &combination_labels };
        let own = labels.get(&js_key(case.ref_id)).copied().flatten();
        case.label = if truthy(own) {
            Some(json!(format!("{} ({})", js_string(own), js_string(case.ref_id))))
        } else {
            copied(case.ref_id)
        };
    }
    load_cases_first(order, |case| case.ref_type)
}

/// `ResultOverlayCase` of `resultOverlayCases(model, result)`.
pub(crate) fn overlay_cases(model: &Value, source: &Value) -> Vec<Value> {
    let labels = by_id(array(model.get("load_cases")), "label");
    let mut seen = HashSet::new();
    let mut cases = Vec::new();
    let notes = combination_notes(rows(source));
    for row in rows(source) {
        if !drawable(row, &notes) {
            continue;
        }
        let basis = row.get("basis_ref");
        let Some(ref_type) = case_ref_type(basis) else { continue };
        let key = basis_key(basis).expect("drawable");
        if !seen.insert(key.clone()) {
            continue;
        }
        let ref_id = basis.and_then(|b| b.get("ref_id"));
        let own = (ref_type == "load_case").then(|| labels.get(&js_key(ref_id)).copied().flatten()).flatten();
        let label = if truthy(own) { Some(json!(format!("{} ({})", js_string(own), js_string(ref_id)))) } else { copied(ref_id) };
        cases.push((ref_type, object([("key", Some(json!(key))), ("basis", Some(frozen_basis(ref_type, ref_id))), ("label", label)])));
    }
    load_cases_first(cases, |case| case.0).into_iter().map(|case| case.1).collect()
}

/// `isDrawableRow(row, rows)`, the result's combination notes given.
fn drawable(row: &Value, notes: &HashMap<String, &'static str>) -> bool {
    finite(row.get("value")).is_some() && is_one_solved_state(row, notes) && basis_key(row.get("basis_ref")).is_some()
}

// ---------------------------------------------------------------------------
// Results panel
// ---------------------------------------------------------------------------

pub(crate) const FAMILIES: [&str; 8] = ["displacement", "rotation", "reaction", "force", "moment", "stress", "ratio", "other"];

/// `countResultFamilies` from each row's family (`semanticLabels(result).family`).
pub(crate) fn family_counts<'a>(total: usize, families: impl IntoIterator<Item = &'a str>) -> Value {
    let mut counts = Map::new();
    counts.insert("total".into(), json!(total));
    for family in FAMILIES {
        counts.insert(family.into(), json!(0));
    }
    for family in families {
        // A family outside the table's vocabulary has no filter; the table
        // vocabulary is fixed, so this keeps the count rather than a NaN.
        let entry = counts.entry(family.to_string()).or_insert(json!(0));
        *entry = json!(entry.as_u64().unwrap_or(0) + 1);
    }
    Value::Object(counts)
}

const UNSTATED_FRAME: &str = "unstated";

/// `countResultFrames`: counts per frame, element local and global first,
/// then the others by name, unstated last, as `[frame, count]` pairs. The
/// others' order is `localeCompare`'s; it equals UTF-16 order for frames of
/// `a`–`z` and `_` only, which every producer frame is. `others_ordered` is
/// false when another frame occurs, and the consumer sorts those.
pub(crate) fn frame_counts(source: &Value) -> Value {
    let mut counts: Vec<(&str, u64)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for row in rows(source) {
        let frame = result_frame(row);
        let at = *index.entry(frame).or_insert_with(|| {
            counts.push((frame, 0));
            counts.len() - 1
        });
        counts[at].1 += 1;
    }
    let class = |frame: &str| match frame {
        "element_local" => 0,
        "global" => 1,
        UNSTATED_FRAME => 3,
        _ => 2,
    };
    let ordered = counts.iter().all(|(frame, _)| class(frame) != 2 || frame.chars().all(|c| c == '_' || c.is_ascii_lowercase()));
    counts.sort_by(|a, b| class(a.0).cmp(&class(b.0)).then_with(|| if ordered { utf16_cmp(a.0, b.0) } else { std::cmp::Ordering::Equal }));
    json!({"counts": counts.iter().map(|(frame, count)| json!([frame, count])).collect::<Vec<_>>(), "others_ordered": ordered})
}

/// `resultFrame(item)`: the frame a row states (`metadata.coordinate_system`,
/// a string with a character that is not white space), else `unstated`.
pub(crate) fn result_frame(row: &Value) -> &str {
    match str_of(meta(row, "coordinate_system")) {
        Some(frame) if frame.chars().any(|c| !js_space(c)) => frame,
        _ => UNSTATED_FRAME,
    }
}

/// `navigatorCases(result.results)`.
pub(crate) fn navigator_cases(source: &Value) -> Vec<Value> {
    struct Entry<'a> {
        key: String,
        basis: Option<&'a Value>,
        envelope: bool,
        note: Option<&'static str>,
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for row in rows(source) {
        let basis = row.get("basis_ref").filter(|b| truthy(Some(b)));
        let key = basis_key(basis).unwrap_or_else(|| "unstated".into());
        let at = *seen.entry(key.clone()).or_insert_with(|| {
            entries.push(Entry { key, basis, envelope: false, note: None });
            entries.len() - 1
        });
        // `derivedRowNote(row) ?? declaredDifferenceNote(row)` (operating-case slice 1b).
        match derived_row_note(row).or_else(|| declared_difference_note(row)) {
            Some(NOTE_RANGE_ENVELOPE) => entries[at].envelope = true,
            Some(note) if entries[at].note.is_none() => entries[at].note = Some(note),
            _ => {}
        }
    }
    let rank = |basis: Option<&Value>| match basis {
        None => 3,
        Some(b) if is_str(b.get("ref_type"), "load_case") => 0,
        Some(b) if is_str(b.get("ref_type"), "combination") => 1,
        Some(_) => 2,
    };
    // A stable sort keeps first-seen order within a rank.
    entries.sort_by_key(|entry| rank(entry.basis));
    entries
        .into_iter()
        .map(|entry| {
            let basis = entry.basis.map(|b| object([("ref_type", copied(b.get("ref_type"))), ("ref_id", copied(b.get("ref_id")))]));
            let label = match entry.basis {
                None => "No case stated".to_string(),
                Some(b) if is_str(b.get("ref_type"), "load_case") => format!("Load case {}", js_string(b.get("ref_id"))),
                Some(b) if is_str(b.get("ref_type"), "combination") => format!("Combination {}", js_string(b.get("ref_id"))),
                Some(b) => format!("{} {}", js_string(b.get("ref_type")), js_string(b.get("ref_id"))),
            };
            let label = match (entry.envelope, entry.note) {
                (true, _) => format!("{label} (range envelope)"),
                (false, Some(note)) => format!("{label} ({note})"),
                (false, None) => label,
            };
            let mut case = json!({"key": entry.key, "basis": basis.unwrap_or(Value::Null), "envelope": entry.envelope});
            if let Some(note) = entry.note {
                case["note"] = json!(note);
            }
            case["label"] = json!(label);
            case
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Support load summary (A2)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Support,
    Node,
}

/// `SUPPORT_LOAD_COLUMNS`: (id, kind, reaction component, of), in display order.
const COLUMNS: [(&str, &str, Option<&str>, Of); 14] = [
    ("Fx", REACTION_COMPONENT_KIND, Some("Fx"), Of::Support),
    ("Fy", REACTION_COMPONENT_KIND, Some("Fy"), Of::Support),
    ("Fz", REACTION_COMPONENT_KIND, Some("Fz"), Of::Support),
    ("F", REACTION_FORCE_MAGNITUDE_KIND, None, Of::Support),
    ("Mx", REACTION_COMPONENT_KIND, Some("Mx"), Of::Support),
    ("My", REACTION_COMPONENT_KIND, Some("My"), Of::Support),
    ("Mz", REACTION_COMPONENT_KIND, Some("Mz"), Of::Support),
    ("M", REACTION_MOMENT_MAGNITUDE_KIND, None, Of::Support),
    ("ux", "global_nodal_displacement_x", None, Of::Node),
    ("uy", "global_nodal_displacement_y", None, Of::Node),
    ("uz", "global_nodal_displacement_z", None, Of::Node),
    ("rx", "global_nodal_rotation_x", None, Of::Node),
    ("ry", "global_nodal_rotation_y", None, Of::Node),
    ("rz", "global_nodal_rotation_z", None, Of::Node),
];

/// `columnOf(row)`: the column index.
fn column_of(row: &Value) -> Option<usize> {
    let kind = str_of(row.get("kind"))?;
    if kind == REACTION_COMPONENT_KIND {
        let component = str_of(meta(row, "component")).unwrap_or("");
        return COLUMNS.iter().position(|c| c.1 == REACTION_COMPONENT_KIND && c.2 == Some(component));
    }
    COLUMNS.iter().position(|c| c.1 != REACTION_COMPONENT_KIND && c.1 == kind)
}

/// `SupportLoadValue` (also `DisplacementValue`).
fn emitted_value(row: &Value, value: f64) -> Value {
    object([("value", Some(json!(value))), ("unit", copied(row.get("unit"))), ("resultId", copied(row.get("id")))])
}

/// `withheldSupportAttributions(result, case)` as (support id, reason).
fn withheld_attributions<'a>(source: &'a Value, case: &Case) -> Vec<(&'a str, String)> {
    if case.ref_type != "load_case" {
        return Vec::new();
    }
    let preview = source.get("contract_evidence").and_then(|e| e.get("preview_cases"));
    let Some(cases) = preview.and_then(Value::as_array) else { return Vec::new() };
    let entry = cases
        .iter()
        .find(|item| (item.is_object() || item.is_array()) && js_key(item.get("load_case_id")) == js_key(case.ref_id));
    let withheld = entry.and_then(|e| e.get("support_attribution")).and_then(|a| a.get("withheld"));
    array(withheld)
        .iter()
        .filter_map(|item| {
            let support = str_of(item.get("support_id"))?;
            Some((support, str_of(item.get("reason")).unwrap_or("withheld").to_string()))
        })
        .collect()
}

type ByEntity<'a> = HashMap<JsKey<'a>, HashMap<String, Vec<&'a Value>>>;

fn support_summary<'a>(
    support: &'a Value,
    model: &'a Value,
    reactions: &ByEntity<'a>,
    movements: &ByEntity<'a>,
    along: &ByEntity<'a>,
    attributions: &[HashMap<&'a str, String>],
    cases: &[Case<'a>],
    standings: &[SummaryStanding],
    any_passed: bool,
) -> Value {
    let mut sign_convention: Option<Value> = None;
    let mut rows_out = Vec::new();
    let mut in_extremes: Vec<(usize, Vec<Option<Value>>)> = Vec::new();
    let mut exclusions = (0u64, 0u64);
    for (case_index, case) in cases.iter().enumerate() {
        let empty = Vec::new();
        let reaction_rows = reactions.get(&js_key(support.get("id"))).and_then(|by| by.get(&case.key)).unwrap_or(&empty);
        let movement_rows = movements.get(&js_key(support.get("node"))).and_then(|by| by.get(&case.key)).unwrap_or(&empty);
        let attribution = support.get("id").and_then(Value::as_str).and_then(|id| attributions[case_index].get(id));
        let mut values: Vec<Option<Value>> = vec![None; COLUMNS.len()];
        let other_frame = reaction_rows.iter().find(|row| !is_str(meta(row, "coordinate_system"), SUPPORT_LOAD_FRAME));
        for row in reaction_rows.iter().chain(movement_rows) {
            let Some(column) = column_of(row) else { continue };
            let of = COLUMNS[column].3;
            if of == Of::Support && other_frame.is_some() {
                continue;
            }
            if of == Of::Node && meta(row, "coordinate_system").is_some() && !is_str(meta(row, "coordinate_system"), SUPPORT_LOAD_FRAME) {
                continue;
            }
            if values[column].is_some() {
                continue;
            }
            values[column] = Some(emitted_value(row, finite(row.get("value")).expect("indexed rows are finite")));
            if of == Of::Support && sign_convention.is_none() && is_str(row.get("kind"), REACTION_COMPONENT_KIND) && truthy(meta(row, "sign_convention")) {
                sign_convention = copied(meta(row, "sign_convention"));
            }
        }
        let absence = if attribution.is_some() && reaction_rows.is_empty() {
            Some("attribution_withheld")
        } else if other_frame.is_some() {
            Some("frame_not_global")
        } else if reaction_rows.is_empty() {
            Some("no_rows")
        } else {
            None
        };
        let detail = match absence {
            Some("attribution_withheld") => json!(attribution.expect("withheld")),
            Some("frame_not_global") => match meta(other_frame.expect("other frame"), "coordinate_system") {
                None | Some(Value::Null) => json!("none stated"),
                Some(value) => value.clone(),
            },
            _ => Value::Null,
        };
        let listed = values.iter().any(Option::is_some);
        let extremes_row = !case.envelope && listed;
        if case.envelope {
            exclusions.0 += 1;
        } else if !extremes_row {
            exclusions.1 += 1;
        }
        let mut map = Map::new();
        for (column, value) in values.iter().enumerate() {
            if let Some(value) = value {
                map.insert(COLUMNS[column].0.into(), value.clone());
            }
        }
        // S-K1 (`supportLoadSummary.ts`): one along row for the support and case is listed; more
        // than one is not resolved by choosing (none is listed, and the reason is stated).
        let along_rows = along.get(&js_key(support.get("id"))).and_then(|by| by.get(&case.key)).unwrap_or(&empty);
        let along_value = match along_rows.as_slice() {
            [row] => object([
                // Encoded as the reaction columns' values (`emitted_value`: the finite f64 `index_rows` admitted).
                ("value", Some(json!(finite(row.get("value")).expect("indexed rows are finite")))),
                ("unit", copied(row.get("unit"))),
                ("resultId", copied(row.get("id"))),
                ("signConvention", Some(meta(row, "sign_convention").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null))),
                ("derivation", Some(derived_row_note(row).map_or(Value::Null, |note| json!(note)))),
            ]),
            _ => Value::Null,
        };
        let along_detail = if along_rows.len() > 1 { json!(SUPPORT_ALONG_MULTIPLE) } else { Value::Null };
        rows_out.push(json!({
            "case": case.to_json(), "standing": standings[case_index].json,
            "reactionAbsence": absence, "reactionAbsenceDetail": detail, "values": Value::Object(map),
            "along": along_value, "alongDetail": along_detail, "inExtremes": extremes_row
        }));
        if extremes_row {
            in_extremes.push((case_index, values));
        }
    }
    let extremes: Vec<Value> = COLUMNS
        .iter()
        .enumerate()
        .map(|(column, spec)| {
            let listed: Vec<(usize, &Value)> =
                in_extremes.iter().filter_map(|(case_index, values)| values[column].as_ref().map(|v| (*case_index, v))).collect();
            extreme(spec.0, &listed, cases, standings, any_passed, |units| format!("Units differ ({units}); no extreme is formed"))
        })
        .collect();
    let boundary = support.get("boundary_association").filter(|b| truthy(Some(b)));
    let equipment = boundary.map(|b| {
        object([
            ("kind", copied(b.get("kind"))),
            ("equipmentReference", copied(b.get("equipment_reference"))),
            ("nozzleReference", Some(b.get("nozzle_reference").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null))),
        ])
    });
    let interfaces: Vec<Value> = array(model.get("equipment_interfaces"))
        .iter()
        .filter(|item| js_key(item.get("node_ref")) == js_key(support.get("node")))
        .map(|item| copied(or(item.get("label"), item.get("id"))).unwrap_or(Value::Null))
        .collect();
    object([
        ("supportId", copied(support.get("id"))),
        ("label", copied(or(support.get("label"), support.get("id")))),
        ("nodeId", copied(support.get("node"))),
        ("equipment", Some(equipment.unwrap_or(Value::Null))),
        ("equipmentInterfaces", Some(json!(interfaces))),
        ("signConvention", Some(sign_convention.unwrap_or(Value::Null))),
        ("direction", Some(stored_direction(support))),
        ("rows", Some(json!(rows_out))),
        ("extremes", Some(json!(extremes))),
        ("extremeRowCount", Some(json!(in_extremes.len()))),
        ("exclusions", Some(json!({"envelope": exclusions.0, "empty": exclusions.1}))),
    ])
}

/// `maxMinOf(listed)`: the first largest and smallest, strict comparisons.
fn max_min<'v>(listed: impl IntoIterator<Item = (usize, &'v Value)>) -> (Option<(usize, &'v Value)>, Option<(usize, &'v Value)>) {
    let mut max: Option<(f64, usize, &Value)> = None;
    let mut min: Option<(f64, usize, &Value)> = None;
    for (case_index, value) in listed {
        let x = value["value"].as_f64().expect("a listed value");
        if max.map_or(true, |m| x > m.0) {
            max = Some((x, case_index, value));
        }
        if min.map_or(true, |m| x < m.0) {
            min = Some((x, case_index, value));
        }
    }
    (max.map(|m| (m.1, m.2)), min.map(|m| (m.1, m.2)))
}

/// The largest and smallest of `listed` (case index, `{value, unit, resultId}`)
/// in order, strict comparisons, unless their units differ; each with its
/// case and its case's standing, and (`checksPassed`) the same over the cases
/// whose solver checks found no problem where `any_passed`.
fn extreme(id: &str, listed: &[(usize, &Value)], cases: &[Case], standings: &[SummaryStanding], any_passed: bool, note: impl Fn(&str) -> String) -> Value {
    let units = {
        let mut units = distinct(listed.iter().map(|(_, v)| v.get("unit")));
        js_default_sort(&mut units);
        units
    };
    let mut out = Map::new();
    out.insert("column".into(), json!(id));
    if units.len() > 1 {
        out.insert("max".into(), Value::Null);
        out.insert("min".into(), Value::Null);
        out.insert("note".into(), json!(note(&js_join(&units))));
        out.insert("checksPassed".into(), Value::Null);
        return Value::Object(out);
    }
    let with_case = |found: Option<(usize, &Value)>| {
        found.map_or(Value::Null, |(case_index, value)| {
            let mut value = value.clone();
            let case = &cases[case_index];
            value["caseKey"] = json!(case.key);
            match &case.label {
                Some(label) => value["caseLabel"] = label.clone(),
                None => drop(value.as_object_mut().map(|o| o.remove("caseLabel"))),
            }
            value["standing"] = standings[case_index].json.clone();
            value
        })
    };
    let (max, min) = max_min(listed.iter().copied());
    out.insert("max".into(), with_case(max));
    out.insert("min".into(), with_case(min));
    out.insert("note".into(), Value::Null);
    let passed = any_passed.then(|| {
        let (max, min) = max_min(listed.iter().copied().filter(|(case_index, _)| standings[*case_index].checks_passed));
        json!({"max": with_case(max), "min": with_case(min)})
    });
    out.insert("checksPassed".into(), passed.unwrap_or(Value::Null));
    Value::Object(out)
}

/// `storedDirection(support)`: the model support's stored `direction` member, as authored, when
/// it is an object whose `x`, `y` and `z` are all numbers; else null.
fn stored_direction(support: &Value) -> Value {
    match support.get("direction") {
        Some(Value::Object(direction)) => match (direction.get("x"), direction.get("y"), direction.get("z")) {
            (Some(x @ Value::Number(_)), Some(y @ Value::Number(_)), Some(z @ Value::Number(_))) => json!({"x": x, "y": y, "z": z}),
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

/// The reaction, node-movement and (S-K1) along-direction indexes, in one pass over the rows: an
/// along row goes to its own index only, never a reaction column, extreme or CSV row.
fn index_rows<'a>(source: &'a Value) -> (ByEntity<'a>, ByEntity<'a>, ByEntity<'a>) {
    let mut reactions: ByEntity = HashMap::new();
    let mut movements: ByEntity = HashMap::new();
    let mut along: ByEntity = HashMap::new();
    for row in rows(source) {
        let Some(key) = basis_key(row.get("basis_ref")) else { continue };
        if finite(row.get("value")).is_none() {
            continue;
        }
        if is_str(row.get("kind"), SUPPORT_ALONG_DIRECTION_KIND) {
            along.entry(js_key(row.get("entity_ref"))).or_default().entry(key).or_default().push(row);
            continue;
        }
        let target = column_of(row).map(|c| COLUMNS[c].3);
        let index = if target == Some(Of::Support) || is_str(row.get("kind"), REACTION_COMPONENT_KIND) {
            &mut reactions
        } else if target == Some(Of::Node) {
            &mut movements
        } else {
            continue;
        };
        index.entry(js_key(row.get("entity_ref"))).or_default().entry(key).or_default().push(row);
    }
    (reactions, movements, along)
}

fn unavailable_support_summaries(reason: &str) -> Value {
    json!({"state": "unavailable", "reason": reason, "frame": SUPPORT_LOAD_FRAME, "cases": [], "standingLine": null, "supports": []})
}

/// `buildSupportLoadSummaries({ model, result, standing })`.
pub(crate) fn support_load_summaries<'a>(model: &'a Value, source: &'a Value, cases: &[Case<'a>], standing: Option<&Standing>) -> Value {
    if !result_solved(source) {
        return unavailable_support_summaries("Mechanics not solved");
    }
    let supports = array(model.get("supports"));
    if supports.is_empty() {
        return unavailable_support_summaries("The model has no supports");
    }
    if cases.is_empty() {
        return unavailable_support_summaries("No load case or combination with result rows");
    }
    let (reactions, movements, along) = index_rows(source);
    let attributions: Vec<HashMap<&str, String>> = cases.iter().map(|case| withheld_attributions(source, case).into_iter().collect()).collect();
    let recovered = recovered_case_ids(source);
    let standings: Vec<SummaryStanding> = cases.iter().map(|case| summary_standing(standing, Some(&case.basis), &recovered)).collect();
    // The cases that can enter the extremes: the line and the second value are read over them.
    let extreme_standings: Vec<&SummaryStanding> = cases.iter().zip(&standings).filter(|(case, _)| !case.envelope).map(|(_, s)| s).collect();
    let any_passed = extreme_standings.iter().any(|s| s.checks_passed);
    json!({
        "state": "available", "reason": null, "frame": SUPPORT_LOAD_FRAME,
        "cases": cases.iter().map(Case::to_json).collect::<Vec<_>>(),
        "standingLine": summary_standing_line(&extreme_standings),
        "supports": supports.iter().map(|s| support_summary(s, model, &reactions, &movements, &along, &attributions, cases, &standings, any_passed)).collect::<Vec<_>>()
    })
}

// ---------------------------------------------------------------------------
// Displacement extremes (A8)
// ---------------------------------------------------------------------------

const DISPLACEMENT_COLUMNS: std::ops::Range<usize> = 8..14;

/// `displacementExtremes.ts` `SUPPORT_FAMILIES`, in its order (model document
/// 0.9.0 added `snubber`).
const SUPPORT_FAMILIES: [(&str, &str); 10] = [
    ("anchor", "Anchor"),
    ("guide", "Guide"),
    ("line_stop", "Line stop"),
    ("vertical_support", "Vertical support"),
    ("spring", "Spring"),
    ("variable_spring_hanger", "Variable spring hanger"),
    ("spring_hanger", "Spring hanger"),
    ("constant_effort_support", "Constant-effort support"),
    ("nonlinear", "Nonlinear support"),
    ("snubber", "Snubber"),
];

fn family_label(family: Option<&str>) -> String {
    match family {
        None => "Family not stated".into(),
        Some(family) => match SUPPORT_FAMILIES.iter().find(|f| f.0 == family) {
            Some((_, label)) => label.to_string(),
            None => format!("{} (as stated)", serde_json::to_string(family).expect("a string")),
        },
    }
}

/// `isSpringHangerSupport` (`springHangerSupport.ts`): the trimmed explicit
/// hanger type, else the trimmed family, by Rust's own `str::trim`.
fn spring_hanger(support: &Value) -> bool {
    let explicit = str_of(support.get("hanger").and_then(|h| h.get("hanger_type"))).map(str::trim).unwrap_or("");
    let hanger_type = if !explicit.is_empty() { Some(explicit) } else { str_of(support.get("family")).map(str::trim) };
    matches!(hanger_type, Some("variable_spring_hanger" | "spring_hanger" | "constant_effort_support"))
}

/// `DisplacementSupport` (`supportOf`).
fn displacement_support(support: &Value) -> (Value, Option<String>, bool) {
    let family = str_of(support.get("family")).filter(|f| !f.is_empty());
    let nonlinear = support.get("nonlinear").filter(|n| family == Some("nonlinear") && truthy(Some(n)));
    let suffix = nonlinear.map_or(String::new(), |n| {
        let parts: Vec<String> = [n.get("behavior"), n.get("dof")].into_iter().filter(|v| truthy(*v)).map(|v| js_string(v).into_owned()).collect();
        format!(" ({})", parts.join(", "))
    });
    let hanger = spring_hanger(support);
    let value = object([
        ("supportId", copied(support.get("id"))),
        ("label", copied(or(support.get("label"), support.get("id")))),
        ("family", Some(json!(family))),
        ("kindText", Some(json!(format!("{}{suffix}", family_label(family))))),
        ("hanger", Some(json!(hanger))),
    ]);
    (value, family.map(String::from), hanger)
}

fn unavailable_displacements(reason: &str) -> Value {
    json!({"state": "unavailable", "reason": reason, "cases": [], "nodes": [], "filters": [], "unusedRows": {"otherFrame": 0, "notModelNode": 0}})
}

/// `buildDisplacementExtremes({ model, result, standing })`. An absent slot
/// of a node's values is `null` (`undefined` in the builder's sparse array).
pub(crate) fn displacement_extremes<'a>(model: &'a Value, source: &'a Value, all_cases: &[Case<'a>], standing: Option<&Standing>) -> Value {
    if !result_solved(source) {
        return unavailable_displacements("Mechanics not solved");
    }
    let nodes = array(model.get("nodes"));
    if nodes.is_empty() {
        return unavailable_displacements("The model has no nodes");
    }
    let mut row_counts: HashMap<String, u64> = HashMap::new();
    let mut movement: Vec<(&Value, String, usize)> = Vec::new();
    for row in rows(source) {
        let Some(component) = column_of(row).filter(|c| DISPLACEMENT_COLUMNS.contains(c)) else { continue };
        let Some(key) = basis_key(row.get("basis_ref")) else { continue };
        if finite(row.get("value")).is_none() || case_ref_type(row.get("basis_ref")).is_none() {
            continue;
        }
        *row_counts.entry(key.clone()).or_default() += 1;
        movement.push((row, key, component - DISPLACEMENT_COLUMNS.start));
    }
    let recovered = recovered_case_ids(source);
    let mut cases: Vec<(&Case, bool)> = Vec::new();
    let mut cases_json = Vec::new();
    for case in all_cases.iter().filter(|case| row_counts.contains_key(&case.key)) {
        // Every case the result states movement rows for may be chosen, but a range envelope.
        let choosable = !case.envelope;
        let mut value = case.to_json();
        value["standing"] = summary_standing(standing, Some(&case.basis), &recovered).json;
        value["rowCount"] = json!(row_counts[&case.key]);
        value["choosable"] = json!(choosable);
        cases_json.push(value);
        cases.push((case, choosable));
    }
    if cases.is_empty() {
        return unavailable_displacements("No load case or combination with displacement or rotation rows");
    }
    let case_index: HashMap<&str, usize> = cases.iter().enumerate().map(|(i, c)| (c.0.key.as_str(), i)).collect();
    let node_index: HashMap<JsKey, usize> = nodes.iter().enumerate().map(|(i, n)| (js_key(n.get("id")), i)).collect();
    let mut values: Vec<[Vec<Value>; 6]> = nodes.iter().map(|_| std::array::from_fn(|_| vec![Value::Null; cases.len()])).collect();
    let (mut other_frame, mut not_model_node) = (0u64, 0u64);
    for (row, key, component) in movement {
        let Some(&at) = case_index.get(key.as_str()) else { continue };
        if !cases[at].1 {
            continue;
        }
        let Some(&node) = node_index.get(&js_key(row.get("entity_ref"))) else {
            not_model_node += 1;
            continue;
        };
        let frame = meta(row, "coordinate_system");
        if frame.is_some() && !is_str(frame, SUPPORT_LOAD_FRAME) {
            other_frame += 1;
            continue;
        }
        let slot = &mut values[node][component][at];
        if slot.is_null() {
            *slot = emitted_value(row, finite(row.get("value")).expect("finite"));
        }
    }
    let mut supports_by_node: HashMap<JsKey, Vec<(Value, Option<String>, bool)>> = HashMap::new();
    for support in array(model.get("supports")) {
        supports_by_node.entry(js_key(support.get("node"))).or_default().push(displacement_support(support));
    }
    let mut node_families: Vec<(Vec<Option<String>>, bool)> = Vec::new();
    let nodes_json: Vec<Value> = nodes
        .iter()
        .zip(values)
        .enumerate()
        .map(|(order, (node, slots))| {
            let supports = supports_by_node.get(&js_key(node.get("id"))).cloned().unwrap_or_default();
            node_families.push((supports.iter().map(|s| s.1.clone()).collect(), supports.iter().any(|s| s.2)));
            let mut map = Map::new();
            for (component, slot) in slots.into_iter().enumerate() {
                map.insert(COLUMNS[DISPLACEMENT_COLUMNS.start + component].0.into(), Value::Array(slot));
            }
            object([
                ("nodeId", copied(node.get("id"))),
                ("label", copied(or(node.get("label"), node.get("id")))),
                ("order", Some(json!(order))),
                ("supports", Some(Value::Array(supports.into_iter().map(|s| s.0).collect()))),
                ("values", Some(Value::Object(map))),
            ])
        })
        .collect();
    json!({
        "state": "available", "reason": null, "cases": cases_json, "nodes": nodes_json,
        "filters": displacement_filters(&node_families), "unusedRows": {"otherFrame": other_frame, "notModelNode": not_model_node}
    })
}

/// `filtersOf(nodes)` from each node's support families and hanger flag.
fn displacement_filters(nodes: &[(Vec<Option<String>>, bool)]) -> Value {
    let count = |test: &dyn Fn(&(Vec<Option<String>>, bool)) -> bool| nodes.iter().filter(|n| test(n)).count();
    let mut stated: Vec<Option<&str>> = Vec::new();
    for (families, _) in nodes {
        for family in families {
            if !stated.contains(&family.as_deref()) {
                stated.push(family.as_deref());
            }
        }
    }
    let known: Vec<&str> = SUPPORT_FAMILIES.iter().map(|f| f.0).filter(|v| stated.contains(&Some(*v))).collect();
    let unknown: Vec<&str> = stated.iter().filter_map(|v| *v).filter(|v| !SUPPORT_FAMILIES.iter().any(|f| f.0 == *v)).collect();
    let mut filters = vec![
        (json!("all"), json!("All nodes"), nodes.len()),
        (json!("supports"), json!("Support nodes"), count(&|n| !n.0.is_empty())),
        (json!("hangers"), json!("Hangers"), count(&|n| n.1)),
    ];
    for family in known.into_iter().chain(unknown) {
        filters.push((json!(format!("family:{family}")), json!(family_label(Some(family))), count(&|n| n.0.iter().any(|f| f.as_deref() == Some(family)))));
    }
    filters.push((json!("family-not-stated"), json!("Family not stated"), count(&|n| n.0.iter().any(Option::is_none))));
    Value::Array(
        filters
            .into_iter()
            .filter(|(id, _, count)| id == "all" || *count > 0)
            .map(|(id, label, count)| json!({"id": id, "label": label, "nodeCount": count}))
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Stress and ratio table (A3): emitted stress groups
// ---------------------------------------------------------------------------

/// `STRESS_KINDS`, in display order.
pub(crate) const STRESS_KINDS: [(&str, &str); 18] = [
    ("pipe_elastic_normal_stress_maximum_v2", "Normal-stress maximum"),
    ("element_local_normal_stress_extreme", "Section normal-stress extreme σ±"),
    ("branch_intensified_bending_stress_v1", "Intensified bending stress (tee)"),
    ("component_equal_factor_intensified_bending_stress_v1", "Intensified bending stress (component)"),
    ("curved_bend_directional_intensified_bending_maximum_v1", "Curved-bend intensified bending maximum"),
    ("curved_bend_directional_intensified_bending_stress_v1", "Curved-bend intensified bending stress"),
    ("element_local_axial_normal_stress", "Axial normal stress"),
    ("element_local_bending_normal_stress_y", "Bending normal stress, local y"),
    ("element_local_bending_normal_stress_z", "Bending normal stress, local z"),
    ("pipe_axial_membrane_stress_v2", "Axial membrane stress"),
    ("element_local_torsional_shear_stress", "Torsional shear stress"),
    ("element_local_transverse_shear_stress_maximum", "Transverse shear stress maximum"),
    ("pipe_section_pressure_hoop_stress", "Pressure hoop stress"),
    ("pipe_section_pressure_longitudinal_stress", "Pressure longitudinal stress"),
    ("pipe_lame_hoop_stress_v2", "Lamé hoop stress"),
    ("pipe_lame_radial_stress_v2", "Lamé radial stress"),
    ("pipe_toroidal_membrane_hoop_stress_v1", "Toroidal membrane hoop stress"),
    ("pipe_toroidal_radial_surface_stress_v1", "Toroidal radial surface stress"),
];

const SECTION_BASES: [&str; 2] = ["nominal_section", "reduced_section"];
const SECTION_BASIS_SEPARATOR: &str = "; section_basis=";

/// `sectionBasisOf(row)`.
pub(crate) fn section_basis_of(row: &Value) -> Option<&str> {
    let token = str_of(meta(row, "basis")).filter(|t| !t.is_empty())?;
    let at = token.rfind(SECTION_BASIS_SEPARATOR)?;
    let basis = &token[at + SECTION_BASIS_SEPARATOR.len()..];
    SECTION_BASES.contains(&basis).then_some(basis)
}

/// The cases by key, for [`stress_row`].
pub(crate) fn case_index<'c>(cases: &'c [Case]) -> HashMap<&'c str, usize> {
    cases.iter().enumerate().map(|(i, c)| (c.key.as_str(), i)).collect()
}

/// How `stressGroups` reads one row: `(kind index, case index, admitted,
/// value)` for a finite row of an emitted stress kind whose basis is a known
/// load case or combination, else none.
pub(crate) fn stress_row(row: &Value, cases: &HashMap<&str, usize>, standing: Option<&Standing>) -> Option<(usize, usize, bool, f64)> {
    let kind = str_of(row.get("kind")).and_then(|k| STRESS_KINDS.iter().position(|s| s.0 == k))?;
    let value = finite(row.get("value"))?;
    let basis = row.get("basis_ref");
    if !truthy(basis) || case_ref_type(basis).is_none() {
        return None;
    }
    let case = *cases.get(basis_key(basis).expect("truthy").as_str())?;
    Some((kind, case, overlay_may_show(standing, basis), value))
}

/// An admitted stress row's `caseLabel`: its case's label, with its derived-row note (RT-A4: a
/// range envelope, an absolute sum or SRSS, or a solved state plus derived bounds).
pub(crate) fn stress_case_label(row: &Value, case: &Case) -> Value {
    match derived_row_note(row) {
        Some(note) => json!(format!("{} ({note})", js_string(case.label.as_ref()))),
        None => case.label.clone().unwrap_or(Value::Null),
    }
}

/// The emitted stress groups of `stressGroups(result, cases, standing)`, in
/// `STRESS_KINDS` order: (kind index, admitted row count, withheld cases).
pub(crate) struct StressGroups {
    pub(crate) groups: Vec<(usize, usize, Vec<Value>)>,
}

/// None for a result whose mechanics are not solved (the table is unavailable).
pub(crate) fn stress_groups(source: &Value, cases: &[Case], standing: Option<&Standing>) -> StressGroups {
    if !result_solved(source) {
        return StressGroups { groups: Vec::new() };
    }
    let index = case_index(cases);
    let mut entries: Vec<Option<(usize, Vec<(usize, u64)>)>> = vec![None; STRESS_KINDS.len()];
    for row in rows(source) {
        let Some((kind, case, admitted, _)) = stress_row(row, &index, standing) else { continue };
        let entry = entries[kind].get_or_insert_with(|| (0, Vec::new()));
        if admitted {
            entry.0 += 1;
        } else {
            match entry.1.iter_mut().find(|held| held.0 == case) {
                Some(held) => held.1 += 1,
                None => entry.1.push((case, 1)),
            }
        }
    }
    let groups = entries
        .into_iter()
        .enumerate()
        .filter_map(|(kind, entry)| {
            let (count, mut withheld) = entry?;
            withheld.sort_by_key(|held| held.0);
            let withheld = withheld
                .into_iter()
                .map(|(case, rows)| {
                    let case = &cases[case];
                    json!({"case": case.to_json(), "rowCount": rows, "reason": case_withheld_reason(standing, Some(&case.basis))})
                })
                .collect();
            Some((kind, count, withheld))
        })
        .collect();
    StressGroups { groups }
}

/// `buildStressRatioTable` without a rule-check run: its header and groups,
/// each group's rows given by `rows` (`{ first, count }` in the stress planes).
pub(crate) fn stress_ratio(source: &Value, groups: &StressGroups) -> Value {
    let run = json!({"state": "none", "rulePackId": null, "outcomeCount": 0, "note": "No rule-check run in this session; emitted stresses are sorted by magnitude."});
    if !result_solved(source) {
        return json!({"state": "unavailable", "reason": "Mechanics not solved", "run": run, "groups": []});
    }
    if groups.groups.is_empty() {
        return json!({"state": "unavailable", "reason": "No emitted stress rows and no rule-check outcomes", "run": run, "groups": []});
    }
    let mut first = 0usize;
    let groups: Vec<Value> = groups
        .groups
        .iter()
        .map(|(kind, count, withheld)| {
            let (kind_id, label) = STRESS_KINDS[*kind];
            let count = *count;
            let group = json!({
                "id": format!("stress:{kind_id}"), "source": "emitted_stress", "label": label, "ref": kind_id,
                "modes": ["stress"], "withheldCases": withheld, "rows": {"first": first, "count": count}
            });
            first += count;
            group
        })
        .collect();
    json!({"state": "available", "reason": null, "run": run, "groups": groups})
}

// ---------------------------------------------------------------------------
// Component bodies, key results, support-state rows, colour quantities
// ---------------------------------------------------------------------------

/// `componentBodies(result)` as `[entity_ref, record]` pairs in insertion order.
pub(crate) fn component_bodies(source: &Value) -> Value {
    let mut seen = HashSet::new();
    let mut bodies = Vec::new();
    for row in rows(source) {
        let body = row.get("component_body");
        if truthy(body) && seen.insert(js_key(row.get("entity_ref"))) {
            bodies.push(json!([copied(row.get("entity_ref")), body]));
        }
    }
    Value::Array(bodies)
}

/// `supportStateRowStandings(result, standing)`: row id (as a property key) to
/// the standing of each support-state row that is not one whose solver checks
/// found no problem.
pub(crate) fn support_state_row_standings(source: &Value, standing: Option<&Standing>) -> Value {
    let mut marks = Map::new();
    let recovered = recovered_case_ids(source);
    for row in rows(source) {
        if !is_str(row.get("kind"), SUPPORT_STATE_ROW_KIND) {
            continue;
        }
        let stated = summary_standing(standing, row.get("basis_ref").filter(|b| !b.is_null()), &recovered);
        if !stated.checks_passed {
            marks.insert(js_string(row.get("id")).into_owned(), json!(stated.text));
        }
    }
    Value::Object(marks)
}

const KEY_RESULTS_NOT_SOLVED: &str = "Mechanics not solved, so no view is drawn. The results table lists the run's diagnostics.";
const KEY_RATIO_ABSENT: &str =
    "No rule pack: the model references none and no rule-check run of this result is held. Stress categories and ratios come only from your rule pack, so none is shown.";
const KEY_SUPPORTS_NONE: &str = "No support is declared as an anchor or equipment connection.";

fn empty_ratio() -> Value {
    json!({"state": "absent", "note": KEY_RATIO_ABSENT, "aggregate": null, "incompleteNote": null, "categories": [], "declaredWithoutOutcomes": []})
}

/// `model.rule_pack_refs?.length ?? 0`.
fn pack_count(model: &Value) -> usize {
    match model.get("rule_pack_refs") {
        Some(Value::Array(items)) => items.len(),
        Some(Value::String(text)) => text.encode_utf16().count(),
        _ => 0,
    }
}

/// `buildKeyResults({ model, result, standing })` with no rule-check run and
/// not historical, without `standingText` (the session's health presentation).
pub(crate) fn key_results(model: &Value, source: &Value, overlay_cases: &[Value], support_summaries: &Value) -> Value {
    if !result_solved(source) {
        return json!({
            "state": "not_solved", "reason": KEY_RESULTS_NOT_SOLVED, "ratio": empty_ratio(), "cases": [],
            "supports": {"reason": KEY_RESULTS_NOT_SOLVED, "items": []}, "contact": {"rowCount": 0, "caseCount": 0}
        });
    }
    let packs = pack_count(model);
    let ratio = if packs == 0 {
        empty_ratio()
    } else {
        json!({
            "aggregate": null, "incompleteNote": null, "categories": [], "declaredWithoutOutcomes": [], "state": "not_run",
            "note": format!("The model references {packs} rule pack{}, but no rule-check run of this result is held, so no stress category or ratio is shown.", if packs == 1 { "" } else { "s" })
        })
    };
    let supports = if support_summaries["state"] != "available" {
        json!({"reason": support_summaries["reason"], "items": []})
    } else {
        let families: HashMap<JsKey, Option<&Value>> = array(model.get("supports")).iter().map(|s| (js_key(s.get("id")), s.get("family"))).collect();
        let items: Vec<Value> = array(support_summaries.get("supports"))
            .iter()
            .filter_map(|summary| {
                let mut parts = Vec::new();
                if families.get(&js_key(summary.get("supportId"))).copied().flatten().is_some_and(|f| is_str(Some(f), "anchor")) {
                    parts.push("anchor");
                }
                if truthy(summary.get("equipment")) || !array(summary.get("equipmentInterfaces")).is_empty() {
                    parts.push("equipment connection");
                }
                (!parts.is_empty()).then(|| {
                    let label = summary.get("label");
                    object([
                        ("supportId", copied(summary.get("supportId"))),
                        ("label", copied(label)),
                        ("text", Some(json!(format!("{} ({})", js_string(label), parts.join(", "))))),
                    ])
                })
            })
            .collect();
        json!({"reason": if items.is_empty() { json!(KEY_SUPPORTS_NONE) } else { Value::Null }, "items": items})
    };
    let mut state_rows = 0u64;
    let mut state_cases = HashSet::new();
    for row in rows(source) {
        if is_str(row.get("kind"), SUPPORT_STATE_ROW_KIND) {
            state_rows += 1;
            state_cases.insert(basis_key(row.get("basis_ref")).unwrap_or_else(|| "unstated".into()));
        }
    }
    json!({
        "state": "available", "reason": null, "ratio": ratio, "cases": overlay_cases, "supports": supports,
        "contact": {"rowCount": state_rows, "caseCount": state_cases.len()}
    })
}

/// `RESULT_COLOUR_QUANTITIES`: (id, kind, attachment).
pub(crate) const COLOUR_QUANTITIES: [(&str, &str, &str); 12] = [
    ("displacement", "displacement_magnitude", "end_nodes"),
    ("normal-stress-maximum", "pipe_elastic_normal_stress_maximum_v2", "member"),
    ("normal-stress-extreme", "element_local_normal_stress_extreme", "member"),
    ("intensified-bending", "component_equal_factor_intensified_bending_stress_v1", "source_rows"),
    ("transverse-shear", "element_local_transverse_shear_stress_maximum", "member"),
    ("torsional-shear", "element_local_torsional_shear_stress", "member"),
    ("axial-force", "element_local_axial_force", "member"),
    ("shear-force-y", "element_local_shear_force_y", "member"),
    ("shear-force-z", "element_local_shear_force_z", "member"),
    ("torsional-moment", "element_local_torsional_moment", "member"),
    ("bending-moment-y", "element_local_bending_moment_y", "member"),
    ("bending-moment-z", "element_local_bending_moment_z", "member"),
];

/// The ids of `availableResultColourQuantities(model, result)` (no ratio table).
pub(crate) fn colour_quantities(model: &Value, source: &Value) -> Value {
    let pipes = array(model.get("pipe_segments"));
    let pipe_ids: HashSet<JsKey> = pipes.iter().map(|p| js_key(p.get("id"))).collect();
    let mut at_node: HashSet<JsKey> = HashSet::new();
    for pipe in pipes {
        at_node.insert(js_key(pipe.get("from")));
        at_node.insert(js_key(pipe.get("to")));
    }
    // `rowsById`, for the ids a source-rows quantity's rows name: the last row of each.
    let rows = rows(source);
    let mut wanted: HashSet<JsKey> = HashSet::new();
    for row in rows {
        if COLOUR_QUANTITIES.iter().any(|q| q.2 == "source_rows" && is_str(row.get("kind"), q.1)) {
            wanted.extend(array(row.get("source_result_refs")).iter().map(|r| js_key(Some(r))));
        }
    }
    let mut by_id: HashMap<JsKey, &Value> = HashMap::new();
    if !wanted.is_empty() {
        for row in rows {
            let id = js_key(row.get("id"));
            if wanted.contains(&id) {
                by_id.insert(id, row);
            }
        }
    }
    let attached = |row: &Value, attachment: &str| match attachment {
        "member" => pipe_ids.contains(&js_key(row.get("entity_ref"))),
        "end_nodes" => at_node.contains(&js_key(row.get("entity_ref"))),
        _ => array(row.get("source_result_refs"))
            .iter()
            .any(|r| by_id.get(&js_key(Some(r))).is_some_and(|s| pipe_ids.contains(&js_key(s.get("entity_ref"))))),
    };
    let notes = combination_notes(rows);
    Value::Array(
        COLOUR_QUANTITIES
            .iter()
            .filter(|(_, kind, attachment)| rows.iter().any(|row| is_str(row.get("kind"), kind) && drawable(row, &notes) && attached(row, attachment)))
            .map(|(id, _, _)| json!(id))
            .collect(),
    )
}
