//! Keep entered units while moving points, polar vectors and axial vectors.
use super::Values;
use crate::editor::creation;
use crate::geometry_operations::{convert, scale, Transform};
use open_pipe_stress_canonical_json::model::{Datum, Quantity, Record};
use open_pipe_stress_units::Dimension;
use serde_json::Value;

type Point = [f64; 3];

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

pub(super) struct Motion<'a> {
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

    fn position(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        creation::position(row)?;
        let keys = ["x", "y", "z"];
        let lengths = keys.map(|name| row.quantity(name).unwrap());
        let common = &lengths[0].unit;
        let transform = Transform::parse(self.description, common).map_err(|e| e.message)?;
        let lengths_in = |q: &Quantity| in_units(q.value, &q.unit, common, Dimension::Length);
        let before = [
            lengths_in(lengths[0])?,
            lengths_in(lengths[1])?,
            lengths_in(lengths[2])?,
        ];
        let after = transform.point(before);
        for (i, q) in lengths.iter().enumerate() {
            if before[i] != after[i] {
                let value = in_units(after[i], common, &q.unit, Dimension::Length)?;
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
            let moved = self.movement.direction(v);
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
        let after = self.direction(before, local, axial);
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
        let index = direction
            .iter()
            .position(|v| v.abs() > 64. * f64::EPSILON)
            .unwrap();
        if direction
            .iter()
            .filter(|v| v.abs() > 64. * f64::EPSILON)
            .count()
            != 1
        {
            return Err(format!(
                "Cannot express the transformed {label} as one signed model axis"
            ));
        }
        let reversed = direction[index] < 0.;
        let prefix = match (kind, reversed) {
            ("+", true) | ("-", false) => "-",
            ("-", true) => "+",
            _ => kind,
        };
        Ok((format!("{}{}", prefix, ["X", "Y", "Z"][index]), reversed))
    }

    fn support(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        self.vector(
            row,
            values,
            "direction",
            Dimension::Dimensionless,
            false,
            false,
        )?;
        if let Some(key) = row.text("stiffness_axis") {
            values.insert(
                "stiffness_axis".into(),
                Datum::Text(self.named_axis(key)?.0),
            );
        }
        let Some(axes) = row.list("restraints") else {
            return Ok(());
        };
        let mut mapped = axes.to_vec();
        for group in [["UX", "UY", "UZ"], ["RX", "RY", "RZ"]] {
            let present: Vec<_> = axes
                .iter()
                .enumerate()
                .filter(|(_, a)| group.contains(&a.as_str()))
                .collect();
            match present.as_slice() {
                [(index, axis)] => {
                    let (name, reversed) = self.named_axis(axis)?;
                    mapped[*index] = name;
                    if reversed && axes.len() == 1 && row.entered("direction_x").is_none() {
                        let sense = match row.text("sense") {
                            Some("positive") => Some("negative"),
                            Some("negative") => Some("positive"),
                            _ => None,
                        };
                        if let Some(answer) = sense {
                            values.insert("sense".into(), Datum::Text(answer.into()));
                        }
                    }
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
            for (key, value) in keys.iter().zip(transformed) {
                put(values, key, value, "1");
            }
        }
        Ok(())
    }

    fn connector(&self, row: &Record, values: &mut Values) -> Result<(), String> {
        for key in ["end_i_offset", "end_j_offset", "reference_translation"] {
            self.vector(row, values, key, Dimension::Length, true, false)?;
        }
        self.vector(
            row,
            values,
            "reference_rotation",
            Dimension::Angle,
            true,
            true,
        )?;
        if self.reflected() {
            // Why: In the new local frame the work matrix changes by the signs of both coordinates.
            let negative = ["tz", "rx", "ry"];
            for (key, _) in row.fields.range("work_".to_owned()..) {
                if let Some(pair) = key.strip_prefix("work_") {
                    let (a, b) = pair.split_once('_').unwrap();
                    if negative.contains(&a) != negative.contains(&b) {
                        let q = row.quantity(key).unwrap();
                        put(values, key, -q.value, &q.unit);
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn values(&self, row: &Record) -> Result<Values, String> {
        let mut changes = Values::new();
        if row.kind == "node"
            || (row.kind == "end" && ["x", "y", "z"].iter().any(|key| row.entered(key).is_some()))
        {
            self.position(row, &mut changes)?;
        }
        if self.translated() {
            return Ok(changes);
        }
        let local = row.text("axes") == Some("local");
        match row.kind.as_str() {
            "pipe" | "expansion_joint" => {
                self.vector(
                    row,
                    &mut changes,
                    "local_y",
                    Dimension::Dimensionless,
                    false,
                    false,
                )?;
                for key in ["offset", "centre_of_gravity"] {
                    self.vector(row, &mut changes, key, Dimension::Length, false, false)?;
                }
                if let Some(axis) = row.text("added_weight_axis") {
                    changes.insert(
                        "added_weight_axis".into(),
                        Datum::Text(self.named_axis(axis)?.0),
                    );
                }
                if row.kind == "expansion_joint" {
                    self.connector(row, &mut changes)?;
                }
            }
            "support" => self.support(row, &mut changes)?,
            "point_load" | "occasional_load" => {
                self.vector(row, &mut changes, "force", Dimension::Force, local, false)?;
                self.vector(row, &mut changes, "moment", Dimension::Moment, local, true)?;
                self.vector(
                    row,
                    &mut changes,
                    "eccentricity",
                    Dimension::Length,
                    local,
                    false,
                )?;
            }
            "distributed_load" => self.vector(
                row,
                &mut changes,
                "",
                Dimension::ForcePerLength,
                local,
                false,
            )?,
            "imposed_motion" => {
                self.vector(
                    row,
                    &mut changes,
                    "movement",
                    Dimension::Length,
                    false,
                    false,
                )?;
                self.vector(row, &mut changes, "rotation", Dimension::Angle, false, true)?;
            }
            "seismic_load" => {
                self.vector(
                    row,
                    &mut changes,
                    "acceleration",
                    Dimension::Acceleration,
                    false,
                    false,
                )?;
                self.vector(
                    row,
                    &mut changes,
                    "g",
                    Dimension::Dimensionless,
                    false,
                    false,
                )?;
            }
            "wind_load" => self.vector(
                row,
                &mut changes,
                "direction",
                Dimension::Dimensionless,
                false,
                false,
            )?,
            "joint_axes" => self.frame(row, &mut changes)?,
            "tie_rod" => {
                for key in ["offset_i", "offset_j"] {
                    self.vector(row, &mut changes, key, Dimension::Length, true, false)?;
                }
            }
            _ => {}
        }
        Ok(changes)
    }
}
