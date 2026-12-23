//! Evaluates a rule pack on held results and on the model they were solved from.
//!
//! It reads nothing but the results and the data the pack names, and changes nothing.
//! Each evaluation is one rule on one case or combination at one place. It reads
//! within or exceeding the person's limit, or has no outcome and says why.

mod summary;

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use open_pipe_stress_canonical_json::model::{Datum, Model, Record};
use swbpipe_results::reader::{Basis, Held, Row};
use serde::Serialize;
use serde_json::Value;

use crate::completeness_checker::{
    check_completeness, AutomaticAnalysisStatus, CompletenessCheckInput, Dimension as Checked,
    QuantityIntent, RequiredFor, RequiredInput, SourceKind, SuppliedInput,
};
use crate::expression_evaluator::{
    evaluate, share_of_limit, BindingSource, ComparisonOperator, Dimension, EvaluationInput,
    EvaluationValue, Expression, FindingCode, Measure, Quantity, Unit, VariableBinding,
};
use crate::rule_pack_document::{
    decode_dimension, decode_expression, parse_solver_result_ref, plan_check_bases, BasisRef,
    CaseChoice, SolverResultSelector, RULE_REQUIRED_LOAD_CASE_MISSING,
    RULE_SOLVER_RESULT_ROW_AMBIGUOUS, RULE_SOLVER_RESULT_ROW_MISSING,
};
use crate::rule_solver_selection::{held_operand, row_matches, tie_rod_of};

pub use summary::{Greatest, Summary};

/// The model holds no value where the rule reads one.
pub const RULE_MODEL_VALUE_MISSING: &str = "RULE_MODEL_VALUE_MISSING";
/// The rule reads a gauge pressure and the model holds an absolute one, or the reverse.
pub const RULE_PRESSURE_BASIS_MISMATCH: &str = "RULE_PRESSURE_BASIS_MISMATCH";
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

/// One number with its unit, as given out.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Amount {
    pub value: f64,
    pub unit: String,
}

impl Amount {
    fn of(measure: &Measure) -> Self {
        Self { value: measure.value(), unit: measure.unit().to_string() }
    }
}

/// Whether a value keeps to the person's limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Within,
    Exceeding,
}

/// The outcome of a rule. A condition has no value, limit or ratio.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    pub standing: Standing,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Amount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Amount>,
    /// How near the value is to its limit, above 1 past it. The outcome never comes from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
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

/// One result an evaluation read, by its row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub input_id: String,
    pub row_id: String,
    pub ordinal: usize,
}

/// One rule on one case or combination at one place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evaluation {
    pub rule_id: String,
    pub rule: String,
    /// The case or combination, or `None` when the rule itself cannot be evaluated.
    pub basis: Option<BasisRef>,
    pub case: Option<String>,
    pub place: Option<Place>,
    pub result: Result<Outcome, Vec<Reason>>,
    pub readings: Vec<Reading>,
}

/// The outcomes of the person's rule pack, by its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackEvaluation {
    pub rule_pack_id: String,
    pub rule_pack: String,
    pub solve: String,
    pub model_state: String,
    pub evaluations: Vec<Evaluation>,
    /// Rules that chose no case or combination of this model.
    pub rules_without_a_case: Vec<String>,
}

enum Source {
    Result { selector: SolverResultSelector, each_place: bool },
    Model(ModelValue),
    Named(Option<Quantity>),
    Library,
    Unusable(Reason),
}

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
    name: String,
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
}

fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty())
}

fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn by_id<'a>(pack: &'a Value, list: &str, key: &str) -> HashMap<&'a str, &'a Value> {
    items(pack, list).iter().filter_map(|item| Some((item.get(key)?.as_str()?, item))).collect()
}

/// Evaluates every rule of the pack on each case or combination it applies to, at each
/// place it reads. `Err` when the results are not those of this state of the model.
pub fn evaluate_rule_pack(input: RunInput) -> Result<PackEvaluation, String> {
    let identity = input.results.identity();
    let state = input.model.state_id();
    if identity.state != state {
        return Err("These results come from another state of the model".to_string());
    }
    let mut reader = Reader {
        input,
        grammar_version: text(input.pack, "/grammar_version").unwrap_or_default(),
        kinds: HashMap::new(),
    };
    let declared = by_id(input.pack, "required_inputs", "input_id");
    let formulas = by_id(input.pack, "formula_declarations", "formula_id");
    let slots = by_id(input.pack, "value_slots", "slot_id");
    let mut evaluations = Vec::new();
    let mut rules_without_a_case = Vec::new();
    for (check, plan) in items(input.pack, "check_definitions").iter().zip(plan_check_bases(input.pack)) {
        let rule = Rule::read(check, &declared, &formulas, &slots);
        let chosen = match plan.bases {
            Ok(bases) => bases,
            Err(message) => {
                evaluations.push(rule.without(None, None, vec![Reason::new("RULE_CASES_MISSING", &rule.id, message)]));
                continue;
            }
        };
        let mut bases: Vec<BasisRef> = Vec::new();
        for choice in chosen.into_iter().flat_map(|planned| cases_of(input.model, &planned.chooses)) {
            if !bases.contains(&choice) {
                bases.push(choice);
            }
        }
        if bases.is_empty() {
            rules_without_a_case.push(rule.name.clone());
        }
        for basis in bases {
            reader.on_case(&rule, &basis, &mut evaluations);
        }
    }
    Ok(PackEvaluation {
        rule_pack_id: text(input.pack, "/metadata/rule_pack_id").unwrap_or_default().to_string(),
        rule_pack: text(input.pack, "/metadata/name")
            .or(text(input.pack, "/metadata/rule_pack_id"))
            .unwrap_or("Unnamed rule pack")
            .to_string(),
        solve: identity.solve.clone(),
        model_state: state,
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

fn limit(check: &Value, slots: &HashMap<&str, &Value>) -> Result<Measure, Reason> {
    let named: Vec<&str> =
        items(check, "value_slot_refs").iter().filter_map(|slot| text(slot, "/ref_id")).collect();
    let refuse = |subject: &str, message: &str| Err(Reason::new(RULE_LIMIT_MISSING, subject, message));
    let [slot_id] = named.as_slice() else {
        return refuse("value_slot_refs", "a rule that gives a value names one limit");
    };
    let Some(quantity) = slots.get(slot_id).and_then(|slot| named_quantity(slot)) else {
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
                    Ok(selector) => Self::Result { each_place: selector.entity_ref.is_none(), selector },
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
        let record = match (text(reference, "/record_ref"), text(reference, "/record_at")) {
            (Some(id), None) => Start::Named(id.to_string()),
            (None, Some("place")) => Start::Place,
            (None, Some("case")) => Start::Case,
            _ => return Err("name one record of the model, or the place or the case of the evaluation".into()),
        };
        let field = text(reference, "/field").ok_or("name the field of the model to read")?;
        let pressure_basis = text(reference, "/pressure_basis").map(str::to_string);
        if pressure_basis.as_deref().is_some_and(|basis| !["gauge", "absolute"].contains(&basis)) {
            return Err("a pressure is read as gauge or absolute".into());
        }
        let path = field.split('.').map(str::to_string).collect();
        Ok(Self::Model(ModelValue { record, path, pressure_basis }))
    }
}

impl Rule {
    fn read(
        check: &Value,
        declared: &HashMap<&str, &Value>,
        formulas: &HashMap<&str, &Value>,
        slots: &HashMap<&str, &Value>,
    ) -> Self {
        let id = text(check, "/check_id").unwrap_or("unnamed_rule").to_string();
        let named = items(check, "required_input_refs").iter().filter_map(|input| text(input, "/ref_id"));
        let inputs = named.map(|input_id| Input::read(input_id, declared.get(input_id).copied())).collect();
        let formula_id = text(check, "/formula_ref/ref_id").unwrap_or_default();
        let formula = match formulas.get(formula_id) {
            None => Err(Reason::new("INVALID_REFERENCE", formula_id, "the pack does not hold the rule's expression")),
            Some(formula) => decode_expression(
                formula.pointer("/declaration_payload/expression_ast").unwrap_or(&Value::Null),
            )
            .map(|expression| {
                let reads = items(formula, "input_refs").iter().filter_map(|input| text(input, "/ref_id"));
                (expression, reads.map(str::to_string).collect())
            })
            .map_err(|error| Reason::new("DECODE_ERROR", formula_id, format!("{error:?}"))),
        };
        Self {
            name: text(check, "/name").unwrap_or(&id).to_string(),
            id,
            inputs,
            formula,
            relation: relation(check),
            limit: limit(check, slots),
        }
    }

    fn without(&self, basis: Option<(&BasisRef, &str)>, place: Option<Place>, reasons: Vec<Reason>) -> Evaluation {
        Evaluation {
            rule_id: self.id.clone(),
            rule: self.name.clone(),
            basis: basis.map(|(basis, _)| basis.clone()),
            case: basis.map(|(_, name)| name.to_string()),
            place,
            result: Err(reasons),
            readings: Vec::new(),
        }
    }

    fn judge(&self, value: Option<EvaluationValue>) -> Result<Outcome, Vec<Reason>> {
        let standing = |holds| if holds { Standing::Within } else { Standing::Exceeding };
        let value = match value {
            Some(EvaluationValue::Boolean(holds)) => {
                return Ok(Outcome { standing: standing(holds), value: None, limit: None, ratio: None });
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
            value: Some(Amount::of(&value)),
            limit: Some(Amount::of(limit)),
            ratio: share_of_limit(&value, limit, upper),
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
    fn read(input_id: &str, declaration: Option<&Value>) -> Self {
        let Some(declaration) = declaration else {
            let reason = Reason::new("INVALID_REFERENCE", input_id, "the pack does not declare this input");
            return Self {
                declared: RequiredInput::rule_check_input(
                    input_id,
                    input_id,
                    SourceKind::Tbd,
                    QuantityIntent::new(Checked::Tbd, ""),
                ),
                dimension: None,
                source: Source::Unusable(reason),
            };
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
            Source::Result { .. } => BindingSource::SolverResultField,
            Source::Named(_) => BindingSource::UserSuppliedValue,
            _ => BindingSource::RulePackRequiredInput,
        }
    }
}

struct At<'r> {
    rule: &'r Rule,
    basis: &'r BasisRef,
    case: &'r str,
    place: Option<Place>,
    rows: BTreeMap<usize, Result<(usize, Row), Reason>>,
}

fn place_of(row: &Row) -> Place {
    Place {
        entity_ref: row.entity_ref.clone(),
        location: row.metadata.as_ref().map(|metadata| metadata.location.clone()),
    }
}

impl Reader<'_> {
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
            let message = format!("the model has no {} '{}'", basis.ref_type.replace('_', " "), basis.ref_id);
            let reason = Reason::new(RULE_REQUIRED_LOAD_CASE_MISSING, &basis.ref_id, message);
            evaluations.push(rule.without(Some((basis, &basis.ref_id)), None, vec![reason]));
            return;
        };
        let case = record.text("name").unwrap_or(&record.id);
        let mut fixed = BTreeMap::new();
        let mut each = Vec::new();
        let mut places: Vec<Place> = Vec::new();
        let mut known = HashMap::new();
        for (index, input) in rule.inputs.iter().enumerate() {
            let Source::Result { selector, each_place } = &input.source else { continue };
            let rows = self.rows(basis, &selector.result_kind);
            let found = rows.map(|rows| {
                let matching = rows.iter().filter(|(_, row, rod)| row_matches(selector, row, rod.as_deref()));
                matching.map(|(ordinal, row, _)| (*ordinal, row.clone())).collect::<Vec<_>>()
            });
            if !each_place {
                fixed.insert(index, found.and_then(|rows| the_one(input, basis, rows)));
                continue;
            }
            let mut at: HashMap<Place, Vec<(usize, Row)>> = HashMap::new();
            let mut unread = None;
            match found {
                Ok(rows) => {
                    for (ordinal, row) in rows {
                        let place = place_of(&row);
                        if known.insert(place.clone(), ()).is_none() {
                            places.push(place.clone());
                        }
                        at.entry(place).or_default().push((ordinal, row));
                    }
                }
                Err(reason) => unread = Some(reason),
            }
            each.push((index, at, unread));
        }
        // Why: A rule that found no place still has one evaluation, which says what is missing.
        let places: Vec<Option<Place>> = if each.is_empty() || places.is_empty() {
            vec![None]
        } else {
            places.into_iter().map(Some).collect()
        };
        for place in places {
            let mut rows = fixed.clone();
            for (index, at, unread) in &mut each {
                let here = place.as_ref().and_then(|place| at.remove(place)).unwrap_or_default();
                let read = match unread {
                    Some(reason) => Err(reason.clone()),
                    None => the_one(&rule.inputs[*index], basis, here),
                };
                rows.insert(*index, read);
            }
            evaluations.push(self.evaluate(At { rule, basis, case, place, rows }));
        }
    }

    fn evaluate(&self, mut at: At) -> Evaluation {
        let mut reasons = Vec::new();
        let mut readings = Vec::new();
        let mut bindings = Vec::new();
        let mut supplied = Vec::new();
        for (index, input) in at.rule.inputs.iter().enumerate() {
            let read = match &input.source {
                Source::Result { .. } => at.rows.remove(&index).unwrap().and_then(|(ordinal, row)| {
                    let input_id = input.declared.input_id.clone();
                    let value = result_value(input, &row)?;
                    readings.push(Reading { input_id, row_id: row.id, ordinal });
                    Ok(Some(value))
                }),
                Source::Model(value) => self.model_value(input, value, &at).map(Some),
                Source::Named(value) => Ok(value.clone()),
                Source::Library => Ok(self.library_value(input)),
                Source::Unusable(reason) => Err(reason.clone()),
            };
            match read {
                Ok(Some(quantity)) => {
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
            _ if !reasons.is_empty() => Err(reasons),
            Err(reason) => Err(vec![reason.clone()]),
            Ok((expression, reads)) => {
                bindings.retain(|binding| reads.contains(&binding.variable_id));
                let result = evaluate(&EvaluationInput {
                    expression: expression.clone(),
                    bindings,
                    required_variable_ids: reads.clone(),
                    statuses: Vec::new(),
                    declared_grammar_version: self.grammar_version.to_string(),
                });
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
        let mut evaluation = at.rule.without(Some((at.basis, at.case)), at.place, Vec::new());
        evaluation.result = result;
        evaluation.readings = readings;
        evaluation
    }

    fn library_value(&self, input: &Input) -> Option<Quantity> {
        let named = |value: &&LibraryValue| value.input_id == input.declared.input_id;
        let value = self.input.library_values.iter().find(named)?;
        Quantity::new(value.value, input.dimension?, &value.unit).ok()
    }

    fn model_value(&self, input: &Input, value: &ModelValue, at: &At) -> Result<Quantity, Reason> {
        let subject = &input.declared.input_id;
        let missing = |message: String| Reason::new(RULE_MODEL_VALUE_MISSING, subject, message);
        let start = match &value.record {
            Start::Named(id) => id.as_str(),
            Start::Case => at.basis.ref_id.as_str(),
            Start::Place => at.place.as_ref().map(|place| place.entity_ref.as_str())
                .ok_or_else(|| missing("the evaluation has no place to read the model at".into()))?,
        };
        let find = |id: &str| self.input.model.get(id).ok_or_else(|| missing(format!("the model has no record '{id}'")));
        let mut record = find(start)?;
        let (last, on_the_way) = value.path.split_last().unwrap();
        for field in on_the_way {
            let next = record.text(field)
                .ok_or_else(|| missing(format!("'{}' names no record in its field {field}", record.id)))?;
            record = find(next)?;
        }
        let Some(Datum::Quantity(quantity)) = record.entered(last) else {
            return Err(missing(format!("'{}' holds no value in its field {last}", record.id)));
        };
        let held = record.text("pressure_basis").filter(|_| last == "pressure");
        if held != value.pressure_basis.as_deref() {
            let says = |basis: Option<&str>| basis.map_or("neither gauge nor absolute".to_string(), |basis| format!("{basis} pressure"));
            let message = format!("the rule reads {} and the model holds {}", says(value.pressure_basis.as_deref()), says(held));
            return Err(Reason::new(RULE_PRESSURE_BASIS_MISMATCH, subject, message));
        }
        let dimension = input.dimension.ok_or_else(|| missing("the pack does not say what kind of quantity this is".into()))?;
        Quantity::new(quantity.value, dimension, &quantity.unit).map_err(|error| missing(error.to_string()))
    }
}

fn the_one(input: &Input, basis: &BasisRef, mut rows: Vec<(usize, Row)>) -> Result<(usize, Row), Reason> {
    let subject = &input.declared.input_id;
    let Source::Result { selector, .. } = &input.source else { unreachable!() };
    let on = format!("{} '{}'", basis.ref_type.replace('_', " "), basis.ref_id);
    match rows.len() {
        1 => Ok(rows.remove(0)),
        0 => {
            let message = format!("no result '{}' on {on} is the one this input names", selector.result_kind);
            Err(Reason::new(RULE_SOLVER_RESULT_ROW_MISSING, subject, message))
        }
        many => {
            let message = format!("{many} results '{}' on {on} fit this input, which must name one", selector.result_kind);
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
