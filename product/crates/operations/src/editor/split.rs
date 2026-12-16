//! Divide one straight member and keep the same physical stations, loads and outer ends.
use super::{
    catalogue::identified, component, creation, load, record, routing, source, write_fields, Values,
};
use crate::geometry_operations::{add, convert, scale, sub};
use open_pipe_stress_canonical_json::model::{
    same_after_conversion, Author, Datum, Draft, Entry, Model, Quantity, Record,
};
use open_pipe_stress_units::Dimension;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub fraction: f64,
    pub new_node: String,
    pub new_pipe: String,
}

fn quantity(value: f64, unit: &str) -> Datum {
    Datum::Quantity(Quantity {
        value,
        unit: unit.into(),
    })
}

fn set(row: &mut Record, field: &str, value: Datum, author: Author) {
    write_fields(row, &Values::from([(field.into(), value)]), author);
}

fn continuation(row: &Record, id: &str, author: Author) -> Record {
    // Why: A split retains the original physical inputs and their sources.
    let mut next = row.clone();
    next.id = id.into();
    next.source = source(author);
    next.kept.clear();
    next
}

impl Split {
    pub(super) fn check(&self, id: &str) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for name in [id, &self.new_node, &self.new_pipe] {
            if !identified(name) || !ids.insert(name) {
                return Err(format!(
                    "Give distinct unpadded split identities, found {name}"
                ));
            }
        }
        if self.fraction <= 0. || self.fraction >= 1. {
            return Err("Split fraction must be strictly between zero and one".into());
        }
        Ok(())
    }

    fn join(&self, a: &Record, b: &Record, author: Author) -> Result<Record, String> {
        let axes = ["x", "y", "z"];
        let start = axes.map(|key| a.quantity(key).unwrap().value);
        let mut end = start;
        for (i, key) in axes.iter().enumerate() {
            let from = a.quantity(key).unwrap();
            let to = b.quantity(key).unwrap();
            end[i] = convert(to.value, &to.unit, &from.unit, Dimension::Length)
                .map_err(|e| e.message)?;
        }
        let point = add(start, scale(sub(end, start), self.fraction));
        let mut node = Record {
            kind: "node".into(),
            id: self.new_node.clone(),
            source: source(author),
            kept: Vec::new(),
            fields: BTreeMap::new(),
        };
        for (key, v) in axes.into_iter().zip(point) {
            set(
                &mut node,
                key,
                quantity(v, &a.quantity(key).unwrap().unit),
                author,
            );
        }
        creation::position(&node)?;
        Ok(node)
    }

    pub(super) fn insert(
        &self,
        before: &Model,
        data: &mut Draft,
        id: &str,
        author: Author,
        related: &mut Vec<String>,
    ) -> Result<BTreeMap<String, Entry>, String> {
        let original = before
            .get(id)
            .filter(|r| r.kind == "pipe")
            .ok_or_else(|| format!("Unknown pipe {id}"))?;
        let mut ids = data.identities();
        for name in [&self.new_pipe, &self.new_node] {
            if !ids.insert(name.clone()) {
                return Err(format!("Split identity {name} is already in use"));
            }
        }
        component::check_span(before, original)?;
        let from = before.get(original.text("from_node").unwrap()).unwrap();
        let to = before.get(original.text("to_node").unwrap()).unwrap();
        let node = self.join(from, to, author)?;
        let cut = Cut {
            from,
            to,
            node: &node,
            fraction: self.fraction,
        };
        let mut first_values =
            Values::from([("to_node".into(), Datum::Text(self.new_node.clone()))]);
        let mut tail = continuation(original, &self.new_pipe, author);
        set(
            &mut tail,
            "from_node",
            Datum::Text(self.new_node.clone()),
            author,
        );
        for key in [
            "number",
            "component_weight",
            "centre_of_gravity_x",
            "centre_of_gravity_y",
            "centre_of_gravity_z",
        ] {
            tail.fields.remove(key);
        }
        if let Some(ends) = original.list("ends") {
            let mut left = Vec::new();
            let mut right = Vec::new();
            for end in ends {
                let row = before.get(end).unwrap();
                if row.text("element").is_some_and(|owner| owner != id) {
                    return Err(format!("End {end} belongs to a different element"));
                }
                if cut.at_end(row)? {
                    right.push(end.clone());
                } else {
                    left.push(end.clone());
                }
            }
            first_values.insert("ends".into(), Datum::List(left));
            set(&mut tail, "ends", Datum::List(right), author);
        }
        let entries = write_fields(record(data, id).unwrap(), &first_values, author);
        let mut companions = BTreeMap::from([(id.to_owned(), self.new_pipe.clone())]);
        let mut added = Vec::new();
        for row in &mut data.records {
            if row.text("replaces_span") == Some(id) {
                return Err(format!(
                    "Joint {} replaces {id}. Release that span before splitting",
                    row.id
                ));
            }
            if row.text("element") != Some(id) {
                continue;
            }
            let mut updates = Values::new();
            let piece = cut.partition(row, &mut updates)?;
            match piece {
                Part::First => {}
                Part::Second => {
                    updates.insert("element".into(), Datum::Text(self.new_pipe.clone()));
                }
                Part::Both(mut values) => {
                    let mut name = format!("{}:{}", self.new_pipe, row.id);
                    while ids.contains(&name) {
                        name.push(':');
                    }
                    ids.insert(name.clone());
                    let mut other = continuation(row, &name, author);
                    // Why: A new boundary at the cut can have the same number as the original outer end.
                    for (left, right) in [("end", "start"), ("end_fraction", "start_fraction")] {
                        if updates.contains_key(left) {
                            row.fields.remove(left);
                            other.fields.remove(right);
                        }
                    }
                    values.insert("element".into(), Datum::Text(self.new_pipe.clone()));
                    write_fields(&mut other, &values, author);
                    companions.insert(row.id.clone(), name);
                    added.push(other);
                }
            }
            write_fields(row, &updates, author);
        }
        for row in &mut added {
            for key in ["reuse_temperature", "reuse_pressure", "reuse_contents"] {
                if let Some(link) = row.text(key) {
                    let source = &companions[link];
                    set(row, key, Datum::Text(source.clone()), author);
                }
            }
        }
        data.records.extend([node, tail]);
        data.records.extend(added);
        for row in &mut data.records {
            expand(row, &companions, author);
            if row.id != id && before.get(&row.id) != Some(row) {
                related.push(row.id.clone());
            }
        }
        Ok(entries)
    }

    pub(super) fn verify(&self, model: &Model, first: &str) -> Result<(), String> {
        routing::check_pipe(model, first)?;
        routing::check_pipe(model, &self.new_pipe)?;
        for row in &model.records().records {
            if let Some(id) = row.text("element") {
                if [first, &self.new_pipe].contains(&id) {
                    match row.kind.as_str() {
                        "wind_span" => load::check(model, row)?,
                        "distributed_load" => load::interval(model, model.get(id).unwrap(), row)?,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}

fn expanded(ids: &[String], companions: &BTreeMap<String, String>) -> Vec<String> {
    let mut list = Vec::new();
    for id in ids {
        list.push(id.clone());
        if let Some(second) = companions.get(id) {
            list.push(second.clone());
        }
    }
    list
}

fn expand(row: &mut Record, companions: &BTreeMap<String, String>, author: Author) {
    for key in ["elements", "members", "spans", "loads", "resisted_loads"] {
        if let Some(old) = row.list(key) {
            let new = expanded(old, companions);
            if new != old {
                set(row, key, Datum::List(new), author);
            }
        }
    }
    if let Some(Datum::List(list)) = row
        .fields
        .get_mut("resisted_loads")
        .and_then(|f| f.offered.as_mut())
    {
        *list = expanded(list, companions);
    }
}

struct Cut<'a> {
    from: &'a Record,
    to: &'a Record,
    node: &'a Record,
    fraction: f64,
}

enum Part {
    First,
    Second,
    Both(Values),
}

impl Cut<'_> {
    fn at_end(&self, row: &Record) -> Result<bool, String> {
        let at = if let Some(node) = row.text("node") {
            [self.from.id == node, self.to.id == node]
        } else {
            [
                routing::same_position(row, self.from)?,
                routing::same_position(row, self.to)?,
            ]
        };
        match at {
            [true, false] => Ok(false),
            [false, true] => Ok(true),
            _ => Err(format!(
                "Locate end {} at one outer node before splitting",
                row.id
            )),
        }
    }

    fn partition(&self, row: &Record, updates: &mut Values) -> Result<Part, String> {
        match row.kind.as_str() {
            "operating_values" | "test_values" => Ok(Part::Both(Values::new())),
            "end" => Ok(if self.at_end(row)? {
                Part::Second
            } else {
                Part::First
            }),
            "intensification" => match creation::required(row, "place")? {
                "start" => Ok(Part::First),
                "end" => Ok(Part::Second),
                "along" => self.station(row, updates),
                _ => Err(format!("{} needs a station on the pipe", row.id)),
            },
            "distributed_load" => self.distributed(row, updates),
            "wind_span" => self.wind(row, updates),
            _ => self.station(row, updates),
        }
    }

    fn measure(&self, row: &Record, key: &str) -> Result<Measure, String> {
        let q = row
            .quantity(key)
            .ok_or_else(|| creation::missing(row, key))?;
        let cut = creation::distance(self.from, self.node, &q.unit)?;
        let total = creation::distance(self.from, self.to, &q.unit)?;
        // Why: On a sloping run the two measured lengths need not add to the rounded original length.
        let from_cut = q.value - cut;
        let remaining = total - q.value;
        let after = if from_cut >= remaining {
            creation::distance(self.node, self.to, &q.unit)? - remaining
        } else if same_after_conversion(q.value, cut)
            && ["x", "y", "z"].iter().any(|key| {
                let start = self.from.quantity(key).unwrap();
                (start.unit != q.unit || self.to.quantity(key).unwrap().unit != q.unit)
                    && start.value != self.node.quantity(key).unwrap().value
            })
        {
            0.
        } else {
            from_cut
        };
        Ok(Measure {
            cut: quantity(cut, &q.unit),
            after: quantity(after, &q.unit),
            distance: after,
            needs_clamp: after == 0. && from_cut > 0.,
        })
    }

    fn station(&self, row: &Record, updates: &mut Values) -> Result<Part, String> {
        let m = self.measure(row, "distance")?;
        if m.distance > 0. {
            updates.insert("distance".into(), m.after);
            return Ok(Part::Second);
        }
        if m.needs_clamp {
            updates.insert("distance".into(), m.cut);
        }
        Ok(Part::First)
    }

    fn distributed(&self, row: &Record, updates: &mut Values) -> Result<Part, String> {
        if row.entered("start").is_none() && row.entered("end").is_none() {
            return Ok(Part::Both(Values::new()));
        }
        let start = self.measure(row, "start")?;
        let end = self.measure(row, "end")?;
        if end.distance <= 0. {
            if end.needs_clamp {
                updates.insert("end".into(), end.cut);
            }
            return Ok(Part::First);
        }
        let mut right = Values::from([("end".into(), end.after)]);
        if start.distance >= 0. {
            right.insert("start".into(), start.after);
            *updates = right;
            return Ok(Part::Second);
        }
        updates.insert("end".into(), end.cut);
        right.insert(
            "start".into(),
            quantity(0., &row.quantity("start").unwrap().unit),
        );
        Ok(Part::Both(right))
    }

    fn wind(&self, row: &Record, updates: &mut Values) -> Result<Part, String> {
        let start = creation::normalized(
            row,
            "start_fraction",
            Dimension::Dimensionless,
            creation::Range::Signed,
        )?;
        let end = creation::normalized(
            row,
            "end_fraction",
            Dimension::Dimensionless,
            creation::Range::Signed,
        )?;
        let span = |a: f64, b: f64| {
            Values::from([
                ("start_fraction".into(), quantity(a, "1")),
                ("end_fraction".into(), quantity(b, "1")),
            ])
        };
        let f = self.fraction;
        if end <= f {
            *updates = span(start / f, end / f);
            Ok(Part::First)
        } else if start >= f {
            *updates = span((start - f) / (1. - f), (end - f) / (1. - f));
            Ok(Part::Second)
        } else {
            *updates = span(start / f, 1.);
            Ok(Part::Both(span(0., (end - f) / (1. - f))))
        }
    }
}

struct Measure {
    cut: Datum,
    after: Datum,
    distance: f64,
    needs_clamp: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: &str, x: f64, unit: &str) -> Record {
        let mut r = Record {
            id: id.into(),
            kind: "node".into(),
            source: source(Author::Person),
            fields: BTreeMap::new(),
            kept: Vec::new(),
        };
        for (axis, v) in [("x", x), ("y", 0.), ("z", 0.)] {
            set(&mut r, axis, quantity(v, unit), Author::Person);
        }
        r
    }

    #[test]
    fn coordinate_and_distance_conversions_must_be_representable_on_both_sides() {
        let zero = at("start", 0., "mm");
        let last = at("end", 2., "mm");
        let midpoint = at("join", 1., "mm");
        let huge = at("huge", f64::MAX, "m");
        let step = Split {
            fraction: 0.5,
            new_node: "join".into(),
            new_pipe: "tail".into(),
        };
        assert!(step.join(&zero, &huge, Author::Assistant).is_err());
        assert!(step
            .join(&zero, &at("small", 4e-321, "mm"), Author::Person)
            .is_err());
        let mut action = at("end", 0., "mm");
        set(&mut action, "distance", quantity(2., "mm"), Author::Person);
        let cut = Cut {
            from: &zero,
            to: &last,
            node: &midpoint,
            fraction: 0.5,
        };
        assert_eq!(cut.measure(&action, "distance").unwrap().distance, 1.);
        let mut at_join = action.clone();
        set(&mut at_join, "distance", quantity(1., "mm"), Author::Person);
        let mut changes = Values::new();
        assert!(matches!(
            cut.station(&at_join, &mut changes),
            Ok(Part::First)
        ));
        assert!(changes.is_empty());
        assert!(Cut { node: &huge, ..cut }
            .measure(&action, "distance")
            .is_err());
        assert!(Cut { to: &huge, ..cut }
            .measure(&action, "distance")
            .is_err());
        let neg = at("minus", -1e308, "m");
        let pos = at("plus", 1e308, "m");
        set(
            &mut action,
            "distance",
            quantity(1e308, "m"),
            Author::Person,
        );
        assert!(Cut {
            node: &neg,
            to: &pos,
            ..cut
        }
        .measure(&action, "distance")
        .is_err());
        let mut incomplete = last.clone();
        incomplete.fields.remove("z");
        assert!(Cut {
            from: &incomplete,
            ..cut
        }
        .at_end(&action)
        .is_err());
        assert!(Cut {
            to: &incomplete,
            ..cut
        }
        .at_end(&action)
        .is_err());
    }
}
