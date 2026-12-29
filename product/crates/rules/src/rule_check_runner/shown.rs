//! What one row of the stress and ratio table says. The window, its CSV file and the reply to
//! the assistant take their words from here, so that they cannot differ.
use swbpipe_results::reader::{rounded, text_label, write_line};

use super::{Amount, Evaluation, Kind, PackEvaluation};

/// Each column by its key and its heading, in the order of [`PackEvaluation::cells`].
pub const COLUMNS: [(&str, &str); 14] = [
    ("outcome", "Outcome"),
    ("ratio", "Ratio"),
    ("rule", "Rule"),
    ("case", "Case"),
    ("place", "Place"),
    ("value", "Value"),
    ("unit", "Unit"),
    ("relation", "Must be"),
    ("limit", "Limit"),
    ("limit_unit", "Limit unit"),
    ("conversion", "Conversion"),
    ("reason", "Why there is no outcome"),
    ("warnings", "Solve warnings"),
    ("inputs", "Inputs as solved or entered"),
];

impl Kind {
    /// The words the table has for it.
    pub fn words(self) -> &'static str {
        match self {
            Self::LooksWrong => "Value looks wrong",
            Self::Exceeding => "Exceeding",
            Self::Within => "Within",
            Self::NoOutcome => "No outcome",
        }
    }
}

fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().collect::<Vec<_>>().join("; ")
}

fn number_and_unit(amount: Option<&Amount>) -> [String; 2] {
    amount.map_or_else(Default::default, |amount| [rounded(amount.value), amount.unit.clone()])
}

// Why: Measure::value preserves the exact side of one even at a binary64 tie, including for an inverted ratio.
pub(super) fn shown_ratio(ratio: f64) -> String {
    let digits = rounded(ratio);
    if digits != "1.00000" {
        return digits;
    }
    match ratio.total_cmp(&1.0) {
        std::cmp::Ordering::Less => "just below 1",
        std::cmp::Ordering::Equal => "1",
        std::cmp::Ordering::Greater => "just above 1",
    }.into()
}

impl Evaluation {
    fn ratio_cell(&self) -> String {
        let Ok(outcome) = &self.result else { return "No ratio: no outcome".into() };
        self.without_a_ratio().or_else(|| outcome.ratio.number().map(shown_ratio)).unwrap()
    }

    fn conversion_cell(&self) -> String {
        let mut said = Vec::new();
        if let Some((outcome, limit)) = self.result.as_ref().ok().and_then(|outcome| Some((outcome, outcome.limit.as_ref()?))) {
            if outcome.compared_in_another_unit() {
                said.push(outcome.value_in_limit_unit.map_or_else(
                    || format!("Value compared in {}, where no one number holds it", limit.unit),
                    |value| format!("Value compared as {} {}", rounded(value), limit.unit),
                ));
            }
        }
        if self.inputs_converted {
            said.push("Inputs in different units were converted".into());
        }
        joined(said)
    }

    fn inputs_cell(&self) -> String {
        let solved = self.readings.iter().map(|one| (&one.input_id, &one.read));
        let entered = self.entered.iter().map(|one| (&one.input_id, &one.read));
        joined(solved.chain(entered).map(|(input, read)| format!("{input}: {} {}", read.value, read.unit)))
    }
}

impl PackEvaluation {
    /// The table row with text protected against spreadsheet formulas.
    pub fn cells(&self, at: usize) -> [String; COLUMNS.len()] {
        self.row(at, text_label)
    }

    /// The same row with original labels for reports. Use [`Self::cells`] for spreadsheets.
    /// Numbers have six significant digits and inputs are given as held.
    pub fn original_cells(&self, at: usize) -> [String; COLUMNS.len()] {
        self.row(at, std::convert::identity)
    }

    fn row(&self, at: usize, label: fn(String) -> String) -> [String; COLUMNS.len()] {
        let one = &self.evaluations[at];
        let outcome = one.result.as_ref().ok();
        let [value, unit] = number_and_unit(outcome.and_then(|outcome| outcome.value.as_ref()));
        let [limit, limit_unit] = number_and_unit(outcome.and_then(|outcome| outcome.limit.as_ref()));
        let relation = self.rules.iter().find(|rule| rule.id == one.rule_id).and_then(|rule| rule.relation).map(|name| {
            let words = name.replace('_', " ");
            if words.ends_with("equal") { words + " to" } else { words }
        });
        let reasons = one.result.as_ref().err().into_iter().flatten();
        [
            one.kind().words().into(),
            one.ratio_cell(),
            label(one.rule.clone()),
            label(one.case.clone().unwrap_or_default()),
            label(joined(one.places.iter().map(ToString::to_string))),
            value,
            label(unit),
            relation.unwrap_or_default(),
            limit,
            label(limit_unit),
            one.conversion_cell(),
            label(joined(reasons.map(|reason| format!("{}: {}", reason.subject, reason.message)))),
            label(joined(one.warnings.iter().map(|warning| format!("{}: {}", warning.case, warning.code)))),
            label(one.inputs_cell()),
        ]
    }

    /// The table as a CSV file: what it is of, then its rows in this order. It gives their number.
    pub fn write_csv(
        &self,
        about: &[(&str, String)],
        order: &[usize],
        output: &mut impl std::io::Write,
    ) -> Result<usize, String> {
        output.write_all(b"\xef\xbb\xbf").map_err(|error| error.to_string())?;
        for (name, value) in about {
            write_line(output, [*name, &text_label(value.clone())])?;
        }
        for statement in self.summary().statements() {
            write_line(output, ["Summary", &text_label(statement)])?;
        }
        write_line(output, COLUMNS.map(|(_, heading)| heading))?;
        for &at in order {
            write_line(output, self.cells(at))?;
        }
        Ok(order.len())
    }
}
