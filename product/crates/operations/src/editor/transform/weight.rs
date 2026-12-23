//! Keep entered weights fixed in model axes while the frame that locates them turns.
//! A couple M = r x F gives its arm r only across the gravity axis g. When a turn Q moves r,
//! the new moment is unique only if Q g = s g, and it is then s times M turned as an axial
//! vector. With g unknown, one sign s must hold for every axis perpendicular to M.
//! Without local y the member frame can have any roll about its chord. A force across the chord
//! has one answer if the chord keeps its line and the two axes across it make a proper turn.
//! Such a turn commutes with every roll. Any one roll then stands for all of them, and a weight
//! on the same member gives a couple its axis in local components alone.
//! The requested motion decides whether an answer is unique. Its displacement and the chord are
//! differences of coordinates. The answer is written in the frame of the stored coordinates.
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

// Why: At 1e7 m a double coordinate can turn a 0.2 m pipe by 1e-8 rad. Such a move must still work.
const STORED_TURN: f64 = 1e-6;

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

struct Setting<'a> {
    member: &'a str,
    run: Option<&'a Motion<'a>>,
    chord: Point,
    requested: Point,
    stored: Point,
    reference: Option<Point>,
}

impl<'a> Setting<'a> {
    fn new(
        row: &Record,
        member: &'a Record,
        run: Option<&'a Motion<'a>>,
        spans: [Point; 3],
    ) -> Result<Self, String> {
        let [Some(chord), Some(requested), Some(stored)] = spans.map(unit) else {
            return Err(format!("Weight {} needs a length on {}", row.id, member.id));
        };
        Ok(Self {
            member: &member.id,
            run,
            chord,
            requested,
            stored,
            reference: reference(member),
        })
    }

    fn turn(&self) -> Option<Turn> {
        let reference = self.reference.unwrap_or_else(|| around(self.chord)[1]);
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

    fn commutes(&self) -> bool {
        self.chord_sense()
            .is_some_and(|sign| self.run.is_none_or(|m| m.reflected() == (sign < 0.)))
    }

    fn force(&self, v: Point) -> Option<Point> {
        if self.reference.is_some() {
            return Some(self.turn()?.force(v));
        }
        let sign = self.chord_sense()?;
        if !self.commutes() && (v[1] != 0. || v[2] != 0.) {
            return None;
        }
        if sign < 0. {
            return Some([-v[0], v[1], -v[2]]);
        }
        if !self.commutes() {
            return Some(v);
        }
        let [_, y, z] = self.turn()?.force(v);
        Some([v[0], y, z])
    }

    fn store(&self, v: Point) -> Option<Point> {
        match self.reference {
            Some(_) => Some(self.turn()?.store(v)),
            None => Some(v),
        }
    }

    fn couple_sign(&self, couple: Point, gravity: Option<Point>) -> Option<f64> {
        let open = self.reference.is_none();
        if open && self.run.is_none() && self.chord_sense()? > 0. {
            return Some(1.);
        }
        let turn = self.turn()?;
        let axes = match gravity {
            Some(axis) => vec![axis],
            // Why: As the pipe rolls, the planes across an unlocated couple cover every direction.
            None if open && self.run.is_some() && !axial(couple) => turn.before.to_vec(),
            None => around(global(turn.before, couple))[1..].to_vec(),
        };
        let mut signs = axes.into_iter().map(|axis| {
            let moved = match self.run {
                Some(motion) => motion.direction(axis, false, false),
                None => global(turn.requested, turn.before.map(|a| dot(a, axis))),
            };
            sense(moved, axis)
        });
        let first = signs.next()??;
        signs.all(|sign| sign == Some(first)).then_some(first)
    }

    fn held(&self, row: &Record) -> Result<(), String> {
        let side = cross(self.requested, self.stored);
        let turned = side[0].hypot(side[1]).hypot(side[2]);
        if self.reference.is_none() && turned.atan2(dot(self.requested, self.stored)) > STORED_TURN
        {
            return Err(format!(
                "Weight {} on {} would turn because its node coordinates round. Enter local y on \
                 the pipe or keep it nearer the origin",
                row.id, self.member
            ));
        }
        Ok(())
    }

    fn need(&self, row: &Record) -> String {
        format!(
            "Weight {} needs a valid local y reference on {} to keep its force fixed in model \
             axes. Correct local y or enter the force in model axes",
            row.id, self.member
        )
    }

    fn gravity(&self, model: &Model, row: &Record, couple: Point) -> Result<Point, String> {
        let before = self.turn().ok_or_else(|| self.need(row))?.before;
        let across = |axis| dot(axis, couple).abs() <= AXIS_ROUNDOFF;
        let entered = measured(row, "force", Dimension::Force)?.and_then(|m| unit(m.vector));
        if let Some(force) = entered {
            return if across(force) {
                Ok(global(before, force))
            } else {
                Err("it is not perpendicular to the force entered with it".into())
            };
        }
        let weights = weights_beside(model, row)?;
        let shared = |axes: &[Point]| axes.iter().all(|a| sense(*a, axes[0]).is_some());
        let here = |weight: &Record| {
            weight.text("axes") == Some("local") && weight.text("element") == Some(self.member)
        };
        if self.reference.is_none() && self.commutes() && weights.iter().all(|(r, _)| here(r)) {
            let forces: Vec<_> = weights.iter().map(|(_, force)| *force).collect();
            if shared(&forces) && across(forces[0]) {
                return Ok(global(before, forces[0]));
            }
        }
        let axes = weights
            .iter()
            .map(|(weight, force)| model_axis(model, weight, *force))
            .collect::<Result<Vec<_>, _>>()?;
        if !shared(&axes) {
            return Err("the weight forces in its load case act along different axes".into());
        }
        // Why: Only a couple along the pipe has a known direction without local y.
        if self.reference.is_none() && !(axial(couple) && self.run.is_some()) {
            return Err(format!("{} needs the local y reference", self.member));
        }
        if dot(global(before, couple), axes[0]).abs() > AXIS_ROUNDOFF {
            return Err("it is not perpendicular to the weight forces in its load case".into());
        }
        Ok(axes[0])
    }

    fn sign(&self, model: &Model, row: &Record, couple: Point) -> Result<f64, String> {
        self.held(row)?;
        let couple = unit(couple).unwrap();
        let gravity = self.gravity(model, row, couple);
        self.couple_sign(couple, gravity.clone().ok())
            .ok_or_else(|| {
                let reason = gravity.err().unwrap_or_else(|| {
                    "the transform tilts its unknown moment arm relative to gravity".into()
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

    fn rewrite(&self, model: &Model, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        let local = !self.member.is_empty();
        let store = |v| self.store(v).ok_or_else(|| self.need(row));
        let turned = |v, axial| self.run.map_or(v, |m| m.direction(v, local, axial));
        if row.kind == "point_load" {
            map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
                if couple == [0.; 3] {
                    return Ok(couple);
                }
                let sign = self.sign(model, row, couple)?;
                store(scale(turned(couple, true), sign))
            })?;
        }
        if row.kind == "point_load" && self.run.is_some() {
            map_vector(row, &mut changes, "eccentricity", Dimension::Length, |v| {
                store(turned(v, false))
            })?;
        }
        if local {
            let (name, dimension) = force_group(row);
            map_vector(row, &mut changes, name, dimension, |v| {
                if v == [0.; 3] {
                    return Ok(v);
                }
                self.held(row)?;
                self.force(v).ok_or_else(|| self.need(row))
            })?;
        }
        Ok(changes)
    }
}

fn axial(v: Point) -> bool {
    v[1] == 0. && v[2] == 0.
}

fn force_group(row: &Record) -> (&'static str, Dimension) {
    if row.kind == "point_load" {
        ("force", Dimension::Force)
    } else {
        ("", Dimension::ForcePerLength)
    }
}

fn ends<'r>(find: impl Fn(&str) -> Option<&'r Record>, member: &Record) -> Result<Ends, String> {
    let end = |key| {
        let node = member
            .text(key)
            .and_then(&find)
            .ok_or_else(|| format!("{} needs {key}", member.id))?;
        creation::position(node)?;
        Ok::<_, String>(["x", "y", "z"].map(|key| node.quantity(key).unwrap().clone()))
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

fn located<'m>(model: &'m Model, member: &'m Record) -> &'m Record {
    let own = ["from_node", "to_node"]
        .iter()
        .all(|key| member.text(key).is_some());
    let replaced = member.text("replaces_span").and_then(|id| model.get(id));
    replaced.filter(|_| !own).unwrap_or(member)
}

fn reference(member: &Record) -> Option<Point> {
    let [Some(x), Some(y), Some(z)] =
        ["local_y_x", "local_y_y", "local_y_z"].map(|key| member.quantity(key))
    else {
        return None;
    };
    Some([x.value, y.value, z.value])
}

fn model_axis(model: &Model, row: &Record, force: Point) -> Result<Point, String> {
    let member = match row.text("axes") {
        Some("model") => return Ok(force),
        Some("local") => row.text("element").and_then(|id| model.get(id)),
        _ => None,
    }
    .ok_or_else(|| format!("weight {} needs model or local axes", row.id))?;
    let chord = ends(|id| model.get(id), member)
        .and_then(|e| span(&e))
        .map_err(|reason| format!("weight {} has no usable frame: {reason}", row.id))?;
    let axes = match (reference(member), unit(chord)) {
        (None, Some(chord)) if axial(force) => return Ok(chord),
        (Some(y), Some(chord)) => frame(chord, y),
        _ => None,
    };
    let axes = axes.ok_or_else(|| {
        format!(
            "weight {} needs a valid local y reference on {}",
            row.id, member.id
        )
    })?;
    Ok(global(axes, force))
}

fn attached_to_nodes(model: &Model, row: &Record) -> bool {
    let nodes = if row.text("node").is_some() {
        vec![row.text("node")]
    } else {
        let member = row.text("element").and_then(|id| model.get(id));
        let member = member.map(|r| located(model, r));
        ["from_node", "to_node"]
            .map(|key| member.and_then(|r| r.text(key)))
            .to_vec()
    };
    nodes.into_iter().all(|id| {
        id.and_then(|id| model.get(id))
            .is_some_and(|node| ["x", "y", "z"].iter().all(|k| node.quantity(k).is_some()))
    })
}

fn weights_beside<'m>(model: &'m Model, row: &Record) -> Result<Vec<(&'m Record, Point)>, String> {
    // Why: Project up can change after entry. The forces keep the axis that applied to the couple.
    let cases = model.records().records.iter().filter(|r| r.kind == "case");
    let mut weights = Vec::new();
    for loads in cases.filter_map(|case| case.list("loads")) {
        if !loads.contains(&row.id) {
            continue;
        }
        for weight in loads.iter().filter_map(|id| model.get(id)) {
            if !explicit_weight(weight) || !attached_to_nodes(model, weight) {
                continue;
            }
            let (name, dimension) = force_group(weight);
            let force = measured(weight, name, dimension)
                .map_err(|reason| format!("weight {} has no usable force: {reason}", weight.id))?;
            if let Some(force) = force.and_then(|m| unit(m.vector)) {
                weights.push((weight, force));
            }
        }
    }
    if weights.is_empty() {
        return Err("no weight force in its load case shows the gravity axis".into());
    }
    Ok(weights)
}

fn acts(row: &Record, name: &str, dimension: Dimension) -> Result<bool, String> {
    Ok(measured(row, name, dimension)?.is_some_and(|m| m.vector != [0.; 3]))
}

fn loaded(row: &Record) -> Result<bool, String> {
    let (name, dimension) = force_group(row);
    Ok(acts(row, name, dimension)?
        || (row.kind == "point_load" && acts(row, "moment", Dimension::Moment)?))
}

fn carried<'m>(
    motion: &Motion,
    model: &'m Model,
    row: &Record,
) -> Result<(&'m Record, Point, Point), String> {
    let member = row
        .text("element")
        .and_then(|id| model.get(id))
        .ok_or_else(|| format!("Local weight {} needs a member", row.id))?;
    let before = ends(|id| model.get(id), member)
        .map_err(|reason| format!("Weight {} on {reason}", row.id))?;
    let after = [motion.landed(&before[0])?, motion.landed(&before[1])?];
    Ok((member, span(&before)?, span(&after)?))
}

pub(super) fn attached(motion: &Motion, model: &Model, row: &Record) -> Result<Values, String> {
    if motion.still() {
        return Ok(Values::new());
    }
    let local = row.text("axes") == Some("local");
    let spans = local.then(|| carried(motion, model, row));
    // Why: A shift needs nothing from a weight whose member keeps its frame or has none.
    if motion.translated() && !matches!(&spans, Some(Ok((_, old, new))) if old != new) {
        return Ok(Values::new());
    }
    let offset = row.kind == "point_load" && acts(row, "eccentricity", Dimension::Length)?;
    if !offset && !loaded(row)? {
        return Ok(Values::new());
    }
    if !local && row.text("axes") != Some("model") {
        return Err(format!("Weight {} needs model or local axes", row.id));
    }
    let setting = if let Some(spans) = spans {
        let (member, old, new) = spans?;
        let requested = motion.direction(old, false, false);
        Setting::new(row, member, Some(motion), [old, requested, new])?
    } else {
        let requested = motion.direction([1., 0., 0.], false, false);
        Setting {
            member: "",
            run: Some(motion),
            chord: [1., 0., 0.],
            requested,
            stored: requested,
            reference: Some([0., 1., 0.]),
        }
    };
    setting.rewrite(model, row)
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
        let located = located(model, member);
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
        if located.id != member.id {
            return Err(format!(
                "Weight {} on {} needs both nodes of its member",
                row.id, member.id
            ));
        }
        let requested = match moves {
            [true, true] => motion.direction(old, false, false),
            [true, false] => sub(old, motion.displacement(&before[0])?),
            _ => add(old, motion.displacement(&before[1])?),
        };
        let setting = Setting::new(row, member, None, [old, requested, new])?;
        corrections.push((index, setting.rewrite(model, row)?));
    }
    for (index, changes) in corrections {
        write_fields(&mut data.records[index], &changes, author);
    }
    Ok(())
}
