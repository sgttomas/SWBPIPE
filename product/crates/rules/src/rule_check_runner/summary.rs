//! What several evaluations come to, with none left out.

use serde::Serialize;

use super::{Evaluation, PackEvaluation, Standing};

/// The greatest ratio found, and the evaluation it belongs to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Greatest {
    pub ratio: f64,
    pub standing: Standing,
    pub evaluation: String,
}

/// Counts and names over every evaluation of a pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Summary {
    pub rule_pack: String,
    pub within: usize,
    pub exceeding: usize,
    pub exceeding_without_a_ratio: Vec<String>,
    pub greatest: Option<Greatest>,
    /// Whether the greatest ratio speaks for the whole pack.
    pub governing: bool,
    pub without_an_outcome: Vec<String>,
    pub within_without_a_ratio: Vec<String>,
    pub rules_without_a_case: Vec<String>,
}

impl Evaluation {
    /// The rule, its case or combination and its place.
    pub fn label(&self) -> String {
        let mut label = self.rule.clone();
        if let Some(case) = &self.case {
            label = format!("{label}, {case}");
        }
        if let Some(place) = &self.place {
            label = format!("{label}, {}", place.entity_ref);
            if let Some(location) = &place.location {
                label = format!("{label} at {location}");
            }
        }
        label
    }
}

impl PackEvaluation {
    pub fn summary(&self) -> Summary {
        let mut summary = Summary {
            rule_pack: self.rule_pack.clone(),
            rules_without_a_case: self.rules_without_a_case.clone(),
            ..Summary::default()
        };
        for evaluation in &self.evaluations {
            let label = evaluation.label();
            let Ok(outcome) = &evaluation.result else {
                summary.without_an_outcome.push(label);
                continue;
            };
            let exceeds = outcome.standing == Standing::Exceeding;
            *if exceeds { &mut summary.exceeding } else { &mut summary.within } += 1;
            let Some(ratio) = outcome.ratio else {
                let list = if exceeds {
                    &mut summary.exceeding_without_a_ratio
                } else {
                    &mut summary.within_without_a_ratio
                };
                list.push(label);
                continue;
            };
            // Why: Of equal ratios the one that exceeds is shown. A strict rule exceeds at exactly 1.
            let leads = summary.greatest.as_ref().is_none_or(|held| {
                ratio > held.ratio || (ratio == held.ratio && exceeds && held.standing == Standing::Within)
            });
            if leads {
                summary.greatest = Some(Greatest { ratio, standing: outcome.standing, evaluation: label });
            }
        }
        summary.governing = summary.greatest.is_some()
            && summary.without_an_outcome.is_empty()
            && summary.exceeding_without_a_ratio.is_empty()
            && summary.rules_without_a_case.is_empty();
        summary
    }
}

impl Summary {
    /// What the summary says, in the order a person should read it.
    pub fn statements(&self) -> Vec<String> {
        let named = |list: &[String]| list.join("; ");
        let mut said = Vec::new();
        if !self.exceeding_without_a_ratio.is_empty() {
            said.push(format!("Exceeding, with no ratio: {}", named(&self.exceeding_without_a_ratio)));
        }
        if let Some(greatest) = &self.greatest {
            let name = if self.governing { "Governing ratio" } else { "Greatest ratio found" };
            let standing = match greatest.standing {
                Standing::Within => "within",
                Standing::Exceeding => "exceeding",
            };
            said.push(format!("{name}: {} ({standing}), {}", greatest.ratio, greatest.evaluation));
        }
        if !self.without_an_outcome.is_empty() {
            let count = self.without_an_outcome.len();
            said.push(format!("Without an outcome, {count}: {}", named(&self.without_an_outcome)));
        }
        if !self.rules_without_a_case.is_empty() {
            said.push(format!("No case or combination chosen: {}", named(&self.rules_without_a_case)));
        }
        if !self.within_without_a_ratio.is_empty() {
            said.push(format!("Within, with no ratio: {}", named(&self.within_without_a_ratio)));
        }
        said.push(format!("{}: {} within, {} exceeding", self.rule_pack, self.within, self.exceeding));
        said
    }
}
