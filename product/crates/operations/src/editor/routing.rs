//! Reconnect one end or trim two incident straight pipes to a circular bend.
use super::{
    catalogue::identified, choices::target, component, creation, fields, record, source,
    write_fields, Values,
};
use crate::bend_authoring::{norm, sub, tangent_slope, unit, valid_turn, ANGLE_MATCH};
use crate::geometry_operations::convert;
use open_pipe_stress_canonical_json::model::{
    Author, Datum, Draft, Entry, Model, Quantity, Record,
};
use open_pipe_stress_product_physics::{arc_geometry, kink, TANGENCY_TOLERANCE_RAD};
use open_pipe_stress_units::Dimension;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Point = [f64; 3];
type Written = BTreeMap<String, Entry>;

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum PipeEnd {
    From,
    To,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub end: PipeEnd,
    pub previous: String,
    pub node: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_y: Option<Point>,
}

fn quantity(value: f64, unit: &str) -> Datum {
    Datum::Quantity(Quantity {
        value,
        unit: unit.into(),
    })
}

fn reference(values: &mut Values, y: Point) {
    for (key, axis) in ["local_y_x", "local_y_y", "local_y_z"].into_iter().zip(y) {
        values.insert(key.into(), quantity(axis, "1"));
    }
}

impl Connection {
    pub(super) fn check(&self) -> Result<(), String> {
        if !identified(&self.previous) || !identified(&self.node) {
            return Err("Name the original and destination nodes".into());
        }
        if self.previous == self.node {
            return Err(format!("The pipe already ends at {}", self.node));
        }
        Ok(())
    }

    pub(super) fn reconnect(
        &self,
        data: &mut Draft,
        id: &str,
        author: Author,
    ) -> Result<Written, String> {
        for row in &data.records {
            if row.text("replaces_span") == Some(id)
                || row
                    .list("members")
                    .is_some_and(|ids| ids.iter().any(|s| s == id))
            {
                return Err(format!("Release {} from {id} before reconnecting", row.id));
            }
            if row.kind == "end"
                && row.text("element") == Some(id)
                && row.text("node") == Some(&self.previous)
            {
                return Err(format!(
                    "{} still locates the end at {}",
                    row.id, self.previous
                ));
            }
        }
        let pipe = target(data, id, "pipe")?;
        let key = match self.end {
            PipeEnd::From => "from_node",
            PipeEnd::To => "to_node",
        };
        if pipe.text(key) != Some(&self.previous) {
            return Err(format!("Expected {id}.{key} to be {}", self.previous));
        }
        let mut values = Values::from([(key.into(), Datum::Text(self.node.clone()))]);
        if let Some(y) = self.local_y {
            reference(&mut values, y);
        }
        Ok(write_fields(pipe, &values, author))
    }
}

pub(super) fn check_pipe(model: &Model, id: &str) -> Result<(), String> {
    component::check_span(model, model.get(id).unwrap())?;
    fields::check_stations(model, &BTreeSet::from([id]))
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CornerMode {
    New,
    Convert,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Corner {
    pub node: String,
    pub incoming: String,
    pub outgoing: String,
    pub tangent_in: String,
    pub tangent_out: String,
    pub mode: CornerMode,
    pub radius: Quantity,
    pub geometry_source: String,
    pub flexibility_in_plane: Quantity,
    pub flexibility_out_of_plane: Quantity,
    pub modifier_source: String,
}

fn locate<'a>(data: &'a Draft, id: &str, kind: &str) -> Result<&'a Record, String> {
    data.records
        .iter()
        .find(|r| r.id == id && r.kind == kind)
        .ok_or_else(|| format!("Unknown {kind} {id}"))
}

fn direction(data: &Draft, pipe: &Record, node: &str) -> Result<(&'static str, Point), String> {
    let (near, far) = if pipe.text("from_node") == Some(node) {
        ("from_node", "to_node")
    } else if pipe.text("to_node") == Some(node) {
        ("to_node", "from_node")
    } else {
        return Err(format!("{} does not meet {node}", pipe.id));
    };
    let remote = locate(data, creation::required(pipe, far)?, "node")?;
    Ok((near, creation::position(remote)?))
}

fn new_record(id: &str, kind: &str, author: Author) -> Record {
    Record {
        id: id.into(),
        kind: kind.into(),
        source: source(author),
        kept: Vec::new(),
        fields: BTreeMap::new(),
    }
}

fn point(id: &str, original: &Record, at: Point, author: Author) -> Result<Record, String> {
    let mut node = new_record(id, "node", author);
    let mut values = Values::new();
    for (key, value) in ["x", "y", "z"].into_iter().zip(at) {
        let scale = &original.quantity(key).unwrap().unit;
        let v = convert(value, "m", scale, Dimension::Length).map_err(|e| e.message)?;
        if v == 0. && value != 0. {
            return Err(format!("Cannot represent {id}.{key} in {scale}"));
        }
        values.insert(key.into(), quantity(v, scale));
    }
    write_fields(&mut node, &values, author);
    Ok(node)
}

struct Turn {
    angle: f64,
    start: Point,
    finish: Point,
    travel: Point,
}

fn turn(a: Point, c: Point, b: Point, radius: f64) -> Result<Turn, String> {
    let before = sub(c, a);
    let after = sub(b, c);
    let u = unit(before).ok_or("No incoming direction")?;
    let v = unit(after).ok_or("No outgoing direction")?;
    let angle = kink(u, v).map_err(|e| e.to_string())?;
    if !valid_turn(angle) {
        return Err("A bend needs a turn away from a straight line or reversal".into());
    }
    let distance = radius * tangent_slope(u, v);
    if !distance.is_finite() || distance >= norm(before) || distance >= norm(after) {
        return Err("The requested radius consumes a straight leg".into());
    }
    let start = std::array::from_fn(|i| c[i] - distance * u[i]);
    let finish = std::array::from_fn(|i| c[i] + distance * v[i]);
    Ok(Turn {
        angle,
        start,
        finish,
        travel: u,
    })
}

fn owner<'a>(data: &'a Draft, pipe: &'a Record) -> Option<&'a str> {
    pipe.text("line").or_else(|| {
        data.records
            .iter()
            .find(|r| {
                r.kind == "line" && r.list("elements").is_some_and(|ids| ids.contains(&pipe.id))
            })
            .map(|r| r.id.as_str())
    })
}

impl Corner {
    pub(super) fn check(&self, id: &str) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for name in [
            id,
            &self.node,
            &self.incoming,
            &self.outgoing,
            &self.tangent_in,
            &self.tangent_out,
        ] {
            if !identified(name) || !ids.insert(name) {
                return Err(format!(
                    "Supply distinct unpadded corner identities, found {name}"
                ));
            }
        }
        if self.geometry_source.trim().is_empty() || self.modifier_source.trim().is_empty() {
            return Err("Name the bend geometry and modifier sources".into());
        }
        for factor in [&self.flexibility_in_plane, &self.flexibility_out_of_plane] {
            if factor.unit != "1" || !crate::bend_authoring::admissible_factor(factor.value) {
                return Err("Both flexibility factors must be positive and dimensionless".into());
            }
        }
        self.radius_m().map(drop)
    }

    fn radius_m(&self) -> Result<f64, String> {
        let r = convert(self.radius.value, &self.radius.unit, "m", Dimension::Length)
            .map_err(|e| e.message)?;
        if r <= 0. {
            return Err("Supply a positive bend radius".into());
        }
        Ok(r)
    }

    fn bend(&self, data: &Draft, id: &str, author: Author) -> Result<Record, String> {
        match self.mode {
            CornerMode::New => {
                if data.records.iter().any(|r| r.id == id) {
                    return Err(format!("{id} is already in use"));
                }
                Ok(new_record(id, "bend", author))
            }
            CornerMode::Convert => {
                let marker = locate(data, id, "bend")?;
                if marker.text("from_node") != Some(&self.node)
                    || marker.entered("to_node").is_some()
                {
                    return Err(format!(
                        "{id} is not a single-ended bend marker at {}",
                        self.node
                    ));
                }
                Ok(marker.clone())
            }
        }
    }

    fn check_references(&self, data: &Draft) -> Result<(), String> {
        for row in &data.records {
            if row.kind == "line" {
                continue;
            }
            for leg in [&self.incoming, &self.outgoing] {
                let direct =
                    row.text("element") == Some(leg) || row.text("replaces_span") == Some(leg);
                let listed = ["members", "elements"]
                    .iter()
                    .any(|key| row.list(key).is_some_and(|ids| ids.contains(leg)));
                if direct || listed {
                    return Err(format!(
                        "{} refers to {leg}. Release it before trimming this corner",
                        row.id
                    ));
                }
            }
        }
        Ok(())
    }

    fn membership(
        &self,
        data: &mut Draft,
        line: &str,
        id: &str,
        author: Author,
        related: &mut Vec<String>,
    ) -> Result<(), String> {
        let line = record(data, line).unwrap();
        if let Some(items) = line.list("elements") {
            let mut entries = items
                .iter()
                .filter(|item| *item != id)
                .cloned()
                .collect::<Vec<_>>();
            let index = |leg: &str| entries.iter().position(|member| member == leg).unwrap();
            let a = index(&self.incoming);
            let b = index(&self.outgoing);
            if a.abs_diff(b) != 1 {
                return Err(format!("The corner legs must be neighbours in {}", line.id));
            }
            entries.insert(a.max(b), id.into());
            if entries != items {
                write_fields(
                    line,
                    &Values::from([("elements".into(), Datum::List(entries))]),
                    author,
                );
                related.push(line.id.clone());
            }
        }
        Ok(())
    }

    pub(super) fn insert(
        &self,
        data: &mut Draft,
        id: &str,
        author: Author,
        related: &mut Vec<String>,
    ) -> Result<Written, String> {
        self.check_references(data)?;
        let corner = locate(data, &self.node, "node")?;
        let incoming = locate(data, &self.incoming, "pipe")?;
        let outgoing = locate(data, &self.outgoing, "pipe")?;
        let (in_key, a) = direction(data, incoming, &self.node)?;
        let (out_key, b) = direction(data, outgoing, &self.node)?;
        let geometry = turn(a, creation::position(corner)?, b, self.radius_m()?)?;
        let mut bend = self.bend(data, id, author)?;
        if let Some(angle) = bend.quantity("angle") {
            let existing = convert(angle.value, &angle.unit, "rad", Dimension::Angle)
                .map_err(|e| e.message)?;
            if (existing - geometry.angle).abs()
                > ANGLE_MATCH * geometry.angle.max(existing.abs()).max(1.)
            {
                return Err(format!("{id} conflicts with the corner angle"));
            }
        }
        let line = owner(data, incoming);
        if line != owner(data, outgoing) {
            return Err("The straight legs belong to different lines".into());
        }
        let line = line.map(str::to_owned);
        for key in [
            "material",
            "section",
            "installation_temperature",
            "insulation_thickness",
            "insulation_density",
            "lining_thickness",
            "lining_density",
            "coating_thickness",
            "coating_density",
            "exposed_to_wind",
        ] {
            if incoming.entered(key) != outgoing.entered(key) {
                return Err(format!("Corner legs disagree on {key}"));
            }
            if let Some(slot) = incoming.fields.get(key) {
                bend.fields.insert(key.into(), slot.clone());
            }
        }
        let mut values = Values::from([
            ("from_node".into(), Datum::Text(self.tangent_in.clone())),
            ("to_node".into(), Datum::Text(self.tangent_out.clone())),
            ("radius".into(), Datum::Quantity(self.radius.clone())),
            ("angle".into(), quantity(geometry.angle, "rad")),
            (
                "geometry_source".into(),
                Datum::Text(self.geometry_source.clone()),
            ),
            (
                "modifier_source".into(),
                Datum::Text(self.modifier_source.clone()),
            ),
            (
                "flexibility_in_plane".into(),
                Datum::Quantity(self.flexibility_in_plane.clone()),
            ),
            (
                "flexibility_out_of_plane".into(),
                Datum::Quantity(self.flexibility_out_of_plane.clone()),
            ),
        ]);
        if let Some(name) = &line {
            values.insert("line".into(), Datum::Text(name.clone()));
        }
        reference(&mut values, geometry.travel);
        let written = write_fields(&mut bend, &values, author);
        let t1 = point(&self.tangent_in, corner, geometry.start, author)?;
        let t2 = point(&self.tangent_out, corner, geometry.finish, author)?;
        if let Some(name) = line {
            self.membership(data, &name, id, author, related)?;
        }
        for (leg, key, node) in [
            (&self.incoming, in_key, &self.tangent_in),
            (&self.outgoing, out_key, &self.tangent_out),
        ] {
            let pipe = record(data, leg).unwrap();
            write_fields(
                pipe,
                &Values::from([(key.into(), Datum::Text(node.clone()))]),
                author,
            );
            related.push(leg.clone());
        }
        let index = data.records.iter().position(|r| r.id == self.node).unwrap();
        data.records.splice(index..=index, [t1, t2]);
        related.extend([
            self.node.clone(),
            self.tangent_in.clone(),
            self.tangent_out.clone(),
        ]);
        match self.mode {
            CornerMode::New => data.records.push(bend),
            CornerMode::Convert => *record(data, id).unwrap() = bend,
        }
        Ok(written)
    }

    pub(super) fn verify(&self, model: &Model, id: &str) -> Result<(), String> {
        let bend = model.get(id).unwrap();
        component::check(model, bend)?;
        let a = creation::position(model.get(&self.tangent_in).unwrap())?;
        let b = creation::position(model.get(&self.tangent_out).unwrap())?;
        let y =
            ["local_y_x", "local_y_y", "local_y_z"].map(|key| bend.quantity(key).unwrap().value);
        let arc = arc_geometry(sub(b, a), self.radius_m()?, y).map_err(|e| e.to_string())?;
        for (leg, near, at, tangent, sign) in [
            (&self.incoming, &self.tangent_in, a, arc.tangent_i, 1.),
            (&self.outgoing, &self.tangent_out, b, arc.tangent_j, -1.),
        ] {
            check_pipe(model, leg)?;
            let (_, far) = direction(model.records(), model.get(leg).unwrap(), near)?;
            let axis = unit(sub(at, far)).unwrap().map(|v| v * sign);
            if kink(axis, tangent).map_err(|e| e.to_string())? > TANGENCY_TOLERANCE_RAD {
                return Err(format!("{leg} would not be tangent to {id}"));
            }
        }
        fields::check_stations(model, &BTreeSet::from([id]))
    }
}
