//! In-process readings of a supplied piecewise quadratic member result.
use super::{Declaration, Held, Identity, Published, Section, StationSign};
use crate::section_basis;

/// A span runs from the preceding end (initially zero) to `end_m` along the member from i to j.
/// The three binary64 values are degree-two Bernstein controls in the source row's unit.
/// All spans use the declaration's station sign, including at an end and on either side of a jump.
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

#[derive(Debug)]
pub(super) struct Stored {
    section: Section,
    spans: Box<[MemberSpan]>,
}

impl Stored {
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of_val(&*self.spans)
    }
}

/// Borrow the held coefficients and their published row from the same solve.
#[derive(Debug)]
pub struct MemberBasis<'a> {
    table: &'a Held,
    ordinal: usize,
    kind: &'a Declaration,
    section: Section,
    spans: &'a [MemberSpan],
}

fn trimmed(value: &str) -> &str {
    value.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

fn specified(value: &str) -> bool {
    let text = trimmed(value);
    !text.is_empty() && !text.eq_ignore_ascii_case("TBD")
}

fn field_section(declared: Section, basis: &str) -> Result<Section, String> {
    if declared == Section::NotApplicable {
        return Ok(declared);
    }
    // Why: A malformed section claim must not fall back to a kind's fixed section.
    let token = match section_basis::split_token(basis) {
        Some((recovery, section)) if specified(recovery) => section,
        None if trimmed(basis) == basis && !basis.contains(section_basis::TOKEN_SEPARATOR) => basis,
        _ => return Err("Invalid member section basis".into()),
    };
    let published = match token {
        "nominal" | section_basis::NOMINAL => Section::Nominal,
        "reduced" | section_basis::REDUCED => Section::Reduced,
        _ if declared == Section::PublishedBasis => {
            return Err("Missing the published section basis".into())
        }
        _ => return Ok(declared),
    };
    if declared != Section::PublishedBasis && declared != published {
        return Err("Section basis disagrees with the result declaration".into());
    }
    Ok(published)
}

impl Held {
    /// Bind a station field to a published end, preserving the end's original action and sign.
    pub fn retain_member_basis(
        &mut self,
        ordinal: usize,
        length_m: f64,
        spans: Box<[MemberSpan]>,
    ) -> Result<(), String> {
        let (row, kind, _) = self.checked_row(ordinal)?;
        let convention = kind
            .station_sign
            .ok_or("No station sign for this result kind")?;
        if trimmed(&row.entity_ref).is_empty()
            || !row.basis_ref.as_ref().is_some_and(|basis| {
                ["load_case", "combination"].contains(&basis.ref_type.as_str())
                    && !trimmed(&basis.ref_id).is_empty()
            })
        {
            return Err("Expected a member value for a named case or combination".into());
        }
        let metadata = row
            .metadata
            .as_ref()
            .ok_or("Missing member field metadata")?;
        for field in [
            &metadata.component,
            &metadata.location,
            &metadata.basis,
            &metadata.sign_convention,
        ] {
            if !specified(field) {
                return Err("Incomplete member field metadata".into());
            }
        }
        // Why: The published frame distinguishes section stresses from local element actions.
        let axes = match metadata.coordinate_system.as_str() {
            "element_local" | "pipe_section" => "member",
            "global" => "model",
            other => other,
        };
        if axes != kind.axes {
            return Err("Member field axes disagree with the result declaration".into());
        }
        let section = field_section(kind.section, &metadata.basis)?;
        let first = spans.first().ok_or("Missing member spans")?;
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
        if start != length_m {
            return Err("The supplied spans must cover the whole member".into());
        }
        // Why: Equilibrium reverses the i-node action on a cut through the member. A section stress keeps its sign.
        let end_value = match metadata.location.as_str() {
            "i" | "end_i" if convention == StationSign::JSideAction => -first.controls[0],
            "i" | "end_i" => first.controls[0],
            "j" | "end_j" => spans.last().unwrap().controls[2],
            _ => return Err("Bind the field to a published member end".into()),
        };
        if row.value.map(f64::to_bits) != Some(end_value.to_bits()) {
            return Err("The field disagrees with its published member end".into());
        }
        if self.member_fields.contains_key(&ordinal) {
            return Err("A field is already held for this row".into());
        }
        self.member_fields
            .insert(ordinal, Stored { section, spans });
        Ok(())
    }

    /// The rows that have a member field, in publication order.
    pub fn member_ordinals(&self) -> impl Iterator<Item = usize> + '_ {
        self.member_fields.keys().copied()
    }

    pub fn member_basis(&self, ordinal: usize) -> Result<MemberBasis<'_>, String> {
        let (_, kind, _) = self.checked_row(ordinal)?;
        let field = self
            .member_fields
            .get(&ordinal)
            .ok_or("No field held for this row")?;
        Ok(MemberBasis {
            table: self,
            ordinal,
            kind,
            section: field.section,
            spans: &field.spans,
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

    /// The actual section selected for this field, including a row-specific stress basis.
    pub fn section(&self) -> Section {
        self.section
    }

    pub fn spans(&self) -> &[MemberSpan] {
        self.spans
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
        // Why: Subtracting a rounded fraction from one loses the load close to the far end.
        let length = span.end_m - start;
        let u = (metres - start) / length;
        let v = (span.end_m - metres) / length;
        let blend = |left: f64, right: f64| {
            // Why: Each convex blend lies between its controls even when rounded products underflow or overflow.
            (v * left + u * right).clamp(left.min(right), left.max(right))
        };
        Some(blend(blend(a, b), blend(b, c)))
    }
}
