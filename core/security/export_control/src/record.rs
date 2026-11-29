//! What a control keeps of its decisions: the tally every summary is read from, the concrete
//! decision records, and the per-member count records.

use std::collections::BTreeMap;

use open_pipe_stress_export_decision::{ExportContext, FindingClass, ReasonCode};
use serde::Serialize;

use crate::vocab::{finding_class, finding_message, Action, Severity, FINDING_REMEDIATION};

/// One decision, as the TypeScript's `RedactionDecision` carries it, less its sequential id. The
/// path is written as the TypeScript writes it, the route projector's key prefix included.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct DecisionRecord {
    pub path: String,
    pub field_class: String,
    pub privacy_classification: String,
    pub redistribution_status: String,
    pub review_status: String,
    pub export_context: ExportContext,
    pub action: Action,
    pub reason_code: ReasonCode,
    pub source_metadata_present: bool,
}

/// The finding a decision that is not an inclusion carries (`findingFor`), less its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub code: ReasonCode,
    pub class: FindingClass,
    pub severity: Severity,
    pub path: String,
    pub action: Action,
    pub message: &'static str,
    pub remediation: &'static str,
}

impl DecisionRecord {
    pub fn finding(&self) -> Option<Finding> {
        if self.action == Action::Include {
            return None;
        }
        Some(Finding {
            code: self.reason_code,
            class: finding_class(self.reason_code),
            severity: if self.action == Action::BlockExport { Severity::Blocking } else { Severity::Warning },
            path: self.path.clone(),
            action: self.action,
            message: finding_message(self.action, self.reason_code),
            remediation: FINDING_REMEDIATION,
        })
    }

    /// The decision as one line of the parity digest: the JSON array `[path, field_class,
    /// privacy_classification, redistribution_status, review_status, export_context, action,
    /// reason_code, source_metadata_present]`.
    pub fn digest_line(&self) -> String {
        serde_json::to_string(&(
            &self.path,
            &self.field_class,
            &self.privacy_classification,
            &self.redistribution_status,
            &self.review_status,
            self.export_context.as_str(),
            self.action.as_str(),
            self.reason_code.as_str(),
            self.source_metadata_present,
        ))
        .expect("strings and a boolean serialise")
    }
}

/// The summary counts the TypeScript summary carries (`summarize`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub decision_count: u64,
    pub finding_count: u64,
    pub redacted_count: u64,
    pub omitted_count: u64,
    pub warning_count: u64,
    pub blocking_count: u64,
}

/// The number of decisions with each action and reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    counts: Vec<u64>,
}

impl Default for Tally {
    fn default() -> Self {
        Tally { counts: vec![0; Action::ALL.len() * ReasonCode::ALL.len()] }
    }
}

fn reason_index(reason: ReasonCode) -> usize {
    ReasonCode::ALL.iter().position(|known| *known == reason).expect("every reason is listed")
}

impl Tally {
    pub(crate) fn add(&mut self, action: Action, reason: ReasonCode, count: u64) {
        self.counts[action.index() * ReasonCode::ALL.len() + reason_index(reason)] += count;
    }

    pub(crate) fn absorb(&mut self, other: &Tally) {
        for (mine, theirs) in self.counts.iter_mut().zip(&other.counts) {
            *mine += theirs;
        }
    }

    /// The number of decisions with `action` and `reason`.
    pub fn count(&self, action: Action, reason: ReasonCode) -> u64 {
        self.counts[action.index() * ReasonCode::ALL.len() + reason_index(reason)]
    }

    /// The number of decisions with `action`.
    pub fn action_count(&self, action: Action) -> u64 {
        ReasonCode::ALL.iter().map(|reason| self.count(action, *reason)).sum()
    }

    /// Every (action, reason, count) with a count of at least one.
    pub fn entries(&self) -> Vec<(Action, ReasonCode, u64)> {
        let mut entries = Vec::new();
        for action in Action::ALL {
            for reason in ReasonCode::ALL {
                let count = self.count(action, *reason);
                if count > 0 {
                    entries.push((action, *reason, count));
                }
            }
        }
        entries
    }

    pub fn summary(&self) -> Summary {
        let total: u64 = self.counts.iter().sum();
        let include = self.action_count(Action::Include);
        let block = self.action_count(Action::BlockExport);
        Summary {
            decision_count: total,
            finding_count: total - include,
            redacted_count: self.action_count(Action::RedactValue) + self.action_count(Action::RedactField),
            omitted_count: self.action_count(Action::OmitField),
            warning_count: total - include - block,
            blocking_count: block,
        }
    }

    /// Whether any decision redacts, omits or blocks.
    pub fn destructive(&self) -> bool {
        Action::ALL.iter().filter(|action| action.is_destructive()).any(|action| self.action_count(*action) > 0)
    }
}

/// For a counted member: what was decided for how many of its values, one record per action and
/// reason among its inclusions and warnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MemberCount {
    /// The member's path, written without the projector's prefix (for example
    /// `$.calculation_report.result_export_refs`).
    pub member: String,
    pub action: Action,
    pub reason_code: ReasonCode,
    /// The finding class every one of these decisions carries (none for an inclusion).
    pub finding_class: Option<FindingClass>,
    pub count: u64,
}

impl MemberCount {
    /// The severity every one of these decisions' findings carries (none for an inclusion).
    pub fn severity(&self) -> Option<Severity> {
        (self.action != Action::Include).then_some(Severity::Warning)
    }

    /// The message every one of these decisions' findings carries (empty for an inclusion).
    pub fn message(&self) -> &'static str {
        finding_message(self.action, self.reason_code)
    }

    pub fn remediation(&self) -> &'static str {
        FINDING_REMEDIATION
    }
}

/// Which decision records a control keeps.
#[derive(Debug, Clone, Copy)]
pub enum Records<'a> {
    /// One record per decision, as the TypeScript returns them.
    All,
    /// For each member named (by its path without the projector's prefix), its inclusions and
    /// warnings are counted per action and reason instead of recorded; every other decision in
    /// it (a redaction, an omission or a block), and every decision outside the members, keeps
    /// its concrete record.
    Counted(&'a [&'a str]),
    /// Only the first `n` blocking decisions; the counts are exact.
    Blocking(usize),
}

pub(crate) struct RecIn<'a> {
    pub path: &'a str,
    pub field_class: &'a str,
    pub privacy: &'a str,
    pub redistribution: &'a str,
    pub review: &'a str,
    pub context: ExportContext,
    pub action: Action,
    pub reason: ReasonCode,
    pub metadata_present: bool,
}

impl RecIn<'_> {
    pub(crate) fn owned(&self) -> DecisionRecord {
        DecisionRecord {
            path: self.path.to_owned(),
            field_class: self.field_class.to_owned(),
            privacy_classification: self.privacy.to_owned(),
            redistribution_status: self.redistribution.to_owned(),
            review_status: self.review.to_owned(),
            export_context: self.context,
            action: self.action,
            reason_code: self.reason,
            source_metadata_present: self.metadata_present,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum CollectMode {
    All,
    Counted,
    Blocking(usize),
}

pub(crate) struct Collector {
    mode: CollectMode,
    pub records: Vec<DecisionRecord>,
    pub member_counts: BTreeMap<(usize, Action, usize), u64>,
}

impl Collector {
    pub(crate) fn new(mode: CollectMode) -> Self {
        Collector { mode, records: Vec::new(), member_counts: BTreeMap::new() }
    }

    pub(crate) fn take(&mut self, record: &RecIn<'_>, member: Option<usize>) {
        match self.mode {
            CollectMode::All => self.records.push(record.owned()),
            CollectMode::Counted => match member {
                Some(member) if matches!(record.action, Action::Include | Action::WarningOnly) => {
                    *self.member_counts.entry((member, record.action, reason_index(record.reason))).or_insert(0) += 1;
                }
                _ => self.records.push(record.owned()),
            },
            CollectMode::Blocking(bound) => {
                if record.action == Action::BlockExport && self.records.len() < bound {
                    self.records.push(record.owned());
                }
            }
        }
    }

    pub(crate) fn reset(&mut self) {
        self.records.clear();
        self.member_counts.clear();
    }

    pub(crate) fn member_counts(&self, members: &[&str]) -> Vec<MemberCount> {
        self.member_counts
            .iter()
            .map(|((member, action, reason), count)| {
                let reason_code = ReasonCode::ALL[*reason];
                MemberCount {
                    member: members[*member].to_owned(),
                    action: *action,
                    reason_code,
                    finding_class: (*action != Action::Include).then(|| finding_class(reason_code)),
                    count: *count,
                }
            })
            .collect()
    }
}
