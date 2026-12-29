//! Keep entered units while moving points, polar vectors and axial vectors.
use super::{selection::Join, Values};
use crate::editor::creation;
use crate::geometry_operations::{convert, scale, sub, Transform};
use crate::load_state_authoring::explicit_weight;
use open_pipe_stress_canonical_json::model::{Datum, Model, Quantity, Record};
use open_pipe_stress_units::Dimension;
use serde_json::Value;

pub(super) type Point = [f64; 3];

// Why: A half-turn can leave a small transverse component on a reversed axis.
pub(super) const AXIS_ROUNDOFF: f64 = 64. * f64::EPSILON;

fn in_units(value: f64, from: &str, to: &str, dimension: Dimension) -> Result<f64, String> {
    let measured = convert(value, from, to, dimension).map_err(|e| e.message)?;
    if measured == 0. && value != 0. {
        return Err(format!(
            "Conversion from {from} to {to} loses a nonzero component"
        ));
    }
    Ok(measured)
}

pub(super) fn named(row: &Record) -> String {
    match row.text("element") {
        Some(pipe) => format!("{} on {pipe}", row.id),
        None => row.id.clone(),
    }
}

fn put(values: &mut Values, key: &str, number: f64, unit: &str) {
    values.insert(
        key.into(),
        Datum::Quantity(Quantity {
            value: number,
            unit: unit.into(),
        }),
    );
}

pub(super) struct Measured<'r> {
    keys: [String; 3],
    quantities: [Option<&'r Quantity>; 3],
    common: &'r str,
    pub vector: Point,
}

pub(super) fn measured<'r>(
    row: &'r Record,
    name: &str,
    dimension: Dimension,
) -> Result<Option<Measured<'r>>, String> {
    let keys = ["x", "y", "z"].map(|a| {
        if name.is_empty() {
            a.to_string()
        } else {
            format!("{name}_{a}")
        }
    });
    let quantities = keys.each_ref().map(|key| row.quantity(key));
    let Some(first) = quantities.iter().flatten().next() else {
        return Ok(None);
    };
    let common = &first.unit;
    let mut vector = [0.; 3];
    for (i, component) in quantities.iter().enumerate() {
        if let Some(q) = component {
            vector[i] = in_units(q.value, &q.unit, common, dimension)
                .map_err(|reason| format!("{}: {reason}", named(row)))?;
        }
    }
    Ok(Some(Measured {
        keys,
        quantities,
        common,
        vector,
    }))
}

pub(super) fn map_vector(
    row: &Record,
    values: &mut Values,
    name: &str,
    dimension: Dimension,
    map: impl FnOnce(Point) -> Result<Point, String>,
) -> Result<(), String> {
    let Some(before) = measured(row, name, dimension)? else {
        return Ok(());
    };
    let after = map(before.vector)?;
    for i in 0..3 {
        if after[i] != before.vector[i] {
            let unit = before.quantities[i].map_or(before.common, |q| &q.unit);
            put(
                values,
                &before.keys[i],
                in_units(after[i], before.common, unit, dimension)
                    .map_err(|reason| format!("{}: {reason}", named(row)))?,
                unit,
            );
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Motion<'a> {
    description: &'a Value,
    movement: Transform,
    pub(super) join: Option<&'a Join>,
}

impl<'a> Motion<'a> {
    pub(super) fn resolve(description: &'a Value, join: Option<&'a Join>) -> Result<Self, String> {
        let movement = Transform::parse(description, "m").map_err(|e| e.message)?;
        let raw = if let Transform::Translate(_) = movement {
            &description["translation"]
        } else {
            &description["origin"]
        };
        for key in ["x", "y", "z"] {
            in_units(
                raw[key].as_f64().unwrap(),
                raw["unit"].as_str().unwrap(),
                "m",
                Dimension::Length,
            )?;
        }
        if let Transform::Rotate { angle, .. } = movement {
            if angle == 0. && description["angle"]["value"].as_f64() != Some(0.) {
                return Err("The angle underflows in radians".into());
            }
        }
        Ok(Self {
            description,
            movement,
            join,
        })
    }

    pub(super) fn check_join(&self, model: &Model) -> Result<(), String> {
        let Some(join) = self.join else { return Ok(()) };
        let source = model.get(&join.source).unwrap();
        let target = model.get(&join.target).unwrap();
        let original = creation::position(source)?;
        creation::position(target)?;
        let axes = ["x", "y", "z"];
        let requested = self.landed(&axes.map(|key| source.quantity(key).unwrap().clone()))?;
        let rotation = if let Transform::Rotate { origin, .. } = self.movement {
            Some(origin)
        } else {
            None
        };
        let input = if self.translated() {
            &self.description["translation"]
        } else {
            &self.description["origin"]
        };
        let converted = axes.iter().enumerate().any(|(i, key)| {
            let unit = &requested[i].unit;
            *unit != target.quantity(key).unwrap().unit
                || (!self.fixed(i) && input["unit"] != *unit)
        });
        let mut error = 0_f64;
        let mut reference = [0.; 3];
        for (i, key) in axes.into_iter().enumerate() {
            let q = &requested[i];
            let held = target.quantity(key).unwrap();
            if rotation.is_none() && !converted && q.value != held.value {
                return Err(format!(
                    "The transformed node {} does not reach {}. Expected {key} = {} {}, found {} {}. This coordinate must match exactly",
                    source.id, target.id, q.value, q.unit, held.value, held.unit
                ));
            }
            reference[i] = in_units(q.value, &q.unit, "m", Dimension::Length)?;
            error = error.hypot(creation::separation(q, held, "m")?);
        }
        // Why: Scale the coordinates before taking the norm so even the largest finite positions have a finite bound.
        let allowance = |point: Point| {
            point
                .into_iter()
                .fold(0_f64, |r, n| r.hypot(n * (64. * f64::EPSILON)))
        };
        let limit = allowance(original)
            .max(allowance(reference))
            .max(rotation.map_or(0., allowance));
        if error > limit {
            return Err(format!(
                "The transformed node {} does not reach {}. The difference is {error} m and the rounding limit is {limit} m",
                source.id, target.id
            ));
        }
        Ok(())
    }

    pub(super) fn translated(&self) -> bool {
        if let Transform::Translate(_) = self.movement {
            true
        } else {
            false
        }
    }

    pub(super) fn reflected(&self) -> bool {
        if let Transform::Mirror { .. } = self.movement {
            true
        } else {
            false
        }
    }

    // Why: Subtracting and adding a distant pivot can erase a small unchanged coordinate.
    fn fixed(&self, i: usize) -> bool {
        match self.movement {
            Transform::Translate(offset) => offset[i] == 0.,
            Transform::Mirror { normal, .. } => normal[i] == 0.,
            Transform::Rotate { axis, angle, .. } => {
                angle == 0. || axis.iter().enumerate().all(|(j, v)| j == i || *v == 0.)
            }
        }
    }

    pub(super) fn still(&self) -> bool {
        (0..3).all(|i| self.fixed(i))
    }

    pub(super) fn displacement(&self, node: &[Quantity; 3]) -> Result<Point, String> {
        let raw = if self.translated() {
            &self.description["translation"]
        } else {
            &self.description["origin"]
        };
        let source = raw["unit"].as_str().unwrap();
        let length = |value, from: &str, to: &str| {
            convert(value, from, to, Dimension::Length).map_err(|e| e.message)
        };
        let mut arm = [0.; 3];
        for (i, (key, q)) in ["x", "y", "z"].into_iter().zip(node).enumerate() {
            let entered = raw[key].as_f64().unwrap();
            arm[i] = if self.translated() {
                length(entered, source, "m")?
            } else {
                // Why: Only the distance from the pivot matters, however far both are from the origin.
                length(q.value - length(entered, source, &q.unit)?, &q.unit, "m")?
            };
        }
        if self.translated() {
            return Ok(arm);
        }
        Ok(sub(self.direction(arm, false, false), arm))
    }

    pub(super) fn landed(&self, node: &[Quantity; 3]) -> Result<[Quantity; 3], String> {
        let mut changes = Values::new();
        self.place(node.each_ref(), &mut changes)?;
        let mut after = node.clone();
        for (key, q) in ["x", "y", "z"].into_iter().zip(&mut after) {
            if let Some(Datum::Quantity(moved)) = changes.remove(key) {
                *q = moved;
            }
        }
        Ok(after)
    }

    fn position(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        creation::position(row)?;
        self.place(
            ["x", "y", "z"].map(|name| row.quantity(name).unwrap()),
            values,
        )
    }

    fn place(&self, lengths: [&Quantity; 3], values: &mut Values) -> Result<(), String> {
        let keys = ["x", "y", "z"];
        if let Transform::Translate(_) = self.movement {
            let offset = &self.description["translation"];
            let unit = offset["unit"].as_str().unwrap();
            for (i, (key, q)) in keys.into_iter().zip(lengths).enumerate() {
                let step = in_units(
                    offset[key].as_f64().unwrap(),
                    unit,
                    &q.unit,
                    Dimension::Length,
                )?;
                if !self.fixed(i) {
                    put(values, key, q.value + step, &q.unit);
                }
            }
            return Ok(());
        }
        let [x, y, z] = lengths;
        let (transform, before, unit) = if let Transform::Mirror { normal, .. } = self.movement {
            // Why: A fixed coordinate in a different unit must not force a round trip through metres.
            let raw = &self.description["origin"];
            let mut active = (0..3).filter(|&i| normal[i] != 0.);
            let first = lengths[active.next().unwrap()].unit.as_str();
            let unit = if active.all(|i| lengths[i].unit == first) {
                first
            } else {
                "m"
            };
            let mut origin = [0.; 3];
            let mut point = [0.; 3];
            for (i, q) in lengths.iter().enumerate() {
                if normal[i] != 0. {
                    point[i] = in_units(q.value, &q.unit, unit, Dimension::Length)?;
                    origin[i] = in_units(
                        raw[keys[i]].as_f64().unwrap(),
                        raw["unit"].as_str().unwrap(),
                        unit,
                        Dimension::Length,
                    )?;
                }
            }
            (Transform::Mirror { normal, origin }, point, unit)
        } else if x.unit == y.unit && x.unit == z.unit {
            (
                Transform::parse(self.description, &x.unit).map_err(|e| e.message)?,
                lengths.map(|q| q.value),
                x.unit.as_str(),
            )
        } else {
            let mut metres = [0.; 3];
            for (value, q) in metres.iter_mut().zip(lengths) {
                *value = in_units(q.value, &q.unit, "m", Dimension::Length)?;
            }
            (self.movement, metres, "m")
        };
        let after = transform.point(before);
        for (i, q) in lengths.into_iter().enumerate() {
            if !self.fixed(i) && before[i] != after[i] {
                let value = in_units(after[i], unit, &q.unit, Dimension::Length)?;
                put(values, keys[i], value, &q.unit);
            }
        }
        Ok(())
    }

    pub(super) fn direction(&self, v: Point, local: bool, axial: bool) -> Point {
        if local {
            // Why: Rebuilding a right-handed local frame after reflection reverses its third axis.
            if self.reflected() {
                if axial {
                    [-v[0], -v[1], v[2]]
                } else {
                    [v[0], v[1], -v[2]]
                }
            } else {
                v
            }
        } else {
            let mut moved = self.movement.direction(v);
            // Why: Recomputing an invariant component can round it and lose its original source.
            for i in 0..3 {
                if self.fixed(i) {
                    moved[i] = v[i];
                }
            }
            if axial && self.reflected() {
                scale(moved, -1.)
            } else {
                moved
            }
        }
    }

    fn vector(
        &self,
        row: &Record,
        values: &mut Values,
        name: &str,
        dimension: Dimension,
        local: bool,
        axial: bool,
    ) -> Result<(), String> {
        map_vector(row, values, name, dimension, |v| {
            Ok(self.direction(v, local, axial))
        })
    }

    fn named_axis(&self, label: &str) -> Result<(String, bool), String> {
        let (kind, coordinate) = label.split_at(1);
        let basis = match coordinate {
            "X" => [1., 0., 0.],
            "Y" => [0., 1., 0.],
            _ => [0., 0., 1.],
        };
        let direction = self.direction(basis, false, kind == "R");
        let mut principal = direction
            .iter()
            .enumerate()
            .filter(|(_, component)| component.abs() > AXIS_ROUNDOFF);
        let (index, coordinate) = principal.next().unwrap();
        if principal.next().is_some() {
            return Err(format!(
                "Cannot express the transformed {label} as one signed model axis"
            ));
        }
        let reversed = coordinate.is_sign_negative();
        let prefix = match (kind, reversed) {
            ("+", true) | ("-", false) => "-",
            ("-", true) => "+",
            _ => kind,
        };
        Ok((format!("{}{}", prefix, ["X", "Y", "Z"][index]), reversed))
    }

    fn support(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        let directed = crate::editor::support::direction(row)?;
        let family = row.text("family").unwrap_or_default();
        if let Some(key) = row.text("stiffness_axis") {
            let (axis, reversed) = self.named_axis(key)?;
            if reversed
                && !directed
                && ["variable_spring_hanger", "spring_hanger"].contains(&family)
            {
                return Err(format!(
                    "{} cannot reverse spring preload on an unsigned hanger axis",
                    row.id
                ));
            }
            if key != axis {
                values.insert("stiffness_axis".into(), Datum::Text(axis));
            }
        }
        let Some(axes) = row.list("restraints") else {
            return Ok(());
        };
        let mut mapped = axes.to_vec();
        let opposite = match row.text("sense") {
            Some("positive") => Some("negative"),
            Some("negative") => Some("positive"),
            _ => None,
        };
        let restraint = |axis: &str| -> Result<_, String> {
            let (name, reversed) = self.named_axis(axis)?;
            if reversed && !directed && family == "constant_effort_support" {
                return Err(format!(
                    "{} cannot reverse a positive constant effort on an unsigned restraint",
                    row.id
                ));
            }
            Ok((name, reversed))
        };
        if let Some(reverse) = opposite.filter(|_| !directed) {
            let mut sense = None;
            for (index, axis) in axes.iter().enumerate() {
                let (name, reversed) = restraint(axis)?;
                if sense
                    .replace(reversed)
                    .is_some_and(|previous| previous != reversed)
                {
                    return Err(format!(
                        "{} would need a different sense on each axis",
                        row.id
                    ));
                }
                mapped[index] = name;
            }
            if sense == Some(true) {
                values.insert("sense".into(), Datum::Text(reverse.into()));
            }
        } else {
            for group in [["UX", "UY", "UZ"], ["RX", "RY", "RZ"]] {
                let present: Vec<_> = axes
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| group.contains(&a.as_str()))
                    .collect();
                match present.as_slice() {
                    [(index, axis)] => {
                        mapped[*index] = restraint(axis)?.0;
                    }
                    [(i, _), (j, _)] => {
                        // Why: Two restrained axes still describe a plane when the basis rotates within it.
                        let normal = group
                            .iter()
                            .find(|key| !axes.iter().any(|a| a == **key))
                            .unwrap();
                        let (moved, _) = self.named_axis(normal)?;
                        if moved != *normal {
                            let mut others = group.into_iter().filter(|k| *k != moved);
                            for slot in [*i, *j] {
                                mapped[slot] = others.next().unwrap().into();
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if mapped != axes {
            values.insert("restraints".into(), Datum::List(mapped));
        }
        Ok(())
    }

    fn frame(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        for suffix in ["x", "y", "z"] {
            let keys = ["x", "y", "z"].map(|axis| format!("{axis}{suffix}"));
            let entry = |key: &str| {
                creation::normalized(row, key, Dimension::Dimensionless, creation::Range::Signed)
            };
            let vector = [entry(&keys[0])?, entry(&keys[1])?, entry(&keys[2])?];
            let transformed = self.direction(vector, false, suffix == "z");
            for ((key, old), value) in keys.iter().zip(vector).zip(transformed) {
                if old != value {
                    put(values, key, value, "1");
                }
            }
        }
        Ok(())
    }

    fn reflect_work(row: &Record, values: &mut Values) {
        // Why: In the new local frame the work matrix changes by the signs of both coordinates.
        let negative = ["tz", "rx", "ry"];
        for key in row.fields.keys() {
            if let Some(pair) = key.strip_prefix("work_") {
                let (a, b) = pair.split_once('_').unwrap();
                if negative.contains(&a) != negative.contains(&b) {
                    let q = row.quantity(key).unwrap();
                    if q.value != 0. {
                        put(values, key, -q.value, &q.unit);
                    }
                }
            }
        }
    }

    pub(super) fn values(&self, model: &Model, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        if row.kind == "node"
            || (row.kind == "end" && ["x", "y", "z"].iter().any(|key| row.entered(key).is_some()))
        {
            self.position(row, &mut changes)?;
        }
        if explicit_weight(row) {
            return super::weight::attached(self, model, row);
        }
        if self.translated() {
            return Ok(changes);
        }
        use Dimension::{
            Acceleration, Angle, Dimensionless, Force, ForcePerLength, Length, Moment,
        };
        let local = row.text("axes") == Some("local");
        let groups: &[(&str, Dimension, bool, bool)] = match row.kind.as_str() {
            kind if kind == "pipe" || crate::editor::component::is_component(kind) => {
                if !self.still() {
                    for key in ["offset", "centre_of_gravity", "eccentric_offset"] {
                        crate::editor::component::vector(row, key, false)?;
                    }
                }
                if let Some(axis) = row.text("added_weight_axis") {
                    let (rotated, _) = self
                        .named_axis(axis)
                        .map_err(|reason| format!("Added weight on {}: {reason}", row.id))?;
                    if rotated != axis {
                        changes.insert("added_weight_axis".into(), Datum::Text(rotated));
                    }
                }
                if row.kind == "expansion_joint" {
                    if self.reflected() {
                        Self::reflect_work(row, &mut changes);
                    }
                    for (key, basis, axial) in [
                        ("end_i_offset", Length, false),
                        ("end_j_offset", Length, false),
                        ("reference_translation", Length, false),
                        ("reference_rotation", Angle, true),
                    ] {
                        self.vector(row, &mut changes, key, basis, true, axial)?;
                    }
                }
                &[
                    ("local_y", Dimensionless, false, false),
                    ("offset", Length, false, false),
                    ("eccentric_offset", Length, false, false),
                    ("centre_of_gravity", Length, false, false),
                ]
            }
            "support" => {
                self.support(row, &mut changes)
                    .map_err(|reason| format!("Support {}: {reason}", row.id))?;
                &[("direction", Dimensionless, false, false)]
            }
            "point_load" | "occasional_load" => &[
                ("force", Force, local, false),
                ("moment", Moment, local, true),
                ("eccentricity", Length, local, false),
            ],
            "distributed_load" => &[("", ForcePerLength, local, false)],
            "imposed_motion" => &[
                ("movement", Length, false, false),
                ("rotation", Angle, false, true),
            ],
            "seismic_load" => &[
                ("acceleration", Acceleration, false, false),
                ("g", Dimensionless, false, false),
            ],
            "wind_load" => &[("direction", Dimensionless, false, false)],
            "joint_axes" => {
                self.frame(row, &mut changes)?;
                &[]
            }
            "tie_rod" => &[
                ("offset_i", Length, true, false),
                ("offset_j", Length, true, false),
            ],
            _ => &[],
        };
        for &(key, basis, relative, axial) in groups {
            self.vector(row, &mut changes, key, basis, relative, axial)?;
        }
        Ok(changes)
    }
}
