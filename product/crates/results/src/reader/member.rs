//! In-process readings of a supplied piecewise quadratic member result.
use super::{Declaration, Held, Identity, Place, Published, Section};

/// A span runs from the preceding end (initially zero) to `end_m` along the member from i to j.
/// The three binary64 values are degree-two Bernstein controls in the source row's unit.
/// The first and last are the limits inside this span. The middle control is not a sample.
#[derive(Debug)]
pub struct MemberSpan {
    pub end_m: f64,
    pub controls: [f64; 3],
}

/// The limit from smaller or larger stations, independent of the force sign convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationSide {
    Left,
    Right,
}

/// Solved coefficients owned once and tied to a published row of this solve.
#[derive(Debug)]
pub struct MemberBasis<'a> {
    table: &'a Held,
    ordinal: usize,
    kind: &'a Declaration,
    spans: Box<[MemberSpan]>,
}

impl Held {
    /// Take the producer's spans at ingestion. No coefficients are inferred from displayed rows.
    pub fn retain_member_basis(
        &self,
        ordinal: usize,
        spans: Box<[MemberSpan]>,
    ) -> Result<MemberBasis<'_>, String> {
        let (row, kind, _) = self.checked_row(ordinal)?;
        if kind.place != Place::Member
            || row.value.is_none()
            || row.entity_ref.trim().is_empty()
            || !row
                .basis_ref
                .as_ref()
                .is_some_and(|basis| basis.is_complete())
        {
            return Err("Expected a member value for a named case or combination".into());
        }
        if kind.section == Section::PublishedBasis
            && !row
                .metadata
                .as_ref()
                .is_some_and(|m| !m.basis.trim().is_empty())
        {
            return Err("Missing the published section basis".into());
        }
        if spans.is_empty() {
            return Err("Missing member spans".into());
        }
        let mut start = 0.;
        for span in &spans {
            if !span.end_m.is_finite()
                || span.end_m <= start
                || !span.controls.iter().all(|c| c.is_finite())
            {
                return Err("Expected increasing member stations and finite controls".into());
            }
            start = span.end_m;
        }
        Ok(MemberBasis {
            table: self,
            ordinal,
            kind,
            spans,
        })
    }
}

impl MemberBasis<'_> {
    pub fn identity(&self) -> &Identity {
        self.table.identity()
    }

    pub fn source(&self) -> Result<Published, String> {
        self.table.published(self.ordinal)
    }

    pub fn declaration(&self) -> &Declaration {
        self.kind
    }

    pub fn spans(&self) -> &[MemberSpan] {
        &self.spans
    }

    /// Read one limit or interior value. A side outside the member has no value.
    pub fn at(&self, metres: f64, side: StationSide) -> Option<f64> {
        if !metres.is_finite() || metres < 0. || (metres == 0. && side == StationSide::Left) {
            return None;
        }
        let index = self.spans.partition_point(|span| match side {
            StationSide::Left => span.end_m < metres,
            StationSide::Right => span.end_m <= metres,
        });
        let span = self.spans.get(index)?;
        let start = if index == 0 {
            0.
        } else {
            self.spans[index - 1].end_m
        };
        let [a, b, c] = span.controls;
        // Why: The two endpoint bits, including signed zeros, belong to the selected side alone.
        if metres == start {
            return Some(a);
        }
        if metres == span.end_m {
            return Some(c);
        }
        let u = (metres - start) / (span.end_m - start);
        let blend = |left: f64, right: f64| {
            // Why: Splitting a constant subnormal into two weighted terms can round both to zero.
            if left.to_bits() == right.to_bits() {
                left
            } else {
                (1. - u) * left + u * right
            }
        };
        Some(blend(blend(a, b), blend(b, c)))
    }
}
