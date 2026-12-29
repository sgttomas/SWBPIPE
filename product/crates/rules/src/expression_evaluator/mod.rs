//! Evaluates the expressions of the engineer's rules.
//!
//! An expression is a tree. Evaluation reads the values bound to it and nothing
//! else, and gives a value with its unit, or a finding that says why it has none
//! and where in the expression the reason lies. It reaches no file, network,
//! process or host code.
//!
//! The language has arithmetic, powers and roots, the six comparisons, `and`, `or`
//! and `not`, a condition, minimum and maximum, interpolation, and exact and step
//! lookup. An argument outside a table has no value there. Nothing is
//! extrapolated or clamped.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

use serde::Serialize;

pub use open_pipe_stress_units::Dimension;

mod exact;
mod unit;
use exact::{begin_work, conversion_made, work_done, Real, Refusal};
pub use unit::{Measure, Power, Unit, UnitRefusal};

/// The version of the language this evaluator implements. Version 1.1.0 adds powers
/// and roots, keeps every unit arithmetic gives, and converts units. A pack's
/// checksum covers the version it declares.
pub const GRAMMAR_VERSION: &str = "1.1.0";

/// The versions a pack may declare. Any other gives no value.
pub const SUPPORTED_GRAMMAR_VERSIONS: &[&str] = &["1.0.0", "1.1.0"];

/// The most parts and table rows, taken together, that one expression may have.
pub const MOST_PARTS: usize = 10_000;

/// How deep the parts of one expression may nest.
pub const DEEPEST_PART: usize = 64;

/// The most work one evaluation may take, in products of 32-bit pieces of its numbers.
/// It is counted, so the same expression is refused on every machine.
pub const MOST_WORK: u64 = 100_000_000;

/// Returns true when `version` is a declared grammar version this evaluator
/// supports (exact match against [`SUPPORTED_GRAMMAR_VERSIONS`]).
pub fn grammar_version_supported(version: &str) -> bool {
    SUPPORTED_GRAMMAR_VERSIONS.contains(&version.trim())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisStatus {
    ModelIncomplete,
    MechanicsSolved,
    RuleInputsIncomplete,
    UserRuleChecked,
    UserRuleFailed,
    HumanReviewRequired,
    HumanApprovedForProject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingSource {
    RulePackRequiredInput,
    UserSuppliedValue,
    SolverResultField,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    pub value: f64,
    pub dimension: Dimension,
    pub unit_ref: String,
    pub unit_required: bool,
    pub dimension_check_required: bool,
}

impl Quantity {
    pub fn new(
        value: f64,
        dimension: Dimension,
        unit_ref: impl Into<String>,
    ) -> Result<Self, EvaluationError> {
        validate_finite("quantity", value)?;
        let unit_ref = unit_ref.into();
        if unit_ref.trim().is_empty() {
            return Err(EvaluationError::MissingUnitRef { name: "quantity" });
        }
        Ok(Self {
            value,
            dimension,
            unit_ref: unit_ref.trim().to_string(),
            unit_required: true,
            dimension_check_required: true,
        })
    }

    pub fn dimensionless(value: f64, unit_ref: impl Into<String>) -> Result<Self, EvaluationError> {
        Self::new(value, Dimension::Dimensionless, unit_ref)
    }

}

#[derive(Debug, Clone, PartialEq)]
pub struct VariableBinding {
    pub variable_id: String,
    pub source: BindingSource,
    pub quantity: Option<Quantity>,
}

impl VariableBinding {
    pub fn new(variable_id: impl Into<String>, source: BindingSource, quantity: Quantity) -> Self {
        Self {
            variable_id: variable_id.into(),
            source,
            quantity: Some(quantity),
        }
    }

    pub fn missing(variable_id: impl Into<String>, source: BindingSource) -> Self {
        Self {
            variable_id: variable_id.into(),
            source,
            quantity: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Abs,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOperator {
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggregateFunction {
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupMode {
    /// The argument must exactly equal a row argument; in-range misses are
    /// blocking [`FindingCode::TableKeyNotFound`] findings.
    Exact,
    /// Step function: the row with the largest argument less than or equal to
    /// the lookup argument applies. Arguments outside the closed
    /// `[first, last]` row-argument range are blocking
    /// [`FindingCode::TableOutOfRange`] findings — never clamped.
    Step,
}

/// One row of a user-supplied table. Values are user value-slots; the table
/// mechanism is public, the values are not repository content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableRow {
    pub argument: f64,
    pub result: f64,
}

/// User-supplied monotone table for interpolation and lookup.
///
/// Row arguments must be strictly increasing. Out-of-range arguments are
/// blocking diagnostics: this evaluator never extrapolates and never clamps.
#[derive(Debug, Clone, PartialEq)]
pub struct UserTable {
    pub table_id: String,
    pub argument_dimension: Dimension,
    pub argument_unit_ref: String,
    pub result_dimension: Dimension,
    pub result_unit_ref: String,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonOperator {
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Literal(Quantity),
    VariableRef(String),
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Compare {
        operator: ComparisonOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    /// The base to the exponent, which is a plain number. A base with a unit takes an
    /// exponent written in the expression as an exact fraction, so that the unit of
    /// the result never depends on a value.
    Power {
        base: Box<Expression>,
        exponent: Box<Expression>,
    },
    /// The root of a whole degree, 2 or more. Degree 2 is the square root.
    Root {
        degree: u32,
        operand: Box<Expression>,
    },
    /// Boolean conjunction/disjunction. Evaluation never short-circuits on a
    /// value: the right operand is evaluated even when the left one decides
    /// the result, so a blocking diagnostic in it still blocks. Operands are
    /// evaluated left to right, and evaluation stops at the first operand
    /// that blocks, so a later operand's diagnostics are not reported.
    Logical {
        operator: LogicalOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    /// The branch the condition chooses, unchanged and in its own unit. Both branches
    /// are evaluated and must be of one kind. A missing value or a wrong type refuses
    /// in either. A reason that depends on a value, such as a zero divisor, refuses
    /// only in the branch taken, so a condition can guard a division.
    Select {
        condition: Box<Expression>,
        then_branch: Box<Expression>,
        else_branch: Box<Expression>,
    },
    /// The least or greatest of one or more quantities that convert to each other,
    /// unchanged and in its own unit. Operands are evaluated left to right, but
    /// their order never decides the result.
    Aggregate {
        function: AggregateFunction,
        operands: Vec<Expression>,
    },
    /// Piecewise-linear interpolation over a user-supplied monotone table
    /// (at least two rows). Arguments outside the closed row-argument range
    /// are blocking findings — no extrapolation, no clamping.
    Interpolate {
        table: UserTable,
        argument: Box<Expression>,
    },
    /// Exact or step lookup over a user-supplied monotone table.
    Lookup {
        table: UserTable,
        mode: LookupMode,
        argument: Box<Expression>,
    },
    UnsupportedForm {
        form_id: String,
    },
    UnsafeHostAccess {
        request: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvaluationValue {
    Quantity(Measure),
    Boolean(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingCode {
    UnsafeConstruct,
    UnsupportedExpressionForm,
    MissingVariable,
    DuplicateBinding,
    InvalidReference,
    MissingRequiredValue,
    /// A value that must be finite is not: a variable binding, a literal, an
    /// arithmetic, conversion or interpolation result (an overflow), or a NaN
    /// table argument. Always blocking.
    NonFiniteInput,
    /// A result that is not zero falls below the smallest binary64 number of full
    /// precision.
    ResultTooSmall,
    /// Two quantities, or one and zero, are too close to say which is larger. This can
    /// arise only where an answer is no fraction and no root of one, as with pi.
    OrderNotEstablished,
    /// The expression has too many parts, nests too deep or takes too much work.
    ExpressionTooLarge,
    /// The operation has no real answer: an even root of a negative number, a
    /// negative number to a fractional power, or zero to the power zero.
    OutsideDomain,
    DivisionByZero,
    UnitMetadataMissing,
    UnitMismatch,
    DimensionMismatch,
    TypeMismatch,
    StatusBoundaryViolation,
    /// The declared rule-pack grammar version is missing, malformed, or not
    /// in [`SUPPORTED_GRAMMAR_VERSIONS`]. Always blocking (`RULE_EVALUATOR_ERROR`
    /// class) — the evaluator never falls back to best-effort evaluation.
    UnsupportedGrammarVersion,
    /// User-supplied table is structurally invalid (empty id, missing unit
    /// metadata, too few rows, non-finite values, or non-strictly-increasing
    /// arguments).
    TableMalformed,
    /// Interpolation/lookup argument is outside the closed row-argument
    /// range. Blocking: no silent extrapolation, no clamping.
    TableOutOfRange,
    /// Exact-mode lookup argument is inside the table range but matches no
    /// row argument exactly.
    TableKeyNotFound,
}

impl FindingCode {
    // Why: These reasons count only in the branch a condition takes.
    fn depends_on_a_value(self) -> bool {
        matches!(
            self,
            Self::DivisionByZero
                | Self::NonFiniteInput
                | Self::ResultTooSmall
                | Self::OutsideDomain
                | Self::OrderNotEstablished
                | Self::TableOutOfRange
                | Self::TableKeyNotFound
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationFinding {
    pub code: FindingCode,
    pub subject_id: String,
    pub message: String,
    /// The part of the expression the reason lies in, such as `expression.left`.
    /// A finding about the inputs or the declared version has its own place.
    pub path: String,
}

impl EvaluationFinding {
    fn new(code: FindingCode, subject_id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            subject_id: subject_id.into(),
            message: message.into(),
            path: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationInput {
    pub expression: Expression,
    pub bindings: Vec<VariableBinding>,
    pub required_variable_ids: Vec<String>,
    pub statuses: Vec<AnalysisStatus>,
    /// Grammar version declared by the rule pack (the same value bound inside
    /// the JCS-hashed `rule_pack_checksum` payload). A version outside
    /// [`SUPPORTED_GRAMMAR_VERSIONS`] blocks evaluation.
    pub declared_grammar_version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationResult {
    pub value: Option<EvaluationValue>,
    pub statuses: Vec<AnalysisStatus>,
    pub source_variable_ids: Vec<String>,
    /// Whether quantities of different units met on the way to the value.
    pub converted: bool,
    pub findings: Vec<EvaluationFinding>,
}

impl EvaluationResult {
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvaluationError {
    NonFiniteInput { name: &'static str, value: f64 },
    MissingUnitRef { name: &'static str },
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { name, value } => {
                write!(f, "{name} must be finite, got {value}")
            }
            Self::MissingUnitRef { name } => {
                write!(f, "{name} must include an explicit unit reference")
            }
        }
    }
}

impl Error for EvaluationError {}

pub fn evaluate(input: &EvaluationInput) -> EvaluationResult {
    let mut findings = Vec::new();
    check_grammar_version(&input.declared_grammar_version, &mut findings);
    let statuses = collect_statuses(&input.statuses, &mut findings);
    let binding_map = build_binding_map(&input.bindings, &mut findings);
    check_required_variables(&input.required_variable_ids, &binding_map, &mut findings);
    for finding in &mut findings {
        finding.path = "inputs".to_string();
    }

    let mut source_variable_ids = Vec::new();
    if let Some(finding) = beyond_size(&input.expression) {
        findings.push(finding);
        return EvaluationResult { value: None, statuses, source_variable_ids, converted: false, findings };
    }
    begin_work();
    let value = eval_part(
        "expression",
        &input.expression,
        &binding_map,
        &mut source_variable_ids,
        &mut findings,
    );

    let converted = conversion_made();

    if let Some(EvaluationValue::Quantity(own)) = &value {
        let settled = own.settles();
        // Why: Rounding the result is work too, and counts before the value is given.
        let mut finding = if work_done() > MOST_WORK {
            Some(too_much_work())
        } else {
            (!settled).then(|| {
                EvaluationFinding::new(
                    FindingCode::OrderNotEstablished,
                    "value",
                    "the result is too close to 1, or to the middle between two numbers, to say which it is",
                )
            })
        };
        if let Some(finding) = &mut finding {
            finding.path = "expression".to_string();
        }
        findings.extend(finding);
    }
    source_variable_ids.sort();
    source_variable_ids.dedup();

    EvaluationResult {
        value: if findings.is_empty() { value } else { None },
        statuses,
        source_variable_ids,
        converted,
        findings,
    }
}

fn inner_parts(expression: &Expression) -> Vec<&Expression> {
    match expression {
        Expression::Literal(_)
        | Expression::VariableRef(_)
        | Expression::UnsupportedForm { .. }
        | Expression::UnsafeHostAccess { .. } => Vec::new(),
        Expression::Unary { operand, .. } | Expression::Root { operand, .. } => vec![operand],
        Expression::Power { base, exponent } => vec![base, exponent],
        Expression::Binary { left, right, .. }
        | Expression::Compare { left, right, .. }
        | Expression::Logical { left, right, .. } => vec![left, right],
        Expression::Select { condition, then_branch, else_branch } => {
            vec![condition, then_branch, else_branch]
        }
        Expression::Aggregate { operands, .. } => operands.iter().collect(),
        Expression::Interpolate { argument, .. } | Expression::Lookup { argument, .. } => vec![argument],
    }
}

// Why: The walk itself stops at the limits, so nothing deeper is ever visited.
fn beyond_size(expression: &Expression) -> Option<EvaluationFinding> {
    fn walk(expression: &Expression, depth: usize, parts: &mut usize) -> bool {
        *parts += 1;
        if depth > DEEPEST_PART || *parts > MOST_PARTS {
            return false;
        }
        if let Expression::Interpolate { table, .. } | Expression::Lookup { table, .. } = expression {
            *parts = parts.saturating_add(table.rows.len());
        }
        *parts <= MOST_PARTS && inner_parts(expression).into_iter().all(|part| walk(part, depth + 1, parts))
    }
    let mut parts = 0;
    if walk(expression, 1, &mut parts) {
        return None;
    }
    let message = if parts > MOST_PARTS {
        format!("an expression may have at most {MOST_PARTS} parts and table rows together")
    } else {
        format!("the parts of an expression may nest at most {DEEPEST_PART} deep")
    };
    let mut finding = EvaluationFinding::new(FindingCode::ExpressionTooLarge, "expression", message);
    finding.path = "expression".to_string();
    Some(finding)
}

fn build_binding_map<'a>(
    bindings: &'a [VariableBinding],
    findings: &mut Vec<EvaluationFinding>,
) -> HashMap<&'a str, &'a VariableBinding> {
    let mut map = HashMap::new();
    let mut seen = HashSet::new();
    for binding in bindings {
        if binding.variable_id.trim().is_empty() {
            findings.push(EvaluationFinding::new(
                FindingCode::InvalidReference,
                "binding",
                "variable binding id must not be empty",
            ));
            continue;
        }
        if !seen.insert(binding.variable_id.as_str()) {
            findings.push(EvaluationFinding::new(
                FindingCode::DuplicateBinding,
                &binding.variable_id,
                "duplicate variable binding",
            ));
            continue;
        }
        if let Some(quantity) = &binding.quantity {
            if !quantity.value.is_finite() {
                findings.push(EvaluationFinding::new(
                    FindingCode::NonFiniteInput,
                    &binding.variable_id,
                    "variable binding quantity must be finite",
                ));
                continue;
            }
            if !quantity_has_required_metadata(quantity) {
                findings.push(unit_metadata_missing(&binding.variable_id));
                continue;
            }
        }
        map.insert(binding.variable_id.as_str(), binding);
    }
    map
}

fn check_required_variables(
    required_variable_ids: &[String],
    bindings: &HashMap<&str, &VariableBinding>,
    findings: &mut Vec<EvaluationFinding>,
) {
    let mut seen = HashSet::new();
    for variable_id in required_variable_ids {
        if variable_id.trim().is_empty() {
            findings.push(EvaluationFinding::new(
                FindingCode::InvalidReference,
                "required_variable",
                "required variable id must not be empty",
            ));
            continue;
        }
        if !seen.insert(variable_id.as_str()) {
            findings.push(EvaluationFinding::new(
                FindingCode::DuplicateBinding,
                variable_id,
                "duplicate required variable id",
            ));
            continue;
        }
        match bindings.get(variable_id.as_str()) {
            Some(binding) if binding.quantity.is_some() => {}
            Some(_) => findings.push(EvaluationFinding::new(
                FindingCode::MissingRequiredValue,
                variable_id,
                "required variable has no supplied value",
            )),
            None => findings.push(EvaluationFinding::new(
                FindingCode::MissingRequiredValue,
                variable_id,
                "required variable is not bound",
            )),
        }
    }
}

fn eval_expression(
    expression: &Expression,
    bindings: &HashMap<&str, &VariableBinding>,
    source_variable_ids: &mut Vec<String>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    match expression {
        Expression::Literal(quantity) => {
            if !quantity.value.is_finite() {
                findings.push(EvaluationFinding::new(
                    FindingCode::NonFiniteInput,
                    "literal",
                    "literal quantity must be finite",
                ));
                None
            } else {
                entered("literal", quantity, findings).map(EvaluationValue::Quantity)
            }
        }
        Expression::VariableRef(variable_id) => {
            eval_variable_ref(variable_id, bindings, source_variable_ids, findings)
        }
        Expression::Unary { operator, operand } => {
            let value = eval_part(".operand", operand, bindings, source_variable_ids, findings)?;
            eval_unary(*operator, value, findings)
        }
        Expression::Binary {
            operator,
            left,
            right,
        } => {
            let left = eval_part(".left", left, bindings, source_variable_ids, findings)?;
            let right = eval_part(".right", right, bindings, source_variable_ids, findings)?;
            eval_binary(*operator, left, right, findings)
        }
        Expression::Power { base, exponent } => {
            let written = written_number(exponent);
            let base = eval_part(".base", base, bindings, source_variable_ids, findings)?;
            let exponent = eval_part(".exponent", exponent, bindings, source_variable_ids, findings)?;
            eval_power(base, exponent, written, findings)
        }
        Expression::Root { degree, operand } => {
            let value = eval_part(".operand", operand, bindings, source_variable_ids, findings)?;
            eval_root(*degree, value, findings)
        }
        Expression::Compare {
            operator,
            left,
            right,
        } => {
            let left = eval_part(".left", left, bindings, source_variable_ids, findings)?;
            let right = eval_part(".right", right, bindings, source_variable_ids, findings)?;
            eval_compare(*operator, left, right, findings)
        }
        Expression::Logical {
            operator,
            left,
            right,
        } => {
            // No value short-circuit: the right operand is evaluated even
            // when the left decides; evaluation stops at the first that blocks.
            let left = eval_part(".left", left, bindings, source_variable_ids, findings)?;
            let right = eval_part(".right", right, bindings, source_variable_ids, findings)?;
            eval_logical(*operator, left, right, findings)
        }
        Expression::Select {
            condition,
            then_branch,
            else_branch,
        } => {
            let condition = eval_part(".condition", condition, bindings, source_variable_ids, findings)?;
            let taken = truth(&condition, findings)?;
            let then_value = eval_branch(".then", then_branch, taken, bindings, source_variable_ids, findings);
            let else_value = eval_branch(".else", else_branch, !taken, bindings, source_variable_ids, findings);
            eval_select(condition, then_value?, else_value?, findings)
        }
        Expression::Aggregate { function, operands } => {
            let mut values = Vec::with_capacity(operands.len());
            for (index, operand) in operands.iter().enumerate() {
                let step = format!(".operands[{index}]");
                values.push(eval_part(&step, operand, bindings, source_variable_ids, findings)?);
            }
            eval_aggregate(*function, values, findings)
        }
        Expression::Interpolate { table, argument } => eval_table_expression(
            table,
            None,
            argument,
            bindings,
            source_variable_ids,
            findings,
        ),
        Expression::Lookup {
            table,
            mode,
            argument,
        } => eval_table_expression(
            table,
            Some(*mode),
            argument,
            bindings,
            source_variable_ids,
            findings,
        ),
        Expression::UnsupportedForm { form_id } => {
            findings.push(EvaluationFinding::new(
                FindingCode::UnsupportedExpressionForm,
                form_id,
                "expression form is not supported by this evaluator",
            ));
            None
        }
        Expression::UnsafeHostAccess { request } => {
            findings.push(EvaluationFinding::new(
                FindingCode::UnsafeConstruct,
                request,
                "host-language, filesystem, network, process, plugin, or reflection access is not permitted",
            ));
            None
        }
    }
}

fn eval_part(
    place: &str,
    expression: &Expression,
    bindings: &HashMap<&str, &VariableBinding>,
    source_variable_ids: &mut Vec<String>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let first = findings.len();
    let mut value = eval_expression(expression, bindings, source_variable_ids, findings);
    // Why: An order given up for lack of steps is not an order too close to tell.
    let gave_up = |found: &[EvaluationFinding]| {
        found.last().is_some_and(|last| last.code == FindingCode::OrderNotEstablished)
    };
    if work_done() > MOST_WORK && (value.is_some() || gave_up(&findings[first..])) {
        findings.truncate(first);
        findings.push(too_much_work());
        value = None;
    }
    for finding in &mut findings[first..] {
        finding.path.insert_str(0, place);
    }
    value
}

fn too_much_work() -> EvaluationFinding {
    EvaluationFinding::new(
        FindingCode::ExpressionTooLarge,
        "expression",
        "working the expression out exactly takes more steps than one evaluation may",
    )
}

fn eval_branch(
    place: &str,
    branch: &Expression,
    needed: bool,
    bindings: &HashMap<&str, &VariableBinding>,
    source_variable_ids: &mut Vec<String>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let first = findings.len();
    let value = eval_part(place, branch, bindings, source_variable_ids, findings);
    if needed || !findings[first..].iter().any(|finding| finding.code.depends_on_a_value()) {
        return value;
    }
    findings.truncate(first);
    let kind = kind_of_part(place, branch, bindings, findings);
    // Why: Every value the branch reads is a source, wherever its evaluation stopped.
    if kind.is_some() {
        add_variables(branch, source_variable_ids);
    }
    kind
}

fn add_variables(expression: &Expression, source_variable_ids: &mut Vec<String>) {
    if let Expression::VariableRef(variable_id) = expression {
        source_variable_ids.push(variable_id.clone());
    }
    for part in inner_parts(expression) {
        add_variables(part, source_variable_ids);
    }
}

// Why: The branch not taken needs a kind, and must not hide a missing input or a wrong type.
fn kind_of_part(
    place: &str,
    expression: &Expression,
    bindings: &HashMap<&str, &VariableBinding>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let mut env = TypeEnv::new();
    for (id, binding) in bindings {
        if let Some(quantity) = &binding.quantity {
            env.insert_typed(*id, quantity.dimension, &quantity.unit_ref);
        }
    }
    let mut fixed = Vec::new();
    let kind = static_type(expression, &env, place, &mut fixed);
    findings.extend(fixed.into_iter().map(|finding| {
        let bound = finding.code == FindingCode::MissingVariable
            && bindings.contains_key(finding.subject_id.as_str());
        let mut own = if bound {
            without_value(&finding.subject_id)
        } else {
            EvaluationFinding::new(finding.code, &finding.subject_id, finding.message)
        };
        own.path = finding.path;
        own
    }));
    static_shadow(&kind)
}

fn entered(
    subject_id: &str,
    quantity: &Quantity,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<Measure> {
    if !quantity_has_required_metadata(quantity) {
        findings.push(unit_metadata_missing(subject_id));
        return None;
    }
    let unit = entered_unit(subject_id, quantity.dimension, &quantity.unit_ref, findings)?;
    Some(Measure::new(quantity.value, unit))
}

fn entered_unit(
    subject_id: &str,
    dimension: Dimension,
    unit_ref: &str,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<Unit> {
    match Unit::entered(unit_ref, dimension) {
        Ok(unit) => Some(unit),
        Err(UnitRefusal::Unresolved) => {
            findings.push(unit_metadata_missing(subject_id));
            None
        }
        Err(UnitRefusal::OtherDimension) => {
            findings.push(EvaluationFinding::new(
                FindingCode::DimensionMismatch,
                subject_id,
                format!("{} is not a unit of {}", unit_ref.trim(), dimension.as_str()),
            ));
            None
        }
    }
}

fn eval_variable_ref(
    variable_id: &str,
    bindings: &HashMap<&str, &VariableBinding>,
    source_variable_ids: &mut Vec<String>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    if variable_id.trim().is_empty() {
        findings.push(EvaluationFinding::new(
            FindingCode::InvalidReference,
            "variable_ref",
            "variable reference must not be empty",
        ));
        return None;
    }

    let Some(binding) = bindings.get(variable_id) else {
        findings.push(EvaluationFinding::new(
            FindingCode::MissingVariable,
            variable_id,
            "variable reference is not bound",
        ));
        return None;
    };
    let Some(quantity) = &binding.quantity else {
        findings.push(without_value(variable_id));
        return None;
    };
    source_variable_ids.push(variable_id.to_string());
    entered(variable_id, quantity, findings).map(EvaluationValue::Quantity)
}

fn without_value(variable_id: &str) -> EvaluationFinding {
    let message = "variable reference has no supplied value";
    EvaluationFinding::new(FindingCode::MissingRequiredValue, variable_id, message)
}

fn eval_unary(
    operator: UnaryOperator,
    value: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let (subject_id, needs) = match operator {
        UnaryOperator::Negate => ("unary_negate", "cannot negate a boolean expression"),
        UnaryOperator::Abs => {
            ("unary_abs", "cannot take the absolute value of a boolean expression")
        }
        UnaryOperator::Not => ("unary_not", "logical not requires a boolean expression"),
    };
    match (operator, value) {
        (UnaryOperator::Not, EvaluationValue::Boolean(value)) => {
            Some(EvaluationValue::Boolean(!value))
        }
        (UnaryOperator::Negate, EvaluationValue::Quantity(quantity)) => {
            scalable(subject_id, &quantity, findings)?;
            let number = quantity.number().clone().negated();
            Some(EvaluationValue::Quantity(Measure::of(number, quantity.unit().clone())))
        }
        (UnaryOperator::Abs, EvaluationValue::Quantity(quantity)) => {
            scalable(subject_id, &quantity, findings)?;
            let below = quantity.number().sign() == Some(Ordering::Less);
            let number = quantity.number().clone();
            let number = if below { number.negated() } else { number };
            Some(EvaluationValue::Quantity(Measure::of(number, quantity.unit().clone())))
        }
        _ => {
            findings.push(EvaluationFinding::new(FindingCode::TypeMismatch, subject_id, needs));
            None
        }
    }
}

// Why: Twice 20 degC has no one meaning.
fn scalable(
    subject_id: &str,
    quantity: &Measure,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<()> {
    if !quantity.unit().is_absolute_temperature() {
        return Some(());
    }
    findings.push(EvaluationFinding::new(
        FindingCode::UnsupportedExpressionForm,
        subject_id,
        "a temperature cannot be scaled; subtract another temperature first and use the difference",
    ));
    None
}

fn eval_logical(
    operator: LogicalOperator,
    left: EvaluationValue,
    right: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let (EvaluationValue::Boolean(left), EvaluationValue::Boolean(right)) = (left, right) else {
        findings.push(EvaluationFinding::new(
            FindingCode::TypeMismatch,
            "logical_expression",
            "logical and/or requires boolean operands",
        ));
        return None;
    };
    let result = match operator {
        LogicalOperator::And => left && right,
        LogicalOperator::Or => left || right,
    };
    Some(EvaluationValue::Boolean(result))
}

fn truth(condition: &EvaluationValue, findings: &mut Vec<EvaluationFinding>) -> Option<bool> {
    if let EvaluationValue::Boolean(condition) = condition {
        return Some(*condition);
    }
    findings.push(EvaluationFinding::new(
        FindingCode::TypeMismatch,
        "select_condition",
        "select condition must be a boolean expression",
    ));
    None
}

fn eval_select(
    condition: EvaluationValue,
    then_value: EvaluationValue,
    else_value: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let condition = truth(&condition, findings)?;
    match (then_value, else_value) {
        (EvaluationValue::Boolean(then_value), EvaluationValue::Boolean(else_value)) => {
            Some(EvaluationValue::Boolean(if condition {
                then_value
            } else {
                else_value
            }))
        }
        (EvaluationValue::Quantity(then_value), EvaluationValue::Quantity(else_value)) => {
            convertible("select_branches", then_value.unit(), else_value.unit(), findings)?;
            Some(EvaluationValue::Quantity(if condition {
                then_value
            } else {
                else_value
            }))
        }
        _ => {
            findings.push(EvaluationFinding::new(
                FindingCode::TypeMismatch,
                "select_branches",
                "select branches must both be quantities or both be booleans",
            ));
            None
        }
    }
}

fn eval_aggregate(
    function: AggregateFunction,
    values: Vec<EvaluationValue>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let subject_id = match function {
        AggregateFunction::Min => "min",
        AggregateFunction::Max => "max",
    };
    let mut quantities = Vec::with_capacity(values.len());
    for value in values {
        let EvaluationValue::Quantity(quantity) = value else {
            findings.push(EvaluationFinding::new(
                FindingCode::TypeMismatch,
                subject_id,
                "min/max operands must be numeric quantities",
            ));
            return None;
        };
        quantities.push(quantity);
    }
    let Some(first) = quantities.first().cloned() else {
        findings.push(EvaluationFinding::new(
            FindingCode::UnsupportedExpressionForm,
            subject_id,
            "min/max requires at least one operand",
        ));
        return None;
    };
    for quantity in &quantities[1..] {
        convertible(subject_id, first.unit(), quantity.unit(), findings)?;
    }
    let sought = if matches!(function, AggregateFunction::Max) { Ordering::Greater } else { Ordering::Less };
    let name = |of: &Measure| of.unit().to_string();
    let leads = |one: &Measure| {
        quantities.iter().all(|other| {
            std::ptr::eq(one, other)
                || one.order(other).is_some_and(|order| order == sought || order.is_eq())
        })
    };
    let near = quantities[1..].iter().fold(&quantities[0], |chosen, quantity| {
        match quantity.order(&chosen) {
            Some(order) if order == sought => quantity,
            _ => chosen,
        }
    });
    // Why: The operand chosen must be ordered against each other one, whatever order they are in.
    let mut leading: Vec<&Measure> = quantities
        .iter()
        .filter(|other| {
            std::ptr::eq(near, *other)
                || other.order(near).is_some_and(|order| order == sought || order.is_eq())
        })
        .collect();
    leading.sort_by_cached_key(|quantity| name(quantity));
    let chosen = leading.into_iter().find(|quantity| work_done() <= MOST_WORK && leads(quantity));
    established(chosen.cloned(), subject_id, findings).map(EvaluationValue::Quantity)
}

fn convertible(
    subject_id: &str,
    left: &Unit,
    right: &Unit,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<()> {
    if left.converts_to(right) {
        return Some(());
    }
    let (code, message) = if left.is_absolute_temperature() != right.is_absolute_temperature()
        && left.powers_match(right)
    {
        (
            FindingCode::DimensionMismatch,
            "one is a temperature and the other a difference of temperatures".to_string(),
        )
    } else if !left.same_dimension(right) {
        (
            FindingCode::DimensionMismatch,
            format!("{left} and {right} are not units of the same kind of quantity"),
        )
    } else {
        let unknown = left.unknown_symbol().or(right.unknown_symbol()).unwrap_or_default();
        (
            FindingCode::UnitMismatch,
            format!("{left} and {right} do not convert, because {unknown} is not a catalogue unit"),
        )
    };
    findings.push(EvaluationFinding::new(code, subject_id, message));
    None
}

/// Validates a user-supplied table. Findings are pushed in a fixed order
/// (id, unit metadata, row count, per-row finiteness, monotonicity) so the
/// diagnostic stream stays deterministic.
pub(crate) fn validate_table(
    table: &UserTable,
    minimum_rows: usize,
    findings: &mut Vec<EvaluationFinding>,
) -> bool {
    let mut valid = true;
    let subject_id = if table.table_id.trim().is_empty() {
        valid = false;
        findings.push(EvaluationFinding::new(
            FindingCode::TableMalformed,
            "table",
            "table id must not be empty",
        ));
        "table".to_string()
    } else {
        table.table_id.trim().to_string()
    };

    if table.argument_unit_ref.trim().is_empty() || table.result_unit_ref.trim().is_empty() {
        valid = false;
        findings.push(EvaluationFinding::new(
            FindingCode::TableMalformed,
            &subject_id,
            "table argument and result unit references must not be empty",
        ));
    }

    if table.rows.len() < minimum_rows {
        valid = false;
        findings.push(EvaluationFinding::new(
            FindingCode::TableMalformed,
            &subject_id,
            format!(
                "table requires at least {minimum_rows} row(s), got {}",
                table.rows.len()
            ),
        ));
    }

    for row in &table.rows {
        if !row.argument.is_finite() || !row.result.is_finite() {
            valid = false;
            findings.push(EvaluationFinding::new(
                FindingCode::TableMalformed,
                &subject_id,
                "table rows must contain finite arguments and results",
            ));
        }
    }

    for pair in table.rows.windows(2) {
        if !(pair[0].argument < pair[1].argument) {
            valid = false;
            findings.push(EvaluationFinding::new(
                FindingCode::TableMalformed,
                &subject_id,
                "table arguments must be strictly increasing (monotone)",
            ));
        }
    }

    valid
}

/// Shared evaluation path for `Interpolate` (`mode == None`) and `Lookup`
/// (`mode == Some(_)`). Table structure is validated first (it is static
/// pack data), then the argument expression is evaluated; findings from both
/// steps surface in that fixed order.
fn eval_table_expression(
    table: &UserTable,
    mode: Option<LookupMode>,
    argument: &Expression,
    bindings: &HashMap<&str, &VariableBinding>,
    source_variable_ids: &mut Vec<String>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let units = table_units(table, mode, findings);
    let argument = eval_part(".argument", argument, bindings, source_variable_ids, findings)?;
    read_table(table, mode, argument, units?, findings)
}

// Why: Apart from the walk above, so that a deep expression keeps none of this on its stack.
fn read_table(
    table: &UserTable,
    mode: Option<LookupMode>,
    argument: EvaluationValue,
    (argument_unit, result_unit): (Unit, Unit),
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let subject_id = table.table_id.trim();
    let argument = table_argument(subject_id, argument, &argument_unit, findings)?;

    let key = |value| Measure::new(value, argument_unit.clone());
    // Why: The rows ascend, so halving finds the last one not above the argument.
    let (mut below, mut above, mut held) = (0, table.rows.len(), None);
    while below < above && held.is_none() {
        let middle = below + (above - below) / 2;
        match established(argument.order(&key(table.rows[middle].argument)), subject_id, findings)? {
            Ordering::Less => above = middle,
            Ordering::Equal => held = Some(middle),
            Ordering::Greater => below = middle + 1,
        }
    }
    if held.is_none() && (below == 0 || below == table.rows.len()) {
        findings.push(table_out_of_range(table, &argument));
        return None;
    }
    let below = below.saturating_sub(1);
    let number = match (mode, held) {
        (_, Some(row)) => Real::written(table.rows[row].result),
        (Some(LookupMode::Step), None) => Real::written(table.rows[below].result),
        (Some(LookupMode::Exact), None) => {
            findings.push(EvaluationFinding::new(
                FindingCode::TableKeyNotFound,
                subject_id,
                "exact lookup argument matches no table row argument",
            ));
            return None;
        }
        (None, None) => {
            let number = argument.converted(&argument_unit).and_then(|argument| {
                interpolate_point(table.rows[below], table.rows[below + 1], argument.number())
            });
            established(number, subject_id, findings)?
        }
    };
    let value = Measure::of(number, result_unit).in_range();
    ranged(value, subject_id, NON_FINITE_INTERPOLATION, findings).map(EvaluationValue::Quantity)
}

fn table_units(
    table: &UserTable,
    mode: Option<LookupMode>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<(Unit, Unit)> {
    let first = findings.len();
    let valid = validate_table(table, if mode.is_none() { 2 } else { 1 }, findings);
    let units = if valid {
        let subject_id = table.table_id.trim();
        entered_unit(subject_id, table.argument_dimension, &table.argument_unit_ref, findings).zip(
            entered_unit(subject_id, table.result_dimension, &table.result_unit_ref, findings),
        )
    } else {
        None
    };
    for finding in &mut findings[first..] {
        finding.path.insert_str(0, ".table");
    }
    units
}

fn table_argument(
    subject_id: &str,
    argument: EvaluationValue,
    unit: &Unit,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<Measure> {
    let EvaluationValue::Quantity(argument) = argument else {
        findings.push(EvaluationFinding::new(
            FindingCode::TypeMismatch,
            subject_id,
            "table argument must be a numeric quantity",
        ));
        return None;
    };
    convertible(subject_id, argument.unit(), unit, findings)?;
    Some(argument)
}

fn interpolate_point(low: TableRow, high: TableRow, x: &Real) -> Option<Real> {
    let less = |a: &Real, b: f64| a.plus(&Real::written(b).negated());
    let rise = less(&Real::written(high.result), low.result);
    let run = less(&Real::written(high.argument), low.argument);
    let share = less(x, low.argument).times(&run.reciprocal()?);
    Some(Real::written(low.result).plus(&rise.times(&share)))
}

fn table_out_of_range(table: &UserTable, argument: &Measure) -> EvaluationFinding {
    let (first, last) = (table.rows[0].argument, table.rows[table.rows.len() - 1].argument);
    EvaluationFinding::new(
        FindingCode::TableOutOfRange,
        table.table_id.trim(),
        format!(
            "table argument {} {} is outside the table range [{first}, {last}] {}; \
             extrapolation and clamping are not permitted",
            argument.value(),
            argument.unit(),
            table.argument_unit_ref.trim()
        ),
    )
}

fn eval_binary(
    operator: BinaryOperator,
    left: EvaluationValue,
    right: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let (EvaluationValue::Quantity(left), EvaluationValue::Quantity(right)) = (left, right) else {
        findings.push(EvaluationFinding::new(
            FindingCode::TypeMismatch,
            "binary_expression",
            "binary arithmetic requires numeric quantities",
        ));
        return None;
    };

    match operator {
        BinaryOperator::Add => add_or_subtract(left, right, false, findings),
        BinaryOperator::Subtract => add_or_subtract(left, right, true, findings),
        BinaryOperator::Multiply => multiply(left, right, findings),
        BinaryOperator::Divide => divide(left, right, findings),
    }
}

fn add_or_subtract(
    left: Measure,
    right: Measure,
    subtract: bool,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let subject_id = "add_subtract";
    let readings = (left.unit().is_absolute_temperature(), right.unit().is_absolute_temperature());
    let left_plain = left.unit().difference();
    convertible(subject_id, &left_plain, &right.unit().difference(), findings)?;
    let unit = match (readings, subtract) {
        ((false, false), _) | ((true, true), true) => left_plain,
        ((true, false), _) => left.unit().clone(),
        ((false, true), false) => right.unit().clone(),
        ((true, true), false) | ((false, true), true) => {
            findings.push(EvaluationFinding::new(
                FindingCode::UnsupportedExpressionForm,
                subject_id,
                "two temperatures do not add, and a temperature cannot be taken from a difference",
            ));
            return None;
        }
    };
    // Why: A shift takes only the size of a degree. Two readings meet on one scale.
    let on = |of: &Measure| {
        if !of.unit().is_absolute_temperature() {
            of.converted(&unit.difference())
        } else if unit.is_absolute_temperature() {
            Some(of.clone())
        } else {
            of.converted(left.unit())
        }
    };
    let (own, other) = established(on(&left).zip(on(&right)), subject_id, findings)?;
    let other = if subtract { other.number().clone().negated() } else { other.number().clone() };
    let sum = Measure::of(own.number().plus(&other), unit).in_range();
    ranged(sum, subject_id, NON_FINITE_SUM, findings).map(EvaluationValue::Quantity)
}

/// T3-SI1c (option D): the finding messages of the producers below. From
/// finite operands, a non-finite arithmetic or interpolation result can only
/// be an overflow (no step can give NaN), and it blocks where it is produced.
const NON_FINITE_SUM: &str = "sum or difference must be finite (it overflowed)";
const NON_FINITE_PRODUCT: &str = "product must be finite (it overflowed)";
const NON_FINITE_QUOTIENT: &str = "quotient must be finite (it overflowed)";
const NON_FINITE_POWER: &str = "power or root must be finite (it overflowed)";
const NON_FINITE_INTERPOLATION: &str =
    "interpolated table value must be finite (a step of the interpolation overflowed)";

fn established<T>(
    value: Option<T>,
    subject_id: &str,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<T> {
    ranged(value.ok_or(Refusal::Unresolved), subject_id, "", findings)
}

// Why: A value given out must be one that binary64 holds, wherever it arises.
fn ranged<T>(
    value: Result<T, Refusal>,
    subject_id: &str,
    too_large: &str,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<T> {
    let (code, message) = match value {
        Ok(value) => return Some(value),
        Err(Refusal::TooLarge) => (FindingCode::NonFiniteInput, too_large),
        Err(Refusal::TooSmall) => (
            FindingCode::ResultTooSmall,
            "the result is not zero but is too small for binary64 to hold at full precision",
        ),
        Err(Refusal::Unresolved) => (
            FindingCode::OrderNotEstablished,
            "two quantities, or one and zero, are too close to say which is larger",
        ),
    };
    findings.push(EvaluationFinding::new(code, subject_id, message));
    None
}

fn computed(
    number: Result<Real, Refusal>,
    unit: Option<Unit>,
    subject_id: &str,
    too_large: &str,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let Some(unit) = unit else {
        findings.push(EvaluationFinding::new(
            FindingCode::UnsupportedExpressionForm,
            subject_id,
            "the unit of the result has a power too large to hold",
        ));
        return None;
    };
    if let (true, Some(unknown)) = (unit.powers_match(&Unit::number()), unit.unknown_symbol()) {
        findings.push(EvaluationFinding::new(
            FindingCode::UnitMismatch,
            subject_id,
            format!("{unit} does not cancel, because {unknown} is not a catalogue unit"),
        ));
        return None;
    }
    let number = ranged(number, subject_id, too_large, findings)?;
    let settled = Measure::of(number, unit).settled().in_range();
    ranged(settled, subject_id, too_large, findings).map(EvaluationValue::Quantity)
}

fn multiply(
    left: Measure,
    right: Measure,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    scalable("multiply", &left, findings)?;
    scalable("multiply", &right, findings)?;
    let unit = left.unit().times(right.unit(), false);
    computed(Ok(left.number().times(right.number())), unit, "multiply", NON_FINITE_PRODUCT, findings)
}

// Why: One list gives each reason with the words every table, file, reply and report shows.
macro_rules! reasons_for_no_ratio {
    ($($name:ident($code:literal) = $words:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum NoRatio { $($name),+ }

        impl NoRatio {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// The unquoted code serialized in an outcome's `no_ratio` field.
            pub const fn code(self) -> &'static str {
                match self { $(Self::$name => $code),+ }
            }

            /// Read an exact recorded code. Unknown spellings have no interpretation.
            pub fn from_code(code: &str) -> Option<Self> {
                match code {
                    $($code => Some(Self::$name),)+
                    _ => None,
                }
            }

            pub fn words(self) -> &'static str {
                match self { $(Self::$name => $words),+ }
            }
        }
    };
}

reasons_for_no_ratio! {
    Condition("condition") = "the rule is a condition",
    TemperatureReading("temperature_reading") = "a temperature on a scale",
    ZeroLimit("zero_limit") = "limit of zero",
    NegativeLimit("negative_limit") = "negative limit",
    NegativeValueUpperLimit("negative_value_upper_limit") = "negative value, upper limit",
    NegativeValueLowerLimit("negative_value_lower_limit") = "negative value, lower limit",
    ZeroValueLowerLimit("zero_value_lower_limit") = "value of zero, lower limit",
    NoOneNumber("no_one_number") = "no one number can be given for it",
}

impl fmt::Display for NoRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "No ratio: {}", self.words())
    }
}

/// How much of its limit a value takes up, above 1 past it: the value over an upper limit,
/// or a lower limit over the value. Where that would mean nothing, the reason.
pub fn share_of_limit(value: &Measure, limit: &Measure, upper: bool) -> Result<f64, NoRatio> {
    if value.unit().is_absolute_temperature() || limit.unit().is_absolute_temperature() {
        return Err(NoRatio::TemperatureReading);
    }
    match (limit.number().sign(), value.number().sign()) {
        (Some(Ordering::Equal), _) => Err(NoRatio::ZeroLimit),
        (Some(Ordering::Less), _) => Err(NoRatio::NegativeLimit),
        // Why: A value whose sign cannot be told is withheld before it is judged.
        (None, _) | (_, None) => Err(NoRatio::NoOneNumber),
        (_, Some(Ordering::Less)) if upper => Err(NoRatio::NegativeValueUpperLimit),
        (_, Some(Ordering::Less)) => Err(NoRatio::NegativeValueLowerLimit),
        (_, Some(Ordering::Equal)) if !upper => Err(NoRatio::ZeroValueLowerLimit),
        _ => Ok(()),
    }?;
    let (top, bottom) = if upper { (value, limit) } else { (limit, value) };
    match divide(top.clone(), bottom.clone(), &mut Vec::new()) {
        Some(EvaluationValue::Quantity(share)) if share.unit().is_number() && share.settles() => Ok(share.value()),
        _ => Err(NoRatio::NoOneNumber),
    }
}

fn divide(
    left: Measure,
    right: Measure,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    if right.number().sign() == Some(Ordering::Equal) {
        findings.push(EvaluationFinding::new(
            FindingCode::DivisionByZero,
            "divide",
            "division by zero is not permitted",
        ));
        return None;
    }
    scalable("divide", &left, findings)?;
    scalable("divide", &right, findings)?;
    let share = right.number().clone().reciprocal().ok_or(Refusal::Unresolved);
    let unit = left.unit().times(right.unit(), true);
    let number = share.map(|share| left.number().times(&share));
    computed(number, unit, "divide", NON_FINITE_QUOTIENT, findings)
}

fn written_number(expression: &Expression) -> Option<Real> {
    match expression {
        Expression::Literal(quantity) => quantity.value.is_finite().then(|| Real::written(quantity.value)),
        Expression::Unary { operator: UnaryOperator::Negate, operand } => {
            written_number(operand).map(Real::negated)
        }
        _ => None,
    }
}

fn eval_power(
    base: EvaluationValue,
    exponent: EvaluationValue,
    written: Option<Real>,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let mut refuse = |code, message: &str| -> Option<EvaluationValue> {
        findings.push(EvaluationFinding::new(code, "power", message));
        None
    };
    let (EvaluationValue::Quantity(base), EvaluationValue::Quantity(exponent)) = (base, exponent)
    else {
        return refuse(FindingCode::TypeMismatch, "a power requires numeric quantities");
    };
    if !exponent.unit().is_number() {
        return refuse(FindingCode::DimensionMismatch, "an exponent is a plain number without a unit");
    }
    let power = if base.unit().is_number() {
        Power::new(0, 1)
    } else {
        written.and_then(|number| number.small_fraction(Power::LARGEST)).and_then(|(a, b)| Power::new(a, b))
    };
    let Some(power) = power else {
        return refuse(
            FindingCode::UnsupportedExpressionForm,
            "the exponent of a quantity with a unit is a number written in the expression, and \
             as a fraction it has no part above 64; write one third as a root of degree 3",
        );
    };
    let (x, e) = (base.number(), exponent.number());
    let (Some(sign), Some(power_sign)) = (x.sign(), e.sign()) else {
        return refuse(FindingCode::OrderNotEstablished, "the base or exponent is too close to zero");
    };
    match (sign, power_sign) {
        (Ordering::Equal, Ordering::Less) => {
            return refuse(FindingCode::DivisionByZero, "zero to a negative power divides by zero");
        }
        (Ordering::Equal, Ordering::Equal) => {
            return refuse(FindingCode::OutsideDomain, "zero to the power zero has no value");
        }
        (Ordering::Less, _) if !e.whole() => {
            return refuse(
                FindingCode::OutsideDomain,
                "a negative number to a fractional power has no real value",
            );
        }
        _ => {}
    }
    scalable("power", &base, findings)?;
    let number = match sign {
        Ordering::Equal => Ok(x.clone()),
        Ordering::Greater => x.to_power(e),
        Ordering::Less => {
            let size = x.clone().negated().to_power(e);
            size.map(|size| if e.odd() { size.negated() } else { size })
        }
    };
    computed(number, base.unit().raised(power), "power", NON_FINITE_POWER, findings)
}

fn eval_root(
    degree: u32,
    value: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let mut refuse = |code, message: &str| -> Option<EvaluationValue> {
        findings.push(EvaluationFinding::new(code, "root", message));
        None
    };
    let EvaluationValue::Quantity(operand) = value else {
        return refuse(FindingCode::TypeMismatch, "a root requires a numeric quantity");
    };
    let power = if degree < 2 { None } else { Power::new(1, i64::from(degree)) };
    let Some(power) = power else {
        return refuse(
            FindingCode::UnsupportedExpressionForm,
            "the degree of a root is a whole number from 2 to 64",
        );
    };
    let sign = operand.number().sign();
    if sign == Some(Ordering::Less) && degree % 2 == 0 {
        return refuse(FindingCode::OutsideDomain, "an even root of a negative number has no real value");
    }
    if sign.is_none() {
        return refuse(FindingCode::OrderNotEstablished, "the number under the root is too close to zero");
    }
    scalable("root", &operand, findings)?;
    let number = Ok(operand.number().rooted(degree));
    computed(number, operand.unit().raised(power), "root", NON_FINITE_POWER, findings)
}

fn eval_compare(
    operator: ComparisonOperator,
    left: EvaluationValue,
    right: EvaluationValue,
    findings: &mut Vec<EvaluationFinding>,
) -> Option<EvaluationValue> {
    let (EvaluationValue::Quantity(left), EvaluationValue::Quantity(right)) = (left, right) else {
        findings.push(EvaluationFinding::new(
            FindingCode::TypeMismatch,
            "comparison",
            "comparison requires numeric quantities",
        ));
        return None;
    };
    convertible("comparison", left.unit(), right.unit(), findings)?;
    let order = established(left.order(&right), "comparison", findings)?;
    Some(EvaluationValue::Boolean(match operator {
        ComparisonOperator::LessThan => order.is_lt(),
        ComparisonOperator::LessThanOrEqual => order.is_le(),
        ComparisonOperator::GreaterThan => order.is_gt(),
        ComparisonOperator::GreaterThanOrEqual => order.is_ge(),
        ComparisonOperator::Equal => order.is_eq(),
        ComparisonOperator::NotEqual => order.is_ne(),
    }))
}

fn check_grammar_version(declared: &str, findings: &mut Vec<EvaluationFinding>) {
    let declared = declared.trim();
    if declared.is_empty() {
        findings.push(EvaluationFinding::new(
            FindingCode::UnsupportedGrammarVersion,
            "grammar_version",
            "rule pack must declare an explicit expression grammar version",
        ));
        return;
    }
    if !is_semver(declared) {
        findings.push(EvaluationFinding::new(
            FindingCode::UnsupportedGrammarVersion,
            "grammar_version",
            format!(
                "declared grammar version '{declared}' is not a MAJOR.MINOR.PATCH \
                 semantic version"
            ),
        ));
        return;
    }
    if !grammar_version_supported(declared) {
        findings.push(EvaluationFinding::new(
            FindingCode::UnsupportedGrammarVersion,
            "grammar_version",
            format!(
                "declared grammar version '{declared}' is not supported by this \
                 evaluator (supported: {SUPPORTED_GRAMMAR_VERSIONS:?})"
            ),
        ));
    }
}

/// Strict `MAJOR.MINOR.PATCH` check: three dot-separated decimal components,
/// no signs, no leading zeros, no pre-release/build suffixes.
fn is_semver(version: &str) -> bool {
    let component_ok = |part: &str| {
        !part.is_empty()
            && part.len() <= 9
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (part == "0" || !part.starts_with('0'))
    };
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| component_ok(part))
}

fn collect_statuses(
    statuses: &[AnalysisStatus],
    findings: &mut Vec<EvaluationFinding>,
) -> Vec<AnalysisStatus> {
    let mut collected = Vec::new();
    if statuses.is_empty() {
        collected.push(AnalysisStatus::RuleInputsIncomplete);
        return collected;
    }
    for status in statuses {
        if *status == AnalysisStatus::HumanApprovedForProject {
            findings.push(EvaluationFinding::new(
                FindingCode::StatusBoundaryViolation,
                "analysis_status",
                "human approval is an external project record, not an evaluator output",
            ));
            collected.push(AnalysisStatus::HumanReviewRequired);
            continue;
        }
        if !collected.contains(status) {
            collected.push(*status);
        }
    }
    collected
}

fn unit_metadata_missing(subject_id: impl Into<String>) -> EvaluationFinding {
    EvaluationFinding::new(
        FindingCode::UnitMetadataMissing,
        subject_id,
        "quantity must include explicit unit metadata and dimension-check intent",
    )
}

fn quantity_has_required_metadata(quantity: &Quantity) -> bool {
    quantity.unit_required
        && quantity.dimension_check_required
        && !quantity.unit_ref.trim().is_empty()
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), EvaluationError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(EvaluationError::NonFiniteInput { name, value })
    }
}

// ---------------------------------------------------------------------------
// Static type check (W-17, DEL-06-02 `Design/rule-pack-unit-check.md` §2.1)
// ---------------------------------------------------------------------------
//
// [`check_expression_types`] derives, without values, every finding the point
// path can derive from an expression, its literals and its variables' types:
// type, dimension and unit mismatches, unrepresentable forms, unsafe
// constructs, empty references, unbound variables, missing literal unit
// metadata and malformed tables. It is additive: [`evaluate`] and the interval
// path are unchanged. Like the interval path, it runs the point path's own
// structural checks on shadow values (a quantity of value 1.0 carrying the
// operand's dimension and unit, or `true`), so the two cannot drift.
//
// Traversal differs from the evaluator's. The evaluator stops a node at its
// first failing child and tests a zero divisor before dimensions; the static
// check has no values, so it visits every child and never reports a
// value-dependent finding (division by zero, table range or key, overflow).
// A type error the evaluator hides behind a value failure is still reported.
// An operand of unknown type gives an unknown result with no finding, and no
// ancestor reports a finding against it. The grammar is unchanged.

/// The static type of one variable in a [`TypeEnv`].
#[derive(Debug, Clone, PartialEq)]
pub enum VariableType {
    /// Bound at run time as a quantity of this dimension and unit, with the
    /// metadata flags every bound quantity carries ([`Quantity::new`]).
    Typed {
        dimension: Dimension,
        unit_ref: String,
    },
    /// Declared, but with `TBD` or empty dimension or unit metadata.
    Unknown,
}

/// Variable ids mapped to their static types. An id absent from the
/// environment is undeclared: a reference to it is reported as
/// [`FindingCode::MissingVariable`], as the evaluator reports an unbound one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypeEnv {
    variables: HashMap<String, VariableType>,
}

impl TypeEnv {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a typed variable. An empty unit reference cannot bind (as
    /// [`Quantity::new`] refuses it), so it declares the variable `Unknown`.
    pub fn insert_typed(
        &mut self,
        variable_id: impl Into<String>,
        dimension: Dimension,
        unit_ref: impl Into<String>,
    ) {
        let unit_ref = unit_ref.into();
        let variable_type = if unit_ref.trim().is_empty() {
            VariableType::Unknown
        } else {
            VariableType::Typed {
                dimension,
                unit_ref: unit_ref.trim().to_string(),
            }
        };
        self.variables.insert(variable_id.into(), variable_type);
    }

    /// Declares a variable whose type is not known statically.
    pub fn insert_unknown(&mut self, variable_id: impl Into<String>) {
        self.variables
            .insert(variable_id.into(), VariableType::Unknown);
    }

    pub fn get(&self, variable_id: &str) -> Option<&VariableType> {
        self.variables.get(variable_id)
    }
}

/// The statically inferred type of an expression.
#[derive(Debug, Clone, PartialEq)]
pub enum StaticType {
    Quantity(Unit),
    Boolean,
    /// Depends on an `Unknown` variable or on a part that already failed.
    Unknown,
}

/// One statically derived finding. `code` and `subject_id` are exactly those
/// the evaluator would report; `path` locates the node with the rule-pack
/// codec's breadcrumbs (`expression`, `expression.left`,
/// `expression.operands[1]`, `expression.table`); `operand_types` are the
/// types the failing rule compared. Nothing here carries a magnitude.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticFinding {
    pub code: FindingCode,
    pub subject_id: String,
    pub message: String,
    pub path: String,
    pub operand_types: Vec<StaticType>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeCheck {
    pub value_type: StaticType,
    pub findings: Vec<StaticFinding>,
}

impl TypeCheck {
    /// True when some finding blocks every evaluation of the expression.
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }
}

/// Type-checks `expression` against `env` without values (see the section
/// comment above).
pub fn check_expression_types(expression: &Expression, env: &TypeEnv) -> TypeCheck {
    let mut findings = Vec::new();
    if let Some(finding) = beyond_size(expression) {
        push_static(&mut findings, vec![EvaluationFinding { path: String::new(), ..finding }], "expression", &[]);
        return TypeCheck { value_type: StaticType::Unknown, findings };
    }
    let value_type = static_type(expression, env, "expression", &mut findings);
    TypeCheck {
        value_type,
        findings,
    }
}

fn static_shadow(value_type: &StaticType) -> Option<EvaluationValue> {
    match value_type {
        StaticType::Quantity(unit) => {
            Some(EvaluationValue::Quantity(Measure::new(1.0, unit.clone())))
        }
        StaticType::Boolean => Some(EvaluationValue::Boolean(true)),
        StaticType::Unknown => None,
    }
}

fn static_type_of_value(value: &EvaluationValue) -> StaticType {
    match value {
        EvaluationValue::Quantity(quantity) => StaticType::Quantity(quantity.unit().clone()),
        EvaluationValue::Boolean(_) => StaticType::Boolean,
    }
}

fn push_static(
    findings: &mut Vec<StaticFinding>,
    produced: Vec<EvaluationFinding>,
    path: &str,
    operand_types: &[StaticType],
) {
    for finding in produced {
        findings.push(StaticFinding {
            code: finding.code,
            subject_id: finding.subject_id,
            message: finding.message,
            path: format!("{path}{}", finding.path),
            operand_types: operand_types.to_vec(),
        });
    }
}

/// Runs one point-path structural check on the shadows of `operand_types`.
/// Any unknown operand gives an unknown result and no finding.
fn static_rule(
    operand_types: &[StaticType],
    path: &str,
    findings: &mut Vec<StaticFinding>,
    rule: impl FnOnce(Vec<EvaluationValue>, &mut Vec<EvaluationFinding>) -> Option<EvaluationValue>,
) -> StaticType {
    let Some(shadows) = operand_types
        .iter()
        .map(static_shadow)
        .collect::<Option<Vec<_>>>()
    else {
        return StaticType::Unknown;
    };
    let mut produced = Vec::new();
    let value = rule(shadows, &mut produced);
    push_static(findings, produced, path, operand_types);
    value
        .as_ref()
        .map(static_type_of_value)
        .unwrap_or(StaticType::Unknown)
}

fn static_type(
    expression: &Expression,
    env: &TypeEnv,
    path: &str,
    findings: &mut Vec<StaticFinding>,
) -> StaticType {
    match expression {
        // Literals and refusal markers are pack content: the point path's own
        // checks apply to them unchanged.
        Expression::Literal(_)
        | Expression::UnsupportedForm { .. }
        | Expression::UnsafeHostAccess { .. } => {
            let mut produced = Vec::new();
            let value = eval_expression(expression, &HashMap::new(), &mut Vec::new(), &mut produced);
            push_static(findings, produced, path, &[]);
            value
                .as_ref()
                .map(static_type_of_value)
                .unwrap_or(StaticType::Unknown)
        }
        Expression::VariableRef(variable_id) => {
            if variable_id.trim().is_empty() {
                push_static(
                    findings,
                    vec![EvaluationFinding::new(
                        FindingCode::InvalidReference,
                        "variable_ref",
                        "variable reference must not be empty",
                    )],
                    path,
                    &[],
                );
                return StaticType::Unknown;
            }
            match env.get(variable_id) {
                Some(VariableType::Typed {
                    dimension,
                    unit_ref,
                }) => {
                    let mut produced = Vec::new();
                    let unit = entered_unit(variable_id, *dimension, unit_ref, &mut produced);
                    push_static(findings, produced, path, &[]);
                    unit.map_or(StaticType::Unknown, StaticType::Quantity)
                }
                Some(VariableType::Unknown) => StaticType::Unknown,
                None => {
                    push_static(
                        findings,
                        vec![EvaluationFinding::new(
                            FindingCode::MissingVariable,
                            variable_id,
                            "variable reference is not bound",
                        )],
                        path,
                        &[],
                    );
                    StaticType::Unknown
                }
            }
        }
        Expression::Unary { operator, operand } => {
            let operand = static_type(operand, env, &format!("{path}.operand"), findings);
            static_rule(&[operand], path, findings, |mut shadows, produced| {
                eval_unary(*operator, shadows.remove(0), produced)
            })
        }
        Expression::Binary {
            operator,
            left,
            right,
        } => {
            let left = static_type(left, env, &format!("{path}.left"), findings);
            let right = static_type(right, env, &format!("{path}.right"), findings);
            static_rule(&[left, right], path, findings, |mut shadows, produced| {
                let right = shadows.remove(1);
                eval_binary(*operator, shadows.remove(0), right, produced)
            })
        }
        Expression::Power { base, exponent } => {
            let written = written_number(exponent);
            let base = static_type(base, env, &format!("{path}.base"), findings);
            let exponent = static_type(exponent, env, &format!("{path}.exponent"), findings);
            static_rule(&[base, exponent], path, findings, |mut shadows, produced| {
                let exponent = shadows.remove(1);
                eval_power(shadows.remove(0), exponent, written, produced)
            })
        }
        Expression::Root { degree, operand } => {
            let operand = static_type(operand, env, &format!("{path}.operand"), findings);
            static_rule(&[operand], path, findings, |mut shadows, produced| {
                eval_root(*degree, shadows.remove(0), produced)
            })
        }
        Expression::Compare {
            operator,
            left,
            right,
        } => {
            let left = static_type(left, env, &format!("{path}.left"), findings);
            let right = static_type(right, env, &format!("{path}.right"), findings);
            static_rule(&[left, right], path, findings, |mut shadows, produced| {
                let right = shadows.remove(1);
                eval_compare(*operator, shadows.remove(0), right, produced)
            })
        }
        Expression::Logical {
            operator,
            left,
            right,
        } => {
            let left = static_type(left, env, &format!("{path}.left"), findings);
            let right = static_type(right, env, &format!("{path}.right"), findings);
            static_rule(&[left, right], path, findings, |mut shadows, produced| {
                let right = shadows.remove(1);
                eval_logical(*operator, shadows.remove(0), right, produced)
            })
        }
        Expression::Select {
            condition,
            then_branch,
            else_branch,
        } => {
            let condition = static_type(condition, env, &format!("{path}.condition"), findings);
            let then_type = static_type(then_branch, env, &format!("{path}.then"), findings);
            let else_type = static_type(else_branch, env, &format!("{path}.else"), findings);
            static_rule(
                &[condition, then_type, else_type],
                path,
                findings,
                |mut shadows, produced| {
                    let else_value = shadows.remove(2);
                    let then_value = shadows.remove(1);
                    eval_select(shadows.remove(0), then_value, else_value, produced)
                },
            )
        }
        Expression::Aggregate { function, operands } => {
            let operands: Vec<StaticType> = operands
                .iter()
                .enumerate()
                .map(|(index, operand)| {
                    static_type(operand, env, &format!("{path}.operands[{index}]"), findings)
                })
                .collect();
            static_rule(&operands, path, findings, |shadows, produced| {
                eval_aggregate(*function, shadows, produced)
            })
        }
        Expression::Interpolate { table, argument } => {
            static_table(table, None, argument, env, path, findings)
        }
        Expression::Lookup {
            table,
            mode,
            argument,
        } => static_table(table, Some(*mode), argument, env, path, findings),
    }
}

/// Mirrors [`eval_table_expression`]'s checks and their order: the table's
/// structure (pack literals), then the argument, then the argument's type
/// against the table's.
fn static_table(
    table: &UserTable,
    mode: Option<LookupMode>,
    argument: &Expression,
    env: &TypeEnv,
    path: &str,
    findings: &mut Vec<StaticFinding>,
) -> StaticType {
    let mut produced = Vec::new();
    let units = table_units(table, mode, &mut produced);
    push_static(findings, produced, path, &[]);
    let argument = static_type(argument, env, &format!("{path}.argument"), findings);
    let Some((argument_unit, result_unit)) = units else {
        return StaticType::Unknown;
    };
    static_rule(&[argument], path, findings, |mut shadows, produced| {
        table_argument(table.table_id.trim(), shadows.remove(0), &argument_unit, produced)?;
        Some(EvaluationValue::Quantity(Measure::new(1.0, result_unit)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(id: &str, value: f64, dimension: Dimension) -> VariableBinding {
        VariableBinding::new(
            id,
            BindingSource::RulePackRequiredInput,
            Quantity::new(value, dimension, unit_ref_for_dimension(dimension)).unwrap(),
        )
    }

    fn binding_with_unit(
        id: &str,
        value: f64,
        dimension: Dimension,
        unit_ref: &str,
    ) -> VariableBinding {
        VariableBinding::new(
            id,
            BindingSource::RulePackRequiredInput,
            Quantity::new(value, dimension, unit_ref).unwrap(),
        )
    }

    fn measured(quantity: Quantity) -> Measure {
        entered("expected", &quantity, &mut Vec::new()).unwrap()
    }

    fn ratio_measure(value: f64) -> Measure {
        measured(Quantity::dimensionless(value, "ratio").unwrap())
    }

    fn unit_ref_for_dimension(dimension: Dimension) -> &'static str {
        match dimension {
            Dimension::Dimensionless => "ratio",
            Dimension::Length => "length_unit",
            Dimension::Mass => "mass_unit",
            Dimension::Time => "time_unit",
            Dimension::Temperature => "temperature_unit",
            Dimension::TemperatureInterval => "temperature_interval_unit",
            Dimension::Angle => "angle_unit",
            Dimension::Rotation => "rotation_unit",
            Dimension::Force => "force_unit",
            Dimension::Moment => "moment_unit",
            Dimension::Pressure => "pressure_unit",
            Dimension::Stress => "stress_unit",
            Dimension::Area => "area_unit",
            Dimension::Volume => "volume_unit",
            Dimension::Density => "density_unit",
            Dimension::LinearStiffness => "linear_stiffness_unit",
            Dimension::RotationalStiffness => "rotational_stiffness_unit",
            Dimension::Displacement => "displacement_unit",
            Dimension::Velocity => "velocity_unit",
            Dimension::Acceleration => "acceleration_unit",
            Dimension::ThermalConductivity => "thermal_conductivity_unit",
            Dimension::SpecificHeat => "specific_heat_unit",
            Dimension::ThermalExpansionCoefficient => "thermal_expansion_coefficient_unit",
            Dimension::SecondMomentArea => "second_moment_area_unit",
            Dimension::SectionModulus => "section_modulus_unit",
            Dimension::MassPerLength => "mass_per_length_unit",
            Dimension::VolumePerLength => "volume_per_length_unit",
            Dimension::Slope => "slope_unit",
            _ => "TBD",
        }
    }

    fn input(expression: Expression, bindings: Vec<VariableBinding>) -> EvaluationInput {
        EvaluationInput {
            expression,
            bindings,
            required_variable_ids: vec![],
            statuses: vec![AnalysisStatus::MechanicsSolved],
            declared_grammar_version: GRAMMAR_VERSION.to_string(),
        }
    }

    fn invented_table() -> UserTable {
        UserTable {
            table_id: "invented_lookup_table".to_string(),
            argument_dimension: Dimension::TemperatureInterval,
            argument_unit_ref: "invented_temperature_unit".to_string(),
            result_dimension: Dimension::Stress,
            result_unit_ref: "invented_stress_unit".to_string(),
            rows: vec![
                TableRow {
                    argument: 10.0,
                    result: 1.5,
                },
                TableRow {
                    argument: 20.0,
                    result: 2.5,
                },
                TableRow {
                    argument: 40.0,
                    result: 3.5,
                },
            ],
        }
    }

    #[test]
    fn evaluates_invented_dimensionally_compatible_expression() {
        let expression = Expression::Compare {
            operator: ComparisonOperator::LessThanOrEqual,
            left: Box::new(Expression::Binary {
                operator: BinaryOperator::Add,
                left: Box::new(Expression::VariableRef("actual_stress".to_string())),
                right: Box::new(Expression::Literal(
                    Quantity::new(5.0, Dimension::Stress, "stress_unit").unwrap(),
                )),
            }),
            right: Box::new(Expression::VariableRef("invented_limit".to_string())),
        };
        let result = evaluate(&input(
            expression,
            vec![
                binding("actual_stress", 95.0, Dimension::Stress),
                binding("invented_limit", 120.0, Dimension::Stress),
            ],
        ));

        assert_eq!(result.value, Some(EvaluationValue::Boolean(true)));
        assert!(result.findings.is_empty());
        assert_eq!(
            result.source_variable_ids,
            vec!["actual_stress".to_string(), "invented_limit".to_string()]
        );
    }

    #[test]
    fn rejects_unsafe_host_access() {
        let result = evaluate(&input(
            Expression::UnsafeHostAccess {
                request: "filesystem".to_string(),
            },
            vec![],
        ));

        assert!(result.is_blocked());
        assert_eq!(result.findings[0].code, FindingCode::UnsafeConstruct);
        assert_eq!(result.value, None);
    }

    #[test]
    fn rejects_unsupported_expression_form() {
        let result = evaluate(&input(
            Expression::UnsupportedForm {
                form_id: "loop".to_string(),
            },
            vec![],
        ));

        assert_eq!(
            result.findings[0].code,
            FindingCode::UnsupportedExpressionForm
        );
        assert_eq!(result.value, None);
    }

    #[test]
    fn reports_missing_variable_binding() {
        let result = evaluate(&input(
            Expression::VariableRef("missing".to_string()),
            vec![],
        ));

        assert_eq!(result.findings[0].code, FindingCode::MissingVariable);
        assert_eq!(result.value, None);
    }

    #[test]
    fn reports_duplicate_binding() {
        let result = evaluate(&input(
            Expression::VariableRef("x".to_string()),
            vec![
                binding("x", 1.0, Dimension::Force),
                binding("x", 2.0, Dimension::Force),
            ],
        ));

        assert!(result
            .findings
            .iter()
            .any(|finding| finding.code == FindingCode::DuplicateBinding));
        assert_eq!(result.value, None);
    }

    #[test]
    fn reports_invalid_empty_reference() {
        let result = evaluate(&input(Expression::VariableRef(" ".to_string()), vec![]));

        assert_eq!(result.findings[0].code, FindingCode::InvalidReference);
        assert_eq!(result.value, None);
    }

    #[test]
    fn reports_missing_required_value() {
        let mut evaluation = input(
            Expression::VariableRef("allowable".to_string()),
            vec![VariableBinding::missing(
                "allowable",
                BindingSource::UserSuppliedValue,
            )],
        );
        evaluation.required_variable_ids = vec!["allowable".to_string()];

        let result = evaluate(&evaluation);

        assert!(result
            .findings
            .iter()
            .any(|finding| finding.code == FindingCode::MissingRequiredValue));
        assert_eq!(result.value, None);
    }

    #[test]
    fn reports_non_finite_literal() {
        let result = evaluate(&input(
            Expression::Literal(Quantity {
                value: f64::NAN,
                dimension: Dimension::Force,
                unit_ref: "force_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            }),
            vec![],
        ));

        assert_eq!(result.findings[0].code, FindingCode::NonFiniteInput);
        assert_eq!(result.value, None);
    }

    #[test]
    fn rejects_division_by_zero() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Divide,
                left: Box::new(Expression::VariableRef("force".to_string())),
                right: Box::new(Expression::Literal(
                    Quantity::dimensionless(0.0, "ratio").unwrap(),
                )),
            },
            vec![binding("force", 10.0, Dimension::Force)],
        ));

        assert_eq!(result.findings[0].code, FindingCode::DivisionByZero);
        assert_eq!(result.value, None);
    }

    #[test]
    fn rejects_dimension_mismatch() {
        let result = evaluate(&input(
            Expression::Compare {
                operator: ComparisonOperator::LessThan,
                left: Box::new(Expression::VariableRef("force".to_string())),
                right: Box::new(Expression::VariableRef("stress".to_string())),
            },
            vec![
                binding("force", 10.0, Dimension::Force),
                binding("stress", 10.0, Dimension::Stress),
            ],
        ));

        assert_eq!(result.findings[0].code, FindingCode::DimensionMismatch);
        assert_eq!(result.value, None);
    }

    #[test]
    fn rejects_missing_unit_metadata_at_boundary() {
        let result = evaluate(&input(
            Expression::VariableRef("force".to_string()),
            vec![VariableBinding::new(
                "force",
                BindingSource::RulePackRequiredInput,
                Quantity {
                    value: 10.0,
                    dimension: Dimension::Force,
                    unit_ref: "".to_string(),
                    unit_required: true,
                    dimension_check_required: true,
                },
            )],
        ));

        assert!(result
            .findings
            .iter()
            .any(|finding| finding.code == FindingCode::UnitMetadataMissing));
        assert_eq!(result.value, None);
    }

    #[test]
    fn compares_one_kind_of_quantity_in_two_units() {
        let result = evaluate(&input(
            Expression::Compare {
                operator: ComparisonOperator::LessThan,
                left: Box::new(Expression::VariableRef("actual".to_string())),
                right: Box::new(Expression::VariableRef("limit".to_string())),
            },
            vec![
                binding_with_unit("actual", 10.0, Dimension::Stress, "MPa"),
                binding_with_unit("limit", 12.0, Dimension::Stress, "psi"),
            ],
        ));

        // Why: 10 MPa is about 1450 psi.
        assert_eq!(result.value, Some(EvaluationValue::Boolean(false)));
    }

    #[test]
    fn permits_dimensionless_scaling_without_derived_dimension_policy() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Multiply,
                left: Box::new(Expression::Literal(
                    Quantity::dimensionless(2.0, "ratio").unwrap(),
                )),
                right: Box::new(Expression::VariableRef("force".to_string())),
            },
            vec![binding("force", 10.0, Dimension::Force)],
        ));

        assert_eq!(
            result.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 20.0,
                dimension: Dimension::Force,
                unit_ref: "force_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );
        assert!(result.findings.is_empty());
    }

    #[test]
    fn multiplies_a_force_by_a_length() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Multiply,
                left: Box::new(Expression::VariableRef("force".to_string())),
                right: Box::new(Expression::VariableRef("length".to_string())),
            },
            vec![
                binding("force", 10.0, Dimension::Force),
                binding("length", 2.0, Dimension::Length),
            ],
        ));

        let Some(EvaluationValue::Quantity(quantity)) = result.value else {
            panic!("{result:?}");
        };
        assert_eq!((quantity.value(), quantity.unit().to_string().as_str()), (20.0, "force_unit*length_unit"));
    }

    #[test]
    fn derived_product_unit_ref_is_commutative() {
        let left = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Multiply,
                left: Box::new(Expression::VariableRef("length".to_string())),
                right: Box::new(Expression::VariableRef("force".to_string())),
            },
            vec![
                binding("force", 10.0, Dimension::Force),
                binding("length", 2.0, Dimension::Length),
            ],
        ));
        let Some(EvaluationValue::Quantity(product)) = left.value else {
            panic!("expected a derived quantity");
        };
        assert_eq!(product.unit().to_string(), "force_unit*length_unit");
    }

    #[test]
    fn multiplies_two_stresses_into_a_squared_stress() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Multiply,
                left: Box::new(Expression::VariableRef("stress_a".to_string())),
                right: Box::new(Expression::VariableRef("stress_b".to_string())),
            },
            vec![
                binding("stress_a", 3.0, Dimension::Stress),
                binding("stress_b", 4.0, Dimension::Stress),
            ],
        ));

        let Some(EvaluationValue::Quantity(quantity)) = result.value else {
            panic!("{result:?}");
        };
        assert_eq!((quantity.value(), quantity.unit().to_string().as_str()), (12.0, "stress_unit^2"));
    }

    #[test]
    fn divides_a_moment_by_a_length() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Divide,
                left: Box::new(Expression::VariableRef("moment".to_string())),
                right: Box::new(Expression::VariableRef("length".to_string())),
            },
            vec![
                binding("moment", 30.0, Dimension::Moment),
                binding("length", 4.0, Dimension::Length),
            ],
        ));

        let Some(EvaluationValue::Quantity(quantity)) = result.value else {
            panic!("{result:?}");
        };
        assert_eq!((quantity.value(), quantity.unit().to_string().as_str()), (7.5, "moment_unit/length_unit"));
    }

    #[test]
    fn divides_a_force_by_an_area() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Divide,
                left: Box::new(Expression::VariableRef("force".to_string())),
                right: Box::new(Expression::VariableRef("area".to_string())),
            },
            vec![
                binding("force", 12.0, Dimension::Force),
                binding("area", 3.0, Dimension::Area),
            ],
        ));

        let Some(EvaluationValue::Quantity(quantity)) = result.value else {
            panic!("{result:?}");
        };
        assert_eq!((quantity.value(), quantity.unit().to_string().as_str()), (4.0, "force_unit/area_unit"));
    }

    #[test]
    fn converts_same_dimension_division_to_dimensionless_ratio() {
        let result = evaluate(&input(
            Expression::Binary {
                operator: BinaryOperator::Divide,
                left: Box::new(Expression::VariableRef("actual".to_string())),
                right: Box::new(Expression::VariableRef("limit".to_string())),
            },
            vec![
                binding("actual", 25.0, Dimension::Stress),
                binding("limit", 100.0, Dimension::Stress),
            ],
        ));

        assert_eq!(
            result.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 0.25,
                dimension: Dimension::Dimensionless,
                unit_ref: "ratio".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );
        assert!(result.findings.is_empty());
    }

    #[test]
    fn maps_human_approval_status_to_boundary_finding() {
        let mut evaluation = input(
            Expression::Literal(Quantity::dimensionless(1.0, "ratio").unwrap()),
            vec![],
        );
        evaluation.statuses = vec![AnalysisStatus::HumanApprovedForProject];

        let result = evaluate(&evaluation);

        assert!(result
            .findings
            .iter()
            .any(|finding| finding.code == FindingCode::StatusBoundaryViolation));
        assert!(result
            .statuses
            .contains(&AnalysisStatus::HumanReviewRequired));
        assert_eq!(result.value, None);
    }

    #[test]
    fn blocks_unsupported_grammar_version() {
        let mut evaluation = input(
            Expression::Literal(Quantity::dimensionless(1.0, "ratio").unwrap()),
            vec![],
        );
        evaluation.declared_grammar_version = "9.0.0".to_string();

        let result = evaluate(&evaluation);

        assert_eq!(
            result.findings[0].code,
            FindingCode::UnsupportedGrammarVersion
        );
        assert_eq!(result.value, None);
    }

    #[test]
    fn blocks_malformed_or_missing_grammar_version() {
        for declared in ["", "1.0", "1.0.0-beta", "v1.0.0", "01.0.0"] {
            let mut evaluation = input(
                Expression::Literal(Quantity::dimensionless(1.0, "ratio").unwrap()),
                vec![],
            );
            evaluation.declared_grammar_version = declared.to_string();
            let result = evaluate(&evaluation);
            assert_eq!(
                result.findings[0].code,
                FindingCode::UnsupportedGrammarVersion,
                "declared version {declared:?} must block"
            );
            assert_eq!(result.value, None);
        }
        assert!(grammar_version_supported(GRAMMAR_VERSION));
    }

    #[test]
    fn evaluates_logical_select_aggregate_and_abs() {
        let boolean = |value: f64, limit: f64| Expression::Compare {
            operator: ComparisonOperator::LessThan,
            left: Box::new(Expression::Literal(
                Quantity::dimensionless(value, "ratio").unwrap(),
            )),
            right: Box::new(Expression::Literal(
                Quantity::dimensionless(limit, "ratio").unwrap(),
            )),
        };

        let logical = evaluate(&input(
            Expression::Logical {
                operator: LogicalOperator::And,
                left: Box::new(boolean(1.0, 2.0)),
                right: Box::new(Expression::Unary {
                    operator: UnaryOperator::Not,
                    operand: Box::new(boolean(3.0, 2.0)),
                }),
            },
            vec![],
        ));
        assert_eq!(logical.value, Some(EvaluationValue::Boolean(true)));

        let select = evaluate(&input(
            Expression::Select {
                condition: Box::new(boolean(1.0, 2.0)),
                then_branch: Box::new(Expression::VariableRef("low".to_string())),
                else_branch: Box::new(Expression::VariableRef("high".to_string())),
            },
            vec![
                binding("low", 5.0, Dimension::Stress),
                binding("high", 9.0, Dimension::Stress),
            ],
        ));
        assert_eq!(
            select.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 5.0,
                dimension: Dimension::Stress,
                unit_ref: "stress_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );

        let aggregate = evaluate(&input(
            Expression::Aggregate {
                function: AggregateFunction::Max,
                operands: vec![
                    Expression::VariableRef("low".to_string()),
                    Expression::VariableRef("high".to_string()),
                    Expression::Unary {
                        operator: UnaryOperator::Abs,
                        operand: Box::new(Expression::Unary {
                            operator: UnaryOperator::Negate,
                            operand: Box::new(Expression::VariableRef("low".to_string())),
                        }),
                    },
                ],
            },
            vec![
                binding("low", 5.0, Dimension::Stress),
                binding("high", 9.0, Dimension::Stress),
            ],
        ));
        assert_eq!(
            aggregate.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 9.0,
                dimension: Dimension::Stress,
                unit_ref: "stress_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );
    }

    #[test]
    fn a_missing_value_in_the_branch_not_taken_still_blocks() {
        let result = evaluate(&input(
            Expression::Select {
                condition: Box::new(Expression::Compare {
                    operator: ComparisonOperator::LessThan,
                    left: Box::new(Expression::Literal(
                        Quantity::dimensionless(1.0, "ratio").unwrap(),
                    )),
                    right: Box::new(Expression::Literal(
                        Quantity::dimensionless(2.0, "ratio").unwrap(),
                    )),
                }),
                then_branch: Box::new(Expression::Literal(
                    Quantity::dimensionless(1.0, "ratio").unwrap(),
                )),
                else_branch: Box::new(Expression::VariableRef("never_bound".to_string())),
            },
            vec![],
        ));

        assert_eq!(result.findings[0].code, FindingCode::MissingVariable);
        assert_eq!(result.value, None);
    }

    #[test]
    fn interpolates_and_looks_up_user_tables() {
        let argument = |value: f64| {
            Box::new(Expression::Literal(
                Quantity::new(value, Dimension::TemperatureInterval, "invented_temperature_unit").unwrap(),
            ))
        };

        let interpolated = evaluate(&input(
            Expression::Interpolate {
                table: invented_table(),
                argument: argument(15.0),
            },
            vec![],
        ));
        assert_eq!(
            interpolated.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 2.0,
                dimension: Dimension::Stress,
                unit_ref: "invented_stress_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );

        let exact = evaluate(&input(
            Expression::Lookup {
                table: invented_table(),
                mode: LookupMode::Exact,
                argument: argument(20.0),
            },
            vec![],
        ));
        assert_eq!(
            exact.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 2.5,
                dimension: Dimension::Stress,
                unit_ref: "invented_stress_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );

        let step = evaluate(&input(
            Expression::Lookup {
                table: invented_table(),
                mode: LookupMode::Step,
                argument: argument(25.0),
            },
            vec![],
        ));
        assert_eq!(
            step.value,
            Some(EvaluationValue::Quantity(measured(Quantity {
                value: 2.5,
                dimension: Dimension::Stress,
                unit_ref: "invented_stress_unit".to_string(),
                unit_required: true,
                dimension_check_required: true,
            })))
        );
    }

    #[test]
    fn blocks_out_of_range_table_arguments_without_extrapolation_or_clamping() {
        for (mode, value) in [
            (None, 5.0),
            (None, 45.0),
            (Some(LookupMode::Step), 9.5),
            (Some(LookupMode::Exact), 41.0),
        ] {
            let argument = Box::new(Expression::Literal(
                Quantity::new(value, Dimension::TemperatureInterval, "invented_temperature_unit").unwrap(),
            ));
            let expression = match mode {
                None => Expression::Interpolate {
                    table: invented_table(),
                    argument,
                },
                Some(mode) => Expression::Lookup {
                    table: invented_table(),
                    mode,
                    argument,
                },
            };
            let result = evaluate(&input(expression, vec![]));
            assert_eq!(
                result.findings[0].code,
                FindingCode::TableOutOfRange,
                "argument {value} must block out of range"
            );
            assert_eq!(result.value, None);
        }
    }

    #[test]
    fn blocks_exact_lookup_key_miss_inside_range() {
        let result = evaluate(&input(
            Expression::Lookup {
                table: invented_table(),
                mode: LookupMode::Exact,
                argument: Box::new(Expression::Literal(
                    Quantity::new(15.0, Dimension::TemperatureInterval, "invented_temperature_unit")
                        .unwrap(),
                )),
            },
            vec![],
        ));

        assert_eq!(result.findings[0].code, FindingCode::TableKeyNotFound);
        assert_eq!(result.value, None);
    }

    #[test]
    fn blocks_malformed_tables() {
        let mut non_monotone = invented_table();
        non_monotone.rows[2].argument = 12.0;
        let mut non_finite = invented_table();
        non_finite.rows[1].result = f64::NAN;
        let mut too_few_rows = invented_table();
        too_few_rows.rows.truncate(1);

        for table in [non_monotone, non_finite, too_few_rows] {
            let result = evaluate(&input(
                Expression::Interpolate {
                    table,
                    argument: Box::new(Expression::Literal(
                        Quantity::new(15.0, Dimension::TemperatureInterval, "invented_temperature_unit")
                            .unwrap(),
                    )),
                },
                vec![],
            ));
            assert_eq!(result.findings[0].code, FindingCode::TableMalformed);
            assert_eq!(result.value, None);
        }
    }

    #[test]
    fn blocks_table_argument_dimension_and_unit_mismatches() {
        let dimension_mismatch = evaluate(&input(
            Expression::Interpolate {
                table: invented_table(),
                argument: Box::new(Expression::Literal(
                    Quantity::new(15.0, Dimension::Stress, "invented_stress_unit").unwrap(),
                )),
            },
            vec![],
        ));
        assert_eq!(
            dimension_mismatch.findings[0].code,
            FindingCode::DimensionMismatch
        );

        let unit_mismatch = evaluate(&input(
            Expression::Interpolate {
                table: invented_table(),
                argument: Box::new(Expression::Literal(
                    Quantity::new(15.0, Dimension::TemperatureInterval, "other_temperature_unit").unwrap(),
                )),
            },
            vec![],
        ));
        assert_eq!(unit_mismatch.findings[0].code, FindingCode::UnitMismatch);
    }


    fn ratio_literal(value: f64) -> Expression {
        Expression::Literal(Quantity::dimensionless(value, "ratio").unwrap())
    }

    fn binary(operator: BinaryOperator, left: Expression, right: Expression) -> Expression {
        Expression::Binary {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    fn variable(id: &str) -> Expression {
        Expression::VariableRef(id.to_string())
    }

    fn finding_records(result: &EvaluationResult) -> Vec<(FindingCode, &str, &str)> {
        result
            .findings
            .iter()
            .map(|f| (f.code, f.subject_id.as_str(), f.message.as_str()))
            .collect()
    }

    const NON_FINITE_RATIO: (FindingCode, &str, &str) = (
        FindingCode::NonFiniteInput,
        "divide",
        "quotient must be finite (it overflowed)",
    );

    const OVERFLOWED_SUM: (FindingCode, &str, &str) = (
        FindingCode::NonFiniteInput,
        "add_subtract",
        "sum or difference must be finite (it overflowed)",
    );
    const OVERFLOWED_PRODUCT: (FindingCode, &str, &str) = (
        FindingCode::NonFiniteInput,
        "multiply",
        "product must be finite (it overflowed)",
    );
    const OVERFLOWED_QUOTIENT: (FindingCode, &str, &str) = (
        FindingCode::NonFiniteInput,
        "divide",
        "quotient must be finite (it overflowed)",
    );
    #[test]
    fn blocks_overflowing_same_dimension_quotient_instead_of_panicking() {
        let quotient = || {
            binary(
                BinaryOperator::Divide,
                variable("actual"),
                variable("limit"),
            )
        };
        for (actual, limit) in [(1.0e308, 1.0e-308), (-1.0e308, 1.0e-308), (f64::MAX, 0.5)] {
            let result = evaluate(&input(
                quotient(),
                vec![
                    binding("actual", actual, Dimension::Stress),
                    binding("limit", limit, Dimension::Stress),
                ],
            ));
            assert_eq!(
                finding_records(&result),
                vec![NON_FINITE_RATIO],
                "{actual} / {limit}"
            );
            assert_eq!(result.value, None);
            assert_eq!(result.statuses, vec![AnalysisStatus::MechanicsSolved]);
            assert_eq!(result.source_variable_ids, vec!["actual", "limit"]);
        }

        let infinite = || {
            binary(
                BinaryOperator::Multiply,
                ratio_literal(1.0e300),
                variable("actual"),
            )
        };
        let not_a_number = binary(BinaryOperator::Subtract, infinite(), infinite());
        for numerator in [infinite(), not_a_number] {
            let result = evaluate(&input(
                binary(BinaryOperator::Divide, numerator, variable("limit")),
                vec![
                    binding("actual", 1.0e300, Dimension::Stress),
                    binding("limit", 2.0, Dimension::Stress),
                ],
            ));
            assert_eq!(finding_records(&result), vec![OVERFLOWED_PRODUCT]);
            assert_eq!(result.value, None);
            assert_eq!(result.source_variable_ids, vec!["actual"]);
        }
    }

    #[test]
    fn blocks_an_i73_differential_quotient_input() {
        let stress = |value: f64| {
            Expression::Literal(
                Quantity::new(value, Dimension::Stress, "invented_stress_unit").unwrap(),
            )
        };
        let expression = binary(
            BinaryOperator::Divide,
            binary(
                BinaryOperator::Subtract,
                binary(BinaryOperator::Multiply, variable("z"), variable("y")),
                stress(1.0e300),
            ),
            variable("y"),
        );
        let result = evaluate(&EvaluationInput {
            expression,
            bindings: vec![
                binding_with_unit("x", 1.0, Dimension::Stress, "invented_stress_unit"),
                binding_with_unit("y", 1.0e-300, Dimension::Stress, "invented_stress_unit"),
                binding("z", 2.0, Dimension::Dimensionless),
            ],
            required_variable_ids: vec![],
            statuses: vec![],
            declared_grammar_version: GRAMMAR_VERSION.to_string(),
        });
        assert_eq!(finding_records(&result), vec![NON_FINITE_RATIO]);
        assert_eq!(result.value, None);
        assert_eq!(result.statuses, vec![AnalysisStatus::RuleInputsIncomplete]);
    }

    #[test]
    fn same_dimension_quotients_of_finite_operands_are_unchanged() {
        let quotient = |left: Expression| binary(BinaryOperator::Divide, left, variable("limit"));
        let largest = evaluate(&input(
            quotient(variable("actual")),
            vec![
                binding("actual", f64::MAX, Dimension::Stress),
                binding("limit", 1.0, Dimension::Stress),
            ],
        ));
        assert!(largest.findings.is_empty());
        assert_eq!(
            largest.value,
            Some(EvaluationValue::Quantity(ratio_measure(f64::MAX)))
        );
        let mismatch = evaluate(&input(
            quotient(variable("actual")),
            vec![
                binding_with_unit("actual", 1.0e308, Dimension::Stress, "stress_unit"),
                binding_with_unit("limit", 1.0e-308, Dimension::Stress, "other_stress_unit"),
            ],
        ));
        assert_eq!(mismatch.findings.len(), 1);
        assert_eq!(mismatch.findings[0].code, FindingCode::UnitMismatch);
        let by_zero = evaluate(&input(
            quotient(variable("actual")),
            vec![
                binding("actual", 1.0e308, Dimension::Stress),
                binding("limit", 0.0, Dimension::Stress),
            ],
        ));
        assert_eq!(by_zero.findings.len(), 1);
        assert_eq!(by_zero.findings[0].code, FindingCode::DivisionByZero);
    }

    #[test]
    fn a_same_dimension_quotient_over_an_overflowing_divisor_blocks_at_the_multiply() {
        let over_infinity = evaluate(&input(
            binary(
                BinaryOperator::Divide,
                variable("limit"),
                binary(
                    BinaryOperator::Multiply,
                    ratio_literal(1.0e300),
                    variable("actual"),
                ),
            ),
            vec![
                binding("actual", 1.0e300, Dimension::Stress),
                binding("limit", 2.0, Dimension::Stress),
            ],
        ));
        assert_eq!(finding_records(&over_infinity), vec![OVERFLOWED_PRODUCT]);
        assert_eq!(over_infinity.value, None);
    }

    #[test]
    fn non_finite_quotients_outside_the_ratio_arm_block_at_divide() {
        let over_ratio = evaluate(&input(
            binary(
                BinaryOperator::Divide,
                variable("actual"),
                ratio_literal(1.0e-308),
            ),
            vec![binding("actual", 1.0e308, Dimension::Stress)],
        ));
        assert_eq!(finding_records(&over_ratio), vec![OVERFLOWED_QUOTIENT]);
        assert_eq!(over_ratio.value, None);
        assert_eq!(over_ratio.source_variable_ids, vec!["actual"]);

        let derived = evaluate(&input(
            binary(
                BinaryOperator::Divide,
                variable("moment"),
                variable("length"),
            ),
            vec![
                binding("moment", 1.0e308, Dimension::Moment),
                binding("length", 1.0e-308, Dimension::Length),
            ],
        ));
        assert_eq!(finding_records(&derived), vec![OVERFLOWED_QUOTIENT]);
        assert_eq!(derived.value, None);
        assert_eq!(derived.source_variable_ids, vec!["length", "moment"]);
    }

    #[test]
    fn a_blocked_ratio_stops_the_enclosing_expression() {
        let overflowing = || binary(BinaryOperator::Divide, variable("a"), variable("b"));
        let bindings = || {
            vec![
                binding("a", 1.0e308, Dimension::Stress),
                binding("b", 1.0e-308, Dimension::Stress),
                binding("c", 1.0, Dimension::Stress),
                binding("d", 0.0, Dimension::Stress),
            ]
        };
        let over_zero_divisor = binary(
            BinaryOperator::Divide,
            overflowing(),
            binary(BinaryOperator::Divide, variable("c"), variable("d")),
        );
        let plus_missing = binary(BinaryOperator::Add, overflowing(), variable("missing"));
        for expression in [over_zero_divisor, plus_missing] {
            let result = evaluate(&input(expression, bindings()));
            assert_eq!(finding_records(&result), vec![NON_FINITE_RATIO]);
            assert_eq!(result.value, None);
            assert_eq!(result.source_variable_ids, vec!["a", "b"]);
        }
    }

    fn temperature_argument(kind: &str) -> Box<Expression> {
        let temperature = Expression::Literal(
            Quantity::new(1.0e300, Dimension::TemperatureInterval, "invented_temperature_unit").unwrap(),
        );
        let infinite = || {
            binary(
                BinaryOperator::Multiply,
                ratio_literal(1.0e300),
                temperature.clone(),
            )
        };
        Box::new(match kind {
            "nan" => binary(BinaryOperator::Subtract, infinite(), infinite()),
            "+inf" => infinite(),
            _ => Expression::Unary {
                operator: UnaryOperator::Negate,
                operand: Box::new(infinite()),
            },
        })
    }

    fn table_expression(mode: Option<LookupMode>, argument: Box<Expression>) -> Expression {
        match mode {
            None => Expression::Interpolate {
                table: invented_table(),
                argument,
            },
            Some(mode) => Expression::Lookup {
                table: invented_table(),
                mode,
                argument,
            },
        }
    }

    #[test]
    fn nan_forming_interpolation_and_step_arguments_block_at_the_multiply() {
        for mode in [None, Some(LookupMode::Step)] {
            let result = evaluate(&input(
                table_expression(mode, temperature_argument("nan")),
                vec![],
            ));
            assert_eq!(
                finding_records(&result),
                vec![OVERFLOWED_PRODUCT],
                "{mode:?}"
            );
            assert_eq!(result.value, None);
        }
    }

    #[test]
    fn non_finite_table_arguments_block_at_the_overflowing_multiply() {
        for mode in [None, Some(LookupMode::Step), Some(LookupMode::Exact)] {
            for kind in ["nan", "+inf", "-inf"] {
                let result = evaluate(&input(
                    table_expression(mode, temperature_argument(kind)),
                    vec![],
                ));
                assert_eq!(
                    finding_records(&result),
                    vec![OVERFLOWED_PRODUCT],
                    "{mode:?} {kind}"
                );
                assert_eq!(result.value, None);
            }
        }
    }

    #[test]
    fn generated_nan_forming_table_arguments_block_at_their_producer() {
        let table = UserTable {
            table_id: "diff_table".to_string(),
            argument_dimension: Dimension::Dimensionless,
            argument_unit_ref: "ratio".to_string(),
            result_dimension: Dimension::Stress,
            result_unit_ref: "invented_stress_unit".to_string(),
            rows: [(-2.0, 1.0), (0.0, -3.0), (0.5, 4.0), (3.0, 4.5)]
                .iter()
                .map(|&(argument, result)| TableRow { argument, result })
                .collect(),
        };
        let z = || variable("z");
        let abs_z = || Expression::Unary {
            operator: UnaryOperator::Abs,
            operand: Box::new(z()),
        };
        let interpolated = Expression::Interpolate {
            table: table.clone(),
            argument: Box::new(binary(
                BinaryOperator::Subtract,
                binary(
                    BinaryOperator::Subtract,
                    binary(BinaryOperator::Multiply, z(), z()),
                    binary(BinaryOperator::Add, z(), z()),
                ),
                z(),
            )),
        };
        let stepped = Expression::Lookup {
            table,
            mode: LookupMode::Step,
            argument: Box::new(binary(
                BinaryOperator::Add,
                binary(BinaryOperator::Divide, abs_z(), abs_z()),
                binary(
                    BinaryOperator::Subtract,
                    binary(BinaryOperator::Add, z(), z()),
                    binary(BinaryOperator::Multiply, z(), z()),
                ),
            )),
        };
        for (expression, expected) in [
            (interpolated, OVERFLOWED_PRODUCT),
            (stepped, OVERFLOWED_SUM),
        ] {
            let result = evaluate(&input(
                expression,
                vec![binding("z", 1.0e308, Dimension::Dimensionless)],
            ));
            assert_eq!(finding_records(&result), vec![expected]);
            assert_eq!(result.value, None);
        }
    }


    fn literal(value: f64, dimension: Dimension) -> Expression {
        Expression::Literal(
            Quantity::new(value, dimension, unit_ref_for_dimension(dimension)).unwrap(),
        )
    }

    fn compare(operator: ComparisonOperator, left: Expression, right: Expression) -> Expression {
        Expression::Compare {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    fn rows_table(table_id: &str, rows: &[(f64, f64)]) -> UserTable {
        UserTable {
            table_id: table_id.to_string(),
            argument_dimension: Dimension::Dimensionless,
            argument_unit_ref: "ratio".to_string(),
            result_dimension: Dimension::Stress,
            result_unit_ref: "stress_unit".to_string(),
            rows: rows
                .iter()
                .map(|&(argument, result)| TableRow { argument, result })
                .collect(),
        }
    }

    fn overflowing_x() -> Expression {
        binary(
            BinaryOperator::Multiply,
            ratio_literal(1.0e300),
            variable("x"),
        )
    }

    fn x_binding() -> Vec<VariableBinding> {
        vec![binding("x", 1.0e300, Dimension::Stress)]
    }

    #[test]
    fn each_producer_blocks_where_its_result_overflows() {
        let interpolation = |rows: &[(f64, f64)], x: f64| Expression::Interpolate {
            table: rows_table("si1c_table", rows),
            argument: Box::new(ratio_literal(x)),
        };
        let cases = [
            (
                "sum",
                binary(
                    BinaryOperator::Add,
                    literal(1.0e308, Dimension::Stress),
                    literal(1.0e308, Dimension::Stress),
                ),
                OVERFLOWED_SUM,
            ),
            (
                "difference (-inf)",
                binary(
                    BinaryOperator::Subtract,
                    literal(-1.0e308, Dimension::Stress),
                    literal(1.0e308, Dimension::Stress),
                ),
                OVERFLOWED_SUM,
            ),
            (
                "ratio x stress (dimensionless-left arm)",
                binary(
                    BinaryOperator::Multiply,
                    ratio_literal(1.0e200),
                    literal(1.0e200, Dimension::Stress),
                ),
                OVERFLOWED_PRODUCT,
            ),
            (
                "stress x ratio (dimensionless-right arm, -inf)",
                binary(
                    BinaryOperator::Multiply,
                    literal(1.0e200, Dimension::Stress),
                    ratio_literal(-1.0e200),
                ),
                OVERFLOWED_PRODUCT,
            ),
            (
                "force x length (derived arm)",
                binary(
                    BinaryOperator::Multiply,
                    literal(1.0e200, Dimension::Force),
                    literal(1.0e200, Dimension::Length),
                ),
                OVERFLOWED_PRODUCT,
            ),
            (
                "stress / ratio (dimensionless-divisor arm)",
                binary(
                    BinaryOperator::Divide,
                    literal(1.0e308, Dimension::Stress),
                    ratio_literal(1.0e-308),
                ),
                OVERFLOWED_QUOTIENT,
            ),
            (
                "ratio / ratio (dimensionless-divisor arm)",
                binary(
                    BinaryOperator::Divide,
                    ratio_literal(1.0e308),
                    ratio_literal(1.0e-308),
                ),
                OVERFLOWED_QUOTIENT,
            ),
            (
                "moment / length (derived arm)",
                binary(
                    BinaryOperator::Divide,
                    literal(1.0e308, Dimension::Moment),
                    literal(1.0e-308, Dimension::Length),
                ),
                OVERFLOWED_QUOTIENT,
            ),
        ];
        for (name, expression, expected) in cases {
            let result = evaluate(&input(expression, vec![]));
            assert_eq!(finding_records(&result), vec![expected], "{name}");
            assert_eq!(result.value, None, "{name}");
        }
        for (rows, x, expected) in [
            ([(0.0, -1.0e308), (1.0, 1.0e308)], 0.5, 0.0),
            ([(-f64::MAX, 0.0), (f64::MAX, 10.0)], 0.0, 5.0),
            ([(-1.0e20, 3.0 * 2f64.powi(970)), (1.0, f64::MAX)], 0.5, f64::MAX),
        ] {
            let Some(EvaluationValue::Quantity(value)) =
                evaluate(&input(interpolation(&rows, x), vec![])).value
            else {
                panic!("an interpolation between finite rows has a value");
            };
            assert_eq!(value.value(), expected);
        }
    }

    #[test]
    fn the_carried_non_finite_reproducers_block_at_the_multiply() {
        let not_a_number = || binary(BinaryOperator::Subtract, overflowing_x(), overflowing_x());
        let hundred = || literal(100.0, Dimension::Stress);
        let cases = [
            Expression::Unary {
                operator: UnaryOperator::Not,
                operand: Box::new(compare(
                    ComparisonOperator::GreaterThan,
                    not_a_number(),
                    hundred(),
                )),
            },
            compare(ComparisonOperator::NotEqual, not_a_number(), hundred()),
            compare(
                ComparisonOperator::GreaterThanOrEqual,
                overflowing_x(),
                hundred(),
            ),
        ];
        for expression in cases {
            let result = evaluate(&input(expression, x_binding()));
            assert_eq!(finding_records(&result), vec![OVERFLOWED_PRODUCT]);
            assert_eq!(result.value, None);
            assert_eq!(result.source_variable_ids, vec!["x"]);
        }
    }

    #[test]
    fn absorbing_forms_block_instead_of_deciding() {
        let s = || literal(2.0, Dimension::Stress);
        let not_a_number = || binary(BinaryOperator::Subtract, overflowing_x(), overflowing_x());
        let select = |condition: bool, then_branch: Expression, else_branch: Expression| {
            let operator = if condition {
                ComparisonOperator::LessThan
            } else {
                ComparisonOperator::GreaterThan
            };
            Expression::Select {
                condition: Box::new(compare(operator, s(), literal(3.0, Dimension::Stress))),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
            }
        };
        let cases = [
            (
                "max(NaN, s)",
                Expression::Aggregate {
                    function: AggregateFunction::Max,
                    operands: vec![not_a_number(), s()],
                },
            ),
            (
                "min(inf, s)",
                Expression::Aggregate {
                    function: AggregateFunction::Min,
                    operands: vec![overflowing_x(), s()],
                },
            ),
            (
                "s / inf (ratio arm)",
                binary(BinaryOperator::Divide, s(), overflowing_x()),
            ),
            (
                "s / inf (dimensionless-divisor arm)",
                binary(
                    BinaryOperator::Divide,
                    s(),
                    binary(
                        BinaryOperator::Multiply,
                        ratio_literal(1.0e300),
                        ratio_literal(1.0e300),
                    ),
                ),
            ),
            (
                "force / inf length (derived arm)",
                binary(
                    BinaryOperator::Divide,
                    literal(2.0, Dimension::Force),
                    binary(
                        BinaryOperator::Multiply,
                        ratio_literal(1.0e300),
                        literal(1.0e300, Dimension::Length),
                    ),
                ),
            ),
            ("select taken", select(true, overflowing_x(), s())),
        ];
        for (name, expression) in cases {
            let result = evaluate(&input(expression, x_binding()));
            assert_eq!(finding_records(&result), vec![OVERFLOWED_PRODUCT], "{name}");
            assert_eq!(result.value, None, "{name}");
        }
        let guarded = evaluate(&input(select(false, overflowing_x(), s()), x_binding()));
        assert_eq!(guarded.value, evaluate(&input(s(), vec![])).value);
        assert!(guarded.value.is_some());
    }

    #[test]
    fn the_comparison_truth_table_is_unreachable() {
        let positive = || {
            binary(
                BinaryOperator::Add,
                literal(f64::MAX, Dimension::Stress),
                literal(f64::MAX, Dimension::Stress),
            )
        };
        let negative = || {
            binary(
                BinaryOperator::Divide,
                literal(-1.0e300, Dimension::Stress),
                ratio_literal(1.0e-300),
            )
        };
        let not_a_number = || {
            binary(
                BinaryOperator::Multiply,
                ratio_literal(0.0),
                overflowing_x(),
            )
        };
        let finite = || literal(1.0, Dimension::Stress);
        let rows: [(Expression, Expression, (FindingCode, &str, &str)); 8] = [
            (not_a_number(), finite(), OVERFLOWED_PRODUCT),
            (not_a_number(), not_a_number(), OVERFLOWED_PRODUCT),
            (positive(), finite(), OVERFLOWED_SUM),
            (negative(), finite(), OVERFLOWED_QUOTIENT),
            (finite(), positive(), OVERFLOWED_SUM),
            (finite(), negative(), OVERFLOWED_QUOTIENT),
            (positive(), positive(), OVERFLOWED_SUM),
            (positive(), negative(), OVERFLOWED_SUM),
        ];
        for (left, right, expected) in rows {
            for operator in [
                ComparisonOperator::LessThan,
                ComparisonOperator::LessThanOrEqual,
                ComparisonOperator::GreaterThan,
                ComparisonOperator::GreaterThanOrEqual,
                ComparisonOperator::Equal,
                ComparisonOperator::NotEqual,
            ] {
                let result = evaluate(&input(
                    compare(operator, left.clone(), right.clone()),
                    x_binding(),
                ));
                assert_eq!(finding_records(&result), vec![expected], "{operator:?}");
                assert_eq!(result.value, None);
            }
        }
    }

    #[test]
    fn finite_boundaries_still_evaluate() {
        let stress = |value: f64| {
            measured(Quantity::new(value, Dimension::Stress, "stress_unit").unwrap())
        };
        let half_max = f64::MAX / 2.0;
        let cases = [
            (
                "MAX + 0",
                binary(
                    BinaryOperator::Add,
                    literal(f64::MAX, Dimension::Stress),
                    literal(0.0, Dimension::Stress),
                ),
                stress(f64::MAX),
            ),
            (
                "MAX * 1",
                binary(
                    BinaryOperator::Multiply,
                    ratio_literal(1.0),
                    literal(f64::MAX, Dimension::Stress),
                ),
                stress(f64::MAX),
            ),
            (
                "MAX/2 + MAX/2",
                binary(
                    BinaryOperator::Add,
                    literal(half_max, Dimension::Stress),
                    literal(half_max, Dimension::Stress),
                ),
                stress(f64::MAX),
            ),
            (
                "-0 + -0",
                binary(
                    BinaryOperator::Add,
                    literal(-0.0, Dimension::Stress),
                    literal(-0.0, Dimension::Stress),
                ),
                stress(-0.0),
            ),
            (
                "MAX / 1 (the largest ratio)",
                binary(
                    BinaryOperator::Divide,
                    literal(f64::MAX, Dimension::Stress),
                    literal(1.0, Dimension::Stress),
                ),
                ratio_measure(f64::MAX),
            ),
            (
                "a wide but finite interpolation",
                Expression::Interpolate {
                    table: rows_table("si1c_table", &[(-1.0e307, 0.0), (1.0e307, 10.0)]),
                    argument: Box::new(ratio_literal(0.0)),
                },
                stress(5.0),
            ),
        ];
        for (name, expression, expected) in cases {
            let result = evaluate(&input(expression, vec![]));
            assert!(result.findings.is_empty(), "{name}: {result:?}");
            let Some(EvaluationValue::Quantity(actual)) = &result.value else {
                panic!("{name}: {result:?}");
            };
            assert_eq!(actual.value().to_bits(), expected.value().to_bits(), "{name}");
            assert_eq!(actual.unit(), expected.unit(), "{name}");
        }
    }

    #[test]
    fn a_producer_blocks_after_its_structural_checks_and_stops_the_expression() {
        let structural = [
            (
                binary(
                    BinaryOperator::Add,
                    literal(1.0e308, Dimension::Stress),
                    Expression::Literal(
                        Quantity::new(1.0e308, Dimension::Stress, "other_stress_unit").unwrap(),
                    ),
                ),
                FindingCode::UnitMismatch,
                "add_subtract",
            ),
            (
                binary(
                    BinaryOperator::Subtract,
                    literal(1.0e308, Dimension::Stress),
                    literal(-1.0e308, Dimension::Length),
                ),
                FindingCode::DimensionMismatch,
                "add_subtract",
            ),
            (
                binary(
                    BinaryOperator::Multiply,
                    literal(1.0e200, Dimension::Stress),
                    literal(1.0e200, Dimension::Length),
                ),
                FindingCode::NonFiniteInput,
                "multiply",
            ),
            (
                binary(
                    BinaryOperator::Divide,
                    literal(1.0e308, Dimension::Stress),
                    literal(1.0e-308, Dimension::Length),
                ),
                FindingCode::NonFiniteInput,
                "divide",
            ),
            (
                binary(
                    BinaryOperator::Divide,
                    literal(1.0e308, Dimension::Stress),
                    ratio_literal(0.0),
                ),
                FindingCode::DivisionByZero,
                "divide",
            ),
            (
                binary(
                    BinaryOperator::Divide,
                    literal(1.0e308, Dimension::Moment),
                    literal(-0.0, Dimension::Length),
                ),
                FindingCode::DivisionByZero,
                "divide",
            ),
        ];
        for (expression, code, subject) in structural {
            let result = evaluate(&input(expression, vec![]));
            assert_eq!(result.findings.len(), 1, "{result:?}");
            assert_eq!(result.findings[0].code, code);
            assert_eq!(result.findings[0].subject_id, subject);
            assert_eq!(result.value, None);
        }

        let stopped = [
            binary(BinaryOperator::Add, overflowing_x(), variable("missing")),
            binary(
                BinaryOperator::Divide,
                overflowing_x(),
                binary(BinaryOperator::Divide, variable("c"), variable("zero")),
            ),
            Expression::Logical {
                operator: LogicalOperator::And,
                left: Box::new(compare(
                    ComparisonOperator::GreaterThan,
                    overflowing_x(),
                    literal(1.0, Dimension::Stress),
                )),
                right: Box::new(compare(
                    ComparisonOperator::GreaterThan,
                    variable("missing"),
                    literal(1.0, Dimension::Stress),
                )),
            },
        ];
        for expression in stopped {
            let result = evaluate(&input(
                expression,
                vec![
                    binding("x", 1.0e300, Dimension::Stress),
                    binding("c", 1.0, Dimension::Stress),
                    binding("zero", 0.0, Dimension::Stress),
                ],
            ));
            assert_eq!(finding_records(&result), vec![OVERFLOWED_PRODUCT]);
            assert_eq!(result.value, None);
            assert_eq!(result.source_variable_ids, vec!["x"]);
        }
    }

    // Why: So a value that is judged always has a sign, and its ratio or the lack of one follows.
    #[test]
    fn a_value_too_near_zero_to_tell_its_sign_is_withheld() {
        let root = |value: f64| Expression::Root { degree: 2, operand: Box::new(ratio_literal(value)) };
        let sum = || binary(BinaryOperator::Add, root(2.0), root(3.0));
        let result = evaluate(&input(binary(BinaryOperator::Subtract, sum(), sum()), Vec::new()));
        assert_eq!((result.value, result.findings[0].code), (None, FindingCode::OrderNotEstablished));
    }
}
