//! Reconnect one end or trim two incident straight pipes to a circular bend.
use super::{
    catalogue::identified, component, creation, fields, record, source, write_fields, Values,
};
use crate::bend_authoring::{norm, sub, tangent_slope, unit, valid_turn, ANGLE_MATCH};
use crate::geometry_operations::convert;
use open_pipe_stress_canonical_json::model::{
    definition::MODEL, Author, Datum, Draft, Entry, Model, Quantity, Record,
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
        let moving = locate(data, id, "pipe")?;
        let key = match self.end {
            PipeEnd::From => "from_node",
            PipeEnd::To => "to_node",
        };
        if moving.text(key) != Some(&self.previous) {
            return Err(format!("Expected {id}.{key} to be {}", self.previous));
        }
        check_terminals(data, moving, &self.previous)?;
        for row in &data.records {
            if row.text("replaces_span") == Some(id)
                || row
                    .list("members")
                    .is_some_and(|ids| ids.iter().any(|s| s == id))
            {
                return Err(format!("Release {} from {id} before reconnecting", row.id));
            }
            if let Some(members) = row.list("members") {
                if interior(data, row, members, &self.node)? {
                    return Err(format!(
                        "Cannot join {id} at {} inside pressure region {}. End the region there first",
                        self.node, row.id
                    ));
                }
            }
        }
        let pipe = record(data, id).unwrap();
        let mut values = Values::from([(key.into(), Datum::Text(self.node.clone()))]);
        if let Some(y) = self.local_y {
            reference(&mut values, y);
        }
        Ok(write_fields(pipe, &values, author))
    }
}

fn same_measure(a: &Record, b: &Record, key: &str, x: f64, y: f64) -> bool {
    let left = a.quantity(key).unwrap();
    let right = b.quantity(key).unwrap();
    if left.unit == right.unit {
        return left.value == right.value;
    }
    same_after_conversion(x, y)
}

pub(super) fn same_after_conversion(x: f64, y: f64) -> bool {
    // Why: Converting two different units to a common scale can round opposite ways.
    (x - y).abs() <= 4. * f64::EPSILON * x.abs().max(y.abs())
}

pub(super) fn same_position(a: &Record, b: &Record) -> Result<bool, String> {
    let left = creation::position(a)?;
    let right = creation::position(b)?;
    Ok(["x", "y", "z"]
        .into_iter()
        .enumerate()
        .all(|(i, key)| same_measure(a, b, key, left[i], right[i])))
}

fn at_node(data: &Draft, end: &Record, node: &str) -> Result<bool, String> {
    match end.text("node") {
        Some(id) => Ok(id == node),
        None => same_position(end, locate(data, node, "node").unwrap()),
    }
}

fn check_terminals(data: &Draft, pipe: &Record, node: &str) -> Result<(), String> {
    let ends = pipe.list("ends").unwrap_or_default();
    for end in data.records.iter().filter(|r| r.kind == "end") {
        if end.text("element") == Some(&pipe.id) || ends.contains(&end.id) {
            if at_node(data, end, node)? {
                return Err(format!("{} still locates the end at {node}", end.id));
            }
        }
    }
    Ok(())
}

fn interior(data: &Draft, region: &Record, members: &[String], node: &str) -> Result<bool, String> {
    let find = |id: &String| data.records.iter().find(|r| r.id == *id).unwrap();
    let touches = members.iter().any(|id| {
        let member = find(id);
        let span = member.text("replaces_span").map_or(member, |span| {
            data.records.iter().find(|r| r.id == span).unwrap()
        });
        ["from_node", "to_node", "branch_node", "run_node"]
            .iter()
            .any(|key| span.text(key) == Some(node))
    });
    if touches {
        for id in region.list("terminals").unwrap_or_default() {
            if at_node(data, find(id), node)? {
                return Ok(false);
            }
        }
    }
    Ok(touches)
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

pub(super) fn point(
    id: &str,
    original: &Record,
    at: Point,
    unit: &str,
    author: Author,
) -> Result<Record, String> {
    let mut node = new_record(id, "node", author);
    let mut values = Values::new();
    for (key, value) in ["x", "y", "z"].into_iter().zip(at) {
        let scale = &original.quantity(key).unwrap().unit;
        let v = convert(value, unit, scale, Dimension::Length).map_err(|e| e.message)?;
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
    let angle = kink(before, after).map_err(|e| e.to_string())?;
    let u = unit(before).ok_or("No incoming direction")?;
    let v = unit(after).ok_or("No outgoing direction")?;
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
    pub(super) fn check(&self, id: &str) -> Result<f64, String> {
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
            if ["line", "end"].contains(&row.kind.as_str()) {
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
        radius: f64,
    ) -> Result<Written, String> {
        self.check_references(data)?;
        let corner = locate(data, &self.node, "node")?;
        let incoming = locate(data, &self.incoming, "pipe")?;
        let outgoing = locate(data, &self.outgoing, "pipe")?;
        let (in_key, a) = direction(data, incoming, &self.node)?;
        let (out_key, b) = direction(data, outgoing, &self.node)?;
        check_terminals(data, incoming, &self.node)?;
        check_terminals(data, outgoing, &self.node)?;
        let geometry = turn(a, creation::position(corner)?, b, radius)?;
        let mut bend = self.bend(data, id, author)?;
        check_terminals(data, &bend, &self.node)?;
        check_angle(&bend, geometry.angle)?;
        let line = owner(data, incoming);
        if line != owner(data, outgoing) {
            return Err("The straight legs belong to different lines".into());
        }
        if owner(data, &bend).is_some_and(|name| Some(name) != line) {
            return Err(format!("{id} already belongs to a different line"));
        }
        let line = line.map(str::to_owned);
        let mut values = Values::new();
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
            if !agrees(incoming, outgoing, key)? {
                return Err(format!("Corner legs disagree on {key}"));
            }
            if let Some(answer) = incoming.entered(key) {
                if bend.entered(key).is_some() {
                    if !agrees(incoming, &bend, key)? {
                        return Err(format!("{id} disagrees with the legs on {key}"));
                    }
                } else {
                    values.insert(key.into(), answer.clone());
                }
            }
        }
        if values.contains_key("section") || values.contains_key("material") {
            fields::invalidate_weight(&mut bend);
        }
        values.extend([
            ("from_node".into(), Datum::Text(self.tangent_in.clone())),
            ("to_node".into(), Datum::Text(self.tangent_out.clone())),
            ("radius".into(), Datum::Quantity(self.radius.clone())),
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
        if bend.entered("angle").is_none() {
            values.insert("angle".into(), quantity(geometry.angle, "rad"));
        }
        reference(&mut values, geometry.travel);
        let written = write_fields(&mut bend, &values, author);
        let [t1, t2] = self.tangents(corner, &geometry, [a, b], radius, author)?;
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

    fn tangents(
        &self,
        corner: &Record,
        geometry: &Turn,
        far: [Point; 2],
        radius: f64,
        author: Author,
    ) -> Result<[Record; 2], String> {
        let t1 = point(&self.tangent_in, corner, geometry.start, "m", author)?;
        let t2 = point(&self.tangent_out, corner, geometry.finish, "m", author)?;
        verify_tangents(far[0], &t1, &t2, far[1], radius, geometry.travel)?;
        Ok([t1, t2])
    }

    pub(super) fn verify(&self, model: &Model, id: &str) -> Result<(), String> {
        let bend = model.get(id).unwrap();
        component::check(model, bend)?;
        check_pipe(model, &self.incoming)?;
        check_pipe(model, &self.outgoing)?;
        fields::check_stations(model, &BTreeSet::from([id]))
    }
}

fn agrees(a: &Record, b: &Record, key: &str) -> Result<bool, String> {
    if let (Some(_), Some(_)) = (a.quantity(key), b.quantity(key)) {
        let domain = &MODEL.types[&MODEL.records["pipe"].fields[key]];
        let dimension = Dimension::from_schema_value(&domain.of[0]).unwrap();
        let magnitude = |row| creation::normalized(row, key, dimension, creation::Range::Signed);
        return Ok(same_measure(a, b, key, magnitude(a)?, magnitude(b)?));
    }
    Ok(a.entered(key) == b.entered(key))
}

fn check_angle(marker: &Record, angle: f64) -> Result<(), String> {
    if marker.entered("angle").is_some() {
        let existing =
            creation::normalized(marker, "angle", Dimension::Angle, creation::Range::Positive)?;
        if (existing - angle).abs() > ANGLE_MATCH * angle.max(existing).max(1.) {
            return Err(format!("{} conflicts with the corner angle", marker.id));
        }
    }
    Ok(())
}

fn check_tangent(id: &str, error: f64) -> Result<(), String> {
    if error > TANGENCY_TOLERANCE_RAD {
        return Err(format!("The bend would not be tangent at {id}"));
    }
    Ok(())
}

// Why: Converting the computed points back into their recorded units can change a very short leg.
fn verify_tangents(
    first: Point,
    start: &Record,
    finish: &Record,
    last: Point,
    radius: f64,
    y: Point,
) -> Result<(), String> {
    let a = creation::position(start)?;
    let b = creation::position(finish)?;
    let arc = arc_geometry(sub(b, a), radius, y).map_err(|e| e.to_string())?;
    for (id, leg, tangent) in [
        (&start.id, sub(a, first), arc.tangent_i),
        (&finish.id, sub(last, b), arc.tangent_j),
    ] {
        let error = kink(leg, tangent).map_err(|e| e.to_string())?;
        check_tangent(id, error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Corner {
        let definition: serde_json::Value = serde_json::from_str(include_str!(
            "../../declarations/insert_bend_at_corner.json"
        ))
        .unwrap();
        serde_json::from_value(definition["example"]["corner"].clone()).unwrap()
    }

    fn position(id: &str, at: Point, scale: &str) -> Record {
        let mut row = new_record(id, "node", Author::Person);
        let values = ["x", "y", "z"]
            .into_iter()
            .zip(at)
            .map(|(key, v)| (key.into(), quantity(v, scale)))
            .collect();
        write_fields(&mut row, &values, Author::Person);
        row
    }

    #[test]
    fn marker_matching_and_tangency_include_the_exact_limit() {
        // Why: Exact binary fractions put this comparison on the inclusive limit.
        let stated = 1_000_000. / 524_288.;
        let boundary: f64 = 999_999. / 524_288.;
        let mut marker = new_record("original", "bend", Author::Person);
        write_fields(
            &mut marker,
            &Values::from([("angle".into(), quantity(stated, "rad"))]),
            Author::Person,
        );
        check_angle(&marker, boundary).unwrap();
        let outside = f64::from_bits(boundary.to_bits() - 1);
        assert_eq!(
            check_angle(&marker, outside).unwrap_err(),
            "original conflicts with the corner angle"
        );
        write_fields(
            &mut marker,
            &Values::from([("angle".into(), quantity(0.25, "rad"))]),
            Author::Person,
        );
        check_angle(&marker, 0.250_000_9).unwrap();
        assert!(check_angle(&marker, 0.250_001_1).is_err());
        check_tangent("first", 0.001).unwrap();
        assert_eq!(
            check_tangent("last", f64::from_bits(0.001_f64.to_bits() + 1)).unwrap_err(),
            "The bend would not be tangent at last"
        );
    }

    #[test]
    fn the_accepted_turn_excludes_both_limiting_angles() {
        let ceiling = std::f64::consts::PI - 1.0e-9;
        assert!(!valid_turn(TANGENCY_TOLERANCE_RAD));
        assert!(valid_turn(f64::from_bits(
            TANGENCY_TOLERANCE_RAD.to_bits() + 1
        )));
        assert!(!valid_turn(ceiling));
        assert!(valid_turn(f64::from_bits(ceiling.to_bits() - 1)));
        assert!(!valid_turn(std::f64::consts::PI));
        assert!(!valid_turn(0.));
        assert!(!valid_turn(f64::NAN));
    }

    #[test]
    fn the_turn_must_fit_each_leg_before_and_after_conversion() {
        let a = [-5., 0., 0.];
        let c = [0.; 3];
        let b = [0., 8., 0.];
        let huge = [f64::MAX, 0., 0.];
        assert_eq!(
            turn(huge, c, b, 1.).err().as_deref(),
            Some("No incoming direction")
        );
        assert_eq!(
            turn(a, c, [0., f64::MAX, 0.], 1.).err().as_deref(),
            Some("No outgoing direction")
        );
        assert!(turn(a, c, [-2., 1., 0.], f64::MAX).is_err());
        for (left, right) in [(5., 8.), (8., 5.), (6., 5.), (5., 6.)] {
            let boundary = turn([-left, 0., 0.], c, [0., right, 0.], 5.);
            assert_eq!(
                boundary.err().as_deref(),
                Some("The requested radius consumes a straight leg")
            );
        }
        let near = turn(a, c, b, f64::from_bits(5f64.to_bits() - 1)).unwrap();
        assert!(near.start[0] > -5.);
        let mut t = turn(a, c, b, 0.5).unwrap();
        assert_eq!(t.start, [-0.5, 0., 0.]);
        assert_eq!(t.finish, [0., 0.5, 0.]);
        let corner = position("turn", c, "mm");
        let actor = Author::Person;
        let metre = position("scale", c, "m");
        let exact = point("one", &metre, [1., 0., 0.], "m", actor).unwrap();
        assert_eq!(exact.quantity("x").unwrap().value, 1.);
        assert!(point("bad", &metre, [1., 0., 0.], "kPa", actor).is_err());
        assert!(point(
            "tiny",
            &position("turn", c, "m"),
            [f64::from_bits(1), 0., 0.],
            "mm",
            actor
        )
        .is_err());
        let plan = sample();
        let both = plan.tangents(&corner, &t, [a, b], 0.5, actor).unwrap();
        assert_eq!(both[0].quantity("x").unwrap().value, -500.);
        assert_eq!(both[1].quantity("y").unwrap().value, 500.);
        assert!(plan.tangents(&corner, &t, [a, b], 0.05, actor).is_err());
        t.finish = huge;
        assert!(plan.tangents(&corner, &t, [a, b], 0.5, actor).is_err());
        t.start = huge;
        assert!(plan.tangents(&corner, &t, [a, b], 0.5, actor).is_err());
    }

    #[test]
    fn stored_positions_must_still_produce_a_real_arc_and_both_tangents() {
        let a = [-2., 0., 0.];
        let b = [0., 3., 0.];
        let start = position("start", [-1., 0., 0.], "m");
        let finish = position("finish", [0., 1., 0.], "m");
        let missing = new_record("blank", "node", Author::Person);
        let y = [1., 0., 0.];
        verify_tangents(a, &start, &finish, b, 1., y).unwrap();
        assert!(verify_tangents(a, &missing, &finish, b, 1., y).is_err());
        assert!(verify_tangents(a, &start, &missing, b, 1., y).is_err());
        assert!(verify_tangents(a, &start, &finish, b, 0.2, y).is_err());
        assert!(verify_tangents([-1., 0., 0.], &start, &finish, b, 1., y).is_err());
        for (left, right, id) in [([-2., 0.1, 0.], b, "start"), (a, [0.1, 3., 0.], "finish")] {
            let message = verify_tangents(left, &start, &finish, right, 1., y).unwrap_err();
            assert!(message.contains(id), "{message}");
        }
        let mut pipe = new_record("pipe", "pipe", Author::Person);
        let links = Values::from([
            ("from_node".into(), Datum::Text("start".into())),
            ("to_node".into(), Datum::Text("missing".into())),
        ]);
        write_fields(&mut pipe, &links, Author::Person);
        let data = Draft {
            schema_version: "1.0.0".into(),
            project: new_record("project", "project", Author::Person),
            records: vec![start, finish],
        };
        assert!(direction(&data, &pipe, "start")
            .unwrap_err()
            .contains("missing"));
    }
}
