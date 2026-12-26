//! What several evaluations come to, with none left out.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use swbpipe_results::reader::rounded;

use super::{BasisRef, Evaluation, Kind, PackEvaluation, Place, Ratio, Standing};

/// The greatest ratio found, and every evaluation tied at the precision of the table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Greatest {
    pub ratio: f64,
    pub standing: Standing,
    /// Where some of them exceed, only those.
    pub evaluations: Vec<Group>,
}

/// Evaluations of one rule on one case that came to the same thing, each by what it reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub rule: String,
    pub case: Option<String>,
    /// The codes of the reasons there is no outcome, or in words why there is no ratio.
    /// Empty where there are both.
    pub reasons: Vec<String>,
    /// The places of each evaluation.
    pub places: Vec<Vec<Place>>,
    /// How many evaluations the rule has on this case.
    pub of: usize,
}

/// Counts and names over every evaluation of a pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Summary {
    pub rule_pack: String,
    pub within: usize,
    pub exceeding: usize,
    /// Those whose value looks wrong are among them.
    pub without_an_outcome: usize,
    /// Those that read a value that could not occur. Something is wrong there, not missing.
    pub looks_wrong: Vec<Group>,
    pub exceeding_without_a_ratio: Vec<Group>,
    pub greatest: Option<Greatest>,
    /// Whether the greatest ratio speaks for the whole pack.
    pub governing: bool,
    pub not_evaluated: Vec<Group>,
    pub within_without_a_ratio: Vec<Group>,
    pub rules_without_a_case: Vec<String>,
    /// The codes of the solve's warnings, by the case they are about.
    pub solved_with_a_warning: BTreeMap<String, BTreeSet<String>>,
    pub warnings_of_no_case: BTreeSet<String>,
}

fn label(rule: &str, case: Option<&str>, places: &[Place]) -> String {
    let parts = [Some(rule), case].into_iter().flatten().map(str::to_string);
    parts.chain((!places.is_empty()).then(|| all_of(places))).collect::<Vec<_>>().join(", ")
}

fn all_of(places: &[Place]) -> String {
    places.iter().map(ToString::to_string).collect::<Vec<_>>().join(" and ")
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.entity_ref)?;
        self.location.iter().try_for_each(|location| write!(f, " at {location}"))
    }
}

impl Evaluation {
    /// The rule, its case or combination and its places.
    pub fn label(&self) -> String {
        label(&self.rule, self.case.as_deref(), &self.places)
    }
}

const NAMED_IN_A_LINE: usize = 3;

impl Group {
    /// Every evaluation of the group, by its rule, its case or combination and its place.
    pub fn names(&self) -> impl Iterator<Item = String> + '_ {
        self.places.iter().map(|place| label(&self.rule, self.case.as_deref(), place))
    }

    fn line(&self) -> String {
        let only = self.places.first().filter(|_| self.of == 1).map_or(&[][..], Vec::as_slice);
        let mut line = label(&self.rule, self.case.as_deref(), only);
        let count = self.places.len();
        let mut places: Vec<String> = self.places.iter().take(NAMED_IN_A_LINE).map(|one| all_of(one)).collect();
        if self.of > 1 {
            if count > places.len() {
                places.push(format!("{} more", count - places.len()));
            }
            line = format!("{line}, at {count} of {} places: {}", self.of, places.join(", "));
        }
        if self.reasons.is_empty() { line } else { format!("{line} ({})", self.reasons.join(", ")) }
    }
}

type Key<'a> = (&'a str, Option<&'a BasisRef>);

fn add<'a>(groups: &mut Vec<Group>, at: &mut BTreeMap<(Key<'a>, Vec<String>), usize>, one: &'a Evaluation, of: usize) {
    let mut reasons: Vec<String> = match &one.result {
        Ok(outcome) => match outcome.ratio {
            Ratio::Formed(_) => Vec::new(),
            Ratio::Missing(why) => vec![why.words().to_string()],
        },
        Err(reasons) => reasons.iter().map(|reason| reason.code.clone()).collect(),
    };
    reasons.sort();
    reasons.dedup();
    let key = ((one.rule_id.as_str(), one.basis.as_ref()), reasons);
    let index = *at.entry(key).or_insert_with_key(|(_, reasons)| {
        groups.push(Group { rule: one.rule.clone(), case: one.case.clone(), reasons: reasons.clone(), places: Vec::new(), of });
        groups.len() - 1
    });
    groups[index].places.push(one.places.clone());
}

impl PackEvaluation {
    pub fn summary(&self) -> Summary {
        let mut summary = Summary {
            rule_pack: self.rule_pack.clone(),
            rules_without_a_case: self.rules_without_a_case.clone(),
            warnings_of_no_case: self.warnings_of_no_case.clone(),
            ..Summary::default()
        };
        let mut sizes: BTreeMap<Key, usize> = BTreeMap::new();
        for one in &self.evaluations {
            *sizes.entry((&one.rule_id, one.basis.as_ref())).or_default() += 1;
        }
        let mut keys: [BTreeMap<_, usize>; 5] = Default::default();
        // Why: Of equal ratios those that exceed are shown. A strict rule exceeds at exactly 1.
        let ratio_of = |one: &Evaluation| {
            let outcome = one.result.as_ref().ok()?;
            Some((outcome.ratio.number()?, outcome.standing == Standing::Exceeding))
        };
        let first = |held: (f64, bool), one: (f64, bool)| if one.0 > held.0 || (one.0 == held.0 && one.1) { one } else { held };
        let greatest = self.evaluations.iter().filter_map(ratio_of).reduce(first);
        let displayed = greatest.map(|(ratio, _)| rounded(ratio));
        summary.greatest = greatest.map(|(ratio, exceeds)| {
            let standing = if exceeds { Standing::Exceeding } else { Standing::Within };
            Greatest { ratio, standing, evaluations: Vec::new() }
        });
        for one in &self.evaluations {
            for warning in &one.warnings {
                let codes = summary.solved_with_a_warning.entry(warning.case.clone()).or_default();
                if !codes.contains(&warning.code) {
                    codes.insert(warning.code.clone());
                }
            }
            let of = sizes[&(one.rule_id.as_str(), one.basis.as_ref())];
            let outcome = match &one.result {
                Ok(outcome) => outcome,
                Err(_) => {
                    summary.without_an_outcome += 1;
                    let wrong = one.kind() == Kind::LooksWrong;
                    let (groups, at) = if wrong { (&mut summary.looks_wrong, 4) } else { (&mut summary.not_evaluated, 0) };
                    add(groups, &mut keys[at], one, of);
                    continue;
                }
            };
            let exceeds = outcome.standing == Standing::Exceeding;
            *if exceeds { &mut summary.exceeding } else { &mut summary.within } += 1;
            match outcome.ratio.number() {
                None if exceeds => add(&mut summary.exceeding_without_a_ratio, &mut keys[1], one, of),
                None => add(&mut summary.within_without_a_ratio, &mut keys[2], one, of),
                Some(ratio) => {
                    // Why: Keep the numerical maximum, but name every place the person sees tied.
                    let leads = summary.greatest.as_mut().filter(|best| {
                        best.standing == outcome.standing && (ratio == best.ratio || Some(rounded(ratio)) == displayed)
                    });
                    if let Some(greatest) = leads {
                        add(&mut greatest.evaluations, &mut keys[3], one, of);
                    }
                }
            }
        }
        summary.governing = summary.greatest.is_some()
            && summary.without_an_outcome == 0
            && summary.exceeding_without_a_ratio.is_empty()
            && summary.rules_without_a_case.is_empty();
        summary
    }
}

impl Summary {
    /// What the summary says, in the order a person should read it. A long group is counted
    /// here and names its first places. [`Group::names`] gives them all.
    pub fn statements(&self) -> Vec<String> {
        let lines = |groups: &[Group]| groups.iter().map(Group::line).collect::<Vec<_>>().join("; ");
        let counted = |groups: &[Group]| groups.iter().map(|group| group.places.len()).sum::<usize>();
        let mut said = Vec::new();
        if !self.looks_wrong.is_empty() {
            said.push(format!("Without an outcome because a value looks wrong, {}: {}", counted(&self.looks_wrong), lines(&self.looks_wrong)));
        }
        if !self.exceeding_without_a_ratio.is_empty() {
            said.push(format!("Exceeding, with no ratio: {}", lines(&self.exceeding_without_a_ratio)));
        }
        if let Some(greatest) = &self.greatest {
            let name = if self.governing { "Governing ratio" } else { "Greatest ratio found" };
            let standing = match greatest.standing {
                Standing::Within => "within",
                Standing::Exceeding => "exceeding",
            };
            let shown = super::shown::shown_ratio(greatest.ratio);
            let number = if !shown.contains('.') || shown.contains('e') { shown.as_str() } else { shown.trim_end_matches('0').trim_end_matches('.') };
            said.push(format!("{name}: {number} ({standing}), {}", lines(&greatest.evaluations)));
        }
        if !self.solved_with_a_warning.is_empty() {
            let named = |(case, codes): (&String, &BTreeSet<String>)| {
                format!("{case} ({})", codes.iter().cloned().collect::<Vec<_>>().join(", "))
            };
            let cases: Vec<String> = self.solved_with_a_warning.iter().map(named).collect();
            said.push(format!("Solved with a warning: {}", cases.join("; ")));
        }
        if !self.warnings_of_no_case.is_empty() {
            let codes: Vec<&str> = self.warnings_of_no_case.iter().map(String::as_str).collect();
            said.push(format!("Warnings of the solve that name no case: {}", codes.join(", ")));
        }
        if !self.not_evaluated.is_empty() {
            said.push(format!("Without an outcome, {}: {}", counted(&self.not_evaluated), lines(&self.not_evaluated)));
        }
        if !self.rules_without_a_case.is_empty() {
            said.push(format!("No case or combination chosen: {}", self.rules_without_a_case.join("; ")));
        }
        if !self.within_without_a_ratio.is_empty() {
            said.push(format!("Within, with no ratio: {}", lines(&self.within_without_a_ratio)));
        }
        said.push(format!("{}: {} within, {} exceeding", self.rule_pack, self.within, self.exceeding));
        said
    }
}
