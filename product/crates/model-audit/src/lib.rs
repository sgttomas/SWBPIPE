//! Nonblocking findings on the open model.
mod size;

use size::{Ends, Nominal};
use swbpipe_model_records::model::{Model, Origin, Quantity, Record, same_after_conversion};
use swbpipe_units::{Dimension, UnitId, canonical_unit, convert, unit_by_symbol};

/// Component IDs refer to records in the model that was examined.
#[derive(Debug, PartialEq, Eq)]
pub enum Warning<'a> {
    RepeatedComponentWeight { components: Vec<&'a str> },
}

#[derive(Clone, Copy, PartialEq)]
struct Amount {
    value: f64,
    unit: UnitId,
    canonical: UnitId,
    si: f64,
}

impl Amount {
    fn read(q: &Quantity, kind: Dimension) -> Option<Self> {
        let unit = unit_by_symbol(&q.unit, kind).ok()?;
        let canonical = canonical_unit(kind)?;
        let si = convert(q.value, unit, canonical).ok()?;
        Some(Self {
            value: q.value,
            unit,
            canonical,
            si,
        })
    }

    fn same(self, other: Self) -> bool {
        if self.unit == other.unit {
            return self.value == other.value;
        }
        if self.canonical != other.canonical {
            return false;
        }
        if self.si.is_normal() && other.si.is_normal() {
            return same_after_conversion(self.si, other.si);
        }
        // Why: A conversion at the edge of the number range can lose a nonzero input.
        let scale = self.value.abs().max(other.value.abs());
        if scale == 0. {
            return true;
        }
        let scaled = |q: Self| convert(q.value / scale, q.unit, q.canonical);
        matches!((scaled(self), scaled(other)), (Ok(a), Ok(b)) if same_after_conversion(a, b))
    }
}

#[derive(PartialEq)]
struct Section<'a> {
    nominal: Option<Nominal<'a>>,
    diameter: Option<Amount>,
}

impl<'a> Section<'a> {
    fn read(row: Option<&'a Record>, outer: Option<&Quantity>) -> Self {
        Self {
            nominal: row.and_then(Nominal::read),
            diameter: outer
                .or_else(|| row?.quantity("outside_diameter"))
                .and_then(|d| Amount::read(d, Dimension::Length)),
        }
    }

    fn differs(&self, other: &Self) -> bool {
        self.diameter
            .zip(other.diameter)
            .is_some_and(|(a, b)| !a.same(b))
            || self
                .nominal
                .as_ref()
                .zip(other.nominal.as_ref())
                .is_some_and(|(a, b)| a.differs(b))
    }
}

#[derive(PartialEq)]
struct Properties<'a> {
    kind: Option<&'a str>,
    ends: Ends<'a>,
    section: Section<'a>,
    outlet: Section<'a>,
    branch: Section<'a>,
}

impl Properties<'_> {
    fn differs(&self, other: &Self) -> bool {
        if self.kind.zip(other.kind).is_some_and(|(a, b)| a != b)
            || self.ends.differs(&other.ends)
            || self.branch.differs(&other.branch)
        {
            return true;
        }
        let changed = self.section.differs(&other.section) || self.outlet.differs(&other.outlet);
        if self.kind == Some("reducer") || other.kind == Some("reducer") {
            // Why: An unclassified component can still match the reducer in either direction.
            changed && (self.section.differs(&other.outlet) || self.outlet.differs(&other.section))
        } else {
            changed
        }
    }
}

struct Component<'a> {
    id: &'a str,
    weight: Amount,
    properties: Properties<'a>,
}

fn imported(row: &Record) -> Option<Amount> {
    let entry = row.fields.get("component_weight")?.entered.as_ref()?;
    if !matches!(entry.source.origin, Origin::Imported { .. }) {
        return None;
    }
    let q = row.quantity("component_weight")?;
    Amount::read(q, Dimension::Force).or_else(|| Amount::read(q, Dimension::Mass))
}

/// Identify equal imported component weights with a known difference in the current model.
/// Each named record has a direct comparison with a different member of its group.
pub fn repeated_component_weights(model: &Model) -> Vec<Warning<'_>> {
    let mut ends = Ends::read(model);
    let mut items = Vec::new();
    for row in &model.records().records {
        let Some(weight) = imported(row) else {
            continue;
        };
        let section = |field| row.text(field).and_then(|id| model.get(id));
        let properties = Properties {
            kind: (row.kind != "unclassified").then_some(row.kind.as_str()),
            ends: ends.remove(row.id.as_str()).unwrap_or_default(),
            section: Section::read(section("section"), None),
            outlet: Section::read(
                section("outlet_section"),
                row.quantity("outlet_outside_diameter"),
            ),
            branch: Section::read(section("branch_section"), None),
        };
        items.push(Component {
            id: &row.id,
            weight,
            properties,
        });
    }
    items.sort_unstable_by(|a, b| {
        (a.weight.canonical == UnitId::Kilogram)
            .cmp(&(b.weight.canonical == UnitId::Kilogram))
            .then(a.weight.si.total_cmp(&b.weight.si))
            .then(a.id.cmp(b.id))
    });
    // Why: At the limits of conversion the sorted numbers can separate a matching pair.
    let can_partition = items
        .iter()
        .all(|item| item.weight.value == 0. || item.weight.si.is_normal());
    let mut warnings = Vec::new();
    for near in items.chunk_by(|a, b| {
        a.weight.canonical == b.weight.canonical
            && (!can_partition || same_after_conversion(a.weight.si, b.weight.si))
    }) {
        if near.len() < 2 || near.iter().all(|x| x.properties == near[0].properties) {
            continue;
        }
        let mut remaining = near.iter().collect::<Vec<_>>();
        while let Some(first) = remaining.pop() {
            let mut group = vec![first];
            let mut next = 0;
            while next < group.len() && !remaining.is_empty() {
                let a = group[next];
                next += 1;
                // Why: Equalities after unit conversion need not be transitive.
                remaining.retain(|b| {
                    if a.weight.same(b.weight) && a.properties.differs(&b.properties) {
                        group.push(*b);
                        false
                    } else {
                        true
                    }
                });
            }
            if group.len() > 1 {
                let mut components: Vec<_> = group.iter().map(|c| c.id).collect();
                components.sort_unstable();
                warnings.push(Warning::RepeatedComponentWeight { components });
            }
        }
    }
    warnings
}
