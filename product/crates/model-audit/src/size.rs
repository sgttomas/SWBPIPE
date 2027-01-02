//! Nominal size is a label within one nominal system. It never supplies a dimension.
use std::collections::{BTreeMap, BTreeSet};
use swbpipe_model_records::model::{Model, Record};

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Label<'a> {
    Number(u128, u128),
    Text(&'a str),
}

fn digits(s: &str) -> Option<u128> {
    s.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| s.parse().ok())
        .flatten()
}

fn fraction(s: &str) -> Option<(u128, u128)> {
    let (numerator, denominator) = if let Some((left, right)) = s.split_once('/') {
        let left = left.trim();
        let (whole, part) = left
            .split_once('-')
            .or_else(|| left.rsplit_once(char::is_whitespace))
            .unwrap_or(("0", left));
        let denominator = digits(right.trim())?;
        (
            digits(whole.trim())?
                .checked_mul(denominator)?
                .checked_add(digits(part.trim())?)?,
            denominator,
        )
    } else if let Some((whole, decimals)) = s.split_once('.') {
        let decimals = decimals.trim_end_matches('0');
        let denominator = 10_u128.checked_pow(decimals.len().try_into().ok()?)?;
        let tail = if decimals.is_empty() {
            0
        } else {
            digits(decimals)?
        };
        let whole = if whole.is_empty() && s.len() > 1 {
            0
        } else {
            digits(whole)?
        };
        (
            whole.checked_mul(denominator)?.checked_add(tail)?,
            denominator,
        )
    } else {
        (digits(s)?, 1)
    };
    if denominator == 0 {
        return None;
    }
    let (mut a, mut b) = (numerator, denominator);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Some((numerator / a, denominator / a))
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Nominal<'a> {
    system: &'a str,
    label: Label<'a>,
}

impl<'a> Nominal<'a> {
    pub(super) fn read(record: &'a Record) -> Option<Self> {
        let text = record.text("nominal_size")?.trim();
        if text.is_empty() {
            return None;
        }
        let label = match fraction(text) {
            Some((n, d)) => Label::Number(n, d),
            None => Label::Text(text),
        };
        Some(Self {
            system: record.text("nominal_system")?,
            label,
        })
    }

    pub(super) fn differs(&self, other: &Self) -> bool {
        self.system == other.system && self.label != other.label
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Ends<'a> {
    count: usize,
    labels: BTreeMap<Nominal<'a>, usize>,
}

impl<'a> Ends<'a> {
    pub(super) fn read(model: &'a Model) -> BTreeMap<&'a str, Self> {
        let mut links = BTreeSet::new();
        for row in &model.records().records {
            if row.kind == "end"
                && let Some(owner) = row.text("element")
            {
                links.insert((owner, row.id.as_str()));
            }
            for id in row.list("ends").unwrap_or_default() {
                links.insert((row.id.as_str(), id.as_str()));
            }
            if let Some(end) = row.text("closed_end") {
                links.insert((row.id.as_str(), end));
            }
        }
        let mut sizes = BTreeMap::<_, Self>::new();
        for (owner, id) in links {
            let ends = sizes.entry(owner).or_default();
            ends.count += 1;
            if let Some(label) = model.get(id).and_then(Nominal::read) {
                *ends.labels.entry(label).or_default() += 1;
            }
        }
        sizes
    }

    pub(super) fn differs(&self, other: &Self) -> bool {
        if self.labels.is_empty() || other.labels.is_empty() {
            return false;
        }
        // Why: Gaps can account for unmatched labels, but a repeated label needs one slot per occurrence.
        let slots = self.count.max(other.count);
        ["inch", "mm"].iter().any(|system| {
            let used: usize = self
                .labels
                .iter()
                .filter(|(key, _)| key.system == *system)
                .map(|(_, n)| n)
                .sum();
            let extra: usize = other
                .labels
                .iter()
                .filter(|(key, _)| key.system == *system)
                .map(|(label, n)| n.saturating_sub(self.labels.get(label).copied().unwrap_or(0)))
                .sum();
            used + extra > slots
        })
    }
}
