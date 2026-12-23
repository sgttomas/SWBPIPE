//! Keep entered weights fixed in model axes while the frame that locates them turns.
//! A couple M = r x F gives its arm r only across the gravity axis g. When a turn Q moves r,
//! the new moment is unique only if Q g = s g, and it is then s times M turned as an axial
//! vector. With g unknown, one sign s must hold for every axis perpendicular to M.
//! Without local y the member frame can have any roll about its chord. A force across the chord
//! has one answer if the chord keeps its line and the two axes across it make a proper turn.
//! Such a turn commutes with every roll. The angle between a weight and a couple on that same
//! member is also free of the roll, so its local components can give the couple its axis.
//! The requested motion decides whether an answer is unique. Its displacement and the chord are
//! differences of coordinates, so the decision is the same wherever the model sits.
//! The answer is then written in the frame of the coordinates that the edit stores.
use super::motion::{map_vector, measured, Motion, Point, AXIS_ROUNDOFF};
use super::{Ids, Values};
use crate::editor::{creation, write_fields};
use crate::geometry_operations::{add, cross, dot, scale, sub};
use crate::load_state_authoring::explicit_weight;
use open_pipe_stress_canonical_json::model::{Author, Draft, Model, Quantity, Record};
use open_pipe_stress_frame_kernel::FrameOrientation;
use open_pipe_stress_units::Dimension;
use std::collections::BTreeMap;

type Frame = [Point; 3];
type Ends = [[Quantity; 3]; 2];

fn unit(v: Point) -> Option<Point> {
    let largest = v.iter().fold(0_f64, |m, x| m.max(x.abs()));
    if largest == 0. {
        return None;
    }
    let v = v.map(|x| x / largest);
    Some(scale(v, 1. / v[0].hypot(v[1]).hypot(v[2])))
}

fn near(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= AXIS_ROUNDOFF)
}

fn sense(moved: Point, original: Point) -> Option<f64> {
    [1., -1.]
        .into_iter()
        .find(|sign| near(moved, scale(original, *sign)))
}

fn frame(chord: Point, reference: Point) -> Option<Frame> {
    let [x, y, z] = FrameOrientation::from_x_axis_and_y_reference(chord, reference)
        .ok()?
        .local_axes;
    let overlap = dot(x, y);
    if overlap == 0. {
        return Some([x, y, z]);
    }
    // Why: The kernel accepts axes a little off square. That would look like a tilt of gravity.
    let y = unit(sub(y, scale(x, overlap)))?;
    Some([x, y, cross(x, y)])
}

fn around(axis: Point) -> Frame {
    let smallest = (0..3)
        .min_by(|i, j| axis[*i].abs().total_cmp(&axis[*j].abs()))
        .unwrap();
    frame(axis, std::array::from_fn(|i| f64::from(i == smallest))).unwrap()
}

fn global(axes: Frame, v: Point) -> Point {
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}

struct Turn {
    before: Frame,
    requested: Frame,
    stored: Frame,
}

impl Turn {
    fn force(&self, v: Point) -> Point {
        if (0..3).all(|i| near(self.stored[i], self.before[i])) {
            return v;
        }
        let fixed = global(self.before, v);
        std::array::from_fn(|i| {
            if self.stored[i] == self.before[i] {
                v[i]
            } else {
                dot(self.stored[i], fixed)
            }
        })
    }

    fn store(&self, v: Point) -> Point {
        if self.stored == self.requested {
            return v;
        }
        let fixed = global(self.requested, v);
        self.stored.map(|axis| dot(axis, fixed))
    }
}

#[derive(Clone, Copy)]
enum Gravity {
    Beside(Point),
    Shared(Point),
    Unknown,
}

struct Setting<'a> {
    member: &'a str,
    run: Option<&'a Motion<'a>>,
    chord: Point,
    requested: Point,
    stored: Point,
    reference: Option<Point>,
}

impl Setting<'_> {
    fn turn(&self, reference: Point) -> Option<Turn> {
        let before = frame(self.chord, reference)?;
        let (requested, moved) = match self.run {
            Some(motion) => (
                std::array::from_fn(|i| motion.direction(before[i], false, i == 2)),
                motion.direction(reference, false, false),
            ),
            None => (frame(self.requested, reference)?, reference),
        };
        let mut stored = requested;
        if self.reference.is_some() {
            let measured = frame(self.stored, moved)?;
            // Why: The solver reads the stored nodes, which can round a turned chord to another direction.
            if !(0..3).all(|i| near(measured[i], requested[i])) {
                stored = measured;
            }
        }
        Some(Turn {
            before,
            requested,
            stored,
        })
    }

    fn chord_sense(&self) -> Option<f64> {
        sense(self.requested, self.chord)
    }

    fn force(&self, v: Point) -> Option<Point> {
        if let Some(reference) = self.reference {
            return Some(self.turn(reference)?.force(v));
        }
        let sign = self.chord_sense()?;
        let commutes = self.run.is_none_or(|m| m.reflected() == (sign < 0.));
        if !commutes && (v[1] != 0. || v[2] != 0.) {
            return None;
        }
        if sign < 0. {
            return Some([-v[0], v[1], -v[2]]);
        }
        let [_, y, z] = self.turn(around(self.chord)[1])?.force(v);
        Some(if commutes { [v[0], y, z] } else { v })
    }

    fn store(&self, v: Point) -> Option<Point> {
        match self.reference {
            Some(reference) => Some(self.turn(reference)?.store(v)),
            None => Some(v),
        }
    }

    fn rolls(&self, couple: Point, gravity: Gravity) -> Vec<Point> {
        if let Some(reference) = self.reference {
            return vec![reference];
        }
        let [_, y, z] = around(self.chord);
        if let Gravity::Shared(axis) = gravity {
            let (gy, gz) = (dot(axis, y), dot(axis, z));
            let a = couple[1] * gy + couple[2] * gz;
            let b = couple[1] * gz - couple[2] * gy;
            let size = a.hypot(b);
            let cosine = -couple[0] * dot(axis, self.chord) / size;
            // Why: Only the rolls that put the couple across a known axis agree with the record.
            if size > AXIS_ROUNDOFF && cosine.abs() <= 1. + AXIS_ROUNDOFF {
                let offset = cosine.clamp(-1., 1.).acos();
                return [offset, -offset]
                    .map(|part| {
                        let (s, c) = (b.atan2(a) + part).sin_cos();
                        add(scale(y, c), scale(z, s))
                    })
                    .to_vec();
            }
        }
        // Why: Three rolls span all gravity axes, and one sign on their span covers every roll.
        vec![y, add(y, z), z]
    }

    fn couple_sign(&self, couple: Point, gravity: Gravity) -> Option<f64> {
        if self.reference.is_none() && self.run.is_none() {
            self.chord_sense()?;
        }
        let mut found = None;
        for reference in self.rolls(couple, gravity) {
            let turn = self.turn(reference)?;
            let moment = global(turn.before, couple);
            let axes = match gravity {
                Gravity::Beside(force) => vec![global(turn.before, force)],
                Gravity::Shared(axis) if dot(axis, moment).abs() <= AXIS_ROUNDOFF => vec![axis],
                _ => around(moment)[1..].to_vec(),
            };
            for axis in axes {
                let moved = match self.run {
                    Some(motion) => motion.direction(axis, false, false),
                    None => global(turn.requested, turn.before.map(|a| dot(a, axis))),
                };
                let sign = sense(moved, axis)?;
                if found.replace(sign).is_some_and(|other| other != sign) {
                    return None;
                }
            }
        }
        found
    }

    fn need(&self, row: &Record) -> String {
        let which = if self.reference.is_some() {
            "a valid"
        } else {
            "the"
        };
        format!(
            "Weight {} needs {which} local y reference on {} to keep its force fixed in model \
             axes. Correct local y or enter the force in model axes",
            row.id, self.member
        )
    }

    fn move_force(&self, row: &Record, changes: &mut Values) -> Result<(), String> {
        let (name, dimension) = force_group(row);
        map_vector(row, changes, name, dimension, |v| {
            if v == [0.; 3] {
                return Ok(v);
            }
            self.force(v).ok_or_else(|| self.need(row))
        })
    }

    fn sign(&self, model: &Model, row: &Record, couple: Point) -> Result<f64, String> {
        let couple = unit(couple).unwrap();
        let entered = measured(row, "force", Dimension::Force)?.and_then(|m| unit(m.vector));
        let evidence = match entered {
            Some(force) => Ok(Gravity::Beside(force)),
            None => shared_axis(model, row),
        };
        let across = |gravity| match gravity {
            Gravity::Beside(force) => dot(force, couple).abs() <= AXIS_ROUNDOFF,
            Gravity::Shared(axis) => self
                .reference
                .and_then(|y| frame(self.chord, y))
                .is_none_or(|axes| dot(global(axes, couple), axis).abs() <= AXIS_ROUNDOFF),
            Gravity::Unknown => true,
        };
        let (gravity, doubt) = match evidence {
            Ok(gravity) if across(gravity) => (gravity, None),
            Ok(_) if entered.is_some() => (
                Gravity::Unknown,
                Some("it is not perpendicular to the force entered with it".into()),
            ),
            Ok(_) => (
                Gravity::Unknown,
                Some("it is not perpendicular to the weight forces in its load case".into()),
            ),
            Err(reason) => (Gravity::Unknown, Some(reason)),
        };
        self.couple_sign(couple, gravity).ok_or_else(|| {
            let reason = doubt.unwrap_or_else(|| {
                if self.reference.is_none() {
                    format!("{} needs the local y reference", self.member)
                } else {
                    "the transform tilts its unknown moment arm relative to gravity".into()
                }
            });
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

fn coordinates(node: &Record) -> Result<[Quantity; 3], String> {
    creation::position(node)?;
    Ok(["x", "y", "z"].map(|key| node.quantity(key).unwrap().clone()))
}

fn ends<'r>(find: impl Fn(&str) -> Option<&'r Record>, member: &Record) -> Result<Ends, String> {
    let end = |key| {
        let node = member
            .text(key)
            .and_then(&find)
            .ok_or_else(|| format!("{} needs {key}", member.id))?;
        coordinates(node)
    };
    Ok([end("from_node")?, end("to_node")?])
}

fn span([from, to]: &Ends) -> Result<Point, String> {
    let mut chord = [0.; 3];
    for i in 0..3 {
        // Why: Subtracting before the change of unit keeps the exact difference far from the origin.
        chord[i] = creation::separation(&from[i], &to[i], "m")?;
    }
    Ok(chord)
}

fn reference(member: &Record) -> Option<Point> {
    let [Some(x), Some(y), Some(z)] =
        ["local_y_x", "local_y_y", "local_y_z"].map(|key| member.quantity(key))
    else {
        return None;
    };
    Some([x.value, y.value, z.value])
}

enum Evidence<'m> {
    Axis(Point),
    Rolling(&'m str, Point),
    Unusable(String),
}

fn evidence<'m>(model: &'m Model, row: &Record, force: Point) -> Evidence<'m> {
    let unusable = |reason: &str| Evidence::Unusable(format!("weight {} {reason}", row.id));
    match row.text("axes") {
        Some("model") => return Evidence::Axis(force),
        Some("local") => {}
        _ => return unusable("in its load case needs model or local axes"),
    }
    let Some(member) = row.text("element").and_then(|id| model.get(id)) else {
        return unusable("in its load case needs a member");
    };
    let chord = ends(|id| model.get(id), member).and_then(|e| span(&e));
    let Some(chord) = chord.ok().and_then(unit) else {
        return unusable("in its load case needs both ends of its member");
    };
    if force[1] == 0. && force[2] == 0. {
        return Evidence::Axis(chord);
    }
    match reference(member) {
        None => Evidence::Rolling(&member.id, chord),
        Some(y) => match frame(chord, y) {
            Some(axes) => Evidence::Axis(global(axes, force)),
            None => unusable("in its load case needs a valid local frame"),
        },
    }
}

fn shared_axis(model: &Model, row: &Record) -> Result<Gravity, String> {
    // Why: Project up can change after entry. The forces keep the axis that applied to the couple.
    let mut common: Option<(&str, Point)> = None;
    let mut rolling: BTreeMap<&str, (&str, Point, Point)> = BTreeMap::new();
    let mut unusable = None;
    let differ =
        |a: &str, b: &str| format!("weights {a} and {b} in its load case act along different axes");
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
            let entered = measured(weight, name, dimension).ok().flatten();
            let Some(force) = entered.and_then(|m| unit(m.vector)) else {
                continue;
            };
            let id = weight.id.as_str();
            let (first, agrees) = match evidence(model, weight, force) {
                Evidence::Axis(axis) => {
                    let (first, other) = *common.get_or_insert((id, axis));
                    (first, sense(axis, other).is_some())
                }
                Evidence::Rolling(member, chord) => {
                    let (first, _, other) = *rolling.entry(member).or_insert((id, chord, force));
                    (first, sense(force, other).is_some())
                }
                Evidence::Unusable(reason) => {
                    unusable.get_or_insert(reason);
                    continue;
                }
            };
            if !agrees {
                return Err(differ(first, id));
            }
        }
    }
    if let Some((first, axis)) = common {
        for (id, chord, force) in rolling.values() {
            let along = dot(axis, *chord);
            let side = sub(axis, scale(*chord, along));
            let across = side[0].hypot(side[1]).hypot(side[2]);
            // Why: No roll can bring these two forces onto one line.
            if (along.abs() - force[0].abs()).abs() > AXIS_ROUNDOFF
                || (across - force[1].hypot(force[2])).abs() > AXIS_ROUNDOFF
            {
                return Err(differ(first, id));
            }
        }
    }
    if row.text("axes") == Some("local") {
        if let Some((_, _, force)) = row.text("element").and_then(|id| rolling.get(id)) {
            return Ok(Gravity::Beside(*force));
        }
    }
    if let Some((_, axis)) = common {
        return Ok(Gravity::Shared(axis));
    }
    Err(match rolling.iter().next() {
        Some((member, (id, ..))) => {
            format!("weight {id} in its load case needs a local y reference on {member}")
        }
        None => unusable
            .unwrap_or_else(|| "no weight force in its load case shows the gravity axis".into()),
    })
}

fn acts(row: &Record, name: &str, dimension: Dimension) -> Result<bool, String> {
    Ok(measured(row, name, dimension)?.is_some_and(|m| m.vector != [0.; 3]))
}

fn loaded(row: &Record) -> Result<bool, String> {
    let (name, dimension) = force_group(row);
    Ok(acts(row, name, dimension)?
        || (row.kind == "point_load" && acts(row, "moment", Dimension::Moment)?))
}

fn carried<'a>(
    motion: &'a Motion<'a>,
    model: &'a Model,
    row: &Record,
) -> Result<Setting<'a>, String> {
    let member = row
        .text("element")
        .and_then(|id| model.get(id))
        .ok_or_else(|| format!("Local weight {} needs a member", row.id))?;
    let before = ends(|id| model.get(id), member)
        .map_err(|reason| format!("Weight {} on {reason}", row.id))?;
    let after = [motion.landed(&before[0])?, motion.landed(&before[1])?];
    let direction = |ends| {
        unit(span(ends)?).ok_or_else(|| format!("Weight {} needs a length on its member", row.id))
    };
    let chord = direction(&before)?;
    Ok(Setting {
        member: &member.id,
        run: Some(motion),
        chord,
        requested: motion.direction(chord, false, false),
        stored: direction(&after)?,
        reference: reference(member),
    })
}

pub(super) fn attached(motion: &Motion, model: &Model, row: &Record) -> Result<Values, String> {
    let mut changes = Values::new();
    let local = row.text("axes") == Some("local");
    if motion.still() || (motion.translated() && !local) {
        return Ok(changes);
    }
    let shifted = if motion.translated() {
        match carried(motion, model, row) {
            Ok(setting) if setting.stored != setting.chord => Some(setting),
            // Why: A shift needs nothing from a weight whose member keeps its frame or has none.
            _ => return Ok(changes),
        }
    } else {
        None
    };
    let offset = row.kind == "point_load" && acts(row, "eccentricity", Dimension::Length)?;
    if !offset && !loaded(row)? {
        return Ok(changes);
    }
    if !local && row.text("axes") != Some("model") {
        return Err(format!("Weight {} needs model or local axes", row.id));
    }
    let setting = if let Some(setting) = shifted {
        setting
    } else if local {
        carried(motion, model, row)?
    } else {
        Setting {
            member: "",
            run: Some(motion),
            chord: [1., 0., 0.],
            requested: motion.direction([1., 0., 0.], false, false),
            stored: motion.direction([1., 0., 0.], false, false),
            reference: Some([0., 1., 0.]),
        }
    };
    let store = |v| {
        if local {
            setting.store(v).ok_or_else(|| setting.need(row))
        } else {
            Ok(v)
        }
    };
    if row.kind == "point_load" {
        map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
            if couple == [0.; 3] {
                return Ok(couple);
            }
            let sign = if motion.translated() {
                1.
            } else {
                setting.sign(model, row, couple)?
            };
            store(scale(motion.direction(couple, local, true), sign))
        })?;
        map_vector(row, &mut changes, "eccentricity", Dimension::Length, |v| {
            store(motion.direction(v, local, false))
        })?;
    }
    if local {
        setting.move_force(row, &mut changes)?;
    }
    Ok(changes)
}

pub(super) fn neighbours(
    motion: &Motion,
    model: &Model,
    data: &mut Draft,
    selected: &Ids,
    author: Author,
) -> Result<(), String> {
    let updated: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut corrections = Vec::new();
    for (index, row) in data.records.iter().enumerate() {
        if selected.contains(&row.id) || !explicit_weight(row) || row.text("axes") != Some("local")
        {
            continue;
        }
        let Some(member) = row.text("element").and_then(|id| model.get(id)) else {
            continue;
        };
        let own = ["from_node", "to_node"].map(|key| member.text(key).is_some()) == [true; 2];
        let located = if own {
            Some(member)
        } else {
            member.text("replaces_span").and_then(|id| model.get(id))
        };
        let Some(located) = located else {
            continue;
        };
        let moves = ["from_node", "to_node"]
            .map(|key| located.text(key).is_some_and(|id| selected.contains(id)));
        if moves == [false; 2] {
            continue;
        }
        // Why: A member without both positions has no frame yet, so nothing recorded can turn.
        let Ok(before) = ends(|id| model.get(id), located) else {
            continue;
        };
        let old = span(&before)?;
        let new = span(&ends(|id| updated.get(id).copied(), located)?)?;
        if old == new || !loaded(row)? {
            continue;
        }
        if !own {
            return Err(format!(
                "Weight {} on {} needs both nodes of its member",
                row.id, member.id
            ));
        }
        let mut requested = motion.direction(old, false, false);
        if moves != [true; 2] {
            let end = usize::from(moves[1]);
            let step = motion.displacement(&before[end])?;
            requested = if moves[1] {
                add(old, step)
            } else {
                sub(old, step)
            };
        }
        let direction =
            |v| unit(v).ok_or_else(|| format!("Weight {} needs a length on {}", row.id, member.id));
        let setting = Setting {
            member: &member.id,
            run: None,
            chord: direction(old)?,
            requested: direction(requested)?,
            stored: direction(new)?,
            reference: reference(member),
        };
        if setting.reference.is_none() && setting.chord_sense() == Some(1.) {
            continue;
        }
        let mut changes = Values::new();
        if row.kind == "point_load" {
            map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
                if couple == [0.; 3] {
                    return Ok(couple);
                }
                let couple = scale(couple, setting.sign(model, row, couple)?);
                setting.store(couple).ok_or_else(|| setting.need(row))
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
