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
//! Any other edit turns a pipe with its chord while its local y reference stays as it was. An
//! offset and the arm of a couple turn with the pipe. A new local y only names the axes again and
//! moves nothing. These edits read the chord from the coordinates in metres, as the solver does.
use super::motion::{map_vector, measured, named, Motion, Point, AXIS_ROUNDOFF};
use super::{Ids, Values};
use crate::editor::{authoring::Effect, component::is_component, creation, write_fields};
use crate::geometry_operations::{add, convert, cross, dot, scale, sub};
use crate::load_state_authoring::explicit_weight;
use crate::pipe_reconnect::kernel_axes;
use open_pipe_stress_canonical_json::model::{
    same_after_conversion, Author, Draft, Model, Quantity, Record,
};
use open_pipe_stress_units::Dimension;
use std::collections::{BTreeMap, BTreeSet};

const CENTRE: [&str; 3] = [
    "centre_of_gravity_x",
    "centre_of_gravity_y",
    "centre_of_gravity_z",
];

type Frame = [Point; 3];
type Ends = [[Quantity; 3]; 2];

// Why: At 1e7 m a double coordinate can turn a 0.2 m pipe by 1e-8 rad. Such a move must still work.
pub(super) const STORED_TURN: f64 = 1e-6;

pub(in crate::editor) fn unit(v: Point) -> Option<Point> {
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
    let [x, y, z] = kernel_axes(chord, reference)?;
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

pub(super) fn global(axes: Frame, v: Point) -> Point {
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}

fn within(axes: Frame, v: Point) -> Point {
    axes.map(|axis| dot(axis, v))
}

struct Turn {
    before: Frame,
    requested: Option<Frame>,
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

    fn store(&self, v: Point) -> Option<Point> {
        let requested = self.requested?;
        if self.stored == requested {
            return Some(v);
        }
        Some(within(self.stored, global(requested, v)))
    }

    fn swing(&self, v: Point) -> Option<Point> {
        Some(global(self.requested?, within(self.before, v)))
    }
}

// Why: An unchanged component must keep its entered value, its source and the assistant's mark.
fn steady(before: Point, after: Point) -> Point {
    let slack = AXIS_ROUNDOFF * before.iter().fold(0_f64, |m, x| m.max(x.abs()));
    std::array::from_fn(|i| {
        if (after[i] - before[i]).abs() <= slack {
            before[i]
        } else {
            after[i]
        }
    })
}

struct Setting<'a> {
    member: &'a str,
    run: Option<&'a Motion<'a>>,
    chord: Point,
    requested: Point,
    stored: Point,
    reference: Option<Point>,
    renamed: Option<Point>,
    in_model: bool,
}

impl<'a> Setting<'a> {
    fn new(
        row: &Record,
        member: &'a Record,
        run: Option<&'a Motion<'a>>,
        spans: [Point; 3],
    ) -> Result<Self, String> {
        if spans.iter().any(|v| unit(*v).is_none()) {
            return Err(format!("Weight {} needs a length on {}", row.id, member.id));
        }
        let [chord, requested, stored] = spans;
        Ok(Self {
            member: &member.id,
            run,
            chord,
            requested,
            stored,
            reference: reference(member),
            renamed: reference(member),
            in_model: run.is_none() && row.text("axes") == Some("model"),
        })
    }

    fn turn(&self) -> Option<Turn> {
        let reference = self.reference.unwrap_or_else(|| around(self.chord)[1]);
        let before = frame(self.chord, reference)?;
        let (requested, moved) = match self.run {
            Some(motion) => (
                Some(std::array::from_fn(|i| {
                    motion.direction(before[i], false, i == 2)
                })),
                motion.direction(reference, false, false),
            ),
            None => (
                frame(self.requested, reference),
                self.renamed.unwrap_or(reference),
            ),
        };
        let mut stored = requested;
        if self.reference.is_some() {
            let measured = frame(self.stored, moved)?;
            // Why: The solver reads the stored nodes, which can round a turned chord to another direction.
            if !requested.is_some_and(|r| (0..3).all(|i| near(measured[i], r[i]))) {
                stored = Some(measured);
            }
        }
        let stored = stored?;
        Some(Turn {
            before,
            requested,
            stored,
        })
    }

    fn chord_sense(&self) -> Option<f64> {
        sense(unit(self.requested)?, unit(self.chord)?)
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
            Some(_) => self.turn()?.store(v),
            None => Some(v),
        }
    }

    fn carried(&self, v: Point, axial: bool) -> Option<Point> {
        if self.in_model {
            return self.turn()?.swing(v);
        }
        self.store(match self.run {
            Some(motion) => motion.direction(v, !self.member.is_empty(), axial),
            None => v,
        })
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
                None => global(turn.requested?, within(turn.before, axis)),
            };
            sense(moved, axis)
        });
        let first = signs.next()??;
        signs.all(|sign| sign == Some(first)).then_some(first)
    }

    fn held(&self, row: &Record) -> Result<(), String> {
        let [requested, stored] = [self.requested, self.stored].map(|v| unit(v).unwrap());
        let side = cross(requested, stored);
        let turned = side[0].hypot(side[1]).hypot(side[2]);
        if self.reference.is_none() && turned.atan2(dot(requested, stored)) > STORED_TURN {
            return Err(format!(
                "Weight {} on {} would turn because its node coordinates round. Enter local y on \
                 the pipe or keep it nearer the origin",
                row.id, self.member
            ));
        }
        Ok(())
    }

    fn need(&self, row: &Record) -> String {
        if self.in_model {
            return format!(
                "Weight {} needs a valid local y reference on {} so that its offset or couple can \
                 turn with the pipe. Enter local y first",
                row.id, self.member
            );
        }
        format!(
            "Weight {} needs a valid local y reference on {} to keep its force fixed in model \
             axes. Correct local y or enter the force in model axes",
            row.id, self.member
        )
    }

    fn own(&self, before: Frame, v: Point) -> Point {
        if self.in_model {
            within(before, v)
        } else {
            v
        }
    }

    fn unplaced(&self, row: &Record) -> String {
        match self.turn() {
            Some(turn) if turn.requested.is_none() => format!(
                "Weight {} on {} cannot turn with its pipe about the old local y. Change local y \
                 in an earlier edit",
                row.id, self.member
            ),
            _ => self.need(row),
        }
    }

    fn gravity(&self, model: &Model, row: &Record, couple: Point) -> Result<Point, String> {
        let before = self.turn().ok_or_else(|| self.need(row))?.before;
        let across = |axis| dot(axis, couple).abs() <= AXIS_ROUNDOFF;
        let entered = measured(row, "force", Dimension::Force)?
            .and_then(|m| unit(m.vector))
            .map(|force| self.own(before, force));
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
        let turn = self
            .turn()
            .filter(|turn| turn.requested.is_some())
            .ok_or_else(|| self.unplaced(row))?;
        let couple = self.own(turn.before, unit(couple).unwrap());
        let gravity = self.gravity(model, row, couple);
        self.couple_sign(couple, gravity.clone().ok())
            .ok_or_else(|| {
                let reason = gravity.err().unwrap_or_else(|| {
                    "the edit tilts its unknown moment arm relative to gravity".into()
                });
                format!(
                    "Cannot transform weight couple {} because {reason}. Enter the force at a \
                     known offset instead of the couple",
                    named(row)
                )
            })
    }

    fn rewrite(&self, model: &Model, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        if row.kind == "point_load" {
            map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
                if couple == [0.; 3] {
                    return Ok(couple);
                }
                let sign = self.sign(model, row, couple)?;
                let turned = self
                    .carried(couple, true)
                    .ok_or_else(|| self.unplaced(row))?;
                Ok(steady(couple, scale(turned, sign)))
            })?;
            map_vector(row, &mut changes, "eccentricity", Dimension::Length, |v| {
                if v == [0.; 3] {
                    return Ok(v);
                }
                let turned = self.carried(v, false).ok_or_else(|| self.unplaced(row))?;
                Ok(steady(v, turned))
            })?;
        }
        if !self.member.is_empty() && !self.in_model {
            let (name, dimension) = force_group(row);
            map_vector(row, &mut changes, name, dimension, |v| {
                if v == [0.; 3] {
                    return Ok(v);
                }
                self.held(row)?;
                let fixed = self.force(v).ok_or_else(|| self.need(row))?;
                Ok(steady(v, fixed))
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

// Why: The solver converts each coordinate to metres before it takes the chord.
fn span([from, to]: &Ends) -> Result<Point, String> {
    let metres =
        |q: &Quantity| convert(q.value, &q.unit, "m", Dimension::Length).map_err(|e| e.message);
    let mut chord = [0.; 3];
    for i in 0..3 {
        chord[i] = metres(&to[i])? - metres(&from[i])?;
    }
    Ok(chord)
}

fn same_length(a: &Quantity, b: &Quantity) -> bool {
    if a.unit == b.unit {
        return a.value == b.value;
    }
    let metres = |q: &Quantity| {
        convert(q.value, &q.unit, "m", Dimension::Length)
            .ok()
            .filter(|x| *x != 0. || q.value == 0.)
    };
    metres(a)
        .zip(metres(b))
        .is_some_and(|(x, y)| same_after_conversion(x, y))
}

pub(in crate::editor) fn same_centre(a: &Record, b: &Record) -> bool {
    CENTRE
        .iter()
        .all(|key| match (a.quantity(key), b.quantity(key)) {
            (Some(x), Some(y)) => same_length(x, y),
            (None, None) => true,
            _ => false,
        })
}

// Why: Subtracting distant coordinates loses precision on that coordinate alone.
struct Difference {
    value: Point,
    error: Point,
}

impl Difference {
    fn between(start: &[Quantity; 3], end: &[Quantity; 3], movement: bool) -> Result<Self, String> {
        let mut value = [0.; 3];
        let mut error = [0.; 3];
        for i in 0..3 {
            let a = &start[i];
            let b = &end[i];
            if a == b || movement && same_length(a, b) {
                continue;
            }
            let metres = |q: &Quantity| {
                convert(q.value, &q.unit, "m", Dimension::Length).map_err(|e| e.message)
            };
            let (x, y) = (metres(a)?, metres(b)?);
            value[i] = creation::separation(a, b, "m")?;
            // Why: In a shared unit the subtraction precedes conversion. Otherwise both inputs round again.
            let uncertainty = |v: f64| v.abs() * f64::EPSILON;
            error[i] = (uncertainty(x) + uncertainty(y)) * if a.unit == b.unit { 0.5 } else { 1.5 };
        }
        Ok(Self { value, error })
    }

    fn along(&self, other: &Self) -> bool {
        if other.value == [0.; 3] {
            return true;
        }
        // Why: An entered displacement across an exactly level chord is evidence even far from the origin.
        if (0..3).any(|i| (self.value[i] == 0.) != (other.value[i] == 0.)) {
            return false;
        }
        // Why: Scale before taking cross products to keep very small or large lengths in range.
        let scaled = |v: &Self| {
            let size = v.value.iter().fold(0_f64, |m, x| m.max(x.abs()));
            (v.value.map(|x| x / size), v.error.map(|x| x / size))
        };
        let (a, da) = scaled(self);
        let (b, db) = scaled(other);
        let error = |i: usize, j: usize| da[i] * b[j].abs() + db[j] * a[i].abs();
        [(0, 1), (1, 2), (2, 0)].into_iter().all(|(i, j)| {
            let (p, q) = (a[i] * b[j], a[j] * b[i]);
            same_after_conversion(p, q)
                || (p.signum() == q.signum() && (p - q).abs() <= error(i, j) + error(j, i))
        })
    }
}

pub(super) fn located<'r>(
    find: impl Fn(&str) -> Option<&'r Record>,
    member: &'r Record,
) -> &'r Record {
    let own = ["from_node", "to_node"]
        .iter()
        .all(|key| member.text(key).is_some());
    let replaced = member.text("replaces_span").and_then(find);
    replaced.filter(|_| !own).unwrap_or(member)
}

pub(super) fn reference(member: &Record) -> Option<Point> {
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
    let find = |id: &str| model.get(id);
    let chord = ends(find, located(find, member))
        .and_then(|e| span(&e))
        .map_err(|reason| format!("weight {} has no usable frame: {reason}", row.id))?;
    let axes = match (reference(member), unit(chord)) {
        (None, Some(along)) if axial(force) => return Ok(along),
        (Some(y), Some(_)) => frame(chord, y),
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
        let member = member.map(|r| located(|id| model.get(id), r));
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
    // Why: A joint can take its ends from the pipe it replaces while keeping its own local y.
    let find = |id: &str| model.get(id);
    let placement = located(find, member);
    let before =
        ends(find, placement).map_err(|reason| format!("Weight {} on {reason}", row.id))?;
    let mut after = [motion.landed(&before[0])?, motion.landed(&before[1])?];
    if let Some(join) = motion.join {
        for (key, point) in ["from_node", "to_node"].into_iter().zip(&mut after) {
            if placement.text(key) == Some(&join.source) {
                let node = model.get(&join.target).unwrap();
                *point = ["x", "y", "z"].map(|axis| node.quantity(axis).unwrap().clone());
            }
        }
    }
    Ok((member, span(&before)?, span(&after)?))
}

pub(super) fn attached(motion: &Motion, model: &Model, row: &Record) -> Result<Values, String> {
    let local = row.text("axes") == Some("local");
    let shift = motion.translated() || motion.still();
    if shift && (!local || !attached_to_nodes(model, row)) {
        return Ok(Values::new());
    }
    let spans = local.then(|| carried(motion, model, row));
    // Why: Even for zero travel a join uses the target's coordinates, which can change the chord.
    if shift && matches!(&spans, Some(Ok((_, old, new))) if old == new) {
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
            renamed: None,
            in_model: false,
        }
    };
    setting.rewrite(model, row)
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct ArmFrame {
    ends: Ends,
    y: Option<Point>,
}

impl ArmFrame {
    pub(in crate::editor) fn capture(model: &Model, member: &Record) -> Option<Self> {
        if !is_component(&member.kind)
            || matches!(
                member.kind.as_str(),
                "bend" | "branch" | "tee" | "olet" | "cap"
            )
        {
            return None;
        }
        let find = |id: &str| model.get(id);
        Some(Self {
            ends: ends(find, located(find, member)).ok()?,
            y: reference(member),
        })
    }

    pub(in crate::editor) fn would_turn(&self, entered: &Record, replayed: &Model) -> bool {
        if !CENTRE
            .iter()
            .any(|key| entered.quantity(key).is_some_and(|q| q.value != 0.))
        {
            return false;
        }
        let next = replayed
            .get(&entered.id)
            .and_then(|r| Self::capture(replayed, r));
        let Some(next) = next else {
            return true;
        };
        !self
            .carry(entered, &next.ends, None, 0)
            .is_ok_and(|values| values.is_empty())
    }

    fn carry(
        &self,
        row: &Record,
        after: &Ends,
        shift: Option<Point>,
        supplied: usize,
    ) -> Result<Values, String> {
        let incomplete = supplied != 0 || CENTRE.iter().any(|key| row.entered(key).is_none());
        self.carry_vector(
            row,
            after,
            shift,
            "centre_of_gravity",
            "centre of gravity",
            incomplete,
        )
    }

    fn carry_vector(
        &self,
        row: &Record,
        after: &Ends,
        shift: Option<Point>,
        group: &str,
        label: &str,
        incomplete: bool,
    ) -> Result<Values, String> {
        let mut changes = Values::new();
        let before = &self.ends;
        if before == after && shift.is_none() {
            return Ok(changes);
        }
        let chord = span(before)?;
        let requested = match shift {
            Some(delta) => add(chord, delta),
            None => span(after)?,
        };
        let Some((axis, next)) = unit(chord).zip(unit(requested)) else {
            return Err(format!("{} needs a chord to turn its {label}", row.id));
        };
        let original = Difference::between(&before[0], &before[1], false)?;
        let change = if let Some(value) = shift {
            Difference {
                value,
                error: [0.; 3],
            }
        } else {
            let a = Difference::between(&before[0], &after[0], true)?;
            let b = Difference::between(&before[1], &after[1], true)?;
            let (value, error) = (sub(b.value, a.value), add(a.error, b.error));
            // Why: Equal movements differ by rounding in the coordinates and as much again in subtracting them.
            let real =
                |i: usize| a.value[i] == 0. || b.value[i] == 0. || value[i].abs() > 2. * error[i];
            Difference {
                value: std::array::from_fn(|i| if real(i) { value[i] } else { 0. }),
                error,
            }
        };
        if dot(axis, next) > 0. && original.along(&change) {
            return Ok(changes);
        }
        if incomplete {
            return Err(format!(
                "Give all three coordinates of the {label} on {} or edit it separately from the turn",
                row.id
            ));
        }
        map_vector(row, &mut changes, group, Dimension::Length, |v| {
            if v == [0.; 3] {
                return Ok(v);
            }
            // Why: A distance along the chord is independent of the unknown roll about it.
            if original.along(&Difference {
                value: v,
                error: [0.; 3],
            }) {
                return Ok(scale(next, dot(v, axis)));
            }
            // Why: A nearly parallel old local Y can amplify even a tiny true turn.
            let frames = self
                .y
                .and_then(|y| frame(chord, y).zip(frame(requested, y)));
            let Some((before, after)) = frames else {
                return Err(format!(
                        "Cannot turn the {label} on {}. First give a local y across both \
                         chords to define the roll, or give all three coordinates with the new connection",
                        row.id
                    ));
            };
            let moved = global(after, within(before, v));
            // Why: A small new component can carry the entire moment about one axis.
            Ok(std::array::from_fn(|i| {
                if (0..3).all(|j| before[j][i] == after[j][i]) {
                    v[i]
                } else {
                    moved[i]
                }
            }))
        })?;
        Ok(changes)
    }
}

pub(super) fn projected(
    model: &Model,
    source: &Record,
    pipe: &Record,
    supplied: &Values,
) -> Result<Values, String> {
    let find = |id: &str| model.get(id);
    let mut changes = Values::new();
    let groups = [
        ("centre_of_gravity", "centre of gravity"),
        ("offset", "offset"),
    ];
    let inherited = |(group, _): &(&str, &str)| {
        let x = format!("{group}_x");
        pipe.entered(&x).is_some() && !supplied.contains_key(&x)
    };
    if !groups.iter().any(inherited) {
        return Ok(changes);
    }
    // Why: No old direction exists before the first complete chord.
    if ["from_node", "to_node"].iter().any(|k| {
        !source.text(k).and_then(find).is_some_and(|r| {
            ["x", "y", "z"]
                .iter()
                .all(|axis| r.quantity(axis).is_some())
        })
    }) {
        return Ok(changes);
    }
    let before = ArmFrame {
        ends: ends(find, source)?,
        y: reference(source),
    };
    if span(&before.ends)? == [0.; 3] {
        return Ok(changes);
    }
    let after = ends(find, pipe)?;
    for (group, label) in groups.into_iter().filter(inherited) {
        changes.extend(before.carry_vector(pipe, &after, None, group, label, false)?);
    }
    Ok(changes)
}

enum Course<'r> {
    Entered,
    Run(&'r Motion<'r>, &'r Ids),
    Split { pipe: &'r str, tail: &'r str },
}

struct Edit<'r, F> {
    model: &'r Model,
    find: F,
    course: Course<'r>,
}

impl<'r, F: Fn(&str) -> Option<&'r Record>> Edit<'r, F> {
    fn spans(&self, member: &Record, old: &Ends, new: &Ends) -> Result<[Point; 3], String> {
        let Course::Run(motion, selected) = &self.course else {
            let [before, after] = [span(old)?, span(new)?];
            // Why: A split keeps the line of the pipe. Only the rounded join can turn its parts.
            let split = matches!(self.course, Course::Split { .. });
            return Ok([before, if split { before } else { after }, after]);
        };
        let [before, after] = [span(old)?, span(new)?];
        let moves = ["from_node", "to_node"]
            .map(|key| member.text(key).is_some_and(|id| selected.contains(id)));
        let requested = match moves {
            [true, true] => motion.direction(before, false, false),
            [true, false] => sub(before, motion.displacement(&old[0])?),
            [false, true] => add(before, motion.displacement(&old[1])?),
            [false, false] => after,
        };
        Ok([before, requested, after])
    }

    fn centre(&self, row: &'r Record, supplied: usize) -> Result<Values, String> {
        if supplied == CENTRE.len() || !CENTRE.iter().any(|key| row.entered(key).is_some()) {
            return Ok(Values::new());
        }
        let Some(old) = self.model.get(&row.id) else {
            return Ok(Values::new());
        };
        // Why: Giving an unfinished member its first chord does not turn an existing one.
        let Some(original) = ArmFrame::capture(self.model, old) else {
            return Ok(Values::new());
        };
        let after = ends(&self.find, located(&self.find, row)).map_err(|reason| {
            format!(
                "Cannot locate the centre of gravity on {}: {reason}",
                row.id
            )
        })?;
        // Why: A shift specifies the displacement directly. Subtracting the landed points can erase it.
        let shift = if let Course::Run(motion, selected) = &self.course {
            let from = located(|id| self.model.get(id), old);
            let moved = |key| from.text(key).is_some_and(|id| selected.contains(id));
            match (moved("from_node"), moved("to_node")) {
                (true, false) => Some(scale(motion.displacement(&original.ends[0])?, -1.)),
                (false, true) => Some(motion.displacement(&original.ends[1])?),
                _ => return Ok(Values::new()),
            }
        } else {
            None
        };
        original.carry(row, &after, shift, supplied)
    }

    fn settle(&self, row: &Record) -> Result<Values, String> {
        let unchanged = Ok(Values::new());
        let local = row.text("axes") == Some("local");
        if !explicit_weight(row) || !(local || row.text("axes") == Some("model")) {
            return unchanged;
        }
        let id = row.text("element").unwrap_or_default();
        let origin = match self.course {
            Course::Split { pipe, tail } if id == tail => pipe,
            _ => id,
        };
        let (Some(member), Some(next)) = (self.model.get(origin), (self.find)(id)) else {
            return unchanged;
        };
        let from = located(|id| self.model.get(id), member);
        let to = located(&self.find, next);
        // Why: A member without both positions has no frame yet, so nothing recorded can turn.
        let Ok(before) = ends(|id| self.model.get(id), from) else {
            return unchanged;
        };
        let after = ends(&self.find, to);
        let [y, renamed] = [member, next].map(reference);
        if after.as_ref() == Ok(&before) && y == renamed {
            return unchanged;
        }
        let named = |reason| format!("Weight {} on {id}: {reason}", row.id);
        let carried = row.kind == "point_load"
            && (acts(row, "eccentricity", Dimension::Length).map_err(named)?
                || acts(row, "moment", Dimension::Moment).map_err(named)?);
        if !(carried || local && loaded(row).map_err(named)?) {
            return unchanged;
        }
        let spans = self
            .spans(from, &before, &after.map_err(named)?)
            .map_err(named)?;
        let [old, _, new] = spans;
        if old == new && y == renamed {
            return unchanged;
        }
        let mut setting = Setting::new(row, member, None, spans)?;
        setting.renamed = renamed;
        // Why: Coordinates that round cannot turn an entry that never used the pipe's axes.
        let stored = !local || unit(new).zip(unit(old)).and_then(|(a, b)| sense(a, b)) == Some(1.);
        let straight = stored && setting.chord_sense() == Some(1.);
        let known = y.is_some_and(|y| frame(old, y).is_some());
        // Why: The first valid local y gives a direction to components that had none.
        if straight && !(local && known) {
            return unchanged;
        }
        if [&from.id, &to.id] != [origin, id] {
            return Err(named("its member needs both nodes".into()));
        }
        if !known && (!local || renamed.is_some() && y != renamed) {
            return Err(setting.need(row));
        }
        if known && renamed.is_none() {
            return if straight && along(row)? {
                unchanged
            } else {
                Err(named(
                    "it has no direction without local y. Keep local y while the weight, its \
                     offset or its couple relies on it"
                        .into(),
                ))
            };
        }
        setting.rewrite(self.model, row)
    }
}

fn along(row: &Record) -> Result<bool, String> {
    let (name, dimension) = force_group(row);
    for (name, dimension) in [
        (name, dimension),
        ("moment", Dimension::Moment),
        ("eccentricity", Dimension::Length),
    ] {
        if measured(row, name, dimension)?.is_some_and(|m| !axial(m.vector)) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn neighbours(
    motion: &Motion,
    model: &Model,
    data: &mut Draft,
    selected: &Ids,
    author: Author,
) -> Result<Vec<String>, String> {
    let updated: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let edit = Edit {
        model,
        find: |id: &str| updated.get(id).copied(),
        course: Course::Run(motion, selected),
    };
    let mut corrections = Vec::new();
    for (index, row) in data.records.iter().enumerate() {
        if !selected.contains(&row.id) {
            let changes = if motion.translated() && is_component(&row.kind) {
                edit.centre(row, 0)?
            } else {
                edit.settle(row)?
            };
            if !changes.is_empty() {
                corrections.push((index, changes));
            }
        }
    }
    let mut corrected = Vec::new();
    for (index, changes) in corrections {
        write_fields(&mut data.records[index], &changes, author);
        if explicit_weight(&data.records[index]) {
            corrected.push(data.records[index].id.clone());
        }
    }
    Ok(corrected)
}

pub(in crate::editor) fn divide(
    model: &Model,
    data: &mut Draft,
    [pipe, tail]: [&str; 2],
    author: Author,
    transfers: &mut crate::editor::authoring::Transfers,
) -> Result<(), String> {
    let updated: BTreeMap<_, _> = data.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let edit = Edit {
        model,
        find: |id: &str| updated.get(id).copied(),
        course: Course::Split { pipe, tail },
    };
    let mut corrections = Vec::new();
    for (index, row) in data.records.iter().enumerate() {
        corrections.push((index, edit.settle(row)?));
    }
    for (index, changes) in corrections {
        let row = &mut data.records[index];
        let entered = row.fields.clone();
        write_fields(row, &changes, author);
        // Why: Both parts still carry the original input, so its source stays with it.
        for key in changes.keys() {
            let source = entered.get(key).and_then(|f| f.entered.as_ref());
            let entry = row.fields.get_mut(key).and_then(|f| f.entered.as_mut());
            if let (Some(entry), Some(old)) = (entry, source) {
                entry.source = old.source.clone();
                if old.source.pending {
                    transfers.preserved.push((row.id.clone(), key.clone()));
                }
            }
        }
    }
    Ok(())
}

pub(in crate::editor) fn settle(
    before: &Model,
    next: Model,
    author: Author,
    target: &str,
    effect: &mut Effect,
) -> Result<Model, String> {
    let edit = Edit {
        model: before,
        find: |id: &str| next.get(id),
        course: Course::Entered,
    };
    let mut corrections = Vec::new();
    for (index, row) in next.records().records.iter().enumerate() {
        // Why: A weight entered by this edit already describes the new frame.
        let changes = if before.get(&row.id).is_some_and(explicit_weight) {
            edit.settle(row)?
        } else if is_component(&row.kind) {
            let supplied = CENTRE
                .iter()
                .filter(|key| row.id == target && effect.entries.contains_key(**key))
                .count();
            edit.centre(row, supplied)?
        } else {
            continue;
        };
        if !changes.is_empty() {
            corrections.push((index, changes));
        }
    }
    if corrections.is_empty() {
        return Ok(next);
    }
    let mut data = next.records().clone();
    for (index, changes) in corrections {
        write_fields(&mut data.records[index], &changes, author);
        let row = &data.records[index];
        if explicit_weight(row) {
            effect.corrected.push(row.id.clone());
        } else if row.id != target && !effect.related.contains(&row.id) {
            effect.related.push(row.id.clone());
        }
    }
    before
        .changed(data)
        .map_err(|issues| issues[0].message.clone())
}

#[derive(Debug, Clone, PartialEq)]
enum Position {
    Metres(Point),
    Unresolved([Option<Quantity>; 3]),
}

// Why: Weight history follows the solver's exact metre coordinates. An unavailable position is not a common value.
fn position(node: &Record) -> Position {
    match creation::position(node) {
        Ok(point) => Position::Metres(point),
        Err(_) => Position::Unresolved(["x", "y", "z"].map(|key| node.quantity(key).cloned())),
    }
}

type Aim = ([Option<String>; 2], [Option<Position>; 2], Option<Point>);

fn aim(model: &Model, member: &Record) -> Aim {
    let find = |id: &str| model.get(id);
    let own = located(find, member);
    let nodes = ["from_node", "to_node"].map(|key| own.text(key).map(String::from));
    let places = nodes
        .each_ref()
        .map(|id| id.as_deref().and_then(find).map(position));
    (nodes, places, reference(member))
}

// Why: A move may turn nothing yet. The next turn starts from it, and a pipe can join the node later.
pub(in crate::editor) fn turned(before: &Model, after: &Model) -> BTreeSet<String> {
    let turned = after.records().records.iter().filter(|row| {
        let Some(old) = before.get(&row.id) else {
            return false;
        };
        match row.kind.as_str() {
            "node" => {
                ["x", "y", "z"]
                    .iter()
                    .any(|key| old.quantity(key) != row.quantity(key))
                    && position(old) != position(row)
            }
            kind if kind == "pipe" || is_component(kind) => aim(before, old) != aim(after, row),
            _ => false,
        }
    });
    turned.map(|row| row.id.clone()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct Reliance {
    pub weight: String,
    pub pipe: String,
    aim: Aim,
}

impl Reliance {
    pub(in crate::editor) fn on(&self, moved: &BTreeSet<String>) -> bool {
        moved.contains(&self.pipe) || self.aim.0.iter().flatten().any(|id| moved.contains(id))
    }
}

pub(in crate::editor) fn relied<'i>(
    before: &Model,
    after: &Model,
    ids: impl Iterator<Item = &'i &'i str>,
) -> Vec<Reliance> {
    let values = |row: Option<&Record>| {
        let fields = row.map(|r| r.fields.iter());
        let entered =
            fields.map(|f| f.filter_map(|(k, v)| Some((k.clone(), v.entered.clone()?.value))));
        entered.map(|f| f.collect::<Vec<_>>())
    };
    let mut found = Vec::new();
    for id in ids {
        let rows = [before, after].map(|model| (model, model.get(id)));
        // Why: A note or a confirmation says nothing about where the weight points.
        if values(rows[0].1) == values(rows[1].1) {
            continue;
        }
        for (model, row) in rows {
            // Why: A bare force in model axes stays true wherever its pipe points.
            let row = row
                .filter(|r| explicit_weight(r) && (offset(r) || r.text("axes") == Some("local")));
            let member = row.and_then(|r| model.get(r.text("element")?));
            found.extend(member.map(|member| Reliance {
                weight: id.to_string(),
                pipe: member.id.clone(),
                aim: aim(model, member),
            }));
        }
    }
    found
}

fn offset(row: &Record) -> bool {
    let arm = [
        ("moment", Dimension::Moment),
        ("eccentricity", Dimension::Length),
    ];
    arm.iter()
        .any(|(name, dimension)| acts(row, name, *dimension).unwrap_or(true))
}

// Why: Local y places the arc of a bend. An offset or couple stays where it was stated, so name it.
pub(in crate::editor) fn swung(before: &Model, after: &Model) -> Vec<String> {
    let side = |model: &Model, bend: &Record| {
        let chord = span(&ends(|id| after.get(id), bend).ok()?).ok()?;
        Some(frame(chord, reference(model.get(&bend.id)?)?)?[1])
    };
    let rows = after.records().records.iter();
    let weights = rows.filter(|row| {
        let bend = row.text("element").and_then(|id| after.get(id));
        let bend = bend.filter(|r| r.kind == "bend" && explicit_weight(row) && offset(row));
        let sides = bend.and_then(|bend| side(before, bend).zip(side(after, bend)));
        sides.is_some_and(|(old, new)| !near(old, new))
    });
    weights.map(|row| row.id.clone()).collect()
}
