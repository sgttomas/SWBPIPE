//! A split is the one edit where a new pipe still represents the same
//! imported part. Its attributes come only from the last validated state.
use super::{Draft, Model, Record};
use crate::document_validator::{DocumentDiagnostic, SEVERITY_BLOCKING};
use open_pipe_stress_units::{convert, unit_by_symbol, Dimension, UnitId};
use std::collections::BTreeSet;

impl Draft {
    /// Record and original-attribute identities share one namespace.
    pub fn identities(&self) -> BTreeSet<String> {
        std::iter::once(&self.project)
            .chain(&self.records)
            .flat_map(|row| {
                std::iter::once(row.id.clone()).chain(row.kept.iter().map(|a| a.id.clone()))
            })
            .collect()
    }
}

fn coordinate(row: &Record, key: &str) -> Option<f64> {
    let entered = row.quantity(key)?;
    let unit = unit_by_symbol(&entered.unit, Dimension::Length).unwrap();
    let value = convert(entered.value, unit, UnitId::Meter).unwrap();
    if value == 0. && entered.value != 0. {
        return None;
    }
    value.is_finite().then_some(value)
}

/// Compare finite magnitudes brought to a common scale from different units.
/// Use the original numbers directly when the units already agree.
pub fn same_after_conversion(x: f64, y: f64) -> bool {
    x.is_finite() && y.is_finite() && (x - y).abs() <= 4. * f64::EPSILON * x.abs().max(y.abs())
}

fn divides_span(a: &Record, join: &Record, b: &Record) -> Option<()> {
    let mut components = Vec::new();
    let mut at_start = true;
    let mut at_finish = true;
    for key in ["x", "y", "z"] {
        let start = coordinate(a, key)?;
        let finish = coordinate(b, key)?;
        let point = coordinate(join, key)?;
        let placed = join.quantity(key).unwrap();
        let coincides = |node: &Record, magnitude| {
            let outer = node.quantity(key).unwrap();
            if placed.unit == outer.unit {
                placed.value == outer.value
            } else {
                same_after_conversion(point, magnitude)
            }
        };
        at_start &= coincides(a, start);
        at_finish &= coincides(b, finish);
        components.push((finish - start, point - start, start.abs().max(finish.abs())));
    }
    if at_start || at_finish {
        return None;
    }
    // Why: The largest displacement is least sensitive to rounding when recovering the cut fraction.
    let (span, offset, reach) = components
        .iter()
        .max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
        .unwrap();
    let fraction = offset / span;
    if !(fraction > 0. && fraction < 1.) {
        return None;
    }
    // Why: Rounding the coordinate used for the fraction also affects every nonzero rise.
    let reference_error = 64. * f64::EPSILON * reach;
    components
        .iter()
        .all(|(length, distance, scale)| {
            let propagated = (length / span).abs() * reference_error;
            (length * fraction - distance).abs() <= 64. * f64::EPSILON * scale + propagated
        })
        .then_some(())
}

impl Model {
    /// The editor checks the requested cut and load positions. Here check
    /// the original span, the new join and both outer node associations.
    /// The supplied draft must pass the ordinary change rules on its own.
    pub fn changed_after_pipe_split(
        &self,
        data: Draft,
        first: &str,
        second: &str,
    ) -> Result<Self, Vec<DocumentDiagnostic>> {
        let next = self.changed(data)?;
        let original = self.split_source(&next, first, second).ok_or_else(|| {
            vec![DocumentDiagnostic {
                code: "MODEL-SPLIT",
                severity: SEVERITY_BLOCKING,
                path: format!("pipe[{first}]"),
                message: format!("Expected {first} and new pipe {second} to split the original chord at a new interior node"),
                affected_refs: vec![first.into(), second.into()],
            }]
        })?;
        let mut ids = next.data.identities();
        let mut data = next.data;
        let tail = &mut data.records[next.index[second]];
        for mut item in original.kept.iter().cloned() {
            item.id = format!("{second}:{}", item.id);
            while ids.contains(&item.id) {
                item.id.push(':');
            }
            ids.insert(item.id.clone());
            tail.kept.push(item);
        }
        Self::from_records(data)
    }

    fn split_source(&self, next: &Model, first: &str, second: &str) -> Option<&Record> {
        let old = self.get(first)?;
        let head = next.get(first)?;
        let tail = next.get(second)?;
        let start = old.text("from_node")?;
        let end = old.text("to_node")?;
        let join = head.text("to_node")?;
        let ids = self.data.identities();
        if [old, head, tail].iter().any(|part| part.kind != "pipe")
            || ids.contains(second)
            || ids.contains(join)
            || start == end
            || head.text("from_node") != Some(start)
            || tail.text("from_node") != Some(join)
            || tail.text("to_node") != Some(end)
            || self.get(start) != next.get(start)
            || self.get(end) != next.get(end)
        {
            return None;
        }
        divides_span(
            self.get(start).unwrap(),
            next.get(join).unwrap(),
            self.get(end).unwrap(),
        )?;
        Some(old)
    }
}
