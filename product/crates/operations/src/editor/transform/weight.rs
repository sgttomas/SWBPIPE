//! Keep entered weights fixed in model axes while the frame that locates them turns.
use super::motion::{map_vector, measured, Motion, Point, AXIS_ROUNDOFF};
use super::{Ids, Values};
use crate::editor::{creation, write_fields};
use crate::geometry_operations::{add, dot, scale, sub};
use crate::load_state_authoring::explicit_weight;
use open_pipe_stress_canonical_json::model::{Author, Draft, Model, Record};
use open_pipe_stress_frame_kernel::FrameOrientation;
use open_pipe_stress_units::Dimension;
use std::collections::BTreeMap;

type Frame = [Point; 3];

fn unit(v: Point) -> Option<Point> {
    let largest = v.iter().fold(0_f64, |m, x| m.max(x.abs()));
    if largest == 0. {
        return None;
    }
    let v = v.map(|x| x / largest);
    Some(scale(v, 1. / v[0].hypot(v[1]).hypot(v[2])))
}

fn sense(moved: Point, original: Point, slack: f64) -> Option<f64> {
    [1., -1.]
        .into_iter()
        .find(|sign| (0..3).all(|i| (moved[i] - sign * original[i]).abs() <= slack))
}

fn frame(chord: Point, reference: Point) -> Option<Frame> {
    FrameOrientation::from_x_axis_and_y_reference(chord, reference)
        .ok()
        .map(|f| f.local_axes)
}

fn around(axis: Point) -> Frame {
    let smallest = (0..3)
        .min_by(|i, j| axis[*i].abs().total_cmp(&axis[*j].abs()))
        .unwrap();
    frame(axis, std::array::from_fn(|i| f64::from(i == smallest))).unwrap()
}

struct Turn {
    before: Frame,
    after: Frame,
    reflected: bool,
}

impl Turn {
    fn global(&self, v: Point) -> Point {
        std::array::from_fn(|i| (0..3).map(|j| self.before[j][i] * v[j]).sum())
    }

    /// Carry an offset fixed to the member. A right-handed frame hides the reflection in its third axis.
    fn arm(&self, v: Point) -> Point {
        let mut local = self.before.map(|axis| dot(axis, v));
        if self.reflected {
            local[2] = -local[2];
        }
        std::array::from_fn(|i| (0..3).map(|j| self.after[j][i] * local[j]).sum())
    }

    fn force(&self, v: Point) -> Point {
        let global = self.global(v);
        std::array::from_fn(|i| {
            if self.after[i] == self.before[i] {
                v[i]
            } else {
                dot(self.after[i], global)
            }
        })
    }
}

enum Path<'a> {
    Run(&'a Motion<'a>),
    Chord(Point),
}

#[derive(Clone, Copy)]
enum Gravity {
    Entered(Point),
    Shared(Point, f64),
    Unknown,
}

/// The axes of one action and their path through the edit.
struct Setting<'a> {
    member: &'a str,
    chord: Point,
    reference: Option<Point>,
    path: Path<'a>,
    slack: f64,
}

impl Setting<'_> {
    fn turn(&self, reference: Point) -> Option<Turn> {
        let before = frame(self.chord, reference)?;
        let (after, reflected) = match self.path {
            Path::Run(motion) => (
                std::array::from_fn(|i| motion.direction(before[i], false, i == 2)),
                motion.reflected(),
            ),
            Path::Chord(next) => (frame(next, reference)?, false),
        };
        Some(Turn {
            before,
            after,
            reflected,
        })
    }

    fn chord_sense(&self) -> Option<f64> {
        let next = match self.path {
            Path::Run(motion) => motion.direction(self.chord, false, false),
            Path::Chord(next) => next,
        };
        sense(next, self.chord, self.slack)
    }

    /// Express a force fixed in model axes in the new frame, if every possible frame agrees.
    fn force(&self, v: Point) -> Option<Point> {
        if let Some(reference) = self.reference {
            return Some(self.turn(reference)?.force(v));
        }
        // Why: Without local y the frame can have any roll. The answer is the same for every roll
        // only if the chord keeps its line and the axes across it make a proper turn.
        let sign = self.chord_sense()?;
        let agreed = match self.path {
            Path::Run(motion) => motion.reflected() == (sign < 0.),
            Path::Chord(_) => true,
        };
        if !agreed && (v[1] != 0. || v[2] != 0.) {
            return None;
        }
        if sign < 0. {
            return Some([-v[0], v[1], -v[2]]);
        }
        let [_, y, z] = self.turn(around(self.chord)[1])?.force(v);
        Some(if agreed { [v[0], y, z] } else { v })
    }

    /// Three rolls stand for all of them because each condition is linear in the gravity axis.
    /// A known axis across the couple leaves at most two rolls.
    fn rolls(&self, couple: Point, gravity: Gravity) -> Vec<Point> {
        if let Some(reference) = self.reference {
            return vec![reference];
        }
        let [_, y, z] = around(self.chord);
        if let Gravity::Shared(axis, _) = gravity {
            let (gy, gz) = (dot(axis, y), dot(axis, z));
            let a = couple[1] * gy + couple[2] * gz;
            let b = couple[1] * gz - couple[2] * gy;
            let size = a.hypot(b);
            let cosine = -couple[0] * dot(axis, self.chord) / size;
            if size > self.slack && cosine.abs() <= 1. + self.slack {
                let offset = cosine.clamp(-1., 1.).acos();
                return [offset, -offset]
                    .map(|part| {
                        let (s, c) = (b.atan2(a) + part).sin_cos();
                        add(scale(y, c), scale(z, s))
                    })
                    .to_vec();
            }
        }
        vec![y, add(y, z), z]
    }

    /// For M = r x F the arm r is known only across gravity. The moved moment is unique when the
    /// turn maps every possible gravity axis onto itself with one sign. That sign multiplies the
    /// couple turned as an axial vector.
    fn couple_sign(&self, couple: Point, gravity: Gravity) -> Option<f64> {
        if let (None, Path::Chord(_)) = (self.reference, &self.path) {
            self.chord_sense()?;
        }
        let slack = match gravity {
            Gravity::Shared(_, extra) => self.slack + extra,
            _ => self.slack,
        };
        let mut found = None;
        for reference in self.rolls(couple, gravity) {
            let turn = self.turn(reference)?;
            let moment = turn.global(couple);
            let axes = match gravity {
                Gravity::Entered(force) => vec![turn.global(force)],
                Gravity::Shared(axis, _) if dot(axis, moment).abs() <= slack => vec![axis],
                _ => around(moment)[1..].to_vec(),
            };
            for axis in axes {
                let sign = sense(turn.arm(axis), axis, slack)?;
                if found.replace(sign).is_some_and(|other| other != sign) {
                    return None;
                }
            }
        }
        found
    }

    fn move_force(&self, row: &Record, changes: &mut Values) -> Result<(), String> {
        let (name, dimension) = force_group(row);
        map_vector(row, changes, name, dimension, |v| {
            if v == [0.; 3] {
                return Ok(v);
            }
            self.force(v).ok_or_else(|| {
                let need = if self.reference.is_some() {
                    "a valid"
                } else {
                    "the"
                };
                format!(
                    "Weight {} needs {need} local y reference on {} to keep its force fixed in \
                     model axes. Correct local y or enter the force in model axes",
                    row.id, self.member
                )
            })
        })
    }

    fn sign(&self, model: &Model, row: &Record, couple: Point) -> Result<f64, String> {
        let couple = unit(couple).unwrap();
        let entered = measured(row, "force", Dimension::Force)?.and_then(|m| unit(m.vector));
        let (gravity, doubt) = match entered {
            Some(force) if dot(force, couple).abs() <= self.slack => {
                (Gravity::Entered(force), None)
            }
            Some(_) => (
                Gravity::Unknown,
                Some("it is not perpendicular to the force entered with it".into()),
            ),
            None => match shared_axis(model, row) {
                Ok((axis, slack)) => (Gravity::Shared(axis, slack), None),
                Err(reason) => (Gravity::Unknown, Some(reason)),
            },
        };
        self.couple_sign(couple, gravity).ok_or_else(|| {
            let across = |axis, extra| {
                self.reference
                    .and_then(|y| self.turn(y))
                    .is_none_or(|t| dot(t.global(couple), axis).abs() <= self.slack + extra)
            };
            let reason = match (doubt, gravity) {
                (Some(reason), _) => reason,
                (None, Gravity::Shared(axis, extra)) if !across(axis, extra) => {
                    "it is not perpendicular to the weight forces in its load case".into()
                }
                _ if self.reference.is_none() => {
                    format!("{} needs the local y reference", self.member)
                }
                _ => "the transform tilts its unknown moment arm relative to gravity".into(),
            };
            let place = if self.member.is_empty() {
                String::new()
            } else {
                format!(" on {}", self.member)
            };
            format!(
                "Cannot transform weight couple {}{place} because {reason}. Enter the force at a \
                 known offset instead of the couple",
                row.id
            )
        })
    }
}

fn force_group(row: &Record) -> (&'static str, Dimension) {
    if row.kind == "point_load" {
        ("force", Dimension::Force)
    } else {
        ("", Dimension::ForcePerLength)
    }
}

fn local(row: &Record) -> Result<bool, String> {
    match row.text("axes") {
        Some("model") => Ok(false),
        Some("local") => Ok(true),
        _ => Err(format!("Weight {} needs model or local axes", row.id)),
    }
}

fn chord<'r>(
    find: impl Fn(&str) -> Option<&'r Record>,
    member: &Record,
) -> Result<(Point, f64), String> {
    let end = |key| {
        let node = member
            .text(key)
            .and_then(&find)
            .ok_or_else(|| format!("{} needs {key}", member.id))?;
        creation::position(node)
    };
    let (from, to) = (end("from_node")?, end("to_node")?);
    let span = sub(to, from);
    let axis = unit(span).ok_or_else(|| format!("{} has no length", member.id))?;
    // Why: Coordinates far from the origin leave a short chord with fewer exact digits.
    let largest = from.iter().chain(&to).fold(0_f64, |m, x| m.max(x.abs()));
    let length = span[0].hypot(span[1]).hypot(span[2]);
    Ok((axis, AXIS_ROUNDOFF * (largest / length).max(1.)))
}

fn reference(member: &Record) -> Option<Point> {
    let [Some(x), Some(y), Some(z)] =
        ["local_y_x", "local_y_y", "local_y_z"].map(|key| member.quantity(key))
    else {
        return None;
    };
    Some([x.value, y.value, z.value])
}

fn member<'m>(model: &'m Model, row: &Record) -> Result<&'m Record, String> {
    row.text("element")
        .and_then(|id| model.get(id))
        .ok_or_else(|| format!("Local weight {} needs a member", row.id))
}

fn force_axis(model: &Model, row: &Record, force: Point) -> Result<(Point, f64), String> {
    if !local(row)? {
        return Ok((force, AXIS_ROUNDOFF));
    }
    let member = member(model, row)?;
    let (chord, slack) = chord(|id| model.get(id), member)?;
    if force[1] == 0. && force[2] == 0. {
        return Ok((chord, slack));
    }
    let axes = reference(member)
        .and_then(|y| frame(chord, y))
        .ok_or_else(|| {
            format!(
                "weight {} in its load case needs a local y reference on {}",
                row.id, member.id
            )
        })?;
    let axis = std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * force[j]).sum());
    Ok((axis, slack))
}

/// The gravity axis when a separate couple was entered. The project up can change afterwards.
fn shared_axis(model: &Model, row: &Record) -> Result<(Point, f64), String> {
    let mut common: Option<(&str, Point, f64)> = None;
    let cases = model.records().records.iter().filter(|r| r.kind == "case");
    for loads in cases.filter_map(|case| case.list("loads")) {
        if !loads.contains(&row.id) {
            continue;
        }
        for weight in loads.iter().filter_map(|id| model.get(id)) {
            if !explicit_weight(weight) {
                continue;
            }
            let (name, dimension) = force_group(weight);
            let Some(force) = measured(weight, name, dimension)?.and_then(|m| unit(m.vector))
            else {
                continue;
            };
            let (axis, slack) = force_axis(model, weight, force)?;
            match common {
                None => common = Some((&weight.id, axis, slack)),
                Some((id, first, extra)) => {
                    if sense(axis, first, slack + extra).is_none() {
                        return Err(format!(
                            "weights {id} and {} in its load case act along different axes",
                            weight.id
                        ));
                    }
                }
            }
        }
    }
    common
        .map(|(_, axis, slack)| (axis, slack))
        .ok_or_else(|| "no weight force in its load case shows the gravity axis".into())
}

/// Move an attached weight with the selected run.
pub(super) fn attached(motion: &Motion, model: &Model, row: &Record) -> Result<Values, String> {
    let mut changes = Values::new();
    if motion.still() {
        return Ok(changes);
    }
    let local = local(row)?;
    let setting = || -> Result<_, String> {
        let (member, chord, reference, slack) = if local {
            let member = member(model, row)?;
            let (chord, slack) = chord(|id| model.get(id), member)
                .map_err(|reason| format!("Weight {} on {reason}", row.id))?;
            (member.id.as_str(), chord, reference(member), slack)
        } else {
            ("", [1., 0., 0.], Some([0., 1., 0.]), AXIS_ROUNDOFF)
        };
        Ok(Setting {
            member,
            chord,
            reference,
            path: Path::Run(motion),
            slack,
        })
    };
    if row.kind == "point_load" {
        map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
            if couple == [0.; 3] {
                return Ok(couple);
            }
            let sign = setting()?.sign(model, row, couple)?;
            Ok(scale(motion.direction(couple, local, true), sign))
        })?;
        map_vector(row, &mut changes, "eccentricity", Dimension::Length, |v| {
            Ok(motion.direction(v, local, false))
        })?;
    }
    if local && loaded(row, false)? {
        setting()?.move_force(row, &mut changes)?;
    }
    Ok(changes)
}

fn loaded(row: &Record, couples: bool) -> Result<bool, String> {
    let (name, dimension) = force_group(row);
    let acts = |name, dimension| -> Result<bool, String> {
        Ok(measured(row, name, dimension)?.is_some_and(|m| m.vector != [0.; 3]))
    };
    Ok(acts(name, dimension)?
        || (couples && row.kind == "point_load" && acts("moment", Dimension::Moment)?))
}

/// Correct local weights on members outside the run whose shared node has moved.
pub(super) fn neighbours(
    model: &Model,
    data: &mut Draft,
    selected: &Ids,
    author: Author,
) -> Result<(), String> {
    let updated: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let find = |id: &str| updated.get(id).copied();
    let mut corrections = Vec::new();
    for (index, row) in data.records.iter().enumerate() {
        if selected.contains(&row.id)
            || !explicit_weight(row)
            || row.text("axes") != Some("local")
            || !loaded(row, true)?
        {
            continue;
        }
        let member = member(model, row)?;
        let span = member
            .text("replaces_span")
            .and_then(|id| model.get(id))
            .unwrap_or(member);
        let moved = [member, span].into_iter().any(|r| {
            ["from_node", "to_node"]
                .iter()
                .filter_map(|key| r.text(key))
                .any(|id| model.get(id) != find(id))
        });
        if !moved {
            continue;
        }
        let refuse = |reason| format!("Weight {} on {reason}", row.id);
        let (before, slack) = chord(|id| model.get(id), member).map_err(refuse)?;
        let (after, rounding) = chord(find, member).map_err(refuse)?;
        let setting = Setting {
            member: &member.id,
            chord: before,
            reference: reference(member),
            path: Path::Chord(after),
            slack: slack.max(rounding),
        };
        if setting.chord_sense() == Some(1.) {
            continue;
        }
        let mut changes = Values::new();
        if row.kind == "point_load" {
            map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
                if couple == [0.; 3] {
                    return Ok(couple);
                }
                Ok(scale(couple, setting.sign(model, row, couple)?))
            })?;
        }
        setting.move_force(row, &mut changes)?;
        corrections.push((index, changes));
    }
    for (index, changes) in corrections {
        write_fields(&mut data.records[index], &changes, author);
    }
    Ok(())
}
