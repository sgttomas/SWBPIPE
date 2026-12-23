//! Keep entered units while moving points, polar vectors and axial vectors.
use super::Values;
use crate::editor::creation;
use crate::geometry_operations::{convert, scale, sub, Transform};
use crate::load_state_authoring::explicit_weight;
use open_pipe_stress_canonical_json::model::{Datum, Model, Quantity, Record};
use open_pipe_stress_frame_kernel::FrameOrientation;
use open_pipe_stress_units::Dimension;
use serde_json::Value;

type Point = [f64; 3];

// Allow the same roundoff when recognizing a signed direction after a turn or reflection.
const AXIS_ROUNDOFF: f64 = 64. * f64::EPSILON;

fn in_units(value: f64, from: &str, to: &str, dimension: Dimension) -> Result<f64, String> {
    let measured = convert(value, from, to, dimension).map_err(|e| e.message)?;
    if measured == 0. && value != 0. {
        return Err(format!(
            "Conversion from {from} to {to} loses a nonzero component"
        ));
    }
    Ok(measured)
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

#[derive(Clone, Copy)]
pub(in crate::editor) struct Motion<'a> {
    description: &'a Value,
    movement: Transform,
}

impl<'a> Motion<'a> {
    pub(super) fn resolve(description: &'a Value) -> Result<Self, String> {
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
        })
    }

    fn translated(&self) -> bool {
        if let Transform::Translate(_) = self.movement {
            true
        } else {
            false
        }
    }

    fn reflected(&self) -> bool {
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

    fn position(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        let metres = creation::position(row)?;
        let keys = ["x", "y", "z"];
        let lengths = keys.map(|name| row.quantity(name).unwrap());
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
        let (transform, before, unit) = if x.unit == y.unit && x.unit == z.unit {
            (
                Transform::parse(self.description, &x.unit).map_err(|e| e.message)?,
                lengths.map(|q| q.value),
                x.unit.as_str(),
            )
        } else {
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

    fn direction(&self, v: Point, local: bool, axial: bool) -> Point {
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
        Self::map_vector(row, values, name, dimension, |v| {
            Ok(self.direction(v, local, axial))
        })
    }

    fn map_vector(
        row: &Record,
        values: &mut Values,
        name: &str,
        dimension: Dimension,
        map: impl FnOnce(Point) -> Result<Point, String>,
    ) -> Result<(), String> {
        let keys = ["x", "y", "z"].map(|a| {
            if name.is_empty() {
                a.to_string()
            } else {
                format!("{name}_{a}")
            }
        });
        let quantities = keys.each_ref().map(|key| row.quantity(key));
        let Some(first) = quantities.iter().flatten().next() else {
            return Ok(());
        };
        let common = &first.unit;
        let mut before = [0.; 3];
        for (i, component) in quantities.iter().enumerate() {
            if let Some(q) = component {
                before[i] = in_units(q.value, &q.unit, common, dimension)?;
            }
        }
        let after = map(before)?;
        for i in 0..3 {
            if after[i] != before[i] {
                let unit = quantities[i].map_or(common, |q| &q.unit);
                put(
                    values,
                    &keys[i],
                    in_units(after[i], common, unit, dimension)?,
                    unit,
                );
            }
        }
        Ok(())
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

    // Why: A reversal still keeps gravity parallel to its original axis, so the lost arm component has no effect.
    fn gravity_sign(&self, model: &Model) -> Option<f64> {
        let up = model.records().project.text("up")?;
        let (moved, reversed) = self.named_axis(up).ok()?;
        (moved[1..] == up[1..]).then_some(if reversed { -1. } else { 1. })
    }

    fn axial_sign(&self, chord: Point) -> Option<f64> {
        let length = chord[0].hypot(chord[1]).hypot(chord[2]);
        if !length.is_finite() || length == 0. {
            return None;
        }
        let axis = chord.map(|distance| distance / length);
        let moved = self.direction(axis, false, false);
        [1., -1.]
            .into_iter()
            .find(|sign| (0..3).all(|i| (moved[i] - sign * axis[i]).abs() <= AXIS_ROUNDOFF))
    }

    fn local_weight(&self, model: &Model, row: &Record, force: Point) -> Result<Point, String> {
        if force == [0.; 3] {
            return Ok(force);
        }
        let member = row
            .text("element")
            .and_then(|id| model.get(id))
            .ok_or_else(|| format!("Local weight {} needs a member", row.id))?;
        let endpoint = |key| {
            let node = member
                .text(key)
                .and_then(|id| model.get(id))
                .ok_or_else(|| format!("Weight {} needs {}.{}", row.id, member.id, key))?;
            creation::position(node)
        };
        let chord = sub(endpoint("to_node")?, endpoint("from_node")?);
        let [Some(x), Some(y), Some(z)] =
            ["local_y_x", "local_y_y", "local_y_z"].map(|key| member.quantity(key))
        else {
            // Why: Changing up leaves entered loads untouched. Without local y, only
            // a purely axial force on the same line has a known direction in both frames.
            if force[1] == 0. && force[2] == 0. {
                if let Some(sign) = self.axial_sign(chord) {
                    return Ok([sign * force[0], 0., 0.]);
                }
            }
            return Err(format!(
                "Weight {} needs the local y reference on {} to keep its force fixed in model axes",
                row.id, member.id
            ));
        };
        let axes =
            FrameOrientation::from_x_axis_and_y_reference(chord, [x.value, y.value, z.value])
                .map_err(|e| {
                    format!(
                        "Weight {} needs a valid local frame on {}: {e:?}",
                        row.id, member.id
                    )
                })?
                .local_axes;
        // Why: The entered force stays fixed while the member's right-handed basis moves.
        let global: Point = std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * force[j]).sum());
        Ok(std::array::from_fn(|i| {
            let moved = self.direction(axes[i], false, i == 2);
            if moved == axes[i] {
                force[i]
            } else {
                (0..3).map(|j| moved[j] * global[j]).sum()
            }
        }))
    }

    fn weight(&self, model: &Model, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        if (0..3).all(|i| self.fixed(i)) {
            return Ok(changes);
        }
        let local = match row.text("axes") {
            Some("model") => false,
            Some("local") => true,
            _ => return Err(format!("Weight {} needs model or local axes", row.id)),
        };
        if row.kind == "point_load" {
            Self::map_vector(row, &mut changes, "moment", Dimension::Moment, |couple| {
                if couple == [0.; 3] {
                    return Ok(couple);
                }
                // Why: A stored couple loses the component of its source arm parallel to gravity.
                let sign = self.gravity_sign(model).ok_or_else(|| {
                    let reason = if model.records().project.text("up").is_none() {
                        "the project up direction is missing"
                    } else {
                        "the transform tilts its unknown moment arm relative to gravity"
                    };
                    format!(
                        "Cannot transform weight couple {} because {reason}. Enter the force at a known offset",
                        row.id
                    )
                })?;
                Ok(scale(self.direction(couple, local, true), sign))
            })?;
            self.vector(
                row,
                &mut changes,
                "eccentricity",
                Dimension::Length,
                local,
                false,
            )?;
        }
        if local {
            let (key, dimension) = if row.kind == "point_load" {
                ("force", Dimension::Force)
            } else {
                ("", Dimension::ForcePerLength)
            };
            Self::map_vector(row, &mut changes, key, dimension, |v| {
                self.local_weight(model, row, v)
            })?;
        }
        Ok(changes)
    }

    pub(super) fn values(&self, model: &Model, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        if row.kind == "node"
            || (row.kind == "end" && ["x", "y", "z"].iter().any(|key| row.entered(key).is_some()))
        {
            self.position(row, &mut changes)?;
        }
        if self.translated() {
            return Ok(changes);
        }
        if explicit_weight(row) {
            return self.weight(model, row);
        }
        use Dimension::{
            Acceleration, Angle, Dimensionless, Force, ForcePerLength, Length, Moment,
        };
        let local = row.text("axes") == Some("local");
        let groups: &[(&str, Dimension, bool, bool)] = match row.kind.as_str() {
            "pipe" | "expansion_joint" => {
                if let Some(axis) = row.text("added_weight_axis") {
                    let (rotated, _) = self.named_axis(axis)?;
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
                    ("centre_of_gravity", Length, false, false),
                ]
            }
            "support" => {
                self.support(row, &mut changes)?;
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
