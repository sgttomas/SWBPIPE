//! Test-only alterations shared by the gate table and the original-input probe.
use super::{ResultItem, ResultMetadata, Source};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Fault {
    Absent,
    Value(f64),
    Twice,
}
pub(super) const FAULTS: [Fault; 5] = [
    Fault::Absent,
    Fault::Value(f64::NAN),
    Fault::Value(f64::INFINITY),
    Fault::Value(f64::NEG_INFINITY),
    Fault::Twice,
];

fn reads(source: &Source, row: &ResultItem) -> bool {
    let Source::Rows {
        kinds,
        entity,
        component,
    } = source
    else {
        return false;
    };
    kinds.contains(&row.kind.as_str())
        && &row.entity_ref == entity
        && component.is_none_or(|c| row.metadata.as_ref().is_some_and(|m| m.component == c))
}

/// Applies `fault` to what `source` reads; `false` where it cannot apply (a
/// reaction vector entry cannot repeat). A value fault on a fact with no row
/// (an optional input) publishes one.
pub(super) fn apply(
    source: &Source,
    fault: Fault,
    rows: &mut Vec<ResultItem>,
    reactions: &mut Vec<f64>,
) -> bool {
    match source {
        Source::Reaction(global) => match fault {
            Fault::Absent => {
                reactions.truncate(*global);
                true
            }
            Fault::Value(v) => {
                reactions[*global] = v;
                true
            }
            Fault::Twice => false,
        },
        Source::Rows {
            kinds,
            entity,
            component,
        } => {
            match fault {
                Fault::Absent => rows.retain(|r| !reads(source, r)),
                Fault::Value(v) => {
                    if rows.iter().any(|r| reads(source, r)) {
                        rows.iter_mut()
                            .filter(|r| reads(source, r))
                            .for_each(|r| r.value = v);
                    } else {
                        rows.push(ResultItem {
                            component_body: None,
                            id: format!("table:{}:{entity}", kinds[0]),
                            kind: kinds[0].to_string(),
                            value: v,
                            unit: String::new(),
                            entity_ref: entity.clone(),
                            basis_ref: None,
                            source_result_refs: Vec::new(),
                            metadata: component.map(|c| ResultMetadata {
                                component: c.to_string(),
                                coordinate_system: "global".into(),
                                location: "node".into(),
                                basis: "table".into(),
                                sign_convention: "support on pipe".into(),
                            }),
                        });
                    }
                }
                Fault::Twice => match rows.iter().find(|r| reads(source, r)).cloned() {
                    Some(row) => rows.push(row),
                    None => return false,
                },
            }
            true
        }
    }
}

pub(super) fn disagree(source: &Source, rows: &mut [ResultItem]) {
    for row in rows.iter_mut().filter(|r| reads(source, r)) {
        row.value += row.value.abs() + 1.0;
    }
}
