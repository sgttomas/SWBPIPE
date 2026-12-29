//! Evaluates a rule pack on held results and on the model they were solved from.
//!
//! It reads nothing but the results and the data the pack names, and changes nothing.
//! Each evaluation is one rule on one case or combination at one place. It reads
//! within or exceeding the person's limit, or has no outcome and says why.

pub(crate) mod entries;
mod shown;
mod summary;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use open_pipe_stress_canonical_json::model::definition::{Domain, Form, MODEL};
use open_pipe_stress_canonical_json::model::{Datum, Model, PressureBasis, Record};
use swbpipe_results::reader::{Basis, Combination, Held, Kinds, Negative, Row, Warnings};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::completeness_checker::{
    check_completeness, AutomaticAnalysisStatus, CompletenessCheckInput, Dimension as Checked,
    QuantityIntent, RequiredFor, RequiredInput, SourceKind, SuppliedInput,
};
use crate::expression_evaluator::{
    evaluate, share_of_limit, BindingSource, ComparisonOperator, Dimension, EvaluationInput,
    EvaluationValue, Expression, FindingCode, Measure, NoRatio, Quantity, Unit, VariableBinding, DEEPEST_PART,
};
use crate::rule_pack_document::{
    decode_dimension, decode_expression, nests_too_deep, parse_solver_result_ref, plan_check_bases, BasisRef,
    CaseChoice, SelectorPlace, SolverResultSelector, RULE_REQUIRED_LOAD_CASE_MISSING,
    RULE_SOLVER_RESULT_ROW_AMBIGUOUS, RULE_SOLVER_RESULT_ROW_MISSING,
};
use crate::rule_solver_selection::{held_operand, row_matches, tie_rod_of};

/// One number with its unit, as the model's records hold one.
pub use open_pipe_stress_canonical_json::model::Quantity as Amount;
pub use shown::COLUMNS;
pub use summary::{Greatest, Group, Summary};

/// The model holds no value where the rule reads one.
pub const RULE_MODEL_VALUE_MISSING: &str = "RULE_MODEL_VALUE_MISSING";
/// The rule and the model do not both say gauge, or both say absolute.
pub const RULE_PRESSURE_BASIS_MISMATCH: &str = "RULE_PRESSURE_BASIS_MISMATCH";
/// The model has none of the records the rule is for.
pub const RULE_PLACE_MISSING: &str = "RULE_PLACE_MISSING";
/// The pack declares one id more than once, so what a rule reads could be either.
pub const RULE_DECLARED_TWICE: &str = "RULE_DECLARED_TWICE";
/// The inputs of one rule read every record of a kind, but not of one kind at the same stations.
pub const RULE_PLACES_DIFFER: &str = "RULE_PLACES_DIFFER";
/// No result of the kind the rule reads is at the station it names.
pub const RULE_STATION_UNKNOWN: &str = "RULE_STATION_UNKNOWN";
/// A result is negative where none can be, such as a magnitude. Something is wrong with it.
pub const RULE_VALUE_IMPOSSIBLE: &str = "RULE_VALUE_IMPOSSIBLE";
/// The rule names no relation between its value and its limit.
pub const RULE_RELATION_MISSING: &str = "RULE_RELATION_MISSING";
/// The pack holds no number for the rule's limit.
pub const RULE_LIMIT_MISSING: &str = "RULE_LIMIT_MISSING";

/// A value of a library the pack names, as read from that library.
#[derive(Debug, Clone)]
pub struct LibraryValue {
    pub input_id: String,
    pub value: f64,
    pub unit: String,
}

/// What an evaluation reads. The results must be those of this state of the model.
#[derive(Debug, Clone, Copy)]
pub struct RunInput<'a> {
    pub pack: &'a Value,
    pub model: &'a Model,
    pub results: &'a Held,
    pub library_values: &'a [LibraryValue],
}

/// Where in the model an evaluation applies.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Place {
    pub entity_ref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

fn given_out(measure: &Measure) -> Amount {
    Amount { value: measure.value(), unit: measure.unit().to_string() }
}

/// Whether a value keeps to the person's limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Within,
    Exceeding,
}

/// How near a value is to its limit, above 1 past it, or why that has no number.
/// The outcome never comes from it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Ratio {
    #[serde(rename = "ratio")]
    Formed(f64),
    #[serde(rename = "no_ratio")]
    Missing(NoRatio),
}

impl Ratio {
    pub fn number(self) -> Option<f64> {
        match self {
            Self::Formed(ratio) => Some(ratio),
            Self::Missing(_) => None,
        }
    }
}

/// The outcome of a rule. A condition has no value or limit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    pub standing: Standing,
    /// The value in the unit its arithmetic gave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Amount>,
    /// The limit in the unit the person wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Amount>,
    /// The value in the unit of the limit, where that is another unit. The two are compared
    /// exactly, and this number is rounded once. Absent where no one number holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_in_limit_unit: Option<f64>,
    #[serde(flatten)]
    pub ratio: Ratio,
}

impl Outcome {
    /// Whether the value was put in the unit of the limit to compare them.
    pub fn compared_in_another_unit(&self) -> bool {
        self.value.as_ref().zip(self.limit.as_ref()).is_some_and(|(value, limit)| value.unit != limit.unit)
    }
}

/// Why an evaluation has no outcome, and which value or part is the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    pub code: String,
    pub subject: String,
    pub message: String,
}

impl Reason {
    fn new(name: impl Into<String>, subject: impl Into<String>, message: impl Into<String>) -> Self {
        let (code, subject, message) = (name.into(), subject.into(), message.into());
        Self { code, subject, message }
    }
}

/// One result an evaluation read, by its row, with the number and unit of the solve.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reading {
    pub input_id: String,
    pub row_id: String,
    pub ordinal: usize,
    pub read: Amount,
}

/// One value an evaluation read from the model, the pack or a library, as it was entered.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entered {
    pub input_id: String,
    pub read: Amount,
}

/// A warning the solve gave about a case, by its code. The solve holds its text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct CaseWarning {
    pub case: String,
    pub code: String,
}

/// One rule on one case or combination at one place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evaluation {
    pub rule_id: String,
    pub rule: String,
    /// The case or combination, or `None` when the rule itself cannot be evaluated.
    pub basis: Option<BasisRef>,
    /// Its name, with its id where another has the same name.
    pub case: Option<String>,
    /// The record and station it applies to, or every one place its rule reads.
    pub places: Vec<Place>,
    #[serde(serialize_with = "outcome_or_reasons")]
    pub result: Result<Outcome, Vec<Reason>>,
    pub readings: Vec<Reading>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entered: Vec<Entered>,
    /// Whether quantities of different units met on the way to the value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inputs_converted: bool,
    /// The warnings of its case, or of the cases its combination is made of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<CaseWarning>,
}

fn outcome_or_reasons<S: Serializer>(result: &Result<Outcome, Vec<Reason>>, to: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(rename_all = "snake_case")]
    enum Shown<'a> {
        Outcome(&'a Outcome),
        NoOutcome(&'a [Reason]),
    }
    match result {
        Ok(outcome) => Shown::Outcome(outcome),
        Err(reasons) => Shown::NoOutcome(reasons),
    }
    .serialize(to)
}

/// What an evaluation came to, in the order a person should read them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    LooksWrong,
    Exceeding,
    Within,
    NoOutcome,
}

impl Evaluation {
    pub fn kind(&self) -> Kind {
        match &self.result {
            Ok(outcome) if outcome.standing == Standing::Exceeding => Kind::Exceeding,
            Ok(_) => Kind::Within,
            Err(reasons) if reasons.iter().any(|reason| reason.code == RULE_VALUE_IMPOSSIBLE) => Kind::LooksWrong,
            Err(_) => Kind::NoOutcome,
        }
    }

    /// What stands in the place of the ratio of an outcome that has none.
    pub fn without_a_ratio(&self) -> Option<String> {
        match self.result.as_ref().ok()?.ratio {
            Ratio::Formed(_) => None,
            Ratio::Missing(why) => Some(why.to_string()),
        }
    }
}

/// A rule as it was evaluated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleRead {
    pub id: String,
    pub name: String,
    /// The relation it tests its value by, where it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relation: Option<&'static str>,
}

/// The outcomes of the person's rule pack, by its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackEvaluation {
    pub rule_pack_id: String,
    pub rule_pack: String,
    pub solve: String,
    pub model_state: String,
    /// The codes of the solve's warnings that name no case or combination.
    pub warnings_of_no_case: BTreeSet<String>,
    /// Every rule of the pack, in its order.
    pub rules: Vec<RuleRead>,
    pub evaluations: Vec<Evaluation>,
    /// Rules that chose no case or combination of this model.
    pub rules_without_a_case: Vec<String>,
}

/// The order to show evaluations in, worst first, from what each came to and its ratio. What
/// exceeds and has no ratio comes before every ratio, and equal ones keep the order given.
pub fn worst_first(came_to: &[(Kind, Option<f64>)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..came_to.len()).collect();
    order.sort_by(|&one, &other| {
        let ((kind, one), (of, other)) = (came_to[one], came_to[other]);
        kind.cmp(&of).then_with(|| match (one, other) {
            (Some(one), Some(other)) => other.total_cmp(&one),
            (None, None) => Ordering::Equal,
            (missing, _) => if missing.is_none() == (kind == Kind::Exceeding) { Ordering::Less } else { Ordering::Greater },
        })
    });
    order
}

impl PackEvaluation {
    /// The place of each evaluation in the list, worst first.
    pub fn worst_first(&self) -> Vec<usize> {
        let ratio = |one: &Evaluation| one.result.as_ref().ok().and_then(|outcome| outcome.ratio.number());
        worst_first(&self.evaluations.iter().map(|one| (one.kind(), ratio(one))).collect::<Vec<_>>())
    }
}

enum Source {
    Result(SolverResultSelector),
    Model(ModelValue),
    Named(Option<Quantity>),
    Library,
    Unusable(Reason),
}

const MODEL_VALUE_MEMBERS: [&str; 4] = ["record_ref", "record_at", "field", "pressure_basis"];

struct ModelValue {
    record: Start,
    path: Vec<String>,
    pressure_basis: Option<String>,
}

enum Start {
    Place,
    Case,
    Named(String),
}

struct Input {
    declared: RequiredInput,
    dimension: Option<Dimension>,
    source: Source,
}

struct Rule {
    id: String,
    name: Option<String>,
    inputs: Vec<Input>,
    formula: Result<(Expression, Vec<String>), Reason>,
    relation: Result<ComparisonOperator, Reason>,
    limit: Result<Measure, Reason>,
}

type Rows = Rc<Vec<(usize, Row, Option<String>)>>;

struct Reader<'a> {
    input: RunInput<'a>,
    grammar_version: &'a str,
    // Why: Rules share their results. Each kind on each case is read once.
    kinds: HashMap<(BasisRef, String), Result<Rows, Reason>>,
    warnings: Warnings,
    case_names: BTreeMap<String, String>,
}

type Declared<'a> = HashMap<&'a str, Vec<&'a Value>>;

fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty())
}

fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn by_id<'a>(pack: &'a Value, list: &str, key: &str) -> Declared<'a> {
    let mut declared = Declared::new();
    for item in items(pack, list) {
        if let Some(id) = text(item, key) {
            declared.entry(id).or_default().push(item);
        }
    }
    declared
}

fn the_declared<'a>(declared: &Declared<'a>, id: &str) -> Result<&'a Value, Reason> {
    match declared.get(id).map(Vec::as_slice) {
        Some([one]) => Ok(one),
        None | Some([]) => Err(Reason::new("INVALID_REFERENCE", id, "the pack does not declare this")),
        Some(_) => Err(Reason::new(RULE_DECLARED_TWICE, id, "the pack declares this more than once")),
    }
}

fn reference<'a>(value: &'a Value, ref_type: &str) -> Option<&'a str> {
    text(value, "/ref_id").filter(|_| text(value, "/ref_type") == Some(ref_type))
}

fn references(item: &Value, list: &str, ref_type: &str) -> Result<Vec<String>, Reason> {
    let named = match item.get(list) {
        None => Some(Vec::new()),
        Some(Value::Array(all)) => all.iter().map(|one| reference(one, ref_type).map(str::to_string)).collect(),
        Some(_) => None,
    };
    named.ok_or_else(|| Reason::new("INVALID_REFERENCE", list, format!("every item of this list must name a {}", ref_type.replace('_', " "))))
}

// Why: No name that stands alone ends as this does, so no two labels are ever the same.
fn with_id(name: &str, id: &str) -> String {
    format!("{name} (id {id:?})")
}

// Why: Two things may share a name. Told by name alone, one could hide the other.
fn told_apart<'a>(named: impl Iterator<Item = (&'a str, &'a str)>) -> BTreeMap<String, String> {
    let named: Vec<(&str, &str)> = named.collect();
    let mut shared: HashMap<&str, usize> = HashMap::new();
    for (_, name) in &named {
        *shared.entry(name).or_default() += 1;
    }
    let told = |(id, name): (&str, &str)| {
        let alone = shared[name] == 1 && !name.ends_with("\")");
        (id.to_string(), if alone { name.to_string() } else { with_id(name, id) })
    };
    named.into_iter().map(told).collect()
}

fn checks_of(pack: &Value) -> Result<(&str, &[Value]), String> {
    let rule_pack = text(pack, "/metadata/name").ok_or("The rule pack has no name")?;
    let checks = items(pack, "check_definitions");
    if checks.is_empty() {
        return Err(format!("The rule pack '{rule_pack}' has no list of rules"));
    }
    Ok((rule_pack, checks))
}

// Why: A second case choice can name the same case directly or through its category.
// Keep the first occurrence, including a named case missing from this model.
fn bases_by_rule<'a>(pack: &Value, model: &'a Model) -> impl Iterator<Item = Result<Vec<BasisRef>, String>> + 'a {
    plan_check_bases(pack).into_iter().map(move |plan| {
        let mut bases = Vec::new();
        for choice in plan.bases?.into_iter().flat_map(|planned| cases_of(model, &planned.chooses)) {
            if !bases.contains(&choice) {
                bases.push(choice);
            }
        }
        Ok(bases)
    })
}

fn result_inputs(inputs: &[Input]) -> impl Iterator<Item = (usize, &Input, &SolverResultSelector)> {
    inputs.iter().enumerate().filter_map(|(index, input)| {
        let Source::Result(selector) = &input.source else { return None };
        Some((index, input, selector))
    })
}

pub(crate) fn result_groups(pack: &Value, model: &Model, kinds: &Kinds) -> Result<Vec<(Basis, String)>, String> {
    let (_, checks) = checks_of(pack)?;
    let declared = by_id(pack, "required_inputs", "/input_id");
    let mut groups = BTreeSet::new();
    for (check, bases) in checks.iter().zip(bases_by_rule(pack, model)) {
        let Ok(bases) = bases else { continue };
        let Ok(inputs) = Rule::inputs(check, &declared) else { continue };
        // Why: IF-04 rejects undeclared kinds before asking for rows. A declared group can be empty.
        let selected: BTreeSet<_> = result_inputs(&inputs)
            .filter_map(|(_, _, selector)| kinds.get(&selector.result_kind).ok())
            .map(|kind| kind.kind.as_str())
            .collect();
        for basis in bases {
            if case_record(model, &basis).is_some() {
                groups.extend(selected.iter().map(|&kind| (basis.clone(), kind)));
            }
        }
    }
    Ok(groups.into_iter().map(|(basis, kind)| (Basis::new(basis.ref_type, basis.ref_id), kind.to_owned())).collect())
}

/// Evaluates every rule of the pack on each case or combination it applies to, at each
/// place it names. `Err` when the results are not those of this state of the model, or
/// do not say how the solve went, or when the pack has no name or no list of rules.
pub fn evaluate_rule_pack(input: RunInput) -> Result<PackEvaluation, String> {
    let identity = input.results.identity();
    let state = input.model.state_id();
    if identity.state != state {
        return Err("These results come from another state of the model".to_string());
    }
    let (rule_pack, checks) = checks_of(input.pack)?;
    let records = &input.model.records().records;
    let cases = records.iter().filter(|record| RECORDS.iter().any(|(kind, _)| *kind == record.kind));
    let mut reader = Reader {
        input,
        case_names: told_apart(cases.map(|record| (record.id.as_str(), record.text("name").unwrap_or(&record.id)))),
        grammar_version: text(input.pack, "/grammar_version").unwrap_or_default(),
        kinds: HashMap::new(),
        warnings: input.results.warnings(&records.iter().filter_map(|record| {
            let (_, basis_type) = RECORDS.iter().find(|(kind, _)| *kind == record.kind)?;
            Some(Basis::new(*basis_type, &record.id))
        }).collect::<Vec<_>>())?,
    };
    let declared = by_id(input.pack, "required_inputs", "/input_id");
    let formulas = by_id(input.pack, "formula_declarations", "/formula_id");
    let slots = by_id(input.pack, "value_slots", "/slot_id");
    let by_check = by_id(input.pack, "check_definitions", "/check_id");
    let mut rules: Vec<Rule> = checks.iter().enumerate().map(|(index, check)| {
        let mut rule = Rule::read(check, &declared, &formulas, &slots);
        // Why: Without an id of its own a rule is told by its place in the pack.
        if let Err(reason) = the_declared(&by_check, &rule.id) {
            rule.formula = Err(if rule.id.is_empty() { Reason::new("INVALID_REFERENCE", "check_id", "the rule has no id") } else { reason });
            loop {
                rule.id = [rule.id.as_str(), &format!("rule {}", index + 1)].join(" ").trim().to_string();
                if !by_check.contains_key(rule.id.as_str()) {
                    break;
                }
            }
        }
        rule
    }).collect();
    let names = told_apart(rules.iter().map(|rule| (rule.id.as_str(), rule.name.as_deref().unwrap_or(&rule.id))));
    for rule in &mut rules {
        rule.name = names.get(&rule.id).cloned();
    }
    let mut evaluations = Vec::new();
    let mut rules_without_a_case = Vec::new();
    for (rule, plan) in rules.iter().zip(bases_by_rule(input.pack, input.model)) {
        let bases = match plan {
            Ok(bases) => bases,
            Err(message) => {
                evaluations.push(rule.without(None, Vec::new(), vec![Reason::new("RULE_CASES_MISSING", &rule.id, message)]));
                continue;
            }
        };
        if bases.is_empty() {
            rules_without_a_case.push(rule.name().to_string());
        }
        for basis in bases {
            let first = evaluations.len();
            reader.on_case(rule, &basis, &mut evaluations);
            let warnings = reader.warnings_of(&basis);
            for evaluation in &mut evaluations[first..] {
                evaluation.warnings.clone_from(&warnings);
            }
        }
    }
    let read = |rule: &Rule| {
        let relation = rule.relation.as_ref().ok();
        let named = relation.and_then(|relation| RELATIONS.iter().find(|(_, one)| one == relation));
        RuleRead { id: rule.id.clone(), name: rule.name().to_string(), relation: named.map(|(name, _)| *name) }
    };
    Ok(PackEvaluation {
        rules: rules.iter().map(read).collect(),
        rule_pack_id: text(input.pack, "/metadata/rule_pack_id").unwrap_or_default().to_string(),
        rule_pack: rule_pack.to_string(),
        solve: identity.solve.clone(),
        model_state: state,
        warnings_of_no_case: reader.warnings.of_no_case,
        evaluations,
        rules_without_a_case,
    })
}

const RECORDS: [(&str, &str); 2] = [("case", "load_case"), ("combination", "combination")];

// Why: A category is whatever name the person gave it, so it is compared whole and as typed.
fn cases_of(model: &Model, choice: &CaseChoice) -> Vec<BasisRef> {
    match choice {
        CaseChoice::Named(basis) => vec![basis.clone()],
        CaseChoice::Category(category) => {
            let kind = |record: &Record| RECORDS.iter().find(|(kind, _)| *kind == record.kind);
            let carries = |record: &&Record| record.text("category") == Some(category.as_str());
            let records = model.records().records.iter().filter(carries);
            records.filter_map(|record| Some(BasisRef::new(kind(record)?.1, &record.id))).collect()
        }
    }
}

fn case_record<'a>(model: &'a Model, basis: &BasisRef) -> Option<&'a Record> {
    let kind = RECORDS.iter().find(|(_, basis_type)| *basis_type == basis.ref_type)?.0;
    model.get(&basis.ref_id).filter(|record| record.kind == kind)
}

/// The relations by which a rule can test a value against its limit.
pub const RELATIONS: [(&str, ComparisonOperator); 4] = [
    ("less_than", ComparisonOperator::LessThan),
    ("less_than_or_equal", ComparisonOperator::LessThanOrEqual),
    ("greater_than", ComparisonOperator::GreaterThan),
    ("greater_than_or_equal", ComparisonOperator::GreaterThanOrEqual),
];

fn relation(check: &Value) -> Result<ComparisonOperator, Reason> {
    let refuse = |message: String| Err(Reason::new(RULE_RELATION_MISSING, "acceptability_relation", message));
    let Some(named) = check.get("acceptability_relation") else {
        return refuse("the rule names no relation between its value and its limit".into());
    };
    match RELATIONS.iter().find(|(name, _)| named.as_str() == Some(*name)) {
        Some((_, relation)) => Ok(*relation),
        None => refuse(format!("{named} is no relation a rule can have")),
    }
}

fn named_quantity(declaration: &Value) -> Option<Quantity> {
    let value = declaration.pointer("/supplied_value/value")?.as_f64()?;
    let unit = text(declaration, "/supplied_value/unit_ref")?;
    let dimension = decode_dimension(text(declaration, "/quantity_intent/dimension")?)?;
    Quantity::new(value, dimension, unit).ok()
}

fn limit(check: &Value, slots: &Declared) -> Result<Measure, Reason> {
    let named = references(check, "value_slot_refs", "value_slot")?;
    let refuse = |subject: &str, message: &str| Err(Reason::new(RULE_LIMIT_MISSING, subject, message));
    let [slot_id] = named.as_slice() else {
        return refuse("value_slot_refs", "a rule that gives a value names one limit");
    };
    let slot = match the_declared(slots, slot_id) {
        Err(reason) if reason.code == RULE_DECLARED_TWICE => return Err(reason),
        slot => slot.ok(),
    };
    let Some(quantity) = slot.and_then(named_quantity) else {
        return refuse(slot_id, "the pack holds no number and unit for this limit");
    };
    match Unit::entered(&quantity.unit_ref, quantity.dimension) {
        Ok(unit) => Ok(Measure::new(quantity.value, unit)),
        Err(_) => refuse(slot_id, "the limit's unit does not measure the kind of quantity it declares"),
    }
}

impl Source {
    fn read(declaration: &Value) -> (SourceKind, Self) {
        let unusable = |message: String| {
            let subject = text(declaration, "/input_id").unwrap_or_default();
            Self::Unusable(Reason::new("RULE_INPUT_UNUSABLE", subject, message))
        };
        match declaration.get("source_kind").and_then(Value::as_str) {
            Some("solver_result") => {
                let reference = declaration.get("solver_result_ref").unwrap_or(&Value::Null);
                let source = match parse_solver_result_ref(reference) {
                    Ok(selector) => Self::Result(selector),
                    Err(message) => unusable(message),
                };
                (SourceKind::SolverResult, source)
            }
            Some("model_input") => (SourceKind::ModelInput, Self::model(declaration).unwrap_or_else(unusable)),
            Some("private_library_value") => (SourceKind::PrivateLibraryValue, Self::Library),
            Some("owner_design_basis") => (SourceKind::OwnerDesignBasis, Self::Named(named_quantity(declaration))),
            Some("user_supplied_rule_value") => {
                (SourceKind::UserSuppliedRuleValue, Self::Named(named_quantity(declaration)))
            }
            _ => (SourceKind::Tbd, unusable("the input does not say where its value comes from".into())),
        }
    }

    fn model(declaration: &Value) -> Result<Self, String> {
        let reference = declaration.get("model_value_ref").unwrap_or(&Value::Null);
        let mut members = reference.as_object().into_iter().flat_map(|members| members.keys());
        // Why: A misspelled member must not be passed over as if it said nothing.
        if let Some(other) = members.find(|member| !MODEL_VALUE_MEMBERS.contains(&member.as_str())) {
            return Err(format!("a reference to a value of the model has no member '{other}'"));
        }
        let both = reference.get("record_ref").is_some() && reference.get("record_at").is_some();
        let record = match (text(reference, "/record_ref"), text(reference, "/record_at")) {
            (Some(id), None) if !both => Start::Named(id.to_string()),
            (None, Some("place")) if !both => Start::Place,
            (None, Some("case")) if !both => Start::Case,
            _ => return Err("name one record of the model, or the place or the case of the evaluation".into()),
        };
        let field = text(reference, "/field").ok_or("name the field of the model to read")?;
        let pressure_basis = match reference.get("pressure_basis") {
            None => None,
            Some(basis) => match basis.as_str() {
                Some(basis @ ("gauge" | "absolute")) => Some(basis.to_string()),
                _ => return Err("a pressure is read as gauge or absolute".into()),
            },
        };
        let path = field.split('.').map(str::to_string).collect();
        Ok(Self::Model(ModelValue { record, path, pressure_basis }))
    }
}

impl Rule {
    fn inputs(check: &Value, declared: &Declared) -> Result<Vec<Input>, Reason> {
        let named = references(check, "required_input_refs", "required_input")?;
        Ok(named.iter().map(|id| Input::read(id, the_declared(declared, id))).collect())
    }

    fn read(
        check: &Value,
        declared: &Declared,
        formulas: &Declared,
        slots: &Declared,
    ) -> Self {
        let (inputs, formula) = match Self::inputs(check, declared) {
            Ok(inputs) => (inputs, Self::formula(check, formulas)),
            Err(reason) => (Vec::new(), Err(reason)),
        };
        Self {
            id: text(check, "/check_id").unwrap_or_default().to_string(),
            name: text(check, "/name").map(str::to_string),
            inputs,
            formula,
            relation: relation(check),
            limit: limit(check, slots),
        }
    }

    fn formula(check: &Value, formulas: &Declared) -> Result<(Expression, Vec<String>), Reason> {
        let formula_id = check.get("formula_ref").and_then(|formula| reference(formula, "formula"))
            .ok_or_else(|| Reason::new("INVALID_REFERENCE", "formula_ref", "the rule names no expression"))?;
        let formula = the_declared(formulas, formula_id)?;
        let written = formula.pointer("/declaration_payload/expression_ast").unwrap_or(&Value::Null);
        if nests_too_deep(written) {
            let message = format!("the parts of an expression may nest at most {DEEPEST_PART} deep");
            return Err(Reason::new(named(FindingCode::ExpressionTooLarge), formula_id, message));
        }
        let expression = decode_expression(written)
            .map_err(|error| Reason::new("DECODE_ERROR", formula_id, error.to_string()))?;
        Ok((expression, references(formula, "input_refs", "required_input")?))
    }

    fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    fn without(&self, basis: Option<(&BasisRef, &str)>, places: Vec<Place>, reasons: Vec<Reason>) -> Evaluation {
        Evaluation {
            rule_id: self.id.clone(),
            rule: self.name().to_string(),
            basis: basis.map(|(basis, _)| basis.clone()),
            case: basis.map(|(_, name)| name.to_string()),
            places,
            result: Err(reasons),
            readings: Vec::new(),
            entered: Vec::new(),
            inputs_converted: false,
            warnings: Vec::new(),
        }
    }

    fn judge(&self, value: Option<EvaluationValue>) -> Result<Outcome, Vec<Reason>> {
        let standing = |holds| if holds { Standing::Within } else { Standing::Exceeding };
        let value = match value {
            Some(EvaluationValue::Boolean(holds)) => {
                return Ok(Outcome {
                    standing: standing(holds),
                    value: None,
                    limit: None,
                    value_in_limit_unit: None,
                    ratio: Ratio::Missing(NoRatio::Condition),
                });
            }
            Some(EvaluationValue::Quantity(value)) => value,
            None => return Err(vec![Reason::new("RULE_VALUE_MISSING", &self.id, "the expression has no value")]),
        };
        let mut reasons = Vec::new();
        reasons.extend(self.relation.as_ref().err().cloned());
        reasons.extend(self.limit.as_ref().err().cloned());
        let (Ok(relation), Ok(limit)) = (&self.relation, &self.limit) else {
            return Err(reasons);
        };
        if !value.unit().converts_to(limit.unit()) {
            let message = format!("{} does not convert to {}, the unit of the limit", value.unit(), limit.unit());
            return Err(vec![Reason::new(named(FindingCode::UnitMismatch), &self.id, message)]);
        }
        let Some(order) = value.order(limit) else {
            let message = "the value and its limit are too close to say which is larger";
            return Err(vec![Reason::new(named(FindingCode::OrderNotEstablished), &self.id, message)]);
        };
        let upper = matches!(relation, ComparisonOperator::LessThan | ComparisonOperator::LessThanOrEqual);
        Ok(Outcome {
            standing: standing(match relation {
                ComparisonOperator::LessThan => order.is_lt(),
                ComparisonOperator::LessThanOrEqual => order.is_le(),
                ComparisonOperator::GreaterThan => order.is_gt(),
                _ => order.is_ge(),
            }),
            value: Some(given_out(&value)),
            limit: Some(given_out(limit)),
            value_in_limit_unit: (value.unit() != limit.unit())
                .then(|| value.stated_in(limit.unit()))
                .flatten()
                .map(|stated| stated.value()),
            ratio: share_of_limit(&value, limit, upper).map_or_else(Ratio::Missing, Ratio::Formed),
        })
    }
}

fn named(finding: FindingCode) -> String {
    format!("{finding:?}")
}

// Why: The checker's list of dimensions is older than the units'. It only compares the two sides.
fn checked(dimension: Option<Dimension>) -> Checked {
    match dimension {
        None => Checked::Tbd,
        Some(Dimension::Length) => Checked::Length,
        Some(Dimension::Force) => Checked::Force,
        Some(Dimension::Moment) => Checked::Moment,
        Some(Dimension::Pressure) => Checked::Pressure,
        Some(Dimension::Stress) => Checked::Stress,
        Some(Dimension::Temperature) => Checked::Temperature,
        Some(_) => Checked::Dimensionless,
    }
}

impl Input {
    fn read(input_id: &str, declaration: Result<&Value, Reason>) -> Self {
        let declaration = match declaration {
            Ok(declaration) => declaration,
            Err(reason) => {
                let intent = QuantityIntent::new(Checked::Tbd, "");
                return Self {
                    declared: RequiredInput::rule_check_input(input_id, input_id, SourceKind::Tbd, intent),
                    dimension: None,
                    source: Source::Unusable(reason),
                };
            }
        };
        let dimension = text(declaration, "/quantity_intent/dimension").and_then(decode_dimension);
        let unit = text(declaration, "/quantity_intent/unit_ref").unwrap_or_default();
        let flag = |pointer| declaration.pointer(pointer).and_then(Value::as_bool).unwrap_or(true);
        let (source_kind, source) = Source::read(declaration);
        Self {
            declared: RequiredInput {
                input_id: input_id.to_string(),
                name: text(declaration, "/name").unwrap_or(input_id).to_string(),
                source_kind,
                quantity_intent: QuantityIntent {
                    dimension: checked(dimension),
                    unit_ref: unit.to_string(),
                    unit_required: flag("/quantity_intent/unit_required"),
                    dimension_check_required: flag("/quantity_intent/dimension_check_required"),
                },
                required_for: RequiredFor::RuleCheck,
                provenance_required: flag("/provenance_required"),
                redistribution_status_required: flag("/redistribution_status_required"),
            },
            dimension,
            source,
        }
    }

    fn binding(&self) -> BindingSource {
        match self.source {
            Source::Result(_) => BindingSource::SolverResultField,
            Source::Named(_) => BindingSource::UserSuppliedValue,
            _ => BindingSource::RulePackRequiredInput,
        }
    }
}

struct At<'r> {
    rule: &'r Rule,
    basis: &'r BasisRef,
    case: &'r str,
    places: Vec<Place>,
    rows: BTreeMap<usize, Result<(usize, Row), Reason>>,
}

fn place_of(row: &Row) -> Place {
    Place {
        entity_ref: row.entity_ref.clone(),
        location: row.metadata.as_ref().map(|metadata| metadata.location.clone()),
    }
}

fn named_warning(case: &str, name: &str) -> CaseWarning {
    let [case, code] = [case, name].map(str::to_string);
    CaseWarning { case, code }
}

impl Reader<'_> {
    // Why: A combination is no better solved than the cases it is made of.
    fn warnings_of(&self, basis: &BasisRef) -> Vec<CaseWarning> {
        // Why: A combination the model lacks may share its id with a case that has warnings.
        if case_record(self.input.model, basis).is_none() {
            return Vec::new();
        }
        let records = &self.input.model.records().records;
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut next = vec![basis.ref_id.as_str()];
        while let Some(case) = next.pop() {
            if !seen.insert(case) {
                continue;
            }
            let Some(record) = self.input.model.get(case) else { continue };
            let Some((_, basis_type)) = RECORDS.iter().find(|(kind, _)| *kind == record.kind) else { continue };
            let name = &self.case_names[case];
            let given = self.warnings.of(&Basis::new(*basis_type, case));
            found.extend(given.map(|warning| named_warning(name, warning)));
            let terms = records.iter().filter(|record| record.kind == "term" && record.text("combination") == Some(case));
            next.extend(terms.filter_map(|term| term.text("operand")));
        }
        found.into_iter().collect()
    }

    fn rows(&mut self, basis: &BasisRef, kind: &str) -> Result<Rows, Reason> {
        let key = (basis.clone(), kind.to_string());
        if let Some(rows) = self.kinds.get(&key) {
            return rows.clone();
        }
        let RunInput { model, results, .. } = self.input;
        let rows = results
            .array(&Basis::new(&basis.ref_type, &basis.ref_id), kind)
            .map(|read| {
                let rows = read.entries.into_iter().filter(|entry| !held_operand(&entry.row));
                Rc::new(rows.map(|entry| {
                    let rod = tie_rod_of(model, &entry.row, basis);
                    (entry.ordinal, entry.row, rod)
                }).collect::<Vec<_>>())
            })
            .map_err(|message| Reason::new("RULE_RESULT_UNREADABLE", kind, message));
        self.kinds.insert(key, rows.clone());
        rows
    }

    fn on_case(&mut self, rule: &Rule, basis: &BasisRef, evaluations: &mut Vec<Evaluation>) {
        let model = self.input.model;
        let Some(record) = case_record(model, basis) else {
            let kind = basis.ref_type.replace('_', " ");
            let named = with_id(&kind, &basis.ref_id);
            let message = format!("the model has no {kind} '{}'", basis.ref_id);
            let reason = Reason::new(RULE_REQUIRED_LOAD_CASE_MISSING, &basis.ref_id, message);
            evaluations.push(rule.without(Some((basis, &named)), Vec::new(), vec![reason]));
            return;
        };
        let case = self.case_names[&record.id].clone();
        let case = case.as_str();
        let mut fixed = BTreeMap::new();
        let mut its_own: Vec<Place> = Vec::new();
        let mut every = Vec::new();
        let mut places: Vec<Place> = Vec::new();
        let mut known = HashSet::new();
        for (index, input, selector) in result_inputs(&rule.inputs) {
            let found = self.rows(basis, &selector.result_kind);
            let (record_kind, locations) = match &selector.place {
                SelectorPlace::One { entity_ref, location } => {
                    let place = Place { entity_ref: entity_ref.clone(), location: location.clone() };
                    if !its_own.contains(&place) {
                        its_own.push(place.clone());
                    }
                    fixed.insert(index, found.and_then(|rows| {
                        let here = rows.iter().filter(|(_, row, _)| place_of(row) == place);
                        let here = here.filter(|(_, row, rod)| row_matches(selector, row, rod.as_deref()));
                        let here = here.map(|(ordinal, row, _)| (*ordinal, row.clone())).collect();
                        the_one(input, selector, basis, Some(&place), here, &rows)
                    }));
                    continue;
                }
                SelectorPlace::Every { record_kind, locations } => (record_kind, locations),
            };
            // Why: The model says which places there are. The rows only say which have a result.
            let stations: Vec<Option<String>> =
                if locations.is_empty() { vec![None] } else { locations.iter().cloned().map(Some).collect() };
            for record in model.records().records.iter().filter(|record| record.kind == *record_kind) {
                for location in &stations {
                    let place = Place { entity_ref: record.id.clone(), location: location.clone() };
                    if known.insert(place.clone()) {
                        places.push(place);
                    }
                }
            }
            let mut at: HashMap<Place, Vec<(usize, Row)>> = HashMap::new();
            if let Ok(rows) = &found {
                for (ordinal, row, rod) in rows.iter() {
                    if row_matches(selector, row, rod.as_deref()) {
                        at.entry(place_of(row)).or_default().push((*ordinal, row.clone()));
                    }
                }
            }
            every.push((index, selector, record_kind, at, found));
        }
        // Why: Read together, inputs from different places would each take the other's value.
        let first = every.first().map(|(_, selector, ..)| *selector);
        let differs = every.iter().find(|(_, selector, ..)| first.is_some_and(|first| !selector.place.same_places(&first.place)));
        if let Some((index, ..)) = differs {
            let message = "the inputs of one rule that read every record of a kind must name the same kind and stations";
            let reason = Reason::new(RULE_PLACES_DIFFER, &rule.inputs[*index].declared.input_id, message);
            evaluations.push(rule.without(Some((basis, case)), its_own, vec![reason]));
            return;
        }
        // Why: A rule for records the model has none of still has one evaluation, which says so.
        let has_none = places.is_empty();
        let places: Vec<Vec<Place>> = match every.is_empty() || has_none {
            true => vec![its_own],
            false => places.into_iter().map(|place| {
                let others = its_own.iter().filter(|own| **own != place).cloned().collect::<Vec<_>>();
                [vec![place], others].concat()
            }).collect(),
        };
        for places in places {
            let mut rows = fixed.clone();
            for (index, selector, record_kind, at, found) in &mut every {
                let input = &rule.inputs[*index];
                let read = match (places.first().filter(|_| !has_none), found) {
                    (_, Err(reason)) => Err(reason.clone()),
                    (None, _) => {
                        let message = format!("the model has no record of kind '{record_kind}'");
                        Err(Reason::new(RULE_PLACE_MISSING, &input.declared.input_id, message))
                    }
                    (Some(place), Ok(all)) => {
                        the_one(input, selector, basis, Some(place), at.remove(place).unwrap_or_default(), all)
                    }
                };
                rows.insert(*index, read);
            }
            evaluations.push(self.evaluate(At { rule, basis, case, places, rows }));
        }
    }

    fn evaluate(&self, mut at: At) -> Evaluation {
        let mut reasons = Vec::new();
        let mut readings = Vec::new();
        let mut entered = Vec::new();
        let mut inputs_converted = false;
        let mut bindings = Vec::new();
        let mut supplied = Vec::new();
        for (index, input) in at.rule.inputs.iter().enumerate() {
            let read = match &input.source {
                Source::Result(_) => at.rows.remove(&index).unwrap().and_then(|(ordinal, row)| {
                    let input_id = input.declared.input_id.clone();
                    let value = result_value(input, &row)?;
                    let impossible = self.could_not_occur(&at, input, &row, &value);
                    let read = Amount { value: value.value, unit: value.unit_ref.clone() };
                    readings.push(Reading { input_id, row_id: row.id, ordinal, read });
                    impossible.map_or(Ok(Some(value)), Err)
                }),
                Source::Model(value) => self.model_value(input, value, &at).map(Some),
                Source::Named(value) => Ok(value.clone()),
                Source::Library => self.library_value(input),
                Source::Unusable(reason) => Err(reason.clone()),
            };
            match read {
                Ok(Some(quantity)) => {
                    if !matches!(input.source, Source::Result(_)) {
                        let read = Amount { value: quantity.value, unit: quantity.unit_ref.clone() };
                        entered.push(Entered { input_id: input.declared.input_id.clone(), read });
                    }
                    supplied.push(SuppliedInput::private_reviewed(
                        &input.declared.input_id,
                        input.declared.quantity_intent.dimension,
                        &quantity.unit_ref,
                    ));
                    bindings.push(VariableBinding::new(&input.declared.input_id, input.binding(), quantity));
                }
                Ok(None) => {}
                Err(reason) => reasons.push(reason),
            }
        }
        let checked = check_completeness(&CompletenessCheckInput {
            required_inputs: at.rule.inputs.iter().map(|input| input.declared.clone()).collect(),
            supplied_inputs: supplied,
            current_statuses: vec![AutomaticAnalysisStatus::MechanicsSolved],
        });
        for finding in checked.findings.into_iter().filter(|finding| finding.is_blocking()) {
            // Why: A value that is missing is named once, by the closest reason.
            if !reasons.iter().any(|reason| reason.subject == finding.input_id) {
                reasons.push(Reason::new(format!("{:?}", finding.code), finding.input_id, finding.message));
            }
        }
        let result = match &at.rule.formula {
            Err(reason) => {
                reasons.push(reason.clone());
                Err(reasons)
            }
            _ if !reasons.is_empty() => Err(reasons),
            Ok((expression, reads)) => {
                bindings.retain(|binding| reads.contains(&binding.variable_id));
                let result = evaluate(&EvaluationInput {
                    expression: expression.clone(),
                    bindings,
                    required_variable_ids: reads.clone(),
                    statuses: Vec::new(),
                    declared_grammar_version: self.grammar_version.to_string(),
                });
                inputs_converted = result.converted;
                if result.findings.is_empty() {
                    at.rule.judge(result.value)
                } else {
                    Err(result.findings.into_iter().map(|finding| {
                        let subject = format!("{} ({})", finding.subject_id, finding.path);
                        Reason::new(named(finding.code), subject, finding.message)
                    }).collect())
                }
            }
        };
        let mut evaluation = at.rule.without(Some((at.basis, at.case)), at.places, Vec::new());
        evaluation.result = result;
        evaluation.readings = readings;
        evaluation.entered = entered;
        evaluation.inputs_converted = inputs_converted;
        evaluation
    }

    // Why: A negative magnitude read as within would hide that the solve or its record is wrong.
    fn could_not_occur(&self, at: &At, input: &Input, row: &Row, value: &Quantity) -> Option<Reason> {
        let kind = self.input.results.kinds().get(&row.kind).ok()?;
        let method = case_record(self.input.model, at.basis).and_then(|record| record.text("method"));
        let unsigned = kind.combine == Combination::SignedComponent && matches!(method, Some("absolute" | "srss"));
        if value.value >= 0.0 || (kind.negative == Negative::Possible && !unsigned) {
            return None;
        }
        let message = format!(
            "the value looks wrong: {} is {} {} on {} at {}, and can never be negative there",
            kind.label, value.value, value.unit_ref, at.case, place_of(row)
        );
        Some(Reason::new(RULE_VALUE_IMPOSSIBLE, &input.declared.input_id, message))
    }

    fn library_value(&self, input: &Input) -> Result<Option<Quantity>, Reason> {
        let input_id = &input.declared.input_id;
        let mut given = self.input.library_values.iter().filter(|value| value.input_id == *input_id);
        let (Some(value), Some(dimension)) = (given.next(), input.dimension) else { return Ok(None) };
        if given.next().is_some() {
            return Err(Reason::new(RULE_DECLARED_TWICE, input_id, "the library gives this value more than once"));
        }
        Ok(Quantity::new(value.value, dimension, &value.unit).ok())
    }

    fn model_value(&self, input: &Input, value: &ModelValue, at: &At) -> Result<Quantity, Reason> {
        let subject = &input.declared.input_id;
        let missing = |message: String| Reason::new(RULE_MODEL_VALUE_MISSING, subject, message);
        let start = match &value.record {
            Start::Named(id) => id.as_str(),
            Start::Case => at.basis.ref_id.as_str(),
            Start::Place => match at.places.split_first() {
                None => return Err(missing("the evaluation has no place to read the model at".into())),
                Some((place, others)) if others.iter().all(|other| other.entity_ref == place.entity_ref) => &place.entity_ref,
                Some(_) => return Err(missing("the rule reads several records, so it must name the one it means".into())),
            },
        };
        let find = |id: &str| self.input.model.get(id).ok_or_else(|| missing(format!("the model has no record '{id}'")));
        let mut record = find(start)?;
        let (last, on_the_way) = value.path.split_last().unwrap();
        for field in on_the_way {
            // Why: Other text, such as a category, can spell the id of a record it does not refer to.
            let refers = domain(record, field).is_some_and(|domain| domain.form == Form::Reference);
            let next = record.text(field).filter(|_| refers)
                .ok_or_else(|| missing(format!("'{}' names no record in its field {field}", record.id)))?;
            record = find(next)?;
        }
        let Some(Datum::Quantity(quantity)) = record.entered(last) else {
            return Err(missing(format!("'{}' holds no value in its field {last}", record.id)));
        };
        let refused = match (record.pressure_basis(last), value.pressure_basis.as_deref()) {
            (None | Some(PressureBasis::NotApplicable), None) => None,
            (Some(PressureBasis::Gauge), Some("gauge")) | (Some(PressureBasis::Absolute), Some("absolute")) => None,
            (None, Some(_)) => Some("the rule reads a pressure and this field holds none"),
            (Some(PressureBasis::NotApplicable), Some(_)) => Some("this is a net pressure on a surface, neither gauge nor absolute"),
            (Some(PressureBasis::NotStated), _) => Some("the model does not say whether this pressure is gauge or absolute"),
            (Some(PressureBasis::Gauge), _) => Some("the model holds a gauge pressure and the rule must say it reads one"),
            (Some(PressureBasis::Absolute), _) => Some("the model holds an absolute pressure and the rule must say it reads one"),
        };
        if let Some(message) = refused {
            return Err(Reason::new(RULE_PRESSURE_BASIS_MISMATCH, subject, message));
        }
        let dimension = input.dimension.ok_or_else(|| missing("the pack does not say what kind of quantity this is".into()))?;
        Quantity::new(quantity.value, dimension, &quantity.unit).map_err(|error| missing(error.to_string()))
    }
}

fn domain(record: &Record, field: &str) -> Option<&'static Domain> {
    MODEL.types.get(MODEL.records.get(&record.kind)?.fields.get(field)?)
}

fn the_one(
    input: &Input,
    selector: &SolverResultSelector,
    basis: &BasisRef,
    place: Option<&Place>,
    mut here: Vec<(usize, Row)>,
    all: &[(usize, Row, Option<String>)],
) -> Result<(usize, Row), Reason> {
    let subject = &input.declared.input_id;
    let on = format!("{} '{}'", basis.ref_type.replace('_', " "), basis.ref_id);
    let kind = &selector.result_kind;
    match here.len() {
        1 => Ok(here.remove(0)),
        0 => {
            let station = place.and_then(|place| place.location.as_ref());
            let has = |station: &String| all.iter().any(|(_, row, _)| place_of(row).location.as_ref() == Some(station));
            // Why: The stations of a kind are declared nowhere, so only the solve can show a wrong name.
            match station {
                Some(station) if !all.is_empty() && !has(station) => Err(Reason::new(
                    RULE_STATION_UNKNOWN,
                    subject,
                    format!("no result '{kind}' on {on} is at a station named '{station}'"),
                )),
                _ => Err(Reason::new(
                    RULE_SOLVER_RESULT_ROW_MISSING,
                    subject,
                    format!("no result '{kind}' on {on} is the one this input names"),
                )),
            }
        }
        many => {
            let message = format!("{many} results '{kind}' on {on} fit this input, which must name one");
            Err(Reason::new(RULE_SOLVER_RESULT_ROW_AMBIGUOUS, subject, message))
        }
    }
}

fn result_value(input: &Input, row: &Row) -> Result<Quantity, Reason> {
    let refuse = |code: &str, message: &str| Err(Reason::new(code, &input.declared.input_id, message));
    // Why: Such a row is a stress of the reference pipe section, not of the component's own body.
    if row.component_body.is_some() {
        return refuse(
            swbpipe_results::component_body::BODY_REFERENCE_SECTION,
            "the result belongs to the pipe section a component is compared with, not to the component",
        );
    }
    let Some(value) = row.value else {
        return refuse(RULE_SOLVER_RESULT_ROW_MISSING, "the solve gave no number for this result");
    };
    let Some(dimension) = input.dimension else {
        return refuse("RuleUnitMissing", "the pack does not say what kind of quantity this is");
    };
    Quantity::new(value, dimension, &row.unit)
        .map_err(|error| Reason::new("RuleUnitMissing", &input.declared.input_id, error.to_string()))
}
