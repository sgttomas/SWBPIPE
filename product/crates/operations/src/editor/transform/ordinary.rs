//! Check the directions a rigid move actually leaves on the stored member.
use super::motion::{measured, named, Motion, Point};
use super::weight::{global, located, reference, unit, STORED_TURN};
use super::{creation, explicit_weight, Ids, Names};
use crate::geometry_operations::{cross, dot, scale, sub};
use crate::pipe_reconnect::kernel_axes;
use open_pipe_stress_canonical_json::model::{Draft, Model, Record};
use open_pipe_stress_product_physics::arc_geometry;
use open_pipe_stress_units::Dimension;
use std::collections::BTreeMap;

struct Member {
    chord: Point,
    y: Option<Point>,
}

impl Member {
    fn read<'a>(
        row: &'a Record,
        find: impl Fn(&str) -> Option<&'a Record>,
    ) -> Result<Self, String> {
        let span = located(&find, row);
        let end = |key| {
            let node = span
                .text(key)
                .and_then(&find)
                .ok_or_else(|| format!("{} needs {key}", span.id))?;
            creation::position(node)
        };
        Ok(Self {
            chord: sub(end("to_node")?, end("from_node")?),
            y: reference(row),
        })
    }

    fn direction(&self, v: Point) -> Option<Point> {
        // Why: Normalise before projection even for a subnormal load or a very large couple.
        let v = unit(v)?;
        if let Some(y) = self.y {
            return unit(global(kernel_axes(self.chord, y)?, v));
        }
        // Why: Without a reference the chord alone locates only an axial action.
        if v[1] != 0. || v[2] != 0. {
            return None;
        }
        Some(scale(unit(self.chord)?, v[0]))
    }

    fn bow(&self, row: &Record) -> Option<Point> {
        if row.kind != "bend" {
            return None;
        }
        let positive =
            |key, dim| creation::normalized(row, key, dim, creation::Range::Positive).ok();
        if row.entered("angle").is_some()
            && positive("angle", Dimension::Angle)? >= std::f64::consts::PI
        {
            return None;
        }
        let radius = positive("radius", Dimension::Length)?;
        Some(arc_geometry(self.chord, radius, self.y?).ok()?.bow_normal)
    }
}

fn misses(expected: Point, actual: Point) -> bool {
    let [x, y, z] = cross(expected, actual);
    x.hypot(y).hypot(z).atan2(dot(expected, actual)) > STORED_TURN
}

pub(super) fn check(
    before: &Model,
    data: &Draft,
    selected: &Ids,
    copies: &Names,
    motion: &Motion,
) -> Result<(), String> {
    // Why: Even a zero move can land on a slightly different stored point at a converted join.
    if motion.still() && motion.join.is_none() {
        return Ok(());
    }
    let rows: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let moved = |id: &str| rows[copies.get(id).map_or(id, String::as_str)];
    let pair = |member: &Record| {
        Ok::<_, String>((
            Member::read(member, |id| before.get(id))?,
            Member::read(moved(&member.id), |id| rows.get(id).copied())?,
        ))
    };
    use Dimension::{Force, ForcePerLength, Length, Moment};
    for row in before
        .records()
        .records
        .iter()
        .filter(|r| selected.contains(&r.id))
    {
        if row.kind == "bend" {
            let (old, new) = pair(row)?;
            if let Some(bow) = old.bow(row) {
                let expected = motion.direction(bow, false, false);
                if new
                    .bow(moved(&row.id))
                    .is_none_or(|actual| misses(expected, actual))
                {
                    return Err(format!(
                        "Rounding would change the bow of bend {}. Choose a local y farther from \
                         the chord or place the run nearer the origin",
                        row.id
                    ));
                }
            }
        }
        if row.text("axes") != Some("local") || explicit_weight(row) {
            continue;
        }
        let groups: &[(&str, Dimension)] = match row.kind.as_str() {
            "point_load" | "occasional_load" => &[
                ("force", Force),
                ("moment", Moment),
                ("eccentricity", Length),
            ],
            "distributed_load" => &[("", ForcePerLength)],
            _ => continue,
        };
        let Some(member) = row.text("element").and_then(|id| before.get(id)) else {
            continue;
        };
        // Why: A single-ended part has no chord to compare. A joint may use its replaced pipe's chord.
        let span = located(|id| before.get(id), member);
        if !matches!(span.kind.as_str(), "pipe" | "bend")
            && (span.text("from_node").is_none() || span.text("to_node").is_none())
        {
            continue;
        }
        for &(name, dim) in groups {
            let Some(v) = measured(row, name, dim)? else {
                continue;
            };
            if v.vector == [0.; 3] {
                continue;
            }
            let (old, new) = pair(member)?;
            // Why: A draft with no transverse axes yet has no transverse direction to compare.
            if old.y.is_none() && (v.vector[1] != 0. || v.vector[2] != 0.) {
                continue;
            }
            let expected = old
                .direction(v.vector)
                .map(|v| motion.direction(v, false, name == "moment"));
            let actual = measured(moved(&row.id), name, dim)?.and_then(|v| new.direction(v.vector));
            if expected.zip(actual).is_none_or(|(a, b)| misses(a, b)) {
                let what = if name.is_empty() {
                    "distributed force"
                } else {
                    name
                };
                let advice = if v.vector[1] == 0. && v.vector[2] == 0. {
                    "Place the run nearer the origin"
                } else {
                    "Choose a local y farther from the chord or place the run nearer the origin"
                };
                return Err(format!(
                    "Cannot keep the requested {what} direction for {} after rounding. {advice}",
                    named(row)
                ));
            }
        }
    }
    Ok(())
}
